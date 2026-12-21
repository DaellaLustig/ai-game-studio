//! Generación estructurada de videojuegos para AI Game Studio.
//! Ollama interpreta la petición y Rust construye el GameSpec.

use axum::{Json, http::StatusCode};
use models::{
    GenerationRequest, GenerationResponse, ModelCapability, ModelError, ModelProvider, ProviderInfo,
};
use protocol::{
    AssetKind, AssetSpec, AssetStatus, ComponentSpec, ControlBinding, EntitySpec, GameDimension,
    GameSpec, MechanicSpec, SceneSpec, TransformSpec, Vec3Spec,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{future::Future, pin::Pin};

const PROVIDER_ID: &str = "ollama";

// -----------------------------------------------------------------------------
// OLLAMA
// -----------------------------------------------------------------------------

#[derive(Clone)]
pub struct OllamaProvider {
    client: reqwest::Client,
    endpoint: String,
    model: String,
}

#[derive(serde::Serialize)]
struct OllamaRequest {
    model: String,
    system: String,
    prompt: String,
    format: Value,
    stream: bool,
    options: Value,
}

#[derive(Deserialize)]
struct OllamaResponse {
    response: String,
}

impl OllamaProvider {
    pub fn new() -> Result<Self, ModelError> {
        let endpoint =
            std::env::var("OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".into());

        let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "qwen2.5:0.5b".into());

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .map_err(|error| ModelError::new(PROVIDER_ID, error.to_string()))?;

        Ok(Self {
            client,
            endpoint: endpoint.trim_end_matches('/').to_string(),
            model,
        })
    }
}

impl ModelProvider for OllamaProvider {
    fn info(&self) -> ProviderInfo {
        ProviderInfo::new(
            PROVIDER_ID,
            "Ollama",
            vec![ModelCapability::Text, ModelCapability::StructuredOutput],
        )
    }

    fn generate<'a>(
        &'a self,
        request: &'a GenerationRequest,
    ) -> Pin<Box<dyn Future<Output = Result<GenerationResponse, ModelError>> + Send + 'a>> {
        Box::pin(async move {
            let model = request.model.as_deref().unwrap_or(&self.model).to_string();

            let payload = OllamaRequest {
                model: model.clone(),
                system: request.system_prompt.clone(),
                prompt: request.user_prompt.clone(),
                format: game_brief_schema(),
                stream: false,
                options: json!({
                    "temperature": 0.1,
                    "top_p": 0.8,
                    "repeat_penalty": 1.15,
                    "num_predict": 192,
                    "num_ctx": 2048
                }),
            };

            let response = self
                .client
                .post(format!("{}/api/generate", self.endpoint))
                .json(&payload)
                .send()
                .await
                .map_err(|error| {
                    ModelError::new(
                        PROVIDER_ID,
                        format!("No se pudo conectar con Ollama: {error}"),
                    )
                })?;

            let status = response.status();

            if !status.is_success() {
                let body = response.text().await.unwrap_or_default();

                return Err(ModelError::new(
                    PROVIDER_ID,
                    format!("Ollama respondió {status}: {body}"),
                ));
            }

            let result: OllamaResponse = response.json().await.map_err(|error| {
                ModelError::new(
                    PROVIDER_ID,
                    format!("Respuesta inválida de Ollama: {error}"),
                )
            })?;

            Ok(GenerationResponse::new(PROVIDER_ID, model, result.response))
        })
    }
}

// -----------------------------------------------------------------------------
// RESPUESTA COMPACTA DEL MODELO
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct GameBrief {
    #[serde(default)]
    title: String,

    #[serde(default)]
    description: String,

    #[serde(default)]
    genre: String,

    #[serde(default)]
    player: String,

    #[serde(default)]
    environment: String,
}

fn game_brief_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": { "type": "string" },
            "description": { "type": "string" },
            "genre": { "type": "string" },
            "player": { "type": "string" },
            "environment": { "type": "string" }
        },
        "required": [
            "title",
            "description",
            "genre",
            "player",
            "environment"
        ],
        "additionalProperties": false
    })
}

// -----------------------------------------------------------------------------
// ENDPOINT
// -----------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct GenerateGameInput {
    pub prompt: String,
}

pub async fn generate_game(
    Json(input): Json<GenerateGameInput>,
) -> Result<Json<GameSpec>, (StatusCode, String)> {
    let prompt = input.prompt.trim();

    if prompt.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "La descripción del videojuego está vacía".into(),
        ));
    }

    // 2048 is a deterministic, fully Rust-generated vertical slice. It must not
    // depend on a model inventing mechanics that this Runtime cannot execute.
    if is_2048_request(prompt) {
        let game = build_2048_game_spec(
            GameBrief {
                title: "2048".into(),
                description: prompt.into(),
                genre: "Puzzle numérico".into(),
                player: String::new(),
                environment: String::new(),
            },
            prompt,
        );
        return Ok(Json(game));
    }

    let provider = OllamaProvider::new().map_err(internal_error)?;

    let system_prompt = r#"
Eres el diseñador de videojuegos de AI Game Studio.

Analiza la petición y devuelve exclusivamente un objeto JSON.

Campos:
- title: título corto y creativo.
- description: descripción breve del videojuego.
- genre: género.
- player: personaje principal.
- environment: escenario principal.

Reglas:
- No incluyas arrays.
- No incluyas mecánicas.
- No incluyas objetos.
- No incluyas escenas.
- No incluyas explicaciones.
- No inventes elementos que contradigan la petición.
- Respeta exactamente el esquema JSON.
"#;

    let request = GenerationRequest::new(system_prompt, prompt);

    let response = provider.generate(&request).await.map_err(internal_error)?;

    let brief: GameBrief = serde_json::from_str(&response.content).map_err(|error| {
        eprintln!(
            "JSON compacto incompatible: {}\n{}",
            error, response.content
        );

        (
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("No se pudo interpretar la descripción: {error}"),
        )
    })?;

    let game = build_game_spec(brief, prompt);

    let validation_issues = game.validate();
    if !validation_issues.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
                "La generación produjo un GameSpec no válido: {}",
                validation_issues
                    .iter()
                    .take(5)
                    .map(|issue| format!("{}: {}", issue.path, issue.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        ));
    }

    println!(
        "GameSpec generado: {} mediante {}/{}",
        game.title, response.provider, response.model
    );

    Ok(Json(game))
}

fn is_2048_request(prompt: &str) -> bool {
    let prompt = prompt.to_lowercase();
    prompt.contains("2048")
        || prompt.contains("dos mil cuarenta y ocho")
        || (prompt.contains("fusion") || prompt.contains("fusión"))
            && (prompt.contains("fichas") || prompt.contains("tiles"))
}

fn build_2048_game_spec(mut brief: GameBrief, original_prompt: &str) -> GameSpec {
    if brief.title.trim().is_empty() || brief.title.eq_ignore_ascii_case("desconocido") {
        brief.title = "2048 — Fusión".into();
    }
    if brief.description.trim().is_empty() {
        brief.description = original_prompt.into();
    }
    if brief.genre.trim().is_empty() {
        brief.genre = "Puzzle numérico".into();
    }

    let mut game = GameSpec::new(brief.title);
    game.description = brief.description;
    game.genre = brief.genre;
    game.dimension = GameDimension::TwoD;
    game.target_platforms = requested_target_platforms(original_prompt);
    game.controls = vec![
        ControlBinding {
            action: "move_up".into(),
            input: "ArrowUp / W".into(),
            description: "Desplazar las fichas hacia arriba".into(),
        },
        ControlBinding {
            action: "move_down".into(),
            input: "ArrowDown / S".into(),
            description: "Desplazar las fichas hacia abajo".into(),
        },
        ControlBinding {
            action: "move_left".into(),
            input: "ArrowLeft / A".into(),
            description: "Desplazar las fichas hacia la izquierda".into(),
        },
        ControlBinding {
            action: "move_right".into(),
            input: "ArrowRight / D".into(),
            description: "Desplazar las fichas hacia la derecha".into(),
        },
        ControlBinding {
            action: "restart".into(),
            input: "R".into(),
            description: "Empezar una partida nueva".into(),
        },
    ];
    game.mechanics.push(MechanicSpec {
        id: "2048_merge_grid".into(),
        name: "Desplazar y fusionar fichas".into(),
        description: "En una cuadrícula 4×4, las fichas iguales se fusionan una sola vez por movimiento. Cada turno válido añade una ficha 2 o 4; el objetivo es alcanzar 2048.".into(),
        rules: json!({ "mode": "2048", "width": 4, "height": 4, "target": 2048, "spawn_values": [2, 4], "spawn_weights": [0.9, 0.1], "one_merge_per_tile_per_turn": true }),
    });
    game.scenes.push(SceneSpec {
        id: "main".into(),
        name: "Tablero 2048".into(),
        description:
            "Desliza las fichas con las flechas o WASD. Une valores iguales hasta llegar a 2048."
                .into(),
        entities: vec![EntitySpec {
            id: "board".into(),
            name: "Cuadrícula 4×4".into(),
            entity_type: "2048_board".into(),
            transform: TransformSpec::default(),
            components: vec![ComponentSpec {
                kind: "game_mode".into(),
                properties: json!({ "mode": "2048", "width": 4, "height": 4, "target": 2048 }),
            }],
            asset_id: None,
        }],
    });
    game
}

fn requested_target_platforms(prompt: &str) -> Vec<String> {
    let prompt = prompt.to_lowercase();
    if prompt.contains("android") {
        vec!["android".into()]
    } else if prompt.contains("ios") || prompt.contains("iphone") || prompt.contains("ipad") {
        vec!["ios".into()]
    } else if prompt.contains("consola") || prompt.contains("console") {
        vec!["console_mod".into()]
    } else if prompt.contains("pc")
        || prompt.contains("escritorio")
        || prompt.contains("desktop")
        || prompt.contains("windows")
        || prompt.contains("linux")
    {
        vec!["linux".into(), "windows".into(), "macos".into()]
    } else if prompt.contains("web") || prompt.contains("navegador") || prompt.contains("browser") {
        vec!["web".into()]
    } else {
        vec![
            "web".into(),
            "linux".into(),
            "windows".into(),
            "macos".into(),
        ]
    }
}

// -----------------------------------------------------------------------------
// CONSTRUCCIÓN DEL GAME SPEC
// -----------------------------------------------------------------------------

fn build_game_spec(mut brief: GameBrief, original_prompt: &str) -> GameSpec {
    let prompt = original_prompt.to_lowercase();

    let dimension = infer_dimension(&prompt);

    if brief.genre.trim().is_empty() || brief.genre.eq_ignore_ascii_case("desconocido") {
        brief.genre = infer_genre(&prompt);
    }

    let detected_player = infer_player(&prompt);

    if detected_player != "Jugador" {
        brief.player = detected_player;
    } else if brief.player.trim().is_empty() || brief.player.eq_ignore_ascii_case("desconocido") {
        brief.player = "Jugador".into();
    }

    let detected_environment = infer_environment(&prompt);

    if detected_environment != "Escenario principal" {
        brief.environment = detected_environment;
    } else if brief.environment.trim().is_empty()
        || brief.environment.eq_ignore_ascii_case("desconocido")
        || brief.environment.to_lowercase().contains("aventura 2d")
    {
        brief.environment = "Escenario principal".into();
    }

    if brief.description.trim().is_empty() || brief.description.eq_ignore_ascii_case("desconocido")
    {
        brief.description = original_prompt.to_string();
    }

    let invalid_title = brief.title.trim().is_empty()
        || brief.title.eq_ignore_ascii_case("desconocido")
        || brief.title.eq_ignore_ascii_case("unknown")
        || brief.title.eq_ignore_ascii_case("untitled");

    if invalid_title {
        brief.title = infer_title(&prompt, &brief.environment);
    }

    let mut assets = Vec::new();
    let mut entities = Vec::new();

    // PERSONAJE

    let player_asset_id = "asset_player".to_string();

    assets.push(AssetSpec {
        id: player_asset_id.clone(),
        name: brief.player.clone(),
        kind: AssetKind::Character,
        prompt: format!(
            "Personaje de videojuego: {}. Estilo: {}.",
            brief.player, brief.genre
        ),
        uri: None,
        status: AssetStatus::Planned,
    });

    entities.push(make_entity(
        "entity_player",
        &brief.player,
        "player",
        &player_asset_id,
        -3.0,
        0.0,
    ));

    // ESCENARIO

    let environment_asset_id = "asset_environment".to_string();

    assets.push(AssetSpec {
        id: environment_asset_id.clone(),
        name: brief.environment.clone(),
        kind: AssetKind::Environment,
        prompt: format!(
            "Escenario de videojuego: {}. Estilo: {}.",
            brief.environment, brief.genre
        ),
        uri: None,
        status: AssetStatus::Planned,
    });

    entities.push(make_entity(
        "entity_environment",
        &brief.environment,
        "environment",
        &environment_asset_id,
        0.0,
        -2.0,
    ));

    // OBJETOS Y DISTRIBUCIÓN ESPACIAL

    let objects = infer_requested_objects(&prompt);

    let mut object_index = 0usize;
    let mut crystal_index = 0usize;

    for object in objects {
        for index in 0..object.quantity {
            object_index += 1;

            let entity_name = if object.quantity > 1 {
                format!("{} {}", object.name, index + 1)
            } else {
                object.name.clone()
            };

            let entity_id = format!("entity_object_{object_index}");
            let asset_id = format!("asset_object_{object_index}");

            assets.push(AssetSpec {
                id: asset_id.clone(),
                name: entity_name.clone(),
                kind: AssetKind::Object,
                prompt: format!(
                    "Recurso visual interactivo: {}. Tipo: {}.",
                    entity_name, object.entity_type
                ),
                uri: None,
                status: AssetStatus::Planned,
            });

            let (x, y) = match object.entity_type.as_str() {
                "key" => (-1.2 + index as f32 * 0.8, 0.0),

                "crystal" => {
                    let i = crystal_index;
                    crystal_index += 1;

                    let y = if i % 2 == 0 { 0.35 } else { 0.9 };
                    (0.8 + i as f32 * 1.6, y)
                }

                "door" => (5.4 + index as f32 * 1.2, 0.0),

                "coin" => {
                    let column = (index % 4) as f32;
                    let row = (index / 4) as f32;
                    (column * 1.4, 0.5 + row * 1.2)
                }

                "chest" => (2.0 + index as f32 * 1.5, 0.0),

                _ => {
                    let column = (object_index % 4) as f32;
                    let row = (object_index / 4) as f32;
                    (column * 1.5, row * 1.2)
                }
            };

            entities.push(make_entity(
                &entity_id,
                &entity_name,
                &object.entity_type,
                &asset_id,
                x,
                y,
            ));
        }
    }

    // MECÁNICAS

    let crystal_count = entities
        .iter()
        .filter(|entity| entity.entity_type == "crystal")
        .count();

    let has_key = entities.iter().any(|entity| entity.entity_type == "key");

    let has_door = entities.iter().any(|entity| entity.entity_type == "door");

    let mut mechanics = vec![
        MechanicSpec {
            id: "mechanic_movement".into(),
            name: "Movimiento del jugador".into(),
            description: "El jugador puede desplazarse por el escenario.".into(),
            rules: json!({
                "actions": ["move_left", "move_right", "move_up", "move_down"]
            }),
        },
        MechanicSpec {
            id: "mechanic_interaction".into(),
            name: "Interacción con objetos".into(),
            description: "El jugador recoge objetos al acercarse a ellos.".into(),
            rules: json!({
                "interaction": "proximity",
                "collectible_objects": true
            }),
        },
    ];

    if has_door {
        mechanics.push(MechanicSpec {
            id: "mechanic_level_completion".into(),
            name: "Completar el nivel".into(),
            description: "El jugador debe cumplir los objetivos para abrir la puerta.".into(),
            rules: json!({
                "requires_key": has_key,
                "required_crystals": crystal_count,
                "door_interaction": "press_e",
                "win_condition": "open_door"
            }),
        });
    }

    // ESCENA

    let scene = SceneSpec {
        id: "scene_main".into(),
        name: brief.environment.clone(),
        description: brief.description.clone(),
        entities,
    };

    GameSpec {
        schema_version: 1,
        title: brief.title,
        description: brief.description,
        genre: brief.genre,
        dimension,
        target_platforms: requested_target_platforms(original_prompt),
        controls: vec![
            ControlBinding {
                action: "move_left".into(),
                input: "A / ArrowLeft".into(),
                description: "Mover a la izquierda.".into(),
            },
            ControlBinding {
                action: "move_right".into(),
                input: "D / ArrowRight".into(),
                description: "Mover a la derecha.".into(),
            },
            ControlBinding {
                action: "move_up".into(),
                input: "W / ArrowUp".into(),
                description: "Mover hacia arriba.".into(),
            },
            ControlBinding {
                action: "move_down".into(),
                input: "S / ArrowDown".into(),
                description: "Mover hacia abajo.".into(),
            },
            ControlBinding {
                action: "interact".into(),
                input: "E".into(),
                description: "Interactuar con la puerta.".into(),
            },
        ],
        mechanics,
        assets,
        scenes: vec![scene],
    }
}

// -----------------------------------------------------------------------------
// INFERENCIAS
// -----------------------------------------------------------------------------

fn infer_dimension(prompt: &str) -> GameDimension {
    let asks_3d = [
        "3d",
        "3-d",
        "tres dimensiones",
        "tridimensional",
        "tridimensionales",
    ]
    .iter()
    .any(|term| prompt.contains(term));

    let asks_2d = [
        "2d",
        "2-d",
        "dos dimensiones",
        "bidimensional",
        "bidimensionales",
    ]
    .iter()
    .any(|term| prompt.contains(term));

    if asks_3d && !asks_2d {
        GameDimension::ThreeD
    } else {
        GameDimension::TwoD
    }
}

fn infer_genre(prompt: &str) -> String {
    if prompt.contains("plataformas") {
        "platformer".into()
    } else if prompt.contains("rol") || prompt.contains("rpg") {
        "rpg".into()
    } else if prompt.contains("puzzle") || prompt.contains("rompecabezas") {
        "puzzle".into()
    } else if prompt.contains("terror") {
        "horror".into()
    } else if prompt.contains("acción") || prompt.contains("accion") {
        "action".into()
    } else {
        "adventure".into()
    }
}

fn infer_title(prompt: &str, environment: &str) -> String {
    if environment != "Escenario principal" {
        format!("Aventura en {}", environment.to_lowercase())
    } else if prompt.contains("cristal") {
        "El misterio de los cristales".into()
    } else {
        "Nueva aventura".into()
    }
}

fn infer_player(prompt: &str) -> String {
    if prompt.contains("exploradora") {
        "Exploradora".into()
    } else if prompt.contains("explorador") {
        "Explorador".into()
    } else if prompt.contains("caballera") {
        "Caballera".into()
    } else if prompt.contains("caballero") {
        "Caballero".into()
    } else if prompt.contains("maga") {
        "Maga".into()
    } else if prompt.contains("mago") {
        "Mago".into()
    } else if prompt.contains("princesa") {
        "Princesa".into()
    } else if prompt.contains("robot") {
        "Robot".into()
    } else {
        "Jugador".into()
    }
}

fn infer_environment(prompt: &str) -> String {
    if contains_any(prompt, &["bosque", "bosques"]) {
        "Bosque".into()
    } else if prompt.contains("desierto") {
        "Desierto".into()
    } else if prompt.contains("castillo") {
        "Castillo".into()
    } else if contains_any(prompt, &["caverna", "cavernas", "cueva", "cuevas"]) {
        "Caverna".into()
    } else if prompt.contains("espacio") {
        "Espacio".into()
    } else if prompt.contains("fantasía") || prompt.contains("fantasia") {
        "Mundo de fantasía".into()
    } else {
        "Escenario principal".into()
    }
}

// -----------------------------------------------------------------------------
// OBJETOS SOLICITADOS
// -----------------------------------------------------------------------------

struct RequestedObject {
    name: String,
    entity_type: String,
    quantity: usize,
}

fn infer_requested_objects(prompt: &str) -> Vec<RequestedObject> {
    let mut objects = Vec::new();

    let definitions = [
        (&["llave", "llaves"][..], "Llave", "key"),
        (&["cristal", "cristales"][..], "Cristal", "crystal"),
        (&["puerta", "puertas"][..], "Puerta", "door"),
        (&["moneda", "monedas"][..], "Moneda", "coin"),
        (&["cofre", "cofres"][..], "Cofre", "chest"),
    ];

    for (keywords, name, entity_type) in definitions {
        if contains_any(prompt, keywords) {
            objects.push(RequestedObject {
                name: name.into(),
                entity_type: entity_type.into(),
                quantity: requested_quantity(prompt, keywords),
            });
        }
    }

    objects
}

fn contains_any(prompt: &str, keywords: &[&str]) -> bool {
    prompt.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        keywords.contains(&word)
    })
}

fn requested_quantity(prompt: &str, keywords: &[&str]) -> usize {
    let words: Vec<&str> = prompt.split_whitespace().collect();

    for (index, word) in words.iter().enumerate() {
        let normalized = word.trim_matches(|c: char| !c.is_alphanumeric());

        if !keywords.contains(&normalized) {
            continue;
        }

        if index > 0 {
            let previous = words[index - 1].trim_matches(|c: char| !c.is_alphanumeric());

            if let Ok(number) = previous.parse::<usize>() {
                return number.clamp(1, 20);
            }

            match previous {
                "un" | "una" | "uno" | "one" => return 1,
                "dos" | "two" => return 2,
                "tres" | "three" => return 3,
                "cuatro" | "four" => return 4,
                "cinco" | "five" => return 5,
                "seis" | "six" => return 6,
                "siete" | "seven" => return 7,
                "ocho" | "eight" => return 8,
                "nueve" | "nine" => return 9,
                "diez" | "ten" => return 10,
                _ => {}
            }
        }
    }

    1
}

// -----------------------------------------------------------------------------
// ENTIDADES
// -----------------------------------------------------------------------------

fn make_entity(
    id: &str,
    name: &str,
    entity_type: &str,
    asset_id: &str,
    x: f32,
    y: f32,
) -> EntitySpec {
    EntitySpec {
        id: id.into(),
        name: name.into(),
        entity_type: entity_type.into(),
        transform: TransformSpec {
            position: Vec3Spec { x, y, z: 0.0 },
            scale: Vec3Spec {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            rotation: Vec3Spec {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        },
        components: vec![
            ComponentSpec {
                kind: "identity".into(),
                properties: json!({
                    "name": name,
                    "entity_type": entity_type
                }),
            },
            ComponentSpec {
                kind: "transform".into(),
                properties: json!({
                    "position": {
                        "x": x,
                        "y": y,
                        "z": 0.0
                    }
                }),
            },
        ],
        asset_id: Some(asset_id.into()),
    }
}

// -----------------------------------------------------------------------------
// ERRORES
// -----------------------------------------------------------------------------

fn internal_error(error: ModelError) -> (StatusCode, String) {
    eprintln!("Error de IA: {error}");
    (StatusCode::BAD_GATEWAY, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_2048_requests_in_spanish_and_english() {
        assert!(is_2048_request("Quiero un juego del tipo 2048"));
        assert!(is_2048_request("Make a 2048 tile game"));
        assert!(is_2048_request("Un puzzle de fusión de fichas"));
    }

    #[test]
    fn builds_a_valid_rust_2048_game_spec_without_assets_or_model_output() {
        let prompt = "Quiero un juego del tipo 2048";
        let game = build_2048_game_spec(
            GameBrief {
                title: "2048".into(),
                description: prompt.into(),
                genre: "Puzzle numérico".into(),
                player: String::new(),
                environment: String::new(),
            },
            prompt,
        );

        assert_eq!(game.dimension, GameDimension::TwoD);
        assert_eq!(game.scenes[0].entities[0].entity_type, "2048_board");
        assert_eq!(game.mechanics[0].rules["target"], 2048);
        assert!(game.validate().is_empty());
    }
}
