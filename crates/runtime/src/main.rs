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

fn main() {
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
        .add_systems(Startup, setup_camera)
        .add_systems(
            Update,
            (
                load_game_spec,
                move_player,
                collect_objects,
                interact_with_door,
            ),
        )
        .run();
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

        if kind == "player" {
            spawn_player(commands, position, rotation, &entity.name);
            continue;
        }

        if kind == "door" {
            spawn_door(commands, position, rotation, &entity.name);
            continue;
        }

        spawn_collectible(commands, &kind, position, rotation, &entity.name);
    }
}

fn spawn_player(commands: &mut Commands, position: Vec3, rotation: f32, name: &str) {
    commands.spawn((
        Player,
        Sprite::from_color(Color::srgb(0.25, 0.70, 1.0), Vec2::new(34.0, 52.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 5.0),
            rotation: Quat::from_rotation_z(rotation),
            ..default()
        },
    ));

    // Cabeza del personaje.
    commands.spawn((
        Player,
        Sprite::from_color(Color::srgb(0.75, 0.88, 1.0), Vec2::new(23.0, 20.0)),
        Transform::from_xyz(position.x, position.y + 28.0, 5.1),
    ));

    info!("Personaje creado: {}", name);
}

fn spawn_door(commands: &mut Commands, position: Vec3, rotation: f32, name: &str) {
    // Marco exterior.
    commands.spawn((
        Door { opened: false },
        Sprite::from_color(Color::srgb(0.38, 0.22, 0.60), Vec2::new(66.0, 112.0)),
        Transform {
            translation: Vec3::new(position.x, position.y, 3.0),
            rotation: Quat::from_rotation_z(rotation),
            ..default()
        },
    ));

    // Panel interior.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.19, 0.12, 0.34), Vec2::new(48.0, 94.0)),
        Transform::from_xyz(position.x, position.y, 3.1),
    ));

    // Pomo.
    commands.spawn((
        Sprite::from_color(Color::srgb(1.0, 0.78, 0.25), Vec2::splat(10.0)),
        Transform::from_xyz(position.x + 14.0, position.y, 3.2),
    ));

    info!("Puerta creada: {}", name);
}

fn spawn_collectible(
    commands: &mut Commands,
    kind: &str,
    position: Vec3,
    rotation: f32,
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
        Sprite::from_color(color, size),
        Transform {
            translation: Vec3::new(position.x, position.y, 4.0),
            rotation: Quat::from_rotation_z(angle + rotation),
            ..default()
        },
    ));

    info!("Objeto creado: {} ({})", name, kind);
}

fn is_type(entity: &EntitySpec, expected: &str) -> bool {
    entity.entity_type.eq_ignore_ascii_case(expected)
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
