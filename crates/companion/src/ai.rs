//! Integración de proveedores de IA para AI Game Studio.
//!
//! Ollama interpreta la petición mediante una respuesta compacta.
//! Rust construye el GameSpec completo y coherente.

use axum::{Json, http::StatusCode};
use models::{
    GenerationRequest, GenerationResponse, ModelCapability, ModelError, ModelProvider, ProviderInfo,
};
use protocol::{
    AssetKind, AssetSpec, AssetStatus, ComponentSpec, ControlBinding, EntitySpec, GameDimension,
    GameSpec, MechanicSpec, SceneSpec, TransformSpec, Vec3Spec,
};
use serde::{Deserialize, Serialize};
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

#[derive(Serialize)]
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

            let url = format!("{}/api/generate", self.endpoint);

            let response = self
                .client
                .post(url)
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
    dimension: String,

    #[serde(default)]
    player: String,

    #[serde(default)]
    environment: String,
}

// -----------------------------------------------------------------------------
// ESQUEMA JSON COMPACTO
// -----------------------------------------------------------------------------

fn game_brief_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {
                "type": "string"
            },
            "description": {
                "type": "string"
            },
            "genre": {
                "type": "string"
            },
            "dimension": {
                "type": "string",
                "enum": ["two_d", "three_d"]
            },
            "player": {
                "type": "string"
            },
            "environment": {
                "type": "string"
            }
        },
        "required": [
            "title",
            "description",
            "genre",
            "dimension",
            "player",
            "environment"
        ],
        "additionalProperties": false
    })
}

// -----------------------------------------------------------------------------
// GENERACIÓN DE VIDEOJUEGOS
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

    let provider = OllamaProvider::new().map_err(internal_error)?;

    let system_prompt = r#"
Eres el diseñador de videojuegos de AI Game Studio.

Analiza la petición y devuelve exclusivamente un objeto JSON.

Campos obligatorios:
- title: título corto.
- description: descripción breve, máximo 25 palabras.
- genre: género del videojuego.
- dimension: two_d o three_d.
- player: personaje principal.
- environment: escenario principal.

REGLAS:
- No incluyas arrays.
- No incluyas mecánicas.
- No incluyas objetos.
- No incluyas escenas.
- No incluyas explicaciones.
- No inventes elementos que contradigan la petición.
- Sé breve.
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
            format!("No se pudo interpretar la descripción del juego: {error}"),
        )
    })?;

    let game = build_game_spec(brief, prompt);

    if game.title.trim().is_empty() || game.scenes.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "No se ha podido construir un proyecto válido".into(),
        ));
    }

    println!(
        "GameSpec generado: {} mediante {}/{}",
        game.title, response.provider, response.model
    );

    Ok(Json(game))
}

// -----------------------------------------------------------------------------
// CONSTRUCCIÓN DEL PROYECTO EN RUST
// -----------------------------------------------------------------------------

fn build_game_spec(mut brief: GameBrief, original_prompt: &str) -> GameSpec {
    let prompt_lower = original_prompt.to_lowercase();

    if brief.title.trim().is_empty() {
        brief.title = "Nueva aventura".into();
    }

    if brief.description.trim().is_empty() {
        brief.description = original_prompt.to_string();
    }

    if brief.genre.trim().is_empty() {
        brief.genre = "adventure".into();
    }

    if brief.player.trim().is_empty() {
        brief.player = infer_player(&prompt_lower);
    }

    if brief.environment.trim().is_empty() {
        brief.environment = infer_environment(&prompt_lower);
    }

    let dimension = if brief.dimension.to_lowercase().contains("3d") || brief.dimension == "three_d"
    {
        GameDimension::ThreeD
    } else {
        GameDimension::TwoD
    };

    let mut objects = infer_requested_objects(&prompt_lower);

    let mut assets = Vec::new();
    let mut entities = Vec::new();

    // PERSONAJE PRINCIPAL

    let player_asset_id = "asset_player".to_string();

    assets.push(AssetSpec {
        id: player_asset_id.clone(),
        name: brief.player.clone(),
        kind: AssetKind::Character,
        prompt: format!(
            "Diseño de personaje para videojuego: {}. Género: {}.",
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

    // ESCENARIO PRINCIPAL

    let environment_asset_id = "asset_environment".to_string();

    assets.push(AssetSpec {
        id: environment_asset_id.clone(),
        name: brief.environment.clone(),
        kind: AssetKind::Environment,
        prompt: format!(
            "Escenario para videojuego: {}. Género: {}.",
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

    // OBJETOS INTERACTIVOS

    let mut object_index = 0usize;

    for object in objects.drain(..) {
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

            let x = -1.0 + object_index as f32 * 1.5;

            entities.push(make_entity(
                &entity_id,
                &entity_name,
                &object.entity_type,
                &asset_id,
                x,
                0.0,
            ));
        }
    }

    // MECÁNICAS

    let mechanics = vec![
        MechanicSpec {
            id: "mechanic_movement".into(),
            name: "Movimiento del jugador".into(),
            description: "El jugador puede desplazarse por el escenario.".into(),
            rules: json!({
                "actions": [
                    "move_left",
                    "move_right",
                    "jump"
                ]
            }),
        },
        MechanicSpec {
            id: "mechanic_interaction".into(),
            name: "Interacción con objetos".into(),
            description:
                "El jugador puede recoger objetos e interactuar con elementos del escenario.".into(),
            rules: json!({
                "interaction": "proximity",
                "collectible_objects": true
            }),
        },
    ];

    // ESCENA PRINCIPAL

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
        target_platforms: vec![
            "linux".into(),
            "windows".into(),
            "macos".into(),
            "web".into(),
        ],
        controls: vec![
            ControlBinding {
                action: "move_left".into(),
                input: "A / ArrowLeft".into(),
                description: "Mover al personaje a la izquierda.".into(),
            },
            ControlBinding {
                action: "move_right".into(),
                input: "D / ArrowRight".into(),
                description: "Mover al personaje a la derecha.".into(),
            },
            ControlBinding {
                action: "jump".into(),
                input: "Space".into(),
                description: "Saltar.".into(),
            },
            ControlBinding {
                action: "interact".into(),
                input: "E".into(),
                description: "Interactuar o recoger objetos.".into(),
            },
        ],
        mechanics,
        assets,
        scenes: vec![scene],
    }
}

// -----------------------------------------------------------------------------
// IDENTIFICACIÓN DE OBJETOS SOLICITADOS
// -----------------------------------------------------------------------------

struct RequestedObject {
    name: String,
    entity_type: String,
    quantity: usize,
}

fn infer_requested_objects(prompt: &str) -> Vec<RequestedObject> {
    let mut objects = Vec::new();

    if contains_any(prompt, &["llave", "llaves"]) {
        objects.push(RequestedObject {
            name: "Llave".into(),
            entity_type: "key".into(),
            quantity: requested_quantity(prompt, &["llave", "llaves"]),
        });
    }

    if contains_any(prompt, &["cristal", "cristales"]) {
        objects.push(RequestedObject {
            name: "Cristal".into(),
            entity_type: "crystal".into(),
            quantity: requested_quantity(prompt, &["cristal", "cristales"]),
        });
    }

    if contains_any(prompt, &["puerta", "puertas"]) {
        objects.push(RequestedObject {
            name: "Puerta".into(),
            entity_type: "door".into(),
            quantity: requested_quantity(prompt, &["puerta", "puertas"]),
        });
    }

    if contains_any(prompt, &["moneda", "monedas"]) {
        objects.push(RequestedObject {
            name: "Moneda".into(),
            entity_type: "coin".into(),
            quantity: requested_quantity(prompt, &["moneda", "monedas"]),
        });
    }

    if contains_any(prompt, &["cofre", "cofres"]) {
        objects.push(RequestedObject {
            name: "Cofre".into(),
            entity_type: "chest".into(),
            quantity: requested_quantity(prompt, &["cofre", "cofres"]),
        });
    }

    objects
}

fn contains_any(prompt: &str, keywords: &[&str]) -> bool {
    keywords.iter().any(|keyword| {
        prompt.split_whitespace().any(|word| {
            word.trim_matches(|character: char| !character.is_alphanumeric()) == *keyword
        })
    })
}

fn requested_quantity(prompt: &str, keywords: &[&str]) -> usize {
    let words: Vec<&str> = prompt.split_whitespace().collect();

    for (index, word) in words.iter().enumerate() {
        let normalized = word.trim_matches(|character: char| !character.is_alphanumeric());

        if !keywords.contains(&normalized) {
            continue;
        }

        if index > 0 {
            let previous =
                words[index - 1].trim_matches(|character: char| !character.is_alphanumeric());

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
// INFERENCIA BÁSICA DEL PERSONAJE Y ESCENARIO
// -----------------------------------------------------------------------------

fn infer_player(prompt: &str) -> String {
    if prompt.contains("exploradora") {
        "Exploradora".into()
    } else if prompt.contains("explorador") {
        "Explorador".into()
    } else if prompt.contains("caballero") {
        "Caballero".into()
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
    if prompt.contains("bosque") {
        "Bosque".into()
    } else if prompt.contains("desierto") {
        "Desierto".into()
    } else if prompt.contains("castillo") {
        "Castillo".into()
    } else if prompt.contains("cueva") {
        "Cueva".into()
    } else if prompt.contains("espacio") {
        "Espacio".into()
    } else if prompt.contains("fantasía") || prompt.contains("fantasia") {
        "Mundo de fantasía".into()
    } else {
        "Escenario principal".into()
    }
}

// -----------------------------------------------------------------------------
// CONSTRUCCIÓN DE ENTIDADES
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
