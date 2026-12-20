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

    /// Validate the cross-crate GameSpec contract before persistence or runtime
    /// loading. Unknown component kinds remain allowed for forward compatibility.
    pub fn validate(&self) -> Vec<GameSpecIssue> {
        use std::collections::BTreeSet;

        let mut issues = Vec::new();
        let mut scene_ids = BTreeSet::new();
        let mut asset_ids = BTreeSet::new();
        let mut mechanic_ids = BTreeSet::new();

        if self.schema_version != GAME_SPEC_VERSION {
            issues.push(GameSpecIssue::new(
                "schema_version",
                format!(
                    "versión no compatible: {}; se esperaba {GAME_SPEC_VERSION}",
                    self.schema_version
                ),
            ));
        }
        if self.title.trim().is_empty() {
            issues.push(GameSpecIssue::new(
                "title",
                "el título no puede estar vacío",
            ));
        }
        if self.scenes.is_empty() {
            issues.push(GameSpecIssue::new(
                "scenes",
                "el GameSpec debe contener al menos una escena",
            ));
        }

        for (index, asset) in self.assets.iter().enumerate() {
            let path = format!("assets[{index}]");
            if asset.id.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    "el id no puede estar vacío",
                ));
            }
            if !asset_ids.insert(asset.id.as_str()) {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    format!("id de asset duplicado `{}`", asset.id),
                ));
            }
            if asset.name.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.name"),
                    "el nombre no puede estar vacío",
                ));
            }
        }

        for (index, mechanic) in self.mechanics.iter().enumerate() {
            let path = format!("mechanics[{index}]");
            if mechanic.id.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    "el id no puede estar vacío",
                ));
            }
            if !mechanic_ids.insert(mechanic.id.as_str()) {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    format!("id de mecánica duplicado `{}`", mechanic.id),
                ));
            }
            if mechanic.name.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.name"),
                    "el nombre no puede estar vacío",
                ));
            }
        }

        for (index, control) in self.controls.iter().enumerate() {
            if control.action.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("controls[{index}].action"),
                    "la acción no puede estar vacía",
                ));
            }
            if control.input.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("controls[{index}].input"),
                    "la entrada no puede estar vacía",
                ));
            }
        }

        for (scene_index, scene) in self.scenes.iter().enumerate() {
            let path = format!("scenes[{scene_index}]");
            if scene.id.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    "el id no puede estar vacío",
                ));
            }
            if !scene_ids.insert(scene.id.as_str()) {
                issues.push(GameSpecIssue::new(
                    format!("{path}.id"),
                    format!("id de escena duplicado `{}`", scene.id),
                ));
            }
            if scene.name.trim().is_empty() {
                issues.push(GameSpecIssue::new(
                    format!("{path}.name"),
                    "el nombre no puede estar vacío",
                ));
            }

            let mut entity_ids = BTreeSet::new();
            for (entity_index, entity) in scene.entities.iter().enumerate() {
                let entity_path = format!("{path}.entities[{entity_index}]");
                if entity.id.trim().is_empty() {
                    issues.push(GameSpecIssue::new(
                        format!("{entity_path}.id"),
                        "el id no puede estar vacío",
                    ));
                }
                if !entity_ids.insert(entity.id.as_str()) {
                    issues.push(GameSpecIssue::new(
                        format!("{entity_path}.id"),
                        format!("id de entidad duplicado `{}` en la escena", entity.id),
                    ));
                }
                if entity.name.trim().is_empty() {
                    issues.push(GameSpecIssue::new(
                        format!("{entity_path}.name"),
                        "el nombre no puede estar vacío",
                    ));
                }
                if entity.entity_type.trim().is_empty() {
                    issues.push(GameSpecIssue::new(
                        format!("{entity_path}.entity_type"),
                        "el tipo no puede estar vacío",
                    ));
                }
                if let Some(asset_id) = &entity.asset_id {
                    if !asset_ids.contains(asset_id.as_str()) {
                        issues.push(GameSpecIssue::new(
                            format!("{entity_path}.asset_id"),
                            format!("asset `{asset_id}` no definido"),
                        ));
                    }
                }
                for (field, value) in [
                    ("position.x", entity.transform.position.x),
                    ("position.y", entity.transform.position.y),
                    ("position.z", entity.transform.position.z),
                    ("scale.x", entity.transform.scale.x),
                    ("scale.y", entity.transform.scale.y),
                    ("scale.z", entity.transform.scale.z),
                    ("rotation.x", entity.transform.rotation.x),
                    ("rotation.y", entity.transform.rotation.y),
                    ("rotation.z", entity.transform.rotation.z),
                ] {
                    if !value.is_finite() {
                        issues.push(GameSpecIssue::new(
                            format!("{entity_path}.transform.{field}"),
                            "el valor debe ser finito",
                        ));
                    }
                }
                for (component_index, component) in entity.components.iter().enumerate() {
                    if component.kind.trim().is_empty() {
                        issues.push(GameSpecIssue::new(
                            format!("{entity_path}.components[{component_index}].kind"),
                            "el tipo no puede estar vacío",
                        ));
                    }
                }
            }
        }

        issues
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameSpecIssue {
    pub path: String,
    pub message: String,
}

impl GameSpecIssue {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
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

    fn valid_game_spec() -> GameSpec {
        let mut game = GameSpec::new("Test Game");
        game.assets.push(AssetSpec {
            id: "hero_asset".into(),
            name: "Hero".into(),
            kind: AssetKind::Sprite2D,
            prompt: String::new(),
            uri: None,
            status: AssetStatus::Planned,
        });
        game.scenes.push(SceneSpec {
            id: "main".into(),
            name: "Main Scene".into(),
            description: String::new(),
            entities: vec![EntitySpec {
                id: "hero".into(),
                name: "Hero".into(),
                entity_type: "player".into(),
                transform: TransformSpec::default(),
                components: Vec::new(),
                asset_id: Some("hero_asset".into()),
            }],
        });
        game
    }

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
    fn game_spec_validation_accepts_a_consistent_scene() {
        assert!(valid_game_spec().validate().is_empty());
    }

    #[test]
    fn game_spec_validation_reports_duplicate_ids_broken_references_and_non_finite_transforms() {
        let mut game = valid_game_spec();
        game.scenes[0].entities[0].asset_id = Some("missing_asset".into());
        game.scenes[0].entities[0].transform.position.x = f32::NAN;
        game.scenes.push(game.scenes[0].clone());

        let issues = game.validate();
        assert!(issues.iter().any(|issue| issue.path == "scenes[1].id"));
        assert!(
            issues
                .iter()
                .any(|issue| issue.path == "scenes[0].entities[0].asset_id")
        );
        assert!(
            issues
                .iter()
                .any(|issue| { issue.path == "scenes[0].entities[0].transform.position.x" })
        );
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
