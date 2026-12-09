//! AI Game Studio - Creative Workspace.

pub use iced;

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Background, Border, Color, Element, Length, Subscription, Task};
use iced_markdown_editor::{Action, EditorState, EditorStyle, Event, Language, markdown_editor};
use protocol::GameSpec;
use serde::Deserialize;

pub const MODULE_NAME: &str = "AI Game Studio";

const BG: Color = Color::from_rgb(0.035, 0.047, 0.082);
const PANEL: Color = Color::from_rgb(0.065, 0.082, 0.125);
const CARD: Color = Color::from_rgb(0.090, 0.110, 0.165);
const ACCENT: Color = Color::from_rgb(0.455, 0.400, 0.965);
const MUTED: Color = Color::from_rgb(0.570, 0.610, 0.690);
const WHITE: Color = Color::from_rgb(0.930, 0.940, 0.975);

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
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct StudioApp {
    prompt: String,
    last_prompt: String,
    generated_game: Option<GameSpec>,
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
}

impl Default for StudioApp {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            last_prompt: String::new(),
            generated_game: None,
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
    GameGenerated(Result<GameSpec, String>),
    ProjectCreated(Result<Project, String>),
    ProjectUpdated(Result<Project, String>),

    // Portapapeles web.
    WebFieldPaste,
    WebFieldPasteText(Option<String>),
    WebFieldCopy,
    WebFieldCopyText(Option<String>),
}

pub fn boot() -> (StudioApp, Task<Message>) {
    let mut state = StudioApp::default();

    state.status = "Conectando con Companion...".to_string();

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
        // Escuchamos también los eventos capturados por los widgets.
        // Es importante: text_input captura Ctrl+C y Ctrl+V.
        iced::event::listen_with(|event, _status, _window| {
            let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) =
                event
            else {
                return None;
            };

            if !modifiers.control() {
                return None;
            }

            match key {
                iced::keyboard::Key::Character(character)
                    if character.eq_ignore_ascii_case("v") =>
                {
                    Some(Message::WebFieldPaste)
                }

                iced::keyboard::Key::Character(character)
                    if character.eq_ignore_ascii_case("c") =>
                {
                    Some(Message::WebFieldCopy)
                }

                _ => None,
            }
        }),
    ])
}

// -----------------------------------------------------------------------------
// UPDATE
// -----------------------------------------------------------------------------

pub fn update(state: &mut StudioApp, message: Message) -> Task<Message> {
    match message {
        Message::DescriptionEditor(action) => {
            let output = state.description_editor.update(action);

            if output.events.contains(&Event::Changed) {
                state.new_project_description = state.description_editor.markdown().to_string();
            }

            return output.task.map(Message::DescriptionEditor);
        }

        // ---------------------------------------------------------------------
        // PORTAPAPELES WEB
        // ---------------------------------------------------------------------
        Message::WebFieldPaste => {
            #[cfg(target_arch = "wasm32")]
            {
                return Task::perform(read_web_clipboard(), Message::WebFieldPasteText);
            }

            #[cfg(not(target_arch = "wasm32"))]
            {
                return Task::none();
            }
        }

        Message::WebFieldPasteText(text) => {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(text) = text {
                    synthesize_web_typing(&text);
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = text;
            }
        }

        Message::WebFieldCopy => {
            #[cfg(target_arch = "wasm32")]
            {
                return iced::advanced::widget::operate(FocusedTextInput::default())
                    .map(Message::WebFieldCopyText);
            }

            #[cfg(not(target_arch = "wasm32"))]
            {
                return Task::none();
            }
        }

        Message::WebFieldCopyText(text) => {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(text) = text {
                    if !text.is_empty() {
                        write_web_clipboard(&text);
                    }
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = text;
            }
        }

        // ---------------------------------------------------------------------
        // CHAT
        // ---------------------------------------------------------------------
        Message::PromptChanged(value) => {
            state.prompt = value;
        }

        Message::SubmitPrompt => {
            let instruction = state.prompt.trim().to_string();

            if !instruction.is_empty() {
                state.last_prompt = instruction.clone();
                state.prompt.clear();
                state.generated_game = None;
                state.status = "Enviando instrucción a Ollama...".to_string();

                return Task::perform(generate_game(instruction), Message::GameGenerated);
            }
        }

        Message::GameGenerated(result) => match result {
            Ok(game) => {
                state.status = format!("Videojuego generado: {}", game.title);
                state.generated_game = Some(game);
            }
            Err(error) => {
                state.status = format!("Error de generación: {error}");
                state.generated_game = None;
            }
        },

        // ---------------------------------------------------------------------
        // PROYECTOS
        // ---------------------------------------------------------------------
        Message::CreateProject => {
            state.new_project_name.clear();
            state.new_project_description.clear();
            state.new_project_genre.clear();
            state.new_project_platform.clear();

            state.description_editor.set_markdown("");

            state.show_project_form = true;
            state.show_project_view = false;

            state.status = "Nuevo proyecto".to_string();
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
        }

        Message::NewProjectNameChanged(value) => {
            state.new_project_name = value;
        }

        Message::NewProjectGenreChanged(value) => {
            state.new_project_genre = value;
        }

        Message::NewProjectPlatformChanged(value) => {
            state.new_project_platform = value;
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
                state.status = format!("Proyecto abierto: {}", project.name);

                state.load_project_into_editor(&project);
                state.active_project = Some(project);

                state.show_project_form = false;
                state.show_project_view = true;
            }
        }

        Message::SelectAsset(asset) => {
            state.selected_asset = Some(asset);
        }
    }

    Task::none()
}

// -----------------------------------------------------------------------------
// OPERACIÓN PARA ENCONTRAR EL TEXT_INPUT ENFOCADO
// -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct FocusedTextInput {
    last_text: Option<String>,
    found: Option<String>,
}

#[cfg(target_arch = "wasm32")]
impl iced::advanced::widget::Operation<Option<String>> for FocusedTextInput {
    fn text_input(
        &mut self,
        _id: Option<&iced::advanced::widget::Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn iced::advanced::widget::operation::TextInput,
    ) {
        self.last_text = Some(state.text().to_owned());
    }

    fn focusable(
        &mut self,
        _id: Option<&iced::advanced::widget::Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        let text = self.last_text.take();

        if state.is_focused() && self.found.is_none() {
            self.found = text;
        }
    }

    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<String>>),
    ) {
        operate(self);
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<String>> {
        iced::advanced::widget::operation::Outcome::Some(self.found.clone())
    }
}

// -----------------------------------------------------------------------------
// PORTAPAPELES DEL NAVEGADOR
// -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
async fn read_web_clipboard() -> Option<String> {
    let window = web_sys::window()?;
    let promise = window.navigator().clipboard().read_text();

    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .ok()?
        .as_string()
}

#[cfg(target_arch = "wasm32")]
fn write_web_clipboard(text: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(text);
    }
}

#[cfg(target_arch = "wasm32")]
fn synthesize_web_typing(text: &str) {
    let Some(canvas) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.query_selector("canvas").ok().flatten())
    else {
        return;
    };

    for character in text
        .chars()
        .filter(|character| !character.is_control())
        .take(1024)
    {
        let init = web_sys::KeyboardEventInit::new();

        init.set_key(&character.to_string());
        init.set_bubbles(true);
        init.set_cancelable(true);

        for kind in ["keydown", "keyup"] {
            if let Ok(event) =
                web_sys::KeyboardEvent::new_with_keyboard_event_init_dict(kind, &init)
            {
                let _ = canvas.dispatch_event(&event);
            }
        }
    }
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

pub fn view(state: &StudioApp) -> Element<'_, Message> {
    let main_panel: Element<'_, Message> = if state.show_project_form {
        project_form(state)
    } else if state.show_project_view {
        project_workspace(state)
    } else {
        chat_panel(state)
    };

    let workspace = row![
        container(main_panel)
            .width(Length::FillPortion(6))
            .height(Length::Fill)
            .style(panel_style),
        container(library_panel(state))
            .width(Length::FillPortion(4))
            .height(Length::Fill)
            .style(panel_style),
    ]
    .spacing(14)
    .height(Length::Fill);

    let footer = row![
        text("ZIRUKATA").size(11).color(WHITE),
        text("AI GAME STUDIO").size(11).color(MUTED),
        text("CREATIVE WORKSPACE").size(10).color(MUTED),
        iced::widget::Space::new().width(Length::Fill),
        text(if state.status.is_empty() {
            "READY"
        } else {
            state.status.as_str()
        })
        .size(10)
        .color(MUTED),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    container(
        column![header(state), workspace, container(footer).padding([8, 6]),]
            .spacing(14)
            .height(Length::Fill),
    )
    .padding(16)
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
            button(text("Nuevo proyecto").size(12))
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
    let content: Element<'_, Message> = if let Some(game) = &state.generated_game {
        let entity_count: usize = game.scenes.iter().map(|scene| scene.entities.len()).sum();

        let scene_names = game
            .scenes
            .iter()
            .map(|scene| format!("{} · {} entidades", scene.name, scene.entities.len()))
            .collect::<Vec<_>>()
            .join("\n");

        column![
            text("AI GAME STUDIO · GENERACIÓN COMPLETADA")
                .size(10)
                .color(ACCENT),
            text(game.title.clone()).size(22).color(WHITE),
            text(game.description.clone()).size(13).color(MUTED),
            text(format!(
                "Dimensión: {:?} · Escenas: {} · Entidades: {} · Recursos: {}",
                game.dimension,
                game.scenes.len(),
                entity_count,
                game.assets.len()
            ))
            .size(11)
            .color(WHITE),
            text("ESCENAS").size(10).color(ACCENT),
            text(scene_names).size(12).color(WHITE),
        ]
        .spacing(12)
        .into()
    } else {
        column![
            text("AI GAME STUDIO").size(10).color(ACCENT),
            text("Generando la estructura de tu videojuego...")
                .size(13)
                .color(WHITE),
            text(state.status.clone()).size(11).color(MUTED),
        ]
        .spacing(8)
        .into()
    };

    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into()
}

fn chat_panel(state: &StudioApp) -> Element<'_, Message> {
    let welcome = column![
        text("ASISTENTE CREATIVO").size(10).color(ACCENT),
        text("¿Qué vamos a crear?").size(29).color(WHITE),
        text("Describe tu videojuego. La IA te ayudará a construirlo paso a paso.")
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
                text("Personajes, escenarios, objetos, mecánicas y mundos completos.")
                    .size(12)
                    .color(MUTED),
                text("Empieza contándome tu idea.").size(11).color(ACCENT),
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
            text_input("Cuéntame qué quieres crear...", &state.prompt)
                .on_input(Message::PromptChanged)
                .on_submit(Message::SubmitPrompt)
                .padding(14)
                .size(14),
            row![
                text("Describe tu idea en lenguaje natural")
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
        .style(if active {
            button::primary
        } else {
            button::secondary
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
