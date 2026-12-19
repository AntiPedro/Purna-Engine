//! Purna Editor entry point: window, baseplate scene, fly camera and grid.

use std::f32::consts::FRAC_PI_2;

use bevy::{
    camera_controller::free_camera::{FreeCamera, FreeCameraPlugin},
    prelude::*,
};

/// Distance between grid lines, in studs.
const GRID_SPACING: f32 = 4.0;
/// Number of grid cells along each axis.
const GRID_CELLS: u32 = 128;

fn main() {
    info!("Purna services: {}", purna_core::SERVICES.join(", "));
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Purna Engine Studio".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FreeCameraPlugin)
        .add_systems(Startup, setup_scene)
        .add_systems(Update, draw_grid)
        .run();
}

/// Spawns the fly camera, the sun and a default baseplate.
fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-56.0, 46.0, 38.0).looking_at(Vec3::ZERO, Vec3::Y),
        FreeCamera {
            walk_speed: 24.0,
            run_speed: 72.0,
            ..default()
        },
    ));

    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(40.0, 80.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        Name::new("Baseplate"),
        Mesh3d(meshes.add(Cuboid::new(512.0, 1.0, 512.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.63, 0.65, 0.68))),
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
}

/// Draws a faint ground grid every frame (immediate-mode gizmo).
fn draw_grid(mut gizmos: Gizmos) {
    gizmos.grid(
        Isometry3d::new(Vec3::new(0.0, 0.02, 0.0), Quat::from_rotation_x(FRAC_PI_2)),
        UVec2::splat(GRID_CELLS),
        Vec2::splat(GRID_SPACING),
        Color::srgba(1.0, 1.0, 1.0, 0.12),
    );
}
