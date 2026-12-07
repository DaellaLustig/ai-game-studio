//! Protocolo compartido entre Studio, Companion y Runtime.
//! Contiene los mensajes y el modelo estructurado de los videojuegos.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 1;
pub const GAME_SPEC_VERSION: u32 = 1;

// -----------------------------------------------------------------------------
// MENSAJERÍA
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudioMessage {
    pub protocol_version: u32,
    pub message_id: String,
    pub kind: String,
    pub payload: String,
}

impl StudioMessage {
    pub fn new(
        message_id: impl Into<String>,
        kind: impl Into<String>,
        payload: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            message_id: message_id.into(),
            kind: kind.into(),
            payload: payload.into(),
        }
    }

    pub fn encode(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn decode(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

// -----------------------------------------------------------------------------
// ESPECIFICACIÓN DEL VIDEOJUEGO
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameSpec {
    pub schema_version: u32,
    pub title: String,
    pub description: String,
    pub genre: String,
    pub dimension: GameDimension,
    #[serde(default)]
    pub target_platforms: Vec<String>,
    #[serde(default)]
    pub controls: Vec<ControlBinding>,
    #[serde(default)]
    pub mechanics: Vec<MechanicSpec>,
    #[serde(default)]
    pub assets: Vec<AssetSpec>,
    #[serde(default)]
    pub scenes: Vec<SceneSpec>,
}

impl GameSpec {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            schema_version: GAME_SPEC_VERSION,
            title: title.into(),
            description: String::new(),
            genre: String::new(),
            dimension: GameDimension::TwoD,
            target_platforms: Vec::new(),
            controls: Vec::new(),
            mechanics: Vec::new(),
            assets: Vec::new(),
            scenes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum GameDimension {
    #[default]
    TwoD,
    ThreeD,
}

// -----------------------------------------------------------------------------
// ESCENAS Y ENTIDADES
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SceneSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub entities: Vec<EntitySpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntitySpec {
    pub id: String,
    pub name: String,
    pub entity_type: String,
    #[serde(default)]
    pub transform: TransformSpec,
    #[serde(default)]
    pub components: Vec<ComponentSpec>,
    #[serde(default)]
    pub asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransformSpec {
    #[serde(default)]
    pub position: Vec3Spec,
    #[serde(default = "default_scale")]
    pub scale: Vec3Spec,
    #[serde(default)]
    pub rotation: Vec3Spec,
}

impl Default for TransformSpec {
    fn default() -> Self {
        Self {
            position: Vec3Spec::default(),
            scale: default_scale(),
            rotation: Vec3Spec::default(),
        }
    }
}

fn default_scale() -> Vec3Spec {
    Vec3Spec {
        x: 1.0,
        y: 1.0,
        z: 1.0,
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct Vec3Spec {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

// -----------------------------------------------------------------------------
// COMPONENTES Y MECÁNICAS
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComponentSpec {
    /// Identificador funcional: sprite, camera, rigid_body, collider...
    pub kind: String,
    #[serde(default)]
    pub properties: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MechanicSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub rules: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ControlBinding {
    pub action: String,
    pub input: String,
    #[serde(default)]
    pub description: String,
}

// -----------------------------------------------------------------------------
// RECURSOS
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetSpec {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default)]
    pub status: AssetStatus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Character,
    Environment,
    Object,
    Animation,
    Texture,
    Audio,
    Script,
    Scene,
    Model3D,
    Sprite2D,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetStatus {
    #[default]
    Planned,
    Generating,
    Ready,
    Failed,
}

// -----------------------------------------------------------------------------
// PRUEBAS
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_message_survives_serialization_roundtrip() {
        let original = StudioMessage::new("test-1", "ping", "hola");
        let json = original.encode().expect("debe serializar");
        let decoded = StudioMessage::decode(&json).expect("debe deserializar");

        assert_eq!(original, decoded);
    }

    #[test]
    fn game_spec_survives_serialization_roundtrip() {
        let mut game = GameSpec::new("Mi primer videojuego");
        game.description = "Una aventura de prueba".into();
        game.genre = "Aventura".into();

        game.scenes.push(SceneSpec {
            id: "scene-1".into(),
            name: "Escena inicial".into(),
            description: "La primera zona del juego".into(),
            entities: vec![EntitySpec {
                id: "player".into(),
                name: "Jugador".into(),
                entity_type: "player".into(),
                transform: TransformSpec::default(),
                components: vec![ComponentSpec {
                    kind: "player_controller".into(),
                    properties: serde_json::json!({
                        "speed": 5.0,
                        "jump": true
                    }),
                }],
                asset_id: None,
            }],
        });

        let json = serde_json::to_string_pretty(&game).expect("debe serializar GameSpec");

        let decoded: GameSpec = serde_json::from_str(&json).expect("debe deserializar GameSpec");

        assert_eq!(game, decoded);
    }

    #[test]
    fn game_spec_uses_defaults_for_optional_collections() {
        let json = r#"{
            "schema_version": 1,
            "title": "Juego mínimo",
            "description": "",
            "genre": "",
            "dimension": "two_d"
        }"#;

        let game: GameSpec = serde_json::from_str(json).expect("debe aceptar campos opcionales");

        assert!(game.scenes.is_empty());
        assert!(game.assets.is_empty());
        assert!(game.mechanics.is_empty());
    }
}
