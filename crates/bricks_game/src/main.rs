#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Ironstrike Bricks: Bevy shell around the engine-free `bricks_world` crate.

mod config;
mod hud;
mod orbit;
mod testhook;
mod world;

use bevy::prelude::*;
use bevy::window::PresentMode;

use config::Settings;

fn main() {
    let settings = Settings::from_env();
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.53, 0.72, 0.92)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.82, 1.0),
            brightness: 900.0,
            ..default()
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ironstrike Bricks".into(),
                canvas: Some("#bricks".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(settings.clone())
        .add_plugins((testhook::TestHookPlugin, world::WorldPlugin, orbit::OrbitCameraPlugin, hud::HudPlugin))
        .add_systems(Startup, spawn_light);
    app.run();
}

fn spawn_light(mut commands: Commands) {
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::new(-0.4, -1.0, -0.6), Vec3::Y),
    ));
}
