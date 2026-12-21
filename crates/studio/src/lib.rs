//! AI Game Studio - Creative Workspace.

pub use iced;

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Background, Border, Color, Element, Length, Subscription, Task};
use iced_markdown_editor::{Action, EditorState, EditorStyle, Event, Language, markdown_editor};
use protocol::GameSpec;
use serde::Deserialize;

pub const MODULE_NAME: &str = "AI Game Studio";

const BG: Color = Color::from_rgb(0.047, 0.055, 0.067);
const PANEL: Color = Color::from_rgb(0.055, 0.063, 0.075);
const CARD: Color = Color::from_rgb(0.078, 0.086, 0.100);
const ACCENT: Color = Color::from_rgb(0.545, 0.475, 1.000);
const ACCENT_SOFT: Color = Color::from_rgb(0.122, 0.110, 0.205);
const MUTED: Color = Color::from_rgb(0.600, 0.630, 0.690);
const WHITE: Color = Color::from_rgb(0.910, 0.930, 0.960);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Characters,
    Environments,
    Objects,
    Animations,
    Textures,
    Audio,
    Scripts,
    Scenes,
}

impl AssetKind {
    fn title(self) -> &'static str {
        match self {
            Self::Characters => "Personajes",
            Self::Environments => "Escenarios",
            Self::Objects => "Objetos",
            Self::Animations => "Animaciones",
            Self::Textures => "Texturas",
            Self::Audio => "Sonidos",
            Self::Scripts => "Scripts",
            Self::Scenes => "Escenas",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Characters => "3D",
            Self::Environments => "ENV",
            Self::Objects => "OBJ",
            Self::Animations => "ANIM",
            Self::Textures => "TEX",
            Self::Audio => "SFX",
            Self::Scripts => "DEV",
            Self::Scenes => "MAP",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub genre: String,
    pub platform: String,
    #[serde(default)]
    pub project_path: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardTarget {
    Prompt,
    ProjectName,
    ProjectGenre,
    ProjectPlatform,
}

pub struct StudioApp {
    prompt: String,
    last_prompt: String,
    generated_game: Option<GameSpec>,
    show_game_json: bool,
    status: String,
    projects: Vec<Project>,
    active_project: Option<Project>,
    selected_asset: Option<AssetKind>,

    new_project_name: String,
    new_project_description: String,
    new_project_genre: String,
    new_project_platform: String,

    description_editor: EditorState,
    show_project_form: bool,
    show_project_view: bool,
    clipboard_target: Option<ClipboardTarget>,
    runtime_open: bool,
}

impl Default for StudioApp {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            last_prompt: String::new(),
            generated_game: None,
            show_game_json: false,
            status: String::new(),
            projects: Vec::new(),
            active_project: None,
            selected_asset: None,
            new_project_name: String::new(),
            new_project_description: String::new(),
            new_project_genre: String::new(),
            new_project_platform: String::new(),
            description_editor: EditorState::new()
                .style(EditorStyle::dark())
                .language(Language::Spanish),
            show_project_form: false,
            show_project_view: false,
            clipboard_target: None,
            runtime_open: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    PromptChanged(String),
    SubmitPrompt,

    CreateProject,
    SaveNewProject,
    SaveProject,
    CancelCreateProject,
    BackToChat,

    NewProjectNameChanged(String),
    NewProjectGenreChanged(String),
    NewProjectPlatformChanged(String),

    DescriptionEditor(Action),

    SelectProject(String),
    SelectAsset(AssetKind),

    ProjectsLoaded(Result<Vec<Project>, String>),
    GameGenerated(String, Result<GameSpec, String>),
    ProjectSpecLoaded(String, Result<Option<GameSpec>, String>),
    ProjectSpecSaved(String, Result<GameSpec, String>),
    RuntimeSpecPublished(Result<String, String>),
    ToggleGameJson,
    ProjectCreated(Result<Project, String>),
    ProjectCreatedFromPrompt(String, Result<Project, String>),
    ProjectUpdated(Result<Project, String>),
    OpenRuntime,
    CloseRuntime,
    SaveShortcut,
    KeyboardEvent(iced::keyboard::Event),
    ClipboardRead(ClipboardTarget, Result<String, String>),
    ClipboardWritten(Result<(), String>),
}

pub fn boot() -> (StudioApp, Task<Message>) {
    let mut state = StudioApp::default();

    state.status = "Conectando con Companion...".to_string();
    prevent_browser_save_dialog();

    (
        state,
        Task::perform(load_projects(), Message::ProjectsLoaded),
    )
}

// -----------------------------------------------------------------------------
// SUSCRIPCIONES
// -----------------------------------------------------------------------------

pub fn subscription(state: &StudioApp) -> Subscription<Message> {
    Subscription::batch([
        state
            .description_editor
            .subscription()
            .map(Message::DescriptionEditor),
        iced::event::listen_with(keyboard_events),
    ])
}

fn keyboard_events(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(event @ iced::keyboard::Event::KeyPressed { .. }) => {
            Some(Message::KeyboardEvent(event))
        }
        _ => None,
    }
}

// -----------------------------------------------------------------------------
// UPDATE
// -----------------------------------------------------------------------------

pub fn update(state: &mut StudioApp, message: Message) -> Task<Message> {
    match message {
        Message::KeyboardEvent(event) => {
            if let iced::keyboard::Event::KeyPressed { key, modifiers, .. } = event {
                let ctrl = modifiers.control();
                let character = match key {
                    iced::keyboard::Key::Character(character) => character.to_lowercase(),
                    _ => String::new(),
                };

                if ctrl {
                    match character.as_str() {
                        "s" => return update(state, Message::SaveShortcut),
                        #[cfg(target_arch = "wasm32")]
                        "c" => {
                            if let Some(target) = state.clipboard_target {
                                let value = clipboard_target_value(state, target);
                                if !value.is_empty() {
                                    return Task::perform(
                                        write_clipboard(value),
                                        Message::ClipboardWritten,
                                    );
                                }
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        "c" => {}
                        #[cfg(target_arch = "wasm32")]
                        "v" => {
                            if let Some(target) = state.clipboard_target {
                                return Task::perform(read_clipboard(), move |result| {
                                    Message::ClipboardRead(target, result)
                                });
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        "v" => {}
                        _ => {}
                    }
                }
            }
        }

        Message::SaveShortcut => {
            if state.show_project_form {
                return update(state, Message::SaveNewProject);
            }

            if state.show_project_view {
                return update(state, Message::SaveProject);
            }
        }

        Message::OpenRuntime => match open_runtime() {
            Ok(()) => {
                state.runtime_open = true;
                state.status = "Runtime integrado abierto.".to_string();
            }
            Err(error) => state.status = format!("No se pudo abrir Runtime: {error}"),
        },

        Message::CloseRuntime => match close_runtime() {
            Ok(()) => {
                state.runtime_open = false;
                state.status = "Runtime cerrado.".to_string();
            }
            Err(error) => state.status = format!("No se pudo cerrar Runtime: {error}"),
        },

        Message::ClipboardRead(target, result) => match result {
            Ok(text) if state.clipboard_target == Some(target) => match target {
                ClipboardTarget::Prompt => state.prompt.push_str(&text),
                ClipboardTarget::ProjectName => state.new_project_name.push_str(&text),
                ClipboardTarget::ProjectGenre => state.new_project_genre.push_str(&text),
                ClipboardTarget::ProjectPlatform => state.new_project_platform.push_str(&text),
            },
            Ok(_) => {}
            Err(error) => {
                state.status = format!("No se pudo leer el portapapeles: {error}");
            }
        },

        Message::ClipboardWritten(result) => match result {
            Ok(()) => state.status = "Texto copiado al portapapeles.".to_string(),
            Err(error) => state.status = format!("No se pudo copiar el texto: {error}"),
        },

        Message::DescriptionEditor(action) => {
            let output = state.description_editor.update(action);

            if output.events.contains(&Event::Changed) {
                state.new_project_description = state.description_editor.markdown().to_string();
                state.clipboard_target = None;
            }

            return output.task.map(Message::DescriptionEditor);
        }

        // ---------------------------------------------------------------------
        // CHAT
        // ---------------------------------------------------------------------
        Message::PromptChanged(value) => {
            state.prompt = value;
            state.clipboard_target = Some(ClipboardTarget::Prompt);
        }

        Message::SubmitPrompt => {
            let instruction = state.prompt.trim().to_string();

            if !instruction.is_empty() {
                state.last_prompt = instruction.clone();
                state.prompt.clear();
                state.generated_game = None;
                state.runtime_open = false;

                if let Some(project) = state.active_project.as_ref() {
                    let project_id = project.id.clone();
                    state.status = "Diseñando el juego en Rust...".to_string();
                    return Task::perform(generate_game(instruction), move |result| {
                        Message::GameGenerated(project_id, result)
                    });
                }

                let name = project_name_from_prompt(&instruction);
                let platform = platform_from_prompt(&instruction);
                state.status = "Creando el proyecto y preparando el juego...".to_string();
                return Task::perform(
                    create_project(name, instruction.clone(), String::new(), platform),
                    move |result| Message::ProjectCreatedFromPrompt(instruction, result),
                );
            }
        }

        Message::GameGenerated(project_id, result) => match result {
            Ok(game) => {
                state.show_game_json = false;
                state.status =
                    format!("Juego generado. Guardando {} en el proyecto...", game.title);

                return Task::perform(save_project_spec(project_id.clone(), game), move |result| {
                    Message::ProjectSpecSaved(project_id, result)
                });
            }
            Err(error) => {
                state.status = format!("Error de generación: {error}");
                state.generated_game = None;
            }
        },

        Message::ProjectSpecSaved(project_id, result) => match result {
            Ok(game) => {
                let is_active = state
                    .active_project
                    .as_ref()
                    .map(|project| project.id == project_id)
                    .unwrap_or(false);

                if !is_active {
                    state.status = format!(
                        "Juego guardado en el proyecto, pero no publicado porque has cambiado de proyecto."
                    );
                    return Task::none();
                }

                state.generated_game = Some(game.clone());
                state.show_game_json = false;
                state.status = format!("Juego guardado. Publicando {} para Bevy...", game.title);

                return Task::perform(publish_runtime_spec(game), Message::RuntimeSpecPublished);
            }
            Err(error) => {
                state.generated_game = None;
                state.status =
                    format!("Juego generado, pero no se pudo guardar en el proyecto: {error}");
            }
        },

        Message::ProjectSpecLoaded(project_id, result) => {
            let is_active = state
                .active_project
                .as_ref()
                .map(|project| project.id == project_id)
                .unwrap_or(false);

            if is_active {
                match result {
                    Ok(Some(game)) => {
                        state.last_prompt = "Juego recuperado del proyecto".to_string();
                        state.show_game_json = false;
                        state.generated_game = Some(game.clone());
                        state.status =
                            format!("Juego recuperado. Preparando Runtime: {}", game.title);
                        return Task::perform(
                            publish_runtime_spec(game),
                            Message::RuntimeSpecPublished,
                        );
                    }
                    Ok(None) => {
                        state.generated_game = None;
                        state.last_prompt.clear();
                        state.status =
                            "Proyecto abierto. Todavía no tiene un juego guardado.".to_string();
                    }
                    Err(error) => {
                        state.generated_game = None;
                        state.last_prompt.clear();
                        state.status =
                            format!("Proyecto abierto, pero no se pudo cargar su juego: {error}");
                    }
                }
            }
        }

        Message::RuntimeSpecPublished(result) => match result {
            Ok(message) => {
                let targets = state
                    .generated_game
                    .as_ref()
                    .map(|game| game.target_platforms.as_slice())
                    .unwrap_or_default();
                if targets.iter().any(|target| target == "web") {
                    match open_runtime() {
                        Ok(()) => {
                            state.runtime_open = true;
                            state.status = format!("{message} · Runtime web iniciado");
                        }
                        Err(error) => {
                            state.status =
                                format!("{message} · No se pudo iniciar Runtime: {error}");
                        }
                    }
                } else {
                    state.status = format!(
                        "{message} · Destino: {}. Falta el exportador nativo para este destino.",
                        targets.join(", ")
                    );
                }
            }
            Err(error) => {
                state.status = format!("Juego generado, pero no publicado: {error}");
            }
        },

        Message::ToggleGameJson => {
            state.show_game_json = !state.show_game_json;
        }

        // ---------------------------------------------------------------------
        // PROYECTOS
        // ---------------------------------------------------------------------
        Message::CreateProject => {
            state.new_project_name.clear();
            state.new_project_description.clear();
            state.new_project_genre.clear();
            state.new_project_platform.clear();
            state.description_editor.set_markdown("");
            state.clipboard_target = Some(ClipboardTarget::Prompt);
            state.prompt.clear();
            state.last_prompt.clear();
            state.generated_game = None;
            state.active_project = None;
            state.runtime_open = false;
            let _ = close_runtime();
            state.show_project_form = false;
            state.show_project_view = false;
            state.status = "Describe el juego que quieres crear.".to_string();
        }

        Message::SaveNewProject => {
            let name = state.new_project_name.trim().to_string();

            if name.is_empty() {
                state.status = "El nombre del proyecto es obligatorio.".to_string();
            } else {
                let description = state.description_editor.markdown().to_string();

                state.new_project_description = description.clone();

                state.status = "Guardando proyecto...".to_string();

                return Task::perform(
                    create_project(
                        name,
                        description,
                        state.new_project_genre.trim().to_string(),
                        state.new_project_platform.trim().to_string(),
                    ),
                    Message::ProjectCreated,
                );
            }
        }

        Message::SaveProject => {
            let Some(project) = state.active_project.as_ref() else {
                state.status = "No hay ningún proyecto abierto.".to_string();

                return Task::none();
            };

            let id = project.id.clone();
            let name = state.new_project_name.trim().to_string();

            if name.is_empty() {
                state.status = "El nombre del proyecto es obligatorio.".to_string();
            } else {
                let description = state.description_editor.markdown().to_string();

                state.status = "Guardando cambios...".to_string();

                return Task::perform(
                    update_project(
                        id,
                        name,
                        description,
                        state.new_project_genre.trim().to_string(),
                        state.new_project_platform.trim().to_string(),
                    ),
                    Message::ProjectUpdated,
                );
            }
        }

        Message::CancelCreateProject => {
            state.show_project_form = false;
            state.status = "Creación de proyecto cancelada.".to_string();
        }

        Message::BackToChat => {
            state.show_project_view = false;
            state.show_project_form = false;
            state.clipboard_target = Some(ClipboardTarget::Prompt);
        }

        Message::NewProjectNameChanged(value) => {
            state.new_project_name = value;
            state.clipboard_target = Some(ClipboardTarget::ProjectName);
        }

        Message::NewProjectGenreChanged(value) => {
            state.new_project_genre = value;
            state.clipboard_target = Some(ClipboardTarget::ProjectGenre);
        }

        Message::NewProjectPlatformChanged(value) => {
            state.new_project_platform = value;
            state.clipboard_target = Some(ClipboardTarget::ProjectPlatform);
        }

        Message::ProjectsLoaded(result) => match result {
            Ok(projects) => {
                state.status = format!("{} proyectos cargados desde SQLite.", projects.len());

                state.projects = projects;
            }

            Err(error) => {
                state.status = format!("Error cargando proyectos: {error}");
            }
        },

        Message::ProjectCreated(result) => match result {
            Ok(project) => {
                state.status = format!("Proyecto creado: {}", project.name);

                state.active_project = Some(project.clone());

                state.projects.retain(|p| p.id != project.id);
                state.projects.insert(0, project.clone());

                state.load_project_into_editor(&project);

                state.show_project_form = false;
                state.show_project_view = true;
            }

            Err(error) => {
                state.status = format!("No se pudo crear el proyecto: {error}");
            }
        },

        Message::ProjectCreatedFromPrompt(instruction, result) => match result {
            Ok(project) => {
                state.active_project = Some(project.clone());
                state.projects.retain(|existing| existing.id != project.id);
                state.projects.insert(0, project.clone());
                state.show_project_form = false;
                state.show_project_view = false;
                let project_id = project.id;
                state.status = "Proyecto listo. Generando juego y Runtime...".to_string();
                return Task::perform(generate_game(instruction), move |result| {
                    Message::GameGenerated(project_id, result)
                });
            }
            Err(error) => {
                state.status = format!("No se pudo preparar el proyecto: {error}");
            }
        },

        Message::ProjectUpdated(result) => match result {
            Ok(project) => {
                state.status = format!("Cambios guardados: {}", project.name);

                state.active_project = Some(project.clone());

                if let Some(existing) = state.projects.iter_mut().find(|p| p.id == project.id) {
                    *existing = project;
                }
            }

            Err(error) => {
                state.status = format!("No se pudieron guardar los cambios: {error}");
            }
        },

        Message::SelectProject(id) => {
            if let Some(project) = state.projects.iter().find(|p| p.id == id).cloned() {
                state.status = format!("Abriendo proyecto: {}", project.name);

                state.load_project_into_editor(&project);
                state.active_project = Some(project.clone());

                state.generated_game = None;
                state.last_prompt.clear();
                state.show_game_json = false;

                state.show_project_form = false;
                state.show_project_view = false;
                state.clipboard_target = Some(ClipboardTarget::Prompt);

                let project_id = project.id.clone();

                return Task::perform(load_project_spec(project_id.clone()), move |result| {
                    Message::ProjectSpecLoaded(project_id, result)
                });
            }
        }

        Message::SelectAsset(asset) => {
            state.selected_asset = Some(asset);
        }
    }

    Task::none()
}

impl StudioApp {
    fn load_project_into_editor(&mut self, project: &Project) {
        self.new_project_name = project.name.clone();
        self.new_project_description = project.description.clone();
        self.new_project_genre = project.genre.clone();
        self.new_project_platform = project.platform.clone();

        self.description_editor.set_markdown(&project.description);
    }
}

// -----------------------------------------------------------------------------
// API COMPANION
// -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
async fn load_projects() -> Result<Vec<Project>, String> {
    use gloo_net::http::Request;

    let response = Request::get("/api/projects")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }

    let body = response.text().await.map_err(|e| e.to_string())?;

    serde_json::from_str(&body).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn load_projects() -> Result<Vec<Project>, String> {
    Err("La API del editor está disponible en el navegador WASM.".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_project(
    name: String,
    description: String,
    genre: String,
    platform: String,
) -> Result<Project, String> {
    use gloo_net::http::Request;

    let body = serde_json::json!({
        "name": name,
        "description": description,
        "genre": genre,
        "platform": platform
    });

    let response = Request::post("/api/projects")
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }

    let body = response.text().await.map_err(|e| e.to_string())?;

    serde_json::from_str(&body).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_project(_: String, _: String, _: String, _: String) -> Result<Project, String> {
    Err("La creación de proyectos está disponible en el navegador WASM.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_project(
    id: String,
    name: String,
    description: String,
    genre: String,
    platform: String,
) -> Result<Project, String> {
    use gloo_net::http::Request;

    let body = serde_json::json!({
        "name": name,
        "description": description,
        "genre": genre,
        "platform": platform
    });

    let response = Request::put(&format!("/api/projects/{id}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }

    let body = response.text().await.map_err(|e| e.to_string())?;

    serde_json::from_str(&body).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_project(
    _: String,
    _: String,
    _: String,
    _: String,
    _: String,
) -> Result<Project, String> {
    Err("La actualización de proyectos está disponible en el navegador WASM.".into())
}

// -----------------------------------------------------------------------------
// INTERFAZ
// -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
async fn generate_game(prompt: String) -> Result<GameSpec, String> {
    use gloo_net::http::Request;

    let body = serde_json::json!({ "prompt": prompt });

    let response = Request::post("/api/games/generate")
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|error| error.to_string())?
        .send()
        .await
        .map_err(|error| format!("No se pudo conectar con Companion: {error}"))?;

    if !response.ok() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    let body = response.text().await.map_err(|error| error.to_string())?;

    serde_json::from_str::<GameSpec>(&body)
        .map_err(|error| format!("Respuesta GameSpec no válida: {error}"))
}

#[cfg(not(target_arch = "wasm32"))]
async fn generate_game(_: String) -> Result<GameSpec, String> {
    Err("La generación está disponible desde la aplicación web WASM.".into())
}

// -----------------------------------------------------------------------------
// GAME SPEC PERSISTENTE POR PROYECTO
// -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
async fn load_project_spec(project_id: String) -> Result<Option<GameSpec>, String> {
    use gloo_net::http::Request;

    let response = Request::get(&format!("/api/projects/{project_id}/spec"))
        .send()
        .await
        .map_err(|error| format!("No se pudo conectar con Companion: {error}"))?;

    // Un proyecto sin GameSpec todavía es un estado normal.
    if response.status() == 404 {
        return Ok(None);
    }

    if !response.ok() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    let body = response.text().await.map_err(|error| error.to_string())?;

    let game = serde_json::from_str::<GameSpec>(&body)
        .map_err(|error| format!("GameSpec no válido: {error}"))?;

    Ok(Some(game))
}

#[cfg(not(target_arch = "wasm32"))]
async fn load_project_spec(_: String) -> Result<Option<GameSpec>, String> {
    Err("La carga de proyectos está disponible desde la aplicación web WASM.".into())
}

#[cfg(target_arch = "wasm32")]
async fn save_project_spec(project_id: String, game: GameSpec) -> Result<GameSpec, String> {
    use gloo_net::http::Request;

    let body = serde_json::to_string(&game)
        .map_err(|error| format!("No se pudo serializar GameSpec: {error}"))?;

    let response = Request::put(&format!("/api/projects/{project_id}/spec"))
        .header("Content-Type", "application/json")
        .body(body)
        .map_err(|error| error.to_string())?
        .send()
        .await
        .map_err(|error| format!("No se pudo conectar con Companion: {error}"))?;

    if !response.ok() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    let body = response.text().await.map_err(|error| error.to_string())?;

    serde_json::from_str::<GameSpec>(&body)
        .map_err(|error| format!("Respuesta GameSpec no válida: {error}"))
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_project_spec(_: String, _: GameSpec) -> Result<GameSpec, String> {
    Err("El guardado está disponible desde la aplicación web WASM.".into())
}

#[cfg(target_arch = "wasm32")]
async fn publish_runtime_spec(game: GameSpec) -> Result<String, String> {
    use gloo_net::http::Request;

    let body = serde_json::to_string(&game)
        .map_err(|error| format!("No se pudo serializar GameSpec: {error}"))?;

    let response = Request::post("/api/runtime/spec")
        .header("Content-Type", "application/json")
        .body(body)
        .map_err(|error| error.to_string())?
        .send()
        .await
        .map_err(|error| format!("No se pudo conectar con Companion: {error}"))?;

    if !response.ok() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    Ok(format!("Juego publicado para Bevy: {}", game.title))
}

#[cfg(not(target_arch = "wasm32"))]
async fn publish_runtime_spec(_: GameSpec) -> Result<String, String> {
    Err("La publicación está disponible desde la aplicación web WASM.".into())
}

#[cfg(target_arch = "wasm32")]
fn clipboard_target_value(state: &StudioApp, target: ClipboardTarget) -> String {
    match target {
        ClipboardTarget::Prompt => state.prompt.clone(),
        ClipboardTarget::ProjectName => state.new_project_name.clone(),
        ClipboardTarget::ProjectGenre => state.new_project_genre.clone(),
        ClipboardTarget::ProjectPlatform => state.new_project_platform.clone(),
    }
}

#[cfg(target_arch = "wasm32")]
async fn read_clipboard() -> Result<String, String> {
    use wasm_bindgen_futures::JsFuture;

    let promise = gloo_utils::window().navigator().clipboard().read_text();
    JsFuture::from(promise)
        .await
        .map_err(|error| format!("{error:?}"))?
        .as_string()
        .ok_or_else(|| "El portapapeles no contiene texto.".into())
}

#[cfg(target_arch = "wasm32")]
async fn write_clipboard(text: String) -> Result<(), String> {
    use wasm_bindgen_futures::JsFuture;

    let promise = gloo_utils::window()
        .navigator()
        .clipboard()
        .write_text(&text);
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|error| format!("{error:?}"))
}

#[cfg(target_arch = "wasm32")]
fn prevent_browser_save_dialog() {
    use wasm_bindgen::JsCast;

    let window = gloo_utils::window();
    let closure = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |event: web_sys::Event| {
            let Ok(keyboard_event) = event.dyn_into::<web_sys::KeyboardEvent>() else {
                return;
            };
            if keyboard_event.ctrl_key()
                && ["s", "c", "v"]
                    .iter()
                    .any(|key| keyboard_event.key().eq_ignore_ascii_case(key))
            {
                keyboard_event.prevent_default();
            }
        },
    );

    let _ = window.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
    closure.forget();
}

#[cfg(not(target_arch = "wasm32"))]
fn prevent_browser_save_dialog() {}

#[cfg(target_arch = "wasm32")]
fn open_runtime() -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let frame = gloo_utils::document()
        .get_element_by_id("runtime-frame")
        .ok_or_else(|| "No se encontró el panel integrado de Runtime.".to_string())?
        .dyn_into::<web_sys::HtmlIFrameElement>()
        .map_err(|_| "El panel Runtime no es un iframe válido.".to_string())?;
    frame.set_src("/runtime/");
    frame.set_hidden(false);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn open_runtime() -> Result<(), String> {
    Err("El Runtime integrado solo está disponible en la versión web.".into())
}

#[cfg(target_arch = "wasm32")]
fn close_runtime() -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let frame = gloo_utils::document()
        .get_element_by_id("runtime-frame")
        .ok_or_else(|| "No se encontró el panel integrado de Runtime.".to_string())?
        .dyn_into::<web_sys::HtmlIFrameElement>()
        .map_err(|_| "El panel Runtime no es un iframe válido.".to_string())?;
    frame.set_hidden(true);
    frame.set_src("about:blank");
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn close_runtime() -> Result<(), String> {
    Err("El Runtime integrado solo está disponible en la versión web.".into())
}

pub fn view(state: &StudioApp) -> Element<'_, Message> {
    let main_panel: Element<'_, Message> = if state.show_project_form {
        project_form(state)
    } else if state.show_project_view {
        project_workspace(state)
    } else {
        chat_panel(state)
    };

    let main_width = if state.runtime_open {
        Length::FillPortion(3)
    } else {
        Length::Fill
    };
    let context_width = if state.runtime_open {
        Length::FillPortion(2)
    } else {
        Length::Fixed(248.0)
    };

    let workspace = row![
        container(agent_sidebar(state))
            .width(Length::Fixed(188.0))
            .height(Length::Fill)
            .style(sidebar_style),
        container(main_panel)
            .width(main_width)
            .height(Length::Fill)
            .style(agent_main_style),
        container(agent_context(state))
            .width(context_width)
            .height(Length::Fill)
            .style(context_style),
    ]
    .height(Length::Fill);

    container(workspace)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(background_style)
        .into()
}

fn header(state: &StudioApp) -> Element<'_, Message> {
    let project_name = state
        .active_project
        .as_ref()
        .map(|p| p.name.as_str())
        .unwrap_or("Sin proyecto");

    container(
        row![
            row![
                container(text("AG").size(17).color(WHITE))
                    .padding([9, 11])
                    .style(accent_badge_style),
                column![
                    text("AI GAME STUDIO").size(19).color(WHITE),
                    text("CREATE WORLDS. BUILD GAMES.").size(9).color(MUTED),
                ]
                .spacing(2),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
            iced::widget::Space::new().width(Length::Fill),
            container(
                column![
                    text("PROYECTO ACTUAL").size(9).color(MUTED),
                    text(project_name).size(12).color(WHITE),
                ]
                .spacing(3),
            )
            .padding([4, 12]),
            button(text("Nuevo juego").size(12))
                .on_press(Message::CreateProject)
                .padding([10, 16])
                .style(button::primary),
        ]
        .align_y(iced::Alignment::Center)
        .spacing(14),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(panel_style)
    .into()
}

fn generation_result(state: &StudioApp) -> Element<'_, Message> {
    let Some(game) = &state.generated_game else {
        return container(
            column![
                text("AI GAME STUDIO · GENERANDO").size(10).color(ACCENT),
                text("Construyendo tu juego…").size(17).color(WHITE),
                text(state.status.as_str()).size(12).color(MUTED),
            ]
            .spacing(9),
        )
        .padding(20)
        .width(Length::Fill)
        .style(card_style)
        .into();
    };

    let details: Element<'_, Message> = if state.show_game_json {
        let json = serde_json::to_string_pretty(game)
            .unwrap_or_else(|error| format!("No se pudo serializar GameSpec: {error}"));

        container(
            scrollable(text(json).size(11).color(Color::from_rgb(0.72, 0.82, 0.91)))
                .height(Length::Fixed(300.0)),
        )
        .padding(14)
        .width(Length::Fill)
        .style(card_style)
        .into()
    } else {
        iced::widget::Space::new().height(Length::Shrink).into()
    };

    let target = game
        .target_platforms
        .iter()
        .map(|target| match target.as_str() {
            "web" => "Web",
            "linux" => "Linux",
            "windows" => "Windows",
            "macos" => "macOS",
            "android" => "Android",
            "ios" => "iOS",
            "console_mod" => "Mod de consola",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let target_label = if target.is_empty() {
        "Destino detectado por el prompt".to_string()
    } else {
        target
    };

    container(
        column![
            row![
                container(text("●").size(11).color(WHITE))
                    .padding([6, 10])
                    .style(accent_badge_style),
                column![
                    text("TU JUEGO").size(9).color(ACCENT),
                    text(game.title.as_str()).size(18).color(WHITE),
                ]
                .spacing(4),
                iced::widget::Space::new().width(Length::Fill),
                button(
                    text(if state.runtime_open {
                        "REINICIAR VISTA"
                    } else {
                        "JUGAR"
                    })
                    .size(10)
                )
                .on_press(Message::OpenRuntime)
                .padding([9, 13])
                .style(button::primary),
                button(
                    text(if state.show_game_json {
                        "CERRAR DATOS"
                    } else {
                        "DATOS"
                    })
                    .size(10)
                )
                .on_press(Message::ToggleGameJson)
                .padding([9, 13])
                .style(button::secondary),
            ]
            .align_y(iced::Alignment::Center),
            text(game.description.as_str()).size(11).color(MUTED),
            text(target_label).size(10).color(ACCENT),
            text(state.status.as_str()).size(10).color(MUTED),
            details,
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(card_style)
    .into()
}

fn agent_sidebar(state: &StudioApp) -> Element<'_, Message> {
    let project_items: Vec<Element<'_, Message>> = state
        .projects
        .iter()
        .map(|project| {
            let active = state
                .active_project
                .as_ref()
                .map(|active| active.id == project.id)
                .unwrap_or(false);

            button(
                container(
                    row![
                        container(text("▣").size(11).color(if active { WHITE } else { MUTED }))
                            .width(Length::Fixed(24.0)),
                        column![
                            text(project.name.as_str()).size(12).color(if active {
                                WHITE
                            } else {
                                MUTED
                            }),
                            text(if project.platform.is_empty() {
                                "Rust · destino por prompt"
                            } else {
                                project.platform.as_str()
                            })
                            .size(9)
                            .color(MUTED),
                        ]
                        .spacing(2),
                    ]
                    .align_y(iced::Alignment::Center),
                )
                .padding([8, 6])
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .on_press(Message::SelectProject(project.id.clone()))
            .style(move |_theme: &iced::Theme, _status| nav_button_style(active))
            .into()
        })
        .collect();

    let project_list: Element<'_, Message> = if project_items.is_empty() {
        container(text("Sin proyectos").size(11).color(MUTED))
            .padding(8)
            .into()
    } else {
        container(scrollable(column(project_items).spacing(3)).height(Length::Fill)).into()
    };

    container(
        column![
            row![
                container(text("Z").size(14).color(WHITE))
                    .padding([8, 10])
                    .style(accent_badge_style),
                column![
                    text("AI GAME STUDIO").size(10).color(WHITE),
                    text("Prompt → juego").size(9).color(MUTED),
                ]
                .spacing(2),
            ]
            .spacing(9)
            .align_y(iced::Alignment::Center),
            button(
                row![
                    text("+").size(16).color(WHITE),
                    text("Nuevo juego").size(12).color(WHITE),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .on_press(Message::CreateProject)
            .padding([10, 12])
            .style(button::primary),
            text("TUS JUEGOS").size(9).color(MUTED),
            project_list,
            iced::widget::Space::new().height(Length::Fill),
            container(
                row![
                    container(text("●").size(8).color(Color::from_rgb(0.30, 0.75, 0.48))),
                    column![
                        text("Companion").size(10).color(WHITE),
                        text("Local").size(9).color(MUTED),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(status_style),
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn agent_context(state: &StudioApp) -> Element<'_, Message> {
    if state.runtime_open {
        return container(
            row![
                column![
                    text("VISTA EN VIVO").size(10).color(ACCENT),
                    text(
                        state
                            .generated_game
                            .as_ref()
                            .map(|game| game.title.as_str())
                            .unwrap_or("Vista integrada")
                    )
                    .size(12)
                    .color(WHITE),
                ]
                .spacing(3),
                iced::widget::Space::new().width(Length::Fill),
                button(text("Cerrar").size(10))
                    .on_press(Message::CloseRuntime)
                    .padding([7, 10])
                    .style(button::secondary),
            ]
            .align_y(iced::Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .into();
    }

    let project_name = state
        .active_project
        .as_ref()
        .map(|project| project.name.as_str())
        .unwrap_or("Nuevo juego");
    let target = state
        .generated_game
        .as_ref()
        .and_then(|game| game.target_platforms.first())
        .map(|platform| platform.as_str())
        .unwrap_or("detectada desde el prompt");
    let runtime_action: Element<'_, Message> = if state.generated_game.is_some() {
        button(
            row![
                text("▶").size(11).color(WHITE),
                text("Probar juego").size(11).color(WHITE),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .on_press(Message::OpenRuntime)
        .padding([10, 12])
        .style(button::primary)
        .into()
    } else {
        container(
            text("Cuando generes el juego, aparecerá aquí la vista en vivo.")
                .size(10)
                .color(MUTED),
        )
        .padding([8, 10])
        .width(Length::Fill)
        .into()
    };

    container(
        column![
            text("VISTA PREVIA").size(9).color(MUTED),
            container(
                column![
                    text("JUEGO ACTUAL").size(9).color(MUTED),
                    text(project_name).size(15).color(WHITE),
                    row![
                        container(text("RUST").size(9).color(ACCENT))
                            .padding([5, 8])
                            .style(accent_badge_style),
                        text(target).size(9).color(MUTED),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                ]
                .spacing(7),
            )
            .padding(12)
            .width(Length::Fill)
            .style(card_style),
            container(
                column![
                    text("ESTADO").size(9).color(ACCENT),
                    text(state.status.as_str()).size(11).color(WHITE),
                ]
                .spacing(10),
            )
            .padding(12)
            .width(Length::Fill)
            .style(card_style),
            runtime_action,
            iced::widget::Space::new().height(Length::Fill),
            container(
                row![
                    text("BEVY · RUST").size(9).color(WHITE),
                    iced::widget::Space::new().width(Length::Fill),
                    text("AI BUILDER").size(8).color(MUTED),
                ]
                .align_y(iced::Alignment::Center),
            )
            .padding([10, 4]),
        ]
        .spacing(10)
        .height(Length::Fill),
    )
    .padding(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn chat_panel(state: &StudioApp) -> Element<'_, Message> {
    let welcome = column![
        text("AI GAME STUDIO · RUST ENGINE").size(10).color(ACCENT),
        text(if state.last_prompt.is_empty() {
            "¿Qué juego quieres crear?"
        } else {
            "Itera con la IA"
        })
        .size(25)
        .color(WHITE),
        text("Un prompt crea el proyecto y prepara una primera versión ejecutable.")
            .size(13)
            .color(MUTED),
    ]
    .spacing(9);

    let conversation: Element<'_, Message> = if state.last_prompt.is_empty() {
        container(
            column![
                container(text("AI").size(24).color(WHITE))
                    .padding([14, 17])
                    .style(accent_badge_style),
                text("Tu próximo videojuego empieza aquí")
                    .size(19)
                    .color(WHITE),
                text("«Haz un 2048 para navegador, con teclado y reinicio»")
                    .size(12)
                    .color(MUTED),
                text("El proyecto se crea al enviar el prompt. Después puedes pedir cambios.")
                    .size(11)
                    .color(ACCENT),
            ]
            .spacing(13),
        )
        .padding(22)
        .width(Length::Fill)
        .style(card_style)
        .into()
    } else {
        column![
            text("TU INSTRUCCIÓN").size(10).color(ACCENT),
            container(text(state.last_prompt.as_str()).size(14).color(WHITE),)
                .padding(16)
                .width(Length::Fill)
                .style(card_style),
            generation_result(state),
        ]
        .spacing(14)
        .into()
    };

    let input = container(
        column![
            text_input(
                "Describe el juego y, si quieres, la plataforma…",
                &state.prompt
            )
            .on_input(Message::PromptChanged)
            .on_submit(Message::SubmitPrompt)
            .padding(14)
            .size(14),
            row![
                text("Web se ejecuta en el navegador · exportación nativa en desarrollo")
                    .size(10)
                    .color(MUTED),
                iced::widget::Space::new().width(Length::Fill),
                button(text("Enviar").size(12))
                    .on_press(Message::SubmitPrompt)
                    .padding([10, 20])
                    .style(button::primary),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(12)
    .width(Length::Fill)
    .style(card_style);

    container(
        column![
            welcome,
            container(
                scrollable(container(conversation).width(Length::Fill).padding([12, 4]),)
                    .height(Length::Fill),
            )
            .height(Length::Fill),
            input,
        ]
        .spacing(18)
        .height(Length::Fill),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn project_name_from_prompt(prompt: &str) -> String {
    let normalized = prompt.trim();
    if normalized.to_lowercase().contains("2048") {
        return "2048".to_string();
    }

    let cleaned = normalized
        .trim_start_matches("Quiero hacer ")
        .trim_start_matches("quiero hacer ")
        .trim_start_matches("Crea ")
        .trim_start_matches("crea ")
        .trim();
    let title: String = cleaned.chars().take(48).collect();
    if title.is_empty() {
        "Nuevo juego".to_string()
    } else {
        title
    }
}

fn platform_from_prompt(prompt: &str) -> String {
    let prompt = prompt.to_lowercase();
    if prompt.contains("android") {
        "android".to_string()
    } else if prompt.contains("ios") || prompt.contains("iphone") || prompt.contains("ipad") {
        "ios".to_string()
    } else if prompt.contains("consola") || prompt.contains("console") {
        "console_mod".to_string()
    } else if prompt.contains("pc")
        || prompt.contains("escritorio")
        || prompt.contains("desktop")
        || prompt.contains("windows")
        || prompt.contains("linux")
    {
        "desktop".to_string()
    } else {
        "web".to_string()
    }
}

fn project_form(state: &StudioApp) -> Element<'_, Message> {
    let description_editor: Element<'_, Message> = markdown_editor(&state.description_editor)
        .width(Length::Fill)
        .height(Length::Fixed(260.0))
        .view()
        .map(Message::DescriptionEditor);

    container(
        column![
            text("NUEVO PROYECTO").size(10).color(ACCENT),
            text("Vamos a crear algo nuevo").size(25).color(WHITE),
            text("Define los datos iniciales. Podrás ampliarlos más adelante.")
                .size(12)
                .color(MUTED),
            text("NOMBRE DEL PROYECTO").size(10).color(MUTED),
            text_input("Ej. Mi aventura", &state.new_project_name)
                .on_input(Message::NewProjectNameChanged)
                .padding(12)
                .size(14),
            text("DESCRIPCIÓN").size(10).color(MUTED),
            text("Puedes usar la barra del editor para dar formato al texto.")
                .size(11)
                .color(MUTED),
            container(description_editor)
                .width(Length::Fill)
                .height(Length::Fixed(270.0))
                .style(card_style),
            text("GÉNERO").size(10).color(MUTED),
            text_input(
                "Ej. Aventura, RPG, plataformas...",
                &state.new_project_genre,
            )
            .on_input(Message::NewProjectGenreChanged)
            .padding(12)
            .size(14),
            text("PLATAFORMA").size(10).color(MUTED),
            text_input("Ej. PC, Android, iOS, Web...", &state.new_project_platform,)
                .on_input(Message::NewProjectPlatformChanged)
                .padding(12)
                .size(14),
            row![
                button(text("Cancelar").size(12))
                    .on_press(Message::CancelCreateProject)
                    .padding([10, 16])
                    .style(button::secondary),
                iced::widget::Space::new().width(Length::Fill),
                button(text("Crear proyecto").size(12))
                    .on_press(Message::SaveNewProject)
                    .padding([10, 18])
                    .style(button::primary),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(card_style)
    .into()
}

fn project_workspace(state: &StudioApp) -> Element<'_, Message> {
    let editor: Element<'_, Message> = markdown_editor(&state.description_editor)
        .width(Length::Fill)
        .height(Length::Fixed(300.0))
        .view()
        .map(Message::DescriptionEditor);

    container(
        column![
            row![
                column![
                    text("ESPACIO DE TRABAJO").size(10).color(ACCENT),
                    text("Editar proyecto").size(25).color(WHITE),
                ]
                .spacing(5),
                iced::widget::Space::new().width(Length::Fill),
                button(text("Volver al chat").size(11))
                    .on_press(Message::BackToChat)
                    .padding([9, 13])
                    .style(button::secondary),
            ]
            .align_y(iced::Alignment::Center),
            text("NOMBRE").size(10).color(MUTED),
            text_input("Nombre del proyecto", &state.new_project_name)
                .on_input(Message::NewProjectNameChanged)
                .padding(11),
            text("DESCRIPCIÓN").size(10).color(MUTED),
            container(editor)
                .width(Length::Fill)
                .height(Length::Fixed(310.0))
                .style(card_style),
            text("GÉNERO").size(10).color(MUTED),
            text_input("Género", &state.new_project_genre)
                .on_input(Message::NewProjectGenreChanged)
                .padding(11),
            text("PLATAFORMA").size(10).color(MUTED),
            text_input("Plataforma", &state.new_project_platform)
                .on_input(Message::NewProjectPlatformChanged)
                .padding(11),
            row![
                button(text("Guardar cambios").size(12))
                    .on_press(Message::SaveProject)
                    .padding([11, 18])
                    .style(button::primary),
                iced::widget::Space::new().width(Length::Fill),
                button(text("Volver").size(12))
                    .on_press(Message::BackToChat)
                    .padding([11, 16])
                    .style(button::secondary),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(card_style)
    .into()
}

fn library_panel(state: &StudioApp) -> Element<'_, Message> {
    let categories = column![
        row![
            category_button(AssetKind::Characters, state.selected_asset),
            category_button(AssetKind::Environments, state.selected_asset),
        ]
        .spacing(8),
        row![
            category_button(AssetKind::Objects, state.selected_asset),
            category_button(AssetKind::Animations, state.selected_asset),
        ]
        .spacing(8),
        row![
            category_button(AssetKind::Textures, state.selected_asset),
            category_button(AssetKind::Audio, state.selected_asset),
        ]
        .spacing(8),
        row![
            category_button(AssetKind::Scripts, state.selected_asset),
            category_button(AssetKind::Scenes, state.selected_asset),
        ]
        .spacing(8),
    ]
    .spacing(8);

    let project_items: Vec<Element<'_, Message>> = state
        .projects
        .iter()
        .map(|project| {
            let active = state
                .active_project
                .as_ref()
                .map(|p| p.id == project.id)
                .unwrap_or(false);

            button(
                container(
                    row![
                        text(project.name.as_str()).size(12).color(WHITE),
                        iced::widget::Space::new().width(Length::Fill),
                        text(if active { "ABIERTO" } else { "ABRIR" })
                            .size(9)
                            .color(ACCENT),
                    ]
                    .align_y(iced::Alignment::Center),
                )
                .padding(10)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .on_press(Message::SelectProject(project.id.clone()))
            .style(if active {
                button::primary
            } else {
                button::secondary
            })
            .into()
        })
        .collect();

    let project_list: Element<'_, Message> = if project_items.is_empty() {
        container(text("Todavía no tienes proyectos.").size(11).color(MUTED))
            .padding(8)
            .width(Length::Fill)
            .into()
    } else {
        container(scrollable(column(project_items).spacing(6)).height(Length::Fixed(110.0)))
            .width(Length::Fill)
            .into()
    };

    let projects_section =
        column![text("PROYECTOS").size(10).color(MUTED), project_list,].spacing(8);

    let content: Element<'_, Message> = match state.selected_asset {
        Some(asset) => column![
            row![
                text(asset.title()).size(20).color(WHITE),
                iced::widget::Space::new().width(Length::Fill),
                text(asset.code()).size(10).color(ACCENT),
            ]
            .align_y(iced::Alignment::Center),
            container(
                column![
                    container(text(asset.code()).size(30).color(ACCENT))
                        .padding(20)
                        .style(accent_badge_style),
                    text("Todavía no hay recursos").size(16).color(WHITE),
                    text(
                        "Los elementos que creemos aparecerán aquí con su miniatura y sus detalles."
                    )
                    .size(12)
                    .color(MUTED),
                ]
                .spacing(14)
                .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(card_style),
        ]
        .spacing(16)
        .into(),

        None => column![
            container(text("LIBRARY").size(11).color(ACCENT))
                .padding([8, 12])
                .style(accent_badge_style),
            text("Tu biblioteca creativa").size(20).color(WHITE),
            text("Aquí encontrarás todo lo que construyas con AI Game Studio.")
                .size(12)
                .color(MUTED),
            container(
                column![
                    text("AÚN NO HAY RECURSOS").size(11).color(WHITE),
                    text("Selecciona una categoría para explorar tu biblioteca.")
                        .size(12)
                        .color(MUTED),
                ]
                .spacing(10)
                .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(card_style),
        ]
        .spacing(14)
        .into(),
    };

    container(
        column![
            row![
                column![
                    text("MI BIBLIOTECA").size(17).color(WHITE),
                    text("Tus recursos y creaciones").size(11).color(MUTED),
                ]
                .spacing(4),
                iced::widget::Space::new().width(Length::Fill),
                text(format!("{} PROYECTOS", state.projects.len()))
                    .size(9)
                    .color(ACCENT),
            ]
            .align_y(iced::Alignment::Center),
            projects_section,
            text("CATEGORÍAS").size(10).color(MUTED),
            categories,
            container(content).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(16)
        .height(Length::Fill),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn category_button(asset: AssetKind, selected: Option<AssetKind>) -> Element<'static, Message> {
    let active = selected == Some(asset);

    let label = column![
        text(asset.code())
            .size(9)
            .color(if active { WHITE } else { ACCENT }),
        text(asset.title())
            .size(11)
            .color(if active { WHITE } else { MUTED }),
    ]
    .spacing(5);

    button(container(label).width(Length::Fill).padding(10))
        .width(Length::Fill)
        .on_press(Message::SelectAsset(asset))
        .style(move |_theme: &iced::Theme, status: button::Status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = if active {
                Color::from_rgb(0.31, 0.24, 0.70)
            } else if hovered {
                Color::from_rgb(0.14, 0.13, 0.25)
            } else {
                Color::from_rgb(0.085, 0.095, 0.15)
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color: WHITE,
                border: Border {
                    radius: 10.0.into(),
                    width: 1.0,
                    color: if active {
                        ACCENT
                    } else {
                        Color::from_rgb(0.17, 0.18, 0.28)
                    },
                },
                ..Default::default()
            }
        })
        .into()
}

// -----------------------------------------------------------------------------
// ESTILOS
// -----------------------------------------------------------------------------

fn background_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(BG)),
        ..Default::default()
    }
}

fn sidebar_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(Color::from_rgb(0.043, 0.050, 0.061))),
        border: Border {
            radius: 0.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    }
}

fn agent_main_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(BG)),
        border: Border {
            radius: 0.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    }
}

fn context_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(PANEL)),
        border: Border {
            radius: 0.0.into(),
            width: 1.0,
            color: Color::from_rgb(0.12, 0.14, 0.18),
        },
        ..Default::default()
    }
}

fn status_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(Color::from_rgb(0.055, 0.065, 0.078))),
        border: Border {
            radius: 8.0.into(),
            width: 1.0,
            color: Color::from_rgb(0.14, 0.16, 0.20),
        },
        ..Default::default()
    }
}

fn nav_button_style(active: bool) -> button::Style {
    button::Style {
        background: Some(Background::Color(if active {
            ACCENT_SOFT
        } else {
            Color::TRANSPARENT
        })),
        text_color: if active { WHITE } else { MUTED },
        border: Border {
            radius: 7.0.into(),
            width: if active { 1.0 } else { 0.0 },
            color: if active {
                Color::from_rgb(0.26, 0.22, 0.42)
            } else {
                Color::TRANSPARENT
            },
        },
        ..Default::default()
    }
}

fn panel_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(PANEL)),
        border: Border {
            radius: 14.0.into(),
            width: 1.0,
            color: Color::from_rgb(0.13, 0.16, 0.23),
        },
        ..Default::default()
    }
}

fn card_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(CARD)),
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: Color::from_rgb(0.15, 0.18, 0.26),
        },
        ..Default::default()
    }
}

fn accent_badge_style(_: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(ACCENT)),
        border: Border {
            radius: 10.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn create_ping() -> protocol::StudioMessage {
    protocol::StudioMessage::new("studio-1", "ping", "hola desde studio")
}
