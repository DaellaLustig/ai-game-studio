use bevy::prelude::*;
use bevy::window::WindowResolution;

const PLAYER_SPEED: f32 = 300.0;
const WORLD_LIMIT_X: f32 = 440.0;
const WORLD_LIMIT_Y: f32 = 240.0;

#[derive(Component)]
struct Player;

#[derive(Component)]
struct Collectible;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "AI Game Studio - Runtime 2D".into(),
                resolution: WindowResolution::new(960, 540),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.035, 0.045, 0.09)))
        .add_systems(Startup, setup)
        .add_systems(Update, (move_player, collect_objects))
        .run();
}

fn setup(mut commands: Commands) {
    // Cámara.
    commands.spawn(Camera2d);

    // Suelo.
    commands.spawn((
        Sprite::from_color(
            Color::srgb(0.10, 0.13, 0.21),
            Vec2::new(900.0, 480.0),
        ),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));

    // Personaje.
    commands.spawn((
        Player,
        Sprite::from_color(
            Color::srgb(0.35, 0.75, 1.0),
            Vec2::new(42.0, 52.0),
        ),
        Transform::from_xyz(-300.0, 0.0, 2.0),
    ));

    // Objetos que se pueden recoger.
    let positions = [
        Vec3::new(-120.0, 100.0, 2.0),
        Vec3::new(40.0, -80.0, 2.0),
        Vec3::new(180.0, 130.0, 2.0),
        Vec3::new(300.0, -120.0, 2.0),
    ];

    for position in positions {
        commands.spawn((
            Collectible,
            Sprite::from_color(
                Color::srgb(1.0, 0.75, 0.20),
                Vec2::splat(25.0),
            ),
            Transform::from_translation(position),
        ));
    }
}

fn move_player(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut player_query: Query<&mut Transform, With<Player>>,
) {
    let mut direction = Vec2::ZERO;

    if keyboard.pressed(KeyCode::ArrowLeft)
        || keyboard.pressed(KeyCode::KeyA)
    {
        direction.x -= 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowRight)
        || keyboard.pressed(KeyCode::KeyD)
    {
        direction.x += 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowUp)
        || keyboard.pressed(KeyCode::KeyW)
    {
        direction.y += 1.0;
    }

    if keyboard.pressed(KeyCode::ArrowDown)
        || keyboard.pressed(KeyCode::KeyS)
    {
        direction.y -= 1.0;
    }

    let direction = direction.normalize_or_zero();

    for mut transform in &mut player_query {
        transform.translation.x +=
            direction.x * PLAYER_SPEED * time.delta_secs();

        transform.translation.y +=
            direction.y * PLAYER_SPEED * time.delta_secs();

        transform.translation.x = transform.translation.x
            .clamp(-WORLD_LIMIT_X, WORLD_LIMIT_X);

        transform.translation.y = transform.translation.y
            .clamp(-WORLD_LIMIT_Y, WORLD_LIMIT_Y);
    }
}

fn collect_objects(
    mut commands: Commands,
    player_query: Query<&Transform, With<Player>>,
    collectible_query: Query<(Entity, &Transform), With<Collectible>>,
) {
    let Some(player_transform) = player_query.iter().next() else {
        return;
    };

    for (entity, collectible_transform) in &collectible_query {
        let distance = player_transform
            .translation
            .distance(collectible_transform.translation);

        if distance < 38.0 {
            commands.entity(entity).despawn();
        }
    }
}
