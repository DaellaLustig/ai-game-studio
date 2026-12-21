use bevy::prelude::*;
use bevy::window::WindowResolution;
use protocol::{EntitySpec, GameDimension, GameSpec};

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};

const PLAYER_SPEED: f32 = 300.0;
const WORLD_SCALE: f32 = 80.0;
const WORLD_LIMIT_X: f32 = 440.0;
const WORLD_LIMIT_Y: f32 = 210.0;

#[derive(Component)]
struct Player;

#[derive(Component)]
struct RuntimeStatusText;

#[derive(Clone, Copy)]
enum CollectibleKind {
    Key,
    Crystal,
    Other,
}

#[derive(Component)]
struct Collectible {
    kind: CollectibleKind,
}

#[derive(Component)]
struct Door {
    opened: bool,
}

#[derive(Resource)]
struct PendingGameSpec(Mutex<Receiver<Result<GameSpec, String>>>);

#[derive(Resource, Default)]
struct GameProgress {
    keys: usize,
    crystals: usize,
    total_crystals: usize,
    requires_key: bool,
}

#[derive(Resource, Default)]
struct Game2048 {
    active: bool,
    cells: [[u32; 4]; 4],
    score: u32,
    random_state: u64,
    won: bool,
    game_over: bool,
}

#[derive(Component)]
struct Game2048Cell(usize);

#[derive(Component)]
struct Game2048Hud;

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async {
            match fetch_runtime_game().await {
                Ok(game) if is_2048_game(&game) => mount_2048_dom_runtime(&game.title),
                Ok(_) => run_bevy_runtime(),
                Err(error) => show_dom_runtime_error(&error),
            }
        });
        return;
    }

    #[cfg(not(target_arch = "wasm32"))]
    run_bevy_runtime();
}

fn run_bevy_runtime() {
    let (sender, receiver) = mpsc::channel();

    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        use gloo_net::http::Request;

        let result = async {
            let response = Request::get("/api/runtime/spec")
                .send()
                .await
                .map_err(|error| format!("Error conectando con Companion: {error}"))?;

            if !response.ok() {
                return Err(format!("Companion respondió HTTP {}", response.status()));
            }

            response
                .json::<GameSpec>()
                .await
                .map_err(|error| format!("GameSpec no válido: {error}"))
        }
        .await;

        let _ = sender.send(result);
    });

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = sender.send(Err(
            "El Runtime necesita ejecutarse en el navegador WASM.".into()
        ));
    }

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "AI Game Studio - Runtime".into(),
                resolution: WindowResolution::new(960, 540),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.025, 0.035, 0.065)))
        .insert_resource(PendingGameSpec(Mutex::new(receiver)))
        .init_resource::<GameProgress>()
        .init_resource::<Game2048>()
        .add_systems(Startup, setup_camera)
        .add_systems(
            Update,
            (
                load_game_spec,
                move_player,
                collect_objects,
                interact_with_door,
                handle_2048_input,
                render_2048,
            )
                .chain(),
        )
        .run();
}

#[cfg(target_arch = "wasm32")]
async fn fetch_runtime_game() -> Result<GameSpec, String> {
    use gloo_net::http::Request;

    let response = Request::get("/api/runtime/spec")
        .send()
        .await
        .map_err(|error| format!("Error conectando con Companion: {error}"))?;
    if !response.ok() {
        return Err(format!("Companion respondió HTTP {}", response.status()));
    }
    response
        .json::<GameSpec>()
        .await
        .map_err(|error| format!("GameSpec no válido: {error}"))
}

fn is_2048_game(game: &GameSpec) -> bool {
    game.mechanics.iter().any(|mechanic| {
        mechanic
            .rules
            .get("mode")
            .and_then(serde_json::Value::as_str)
            == Some("2048")
    })
}

#[cfg(target_arch = "wasm32")]
fn mount_2048_dom_runtime(title: &str) {
    use std::{cell::RefCell, rc::Rc};
    use wasm_bindgen::{JsCast, closure::Closure};

    let Some(window) = web_sys::window() else {
        show_dom_runtime_error("El navegador no expone Window.");
        return;
    };
    let Some(document) = window.document() else {
        show_dom_runtime_error("El navegador no expone Document.");
        return;
    };
    let Some(body) = document.body() else {
        show_dom_runtime_error("No se encontró el body del Runtime.");
        return;
    };

    let safe_title = escape_html(title);
    body.set_inner_html(&format!(
        r#"<style>
            * {{ box-sizing: border-box; }}
            html, body {{ margin: 0; min-height: 100%; background: #101113; color: #f5f2eb; font-family: Inter, ui-sans-serif, system-ui, sans-serif; }}
            body {{ min-height: 100vh; display: grid; place-items: center; padding: 28px 18px; }}
            main {{ width: min(100%, 560px); }}
            header {{ display: flex; justify-content: space-between; align-items: end; gap: 20px; margin-bottom: 20px; }}
            .eyebrow {{ color: #a7cf6a; font-size: 11px; letter-spacing: .16em; font-weight: 750; text-transform: uppercase; }}
            h1 {{ font-size: clamp(32px, 8vw, 48px); line-height: 1; letter-spacing: -.05em; margin: 7px 0 0; }}
            .score {{ min-width: 100px; padding: 10px 14px; border-radius: 12px; background: #27282a; text-align: center; }}
            .score small {{ display: block; color: #aaa9a4; font-size: 10px; text-transform: uppercase; letter-spacing: .12em; }}
            .score strong {{ display: block; margin-top: 2px; font-size: 22px; }}
            .board-wrap {{ padding: clamp(10px, 3vw, 16px); border-radius: 18px; background: #766f64; box-shadow: 0 24px 70px #0006; }}
            #board {{ display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: clamp(7px, 2vw, 11px); aspect-ratio: 1; }}
            .tile {{ display: grid; place-items: center; border-radius: 11px; background: #8d867b; font-size: clamp(19px, 6vw, 34px); font-weight: 800; color: #332f2a; font-variant-numeric: tabular-nums; }}
            .v2 {{ background: #eee8dc; }} .v4 {{ background: #eee0be; }} .v8 {{ background: #f2ad68; color: white; }} .v16 {{ background: #f28a58; color: white; }} .v32 {{ background: #ec6e51; color: white; }} .v64 {{ background: #df5140; color: white; }}
            .vbig {{ background: #c9aa4d; color: white; font-size: clamp(16px, 4vw, 25px); }}
            #status {{ min-height: 24px; margin: 16px 2px 8px; color: #d7d2c8; font-size: 13px; }}
            .controls {{ display: flex; justify-content: center; flex-wrap: wrap; gap: 8px; }}
            .controls button {{ border: 1px solid #3b3c3e; border-radius: 10px; background: #242527; color: #f5f2eb; min-width: 48px; min-height: 42px; font: inherit; font-weight: 700; cursor: pointer; }}
            .controls button:hover {{ border-color: #a7cf6a; }} .controls .reset {{ padding: 0 14px; margin-left: 8px; }}
            .hint {{ text-align: center; color: #93928d; font-size: 12px; margin: 13px 0 0; }}
            @media (max-width: 420px) {{ body {{ padding: 18px 12px; }} header {{ align-items: center; }} .score {{ min-width: 78px; }} }}
        </style>
        <main>
            <header><div><div class="eyebrow">Rust · juego listo</div><h1>{safe_title}</h1></div><div class="score"><small>Puntuación</small><strong id="score">0</strong></div></header>
            <section class="board-wrap"><div id="board" role="grid" aria-label="Tablero 2048"></div></section>
            <div id="status" aria-live="polite">Une las fichas hasta alcanzar 2048.</div>
            <nav class="controls" id="controls" aria-label="Controles del juego">
                <button data-action="up" aria-label="Arriba">↑</button><button data-action="left" aria-label="Izquierda">←</button><button data-action="down" aria-label="Abajo">↓</button><button data-action="right" aria-label="Derecha">→</button><button class="reset" data-action="reset">Nueva partida</button>
            </nav>
            <p class="hint">Usa las flechas o W A S D · R para reiniciar</p>
        </main>"#
    ));

    let mut initial_game = Game2048 {
        active: true,
        ..Game2048::default()
    };
    initial_game.random_state = title.bytes().fold(0x2048_u64, |state, byte| {
        state.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    restart_2048(&mut initial_game);
    let game = Rc::new(RefCell::new(initial_game));

    let render_game = Rc::clone(&game);
    let render_document = document.clone();
    let render: Rc<dyn Fn()> = Rc::new(move || {
        let game = render_game.borrow();
        let mut html = String::new();
        for value in game.cells.iter().flatten() {
            let class = match value {
                0 => "tile empty",
                2 => "tile v2",
                4 => "tile v4",
                8 => "tile v8",
                16 => "tile v16",
                32 => "tile v32",
                64 => "tile v64",
                _ => "tile vbig",
            };
            html.push_str(&format!(
                "<div class=\"{class}\" role=\"gridcell\">{}</div>",
                if *value == 0 {
                    String::new()
                } else {
                    value.to_string()
                }
            ));
        }
        if let Some(board) = render_document.get_element_by_id("board") {
            board.set_inner_html(&html);
        }
        if let Some(score) = render_document.get_element_by_id("score") {
            score.set_text_content(Some(&game.score.to_string()));
        }
        if let Some(status) = render_document.get_element_by_id("status") {
            let message = if game.game_over {
                "Fin de partida · R o Nueva partida para reiniciar".to_string()
            } else if game.won {
                "¡Has llegado a 2048! Puedes seguir jugando o reiniciar.".to_string()
            } else {
                "Desplaza las fichas y combina los mismos valores.".to_string()
            };
            status.set_text_content(Some(&message));
        }
    });
    render();

    let key_game = Rc::clone(&game);
    let key_render = Rc::clone(&render);
    let keyboard =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            let action = match event.key().as_str() {
                "ArrowUp" | "w" | "W" => Some(Grid2048Direction::Up),
                "ArrowDown" | "s" | "S" => Some(Grid2048Direction::Down),
                "ArrowLeft" | "a" | "A" => Some(Grid2048Direction::Left),
                "ArrowRight" | "d" | "D" => Some(Grid2048Direction::Right),
                "r" | "R" => {
                    restart_2048(&mut key_game.borrow_mut());
                    key_render();
                    return;
                }
                _ => None,
            };
            if let Some(direction) = action {
                event.prevent_default();
                move_2048(&mut key_game.borrow_mut(), direction);
                key_render();
            }
        });
    let _ = window.add_event_listener_with_callback("keydown", keyboard.as_ref().unchecked_ref());
    keyboard.forget();

    let button_game = Rc::clone(&game);
    let button_render = Rc::clone(&render);
    let controls = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        match target.get_attribute("data-action").as_deref() {
            Some("up") => {
                move_2048(&mut button_game.borrow_mut(), Grid2048Direction::Up);
            }
            Some("down") => {
                move_2048(&mut button_game.borrow_mut(), Grid2048Direction::Down);
            }
            Some("left") => {
                move_2048(&mut button_game.borrow_mut(), Grid2048Direction::Left);
            }
            Some("right") => {
                move_2048(&mut button_game.borrow_mut(), Grid2048Direction::Right);
            }
            Some("reset") => restart_2048(&mut button_game.borrow_mut()),
            _ => return,
        }
        button_render();
    });
    if let Some(controls_element) = document.get_element_by_id("controls") {
        let _ = controls_element
            .add_event_listener_with_callback("click", controls.as_ref().unchecked_ref());
        controls.forget();
    }
}

#[cfg(target_arch = "wasm32")]
fn show_dom_runtime_error(message: &str) {
    if let Some(body) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
    {
        body.set_inner_html(&format!(
            "<main style='font:16px system-ui;color:#eee;background:#111;min-height:100vh;padding:32px'><h1>Runtime no disponible</h1><p>{}</p></main>",
            escape_html(message)
        ));
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

// -----------------------------------------------------------------------------
// CÁMARA
// -----------------------------------------------------------------------------

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        RuntimeStatusText,
        Text2d::new("Conectando con AI Game Studio..."),
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.93, 0.98)),
        Transform::from_xyz(-440.0, 245.0, 20.0),
    ));
}

// -----------------------------------------------------------------------------
// CARGA DEL GAME SPEC
// -----------------------------------------------------------------------------

fn load_game_spec(
    mut commands: Commands,
    pending: Res<PendingGameSpec>,
    mut progress: ResMut<GameProgress>,
    mut game_2048: ResMut<Game2048>,
    mut status: Query<&mut Text2d, With<RuntimeStatusText>>,
    mut loaded: Local<bool>,
) {
    if *loaded {
        return;
    }

    let result = {
        let Ok(receiver) = pending.0.lock() else {
            return;
        };

        receiver.try_recv()
    };

    match result {
        Ok(Ok(game)) => {
            *loaded = true;

            info!("GameSpec recibido: {}", game.title);

            let issues = game.validate();
            if !issues.is_empty() {
                let summary = issues
                    .iter()
                    .take(5)
                    .map(|issue| format!("{}: {}", issue.path, issue.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                set_runtime_status(&mut status, format!("GameSpec inválido: {summary}"));
                error!("El Runtime rechazó un GameSpec inválido: {summary}");
                return;
            }

            if game.dimension != GameDimension::TwoD {
                set_runtime_status(
                    &mut status,
                    "Este Runtime todavía admite juegos 2D. Cambia la dimensión del juego para probarlo.",
                );
                error!(
                    "Este Runtime todavía solo admite juegos 2D. \
                     Dimensión recibida: {:?}",
                    game.dimension
                );
                return;
            }

            let Some(scene) = game.scenes.first() else {
                set_runtime_status(
                    &mut status,
                    "El GameSpec no contiene escenas. Genera o guarda una escena antes de ejecutar.",
                );
                error!("El GameSpec no contiene escenas.");
                return;
            };

            if game.mechanics.iter().any(|mechanic| {
                mechanic.rules.get("mode").and_then(|mode| mode.as_str()) == Some("2048")
            }) {
                game_2048.active = true;
                game_2048.random_state = game.title.bytes().fold(0x2048_u64, |state, byte| {
                    state.wrapping_mul(31).wrapping_add(u64::from(byte))
                });
                restart_2048(&mut game_2048);
                spawn_2048_board(&mut commands, &mut game_2048);
                set_runtime_status(&mut status, "");
                info!("Partida 2048 preparada desde GameSpec: {}", game.title);
                return;
            }

            info!("Construyendo escena: {}", scene.name);
            set_runtime_status(
                &mut status,
                format!(
                    "{}  ·  WASD / flechas para moverte  ·  E para interactuar",
                    game.title
                ),
            );

            progress.total_crystals = scene
                .entities
                .iter()
                .filter(|entity| is_type(entity, "crystal"))
                .count();

            progress.requires_key = scene.entities.iter().any(|entity| is_type(entity, "key"));

            spawn_environment(&mut commands);

            spawn_scene(&mut commands, &scene.entities);

            info!(
                "Nivel preparado. Cristales necesarios: {}. Necesita llave: {}",
                progress.total_crystals, progress.requires_key
            );
        }

        Ok(Err(error)) => {
            *loaded = true;
            set_runtime_status(&mut status, format!("No se pudo cargar el juego: {error}"));
            error!("No se pudo cargar el videojuego: {}", error);
        }

        Err(mpsc::TryRecvError::Empty) => {}

        Err(mpsc::TryRecvError::Disconnected) => {
            *loaded = true;
            set_runtime_status(
                &mut status,
                "Se perdió la conexión con Companion. Vuelve a Studio e inténtalo de nuevo.",
            );
            error!("Se perdió la conexión con Companion.");
        }
    }
}

fn set_runtime_status(
    status: &mut Query<&mut Text2d, With<RuntimeStatusText>>,
    message: impl Into<String>,
) {
    if let Ok(mut text) = status.single_mut() {
        text.0 = message.into();
    }
}

// -----------------------------------------------------------------------------
// ESCENARIO
// -----------------------------------------------------------------------------

fn spawn_environment(commands: &mut Commands) {
    // Fondo de la caverna.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.075, 0.085, 0.14), Vec2::new(1200.0, 620.0)),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));

    // Zona de iluminación central.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.105, 0.12, 0.19), Vec2::new(1000.0, 250.0)),
        Transform::from_xyz(0.0, -85.0, 1.0),
    ));

    // Suelo.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.16, 0.14, 0.19), Vec2::new(1200.0, 45.0)),
        Transform::from_xyz(0.0, -245.0, 2.0),
    ));

    // Superficie del suelo.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.30, 0.25, 0.32), Vec2::new(1200.0, 12.0)),
        Transform::from_xyz(0.0, -218.0, 2.1),
    ));

    // Formaciones rocosas decorativas.
    for index in 0..9 {
        let x = -500.0 + index as f32 * 125.0;
        let height = 35.0 + (index % 3) as f32 * 18.0;

        commands.spawn((
            Sprite::from_color(Color::srgb(0.12, 0.13, 0.20), Vec2::new(45.0, height)),
            Transform {
                translation: Vec3::new(x, 210.0, 1.5),
                rotation: Quat::from_rotation_z(if index % 2 == 0 { 0.10 } else { -0.10 }),
                ..default()
            },
        ));
    }

    // Pequeñas formaciones rocosas en el fondo.
    for index in 0..7 {
        let x = -480.0 + index as f32 * 150.0;

        commands.spawn((
            Sprite::from_color(Color::srgb(0.13, 0.12, 0.18), Vec2::new(65.0, 28.0)),
            Transform::from_xyz(x, -175.0, 2.2),
        ));
    }
}

// -----------------------------------------------------------------------------
// CONSTRUCCIÓN DE ENTIDADES
// -----------------------------------------------------------------------------

fn spawn_scene(commands: &mut Commands, entities: &[EntitySpec]) {
    for entity in entities {
        let kind = entity.entity_type.to_lowercase();

        if kind == "environment" {
            info!("Escenario: {}", entity.name);
            continue;
        }

        let position = Vec3::new(
            entity.transform.position.x * WORLD_SCALE,
            entity.transform.position.y * WORLD_SCALE,
            3.0,
        );

        let rotation = entity.transform.rotation.z.to_radians();
        let scale = Vec3::new(
            entity.transform.scale.x,
            entity.transform.scale.y,
            entity.transform.scale.z,
        );

        if kind == "player" {
            spawn_player(commands, position, rotation, scale, &entity.name);
            continue;
        }

        if kind == "door" {
            spawn_door(commands, position, rotation, scale, &entity.name);
            continue;
        }

        if matches!(kind.as_str(), "key" | "crystal" | "coin" | "chest") {
            spawn_collectible(commands, &kind, position, rotation, scale, &entity.name);
        } else {
            spawn_generic(commands, position, rotation, scale, &entity.name, &kind);
        }
    }
}

fn spawn_player(commands: &mut Commands, position: Vec3, rotation: f32, scale: Vec3, name: &str) {
    commands.spawn((
        Player,
        Name::new(name.to_string()),
        Sprite::from_color(Color::srgb(0.25, 0.70, 1.0), Vec2::new(34.0, 52.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 5.0),
            rotation: Quat::from_rotation_z(rotation),
            scale,
            ..default()
        },
    ));

    // Cabeza del personaje.
    commands.spawn((
        Player,
        Name::new(format!("{name} · cabeza")),
        Sprite::from_color(Color::srgb(0.75, 0.88, 1.0), Vec2::new(23.0, 20.0)),
        Transform {
            translation: Vec3::new(position.x, position.y + 28.0 * scale.y, 5.1),
            scale,
            ..default()
        },
    ));

    info!("Personaje creado: {}", name);
}

fn spawn_door(commands: &mut Commands, position: Vec3, rotation: f32, scale: Vec3, name: &str) {
    // Marco exterior.
    commands.spawn((
        Door { opened: false },
        Name::new(name.to_string()),
        Sprite::from_color(Color::srgb(0.38, 0.22, 0.60), Vec2::new(66.0, 112.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 3.0),
            rotation: Quat::from_rotation_z(rotation),
            scale,
            ..default()
        },
    ));

    // Panel interior.
    commands.spawn((
        Name::new(format!("{name} · panel")),
        Sprite::from_color(Color::srgb(0.19, 0.12, 0.34), Vec2::new(48.0, 94.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 3.1),
            scale,
            ..default()
        },
    ));

    // Pomo.
    commands.spawn((
        Name::new(format!("{name} · pomo")),
        Sprite::from_color(Color::srgb(1.0, 0.78, 0.25), Vec2::splat(10.0)),
        Transform {
            translation: Vec3::new(position.x + 14.0 * scale.x, position.y, 3.2),
            scale,
            ..default()
        },
    ));

    info!("Puerta creada: {}", name);
}

fn spawn_collectible(
    commands: &mut Commands,
    kind: &str,
    position: Vec3,
    rotation: f32,
    scale: Vec3,
    name: &str,
) {
    let (color, size, collectible_kind, angle) = match kind {
        "key" => (
            Color::srgb(1.0, 0.76, 0.16),
            Vec2::new(38.0, 12.0),
            CollectibleKind::Key,
            0.0,
        ),

        "crystal" => (
            Color::srgb(0.12, 0.90, 1.0),
            Vec2::new(27.0, 38.0),
            CollectibleKind::Crystal,
            45.0_f32.to_radians(),
        ),

        "coin" => (
            Color::srgb(1.0, 0.83, 0.20),
            Vec2::splat(23.0),
            CollectibleKind::Other,
            45.0_f32.to_radians(),
        ),

        "chest" => (
            Color::srgb(0.67, 0.34, 0.15),
            Vec2::new(43.0, 32.0),
            CollectibleKind::Other,
            0.0,
        ),

        _ => (
            Color::srgb(0.90, 0.55, 0.25),
            Vec2::splat(25.0),
            CollectibleKind::Other,
            0.0,
        ),
    };

    commands.spawn((
        Collectible {
            kind: collectible_kind,
        },
        Name::new(name.to_string()),
        Sprite::from_color(color, size),
        Transform {
            translation: Vec3::new(position.x, position.y, 4.0),
            rotation: Quat::from_rotation_z(angle + rotation),
            scale,
            ..default()
        },
    ));

    info!("Objeto creado: {} ({})", name, kind);
}

fn spawn_generic(
    commands: &mut Commands,
    position: Vec3,
    rotation: f32,
    scale: Vec3,
    name: &str,
    kind: &str,
) {
    let color = match kind {
        "platform" | "ground" | "wall" => Color::srgb(0.42, 0.45, 0.52),
        "enemy" => Color::srgb(0.88, 0.28, 0.34),
        "npc" | "character" => Color::srgb(0.46, 0.72, 0.48),
        _ => Color::srgb(0.72, 0.54, 0.88),
    };

    commands.spawn((
        Name::new(name.to_string()),
        Sprite::from_color(color, Vec2::splat(30.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 4.0),
            rotation: Quat::from_rotation_z(rotation),
            scale,
        },
    ));
    info!("Entidad genérica creada: {} ({})", name, kind);
}

fn is_type(entity: &EntitySpec, expected: &str) -> bool {
    entity.entity_type.eq_ignore_ascii_case(expected)
}

fn spawn_2048_board(commands: &mut Commands, game: &mut Game2048) {
    let board_size = 412.0;
    commands.spawn((
        Name::new("Tablero 2048"),
        Sprite::from_color(Color::srgb(0.73, 0.68, 0.61), Vec2::splat(board_size)),
        Transform::from_xyz(0.0, 0.0, 1.0),
    ));

    commands.spawn((
        Game2048Hud,
        Text2d::new("2048  ·  Puntuación: 0"),
        TextFont {
            font_size: FontSize::Px(24.0),
            ..default()
        },
        TextColor(Color::srgb(0.96, 0.94, 0.90)),
        Transform::from_xyz(0.0, 235.0, 5.0),
    ));
    commands.spawn((
        Name::new("Instrucciones 2048"),
        Text2d::new("Flechas / WASD para mover · R para reiniciar"),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.78, 0.79, 0.81)),
        Transform::from_xyz(0.0, -235.0, 5.0),
    ));

    for row in 0..4 {
        for column in 0..4 {
            let x = -150.0 + column as f32 * 100.0;
            let y = 150.0 - row as f32 * 100.0;
            let index = row * 4 + column;
            commands.spawn((
                Game2048Cell(index),
                Name::new(format!("Casilla {}-{}", row + 1, column + 1)),
                Sprite::from_color(Color::srgb(0.81, 0.78, 0.72), Vec2::splat(88.0)),
                Text2d::new(""),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::srgb(0.28, 0.25, 0.22)),
                Transform::from_xyz(x, y, 2.0),
            ));
        }
    }

    restart_2048(game);
}

fn restart_2048(game: &mut Game2048) {
    game.cells = [[0; 4]; 4];
    game.score = 0;
    game.won = false;
    game.game_over = false;
    spawn_2048_tile(game);
    spawn_2048_tile(game);
}

fn spawn_2048_tile(game: &mut Game2048) {
    let empty: Vec<(usize, usize)> = game
        .cells
        .iter()
        .enumerate()
        .flat_map(|(row, cells)| {
            cells
                .iter()
                .enumerate()
                .filter_map(move |(column, value)| (*value == 0).then_some((row, column)))
        })
        .collect();
    if empty.is_empty() {
        return;
    }

    game.random_state = game
        .random_state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    let index = (game.random_state as usize) % empty.len();
    let value = if game.random_state >> 60 == 0 { 4 } else { 2 };
    let (row, column) = empty[index];
    game.cells[row][column] = value;
}

#[derive(Clone, Copy)]
enum Grid2048Direction {
    Up,
    Down,
    Left,
    Right,
}

fn move_2048(game: &mut Game2048, direction: Grid2048Direction) -> bool {
    if game.game_over {
        return false;
    }

    let before = game.cells;
    let mut gained = 0;
    for line in 0..4 {
        let mut positions = [(0, 0); 4];
        for offset in 0..4 {
            positions[offset] = match direction {
                Grid2048Direction::Up => (offset, line),
                Grid2048Direction::Down => (3 - offset, line),
                Grid2048Direction::Left => (line, offset),
                Grid2048Direction::Right => (line, 3 - offset),
            };
        }

        let values = positions
            .iter()
            .map(|(row, column)| game.cells[*row][*column])
            .collect::<Vec<_>>();
        let (merged, points) = merge_2048_line(values);
        gained += points;

        for (offset, (row, column)) in positions.into_iter().enumerate() {
            game.cells[row][column] = merged[offset];
        }
    }

    if game.cells == before {
        return false;
    }

    game.score += gained;
    game.won |= game.cells.iter().flatten().any(|value| *value >= 2048);
    spawn_2048_tile(game);
    game.game_over = !grid_2048_has_moves(&game.cells);
    true
}

fn merge_2048_line(values: Vec<u32>) -> ([u32; 4], u32) {
    let values: Vec<u32> = values.into_iter().filter(|value| *value != 0).collect();
    let mut merged = [0; 4];
    let mut output = 0;
    let mut points = 0;
    let mut index = 0;

    while index < values.len() {
        if index + 1 < values.len() && values[index] == values[index + 1] {
            merged[output] = values[index] * 2;
            points += merged[output];
            index += 2;
        } else {
            merged[output] = values[index];
            index += 1;
        }
        output += 1;
    }

    (merged, points)
}

fn grid_2048_has_moves(cells: &[[u32; 4]; 4]) -> bool {
    for row in 0..4 {
        for column in 0..4 {
            if cells[row][column] == 0
                || row + 1 < 4 && cells[row][column] == cells[row + 1][column]
                || column + 1 < 4 && cells[row][column] == cells[row][column + 1]
            {
                return true;
            }
        }
    }
    false
}

fn handle_2048_input(keyboard: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game2048>) {
    if !game.active {
        return;
    }
    if keyboard.just_pressed(KeyCode::KeyR) {
        restart_2048(&mut game);
        return;
    }

    let direction = if keyboard.just_pressed(KeyCode::ArrowUp)
        || keyboard.just_pressed(KeyCode::KeyW)
    {
        Some(Grid2048Direction::Up)
    } else if keyboard.just_pressed(KeyCode::ArrowDown) || keyboard.just_pressed(KeyCode::KeyS) {
        Some(Grid2048Direction::Down)
    } else if keyboard.just_pressed(KeyCode::ArrowLeft) || keyboard.just_pressed(KeyCode::KeyA) {
        Some(Grid2048Direction::Left)
    } else if keyboard.just_pressed(KeyCode::ArrowRight) || keyboard.just_pressed(KeyCode::KeyD) {
        Some(Grid2048Direction::Right)
    } else {
        None
    };

    if let Some(direction) = direction {
        move_2048(&mut game, direction);
    }
}

fn render_2048(
    game: Res<Game2048>,
    mut cells: Query<(&Game2048Cell, &mut Sprite, &mut Text2d, &mut TextColor)>,
    mut hud: Query<&mut Text2d, With<Game2048Hud>>,
) {
    if !game.active {
        return;
    }

    for (cell, mut sprite, mut label, mut text_color) in &mut cells {
        let value = game.cells[cell.0 / 4][cell.0 % 4];
        sprite.color = tile_2048_color(value);
        label.0 = if value == 0 {
            String::new()
        } else {
            value.to_string()
        };
        text_color.0 = if value <= 4 {
            Color::srgb(0.31, 0.28, 0.24)
        } else {
            Color::srgb(0.98, 0.97, 0.93)
        };
    }

    if let Ok(mut label) = hud.single_mut() {
        label.0 = if game.game_over {
            format!(
                "FIN DE PARTIDA  ·  Puntuación: {}  ·  R para reiniciar",
                game.score
            )
        } else if game.won {
            format!(
                "¡2048!  ·  Puntuación: {}  ·  Puedes continuar o pulsar R",
                game.score
            )
        } else {
            format!("2048  ·  Puntuación: {}  ·  Objetivo: 2048", game.score)
        };
    }
}

fn tile_2048_color(value: u32) -> Color {
    match value {
        0 => Color::srgb(0.81, 0.78, 0.72),
        2 => Color::srgb(0.93, 0.89, 0.82),
        4 => Color::srgb(0.93, 0.86, 0.70),
        8 => Color::srgb(0.95, 0.67, 0.42),
        16 => Color::srgb(0.96, 0.55, 0.37),
        32 => Color::srgb(0.96, 0.42, 0.31),
        64 => Color::srgb(0.92, 0.30, 0.21),
        128 => Color::srgb(0.91, 0.73, 0.36),
        256 => Color::srgb(0.91, 0.70, 0.28),
        512 => Color::srgb(0.90, 0.67, 0.20),
        1024 => Color::srgb(0.88, 0.63, 0.12),
        _ => Color::srgb(0.78, 0.52, 0.08),
    }
}

// -----------------------------------------------------------------------------
// MOVIMIENTO
// -----------------------------------------------------------------------------

fn move_player(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut player_query: Query<&mut Transform, With<Player>>,
) {
    let mut direction = Vec2::ZERO;

    if keyboard.pressed(KeyCode::ArrowLeft) || keyboard.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowRight) || keyboard.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowUp) || keyboard.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowDown) || keyboard.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }

    let direction = direction.normalize_or_zero();

    for mut transform in &mut player_query {
        transform.translation.x += direction.x * PLAYER_SPEED * time.delta_secs();

        transform.translation.y += direction.y * PLAYER_SPEED * time.delta_secs();

        transform.translation.x = transform.translation.x.clamp(-WORLD_LIMIT_X, WORLD_LIMIT_X);

        transform.translation.y = transform.translation.y.clamp(-WORLD_LIMIT_Y, WORLD_LIMIT_Y);
    }
}

// -----------------------------------------------------------------------------
// RECOGIDA DE OBJETOS
// -----------------------------------------------------------------------------

fn collect_objects(
    mut commands: Commands,
    player_query: Query<&Transform, With<Player>>,
    collectible_query: Query<(Entity, &Transform, &Collectible)>,
    mut progress: ResMut<GameProgress>,
) {
    let Some(player) = player_query.iter().next() else {
        return;
    };

    for (entity, transform, collectible) in &collectible_query {
        let distance = player
            .translation
            .truncate()
            .distance(transform.translation.truncate());

        if distance >= 38.0 {
            continue;
        }

        match collectible.kind {
            CollectibleKind::Key => {
                progress.keys += 1;
                info!("Llave recogida. Llaves: {}", progress.keys);
            }

            CollectibleKind::Crystal => {
                progress.crystals += 1;

                info!(
                    "Cristal recogido: {}/{}",
                    progress.crystals, progress.total_crystals
                );
            }

            CollectibleKind::Other => {
                info!("Objeto recogido.");
            }
        }

        commands.entity(entity).despawn();
    }
}

// -----------------------------------------------------------------------------
// PUERTA Y COMPLETAR NIVEL
// -----------------------------------------------------------------------------

fn interact_with_door(
    keyboard: Res<ButtonInput<KeyCode>>,
    player_query: Query<&Transform, With<Player>>,
    mut door_query: Query<(&Transform, &mut Sprite, &mut Door)>,
    progress: Res<GameProgress>,
) {
    if !keyboard.just_pressed(KeyCode::KeyE) {
        return;
    }

    let Some(player) = player_query.iter().next() else {
        return;
    };

    for (transform, mut sprite, mut door) in &mut door_query {
        if door.opened {
            continue;
        }

        let distance = player
            .translation
            .truncate()
            .distance(transform.translation.truncate());

        if distance > 75.0 {
            continue;
        }

        let has_key = !progress.requires_key || progress.keys > 0;

        let all_crystals_collected = progress.crystals >= progress.total_crystals;

        if has_key && all_crystals_collected {
            door.opened = true;
            sprite.color = Color::srgb(0.20, 0.90, 0.40);

            info!("¡Puerta abierta! ¡Nivel completado!");
        } else {
            info!(
                "Puerta cerrada. Llaves: {}. Cristales: {}/{}",
                progress.keys, progress.crystals, progress.total_crystals
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_merges_equal_tiles_once_and_awards_points() {
        let (line, score) = merge_2048_line(vec![2, 0, 2, 2]);
        assert_eq!(line, [4, 2, 0, 0]);
        assert_eq!(score, 4);
    }

    #[test]
    fn a_newly_merged_tile_does_not_merge_again_in_the_same_move() {
        let (line, score) = merge_2048_line(vec![2, 2, 4, 0]);
        assert_eq!(line, [4, 4, 0, 0]);
        assert_eq!(score, 4);
    }

    #[test]
    fn full_board_without_equal_neighbors_is_game_over() {
        let cells = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]];
        assert!(!grid_2048_has_moves(&cells));
    }
}
