//! Contratos compartidos entre Studio, Companion, Models y Runtime.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 1;
pub const GAME_SPEC_VERSION: u32 = 1;

// ============================================================
// MENSAJERÍA
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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

    pub fn decode(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }
}

// ============================================================
// CONVERSACIÓN
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
    System,
    Agent,
}

impl Default for ChatRole {
    fn default() -> Self {
        Self::Assistant
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub content: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub status: ChatMessageStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatMessageStatus {
    #[default]
    Complete,
    Thinking,
    Generating,
    Failed,
}

// ============================================================
// ARTEFACTOS
// ============================================================

/// Un artefacto es cualquier resultado creado por un agente:
/// personaje, escena, modelo, animación, audio, mecánica, script...
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Artifact {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub kind: ArtifactKind,
    #[serde(default)]
    pub status: ArtifactStatus,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default)]
    pub preview_uri: Option<String>,
    #[serde(default)]
    pub data: Value,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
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
    Mechanic,
    Game,
    Other,
}

impl Default for ArtifactKind {
    fn default() -> Self {
        Self::Other
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactStatus {
    #[default]
    Planned,
    Generating,
    Ready,
    Failed,
}

// ============================================================
// ESPECIFICACIÓN DEL JUEGO
// ============================================================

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
    pub transform: TransformSpec,
    #[serde(default)]
    pub components: Vec<ComponentSpec>,
    #[serde(default)]
    pub asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransformSpec {
    pub position: Vec3Spec,
    pub scale: Vec3Spec,
    pub rotation: Vec3Spec,
}

impl Default for TransformSpec {
    fn default() -> Self {
        Self {
            position: Vec3Spec::default(),
            scale: Vec3Spec {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            rotation: Vec3Spec::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct Vec3Spec {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComponentSpec {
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ControlBinding {
    pub action: String,
    pub input: String,
    #[serde(default)]
    pub description: String,
}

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetStatus {
    #[default]
    Planned,
    Generating,
    Ready,
    Failed,
}

// ============================================================
// RUNTIME: EJECUCIÓN Y DEPURACIÓN
// ============================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeMode {
    #[default]
    Stopped,
    Running,
    Debugging,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuntimeState {
    pub mode: RuntimeMode,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub scene_id: Option<String>,
    #[serde(default)]
    pub frame: u64,
    #[serde(default)]
    pub stats: RuntimeStats,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            mode: RuntimeMode::Stopped,
            project_id: None,
            scene_id: None,
            frame: 0,
            stats: RuntimeStats::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuntimeStats {
    #[serde(default)]
    pub fps: f32,
    #[serde(default)]
    pub frame_time_ms: f32,
    #[serde(default)]
    pub entity_count: u32,
    #[serde(default)]
    pub memory_bytes: u64,
}

impl Default for RuntimeStats {
    fn default() -> Self {
        Self {
            fps: 0.0,
            frame_time_ms: 0.0,
            entity_count: 0,
            memory_bytes: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "command", content = "data", rename_all = "snake_case")]
pub enum RuntimeCommand {
    Run,
    Debug,
    Pause,
    Resume,
    StepFrame,
    Restart,
    Stop,
    SelectEntity {
        entity_id: String,
    },
    SetComponent {
        entity_id: String,
        component: String,
        properties: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum RuntimeEvent {
    Started,
    Paused,
    Resumed,
    Stopped,
    FrameAdvanced { frame: u64 },
    EntitySelected { entity_id: String },
    StatsUpdated { stats: RuntimeStats },
    DiagnosticAdded { diagnostic: Diagnostic },
}

// ============================================================
// DIAGNÓSTICOS
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Diagnostic {
    pub id: String,
    pub level: DiagnosticLevel,
    pub message: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub entity_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trip() {
        let message = StudioMessage::new("test-1", "ping", "hello");
        let encoded = message.encode().unwrap();
        let decoded = StudioMessage::decode(&encoded).unwrap();
        assert_eq!(message, decoded);
    }

    #[test]
    fn game_spec_round_trip() {
        let mut game = GameSpec::new("Test Game");
        game.description = "A test game".into();
        game.genre = "Adventure".into();

        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: GameSpec = serde_json::from_str(&encoded).unwrap();

        assert_eq!(game, decoded);
    }

    #[test]
    fn game_spec_accepts_missing_collections() {
        let json = r#"{
            "schema_version": 1,
            "title": "Test",
            "description": "",
            "genre": "",
            "dimension": "two_d"
        }"#;

        let game: GameSpec = serde_json::from_str(json).unwrap();

        assert!(game.scenes.is_empty());
        assert!(game.assets.is_empty());
        assert!(game.mechanics.is_empty());
    }

    #[test]
    fn runtime_commands_are_serializable() {
        let command = RuntimeCommand::StepFrame;
        let json = serde_json::to_string(&command).unwrap();
        let decoded: RuntimeCommand = serde_json::from_str(&json).unwrap();

        assert_eq!(command, decoded);
    }

    #[test]
    fn artifacts_are_serializable() {
        let artifact = Artifact {
            id: "artifact-1".into(),
            project_id: "project-1".into(),
            name: "Hero".into(),
            kind: ArtifactKind::Character,
            status: ArtifactStatus::Ready,
            description: "Main character".into(),
            uri: None,
            preview_uri: None,
            data: serde_json::json!({"dimension": "2d"}),
            created_at: String::new(),
            updated_at: String::new(),
        };

        let json = serde_json::to_string(&artifact).unwrap();
        let decoded: Artifact = serde_json::from_str(&json).unwrap();

        assert_eq!(artifact, decoded);
    }
}
