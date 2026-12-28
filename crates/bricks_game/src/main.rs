#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Ironstrike Bricks: Bevy shell around the engine-free `bricks_world` crate.

mod config;
mod fire;
mod hud;
mod mining;
mod orbit;
mod player;
mod sky;
mod testhook;
mod touch;
mod world;

use bevy::camera::Hdr;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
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
        .add_plugins((
            testhook::TestHookPlugin,
            world::WorldPlugin,
            orbit::OrbitCameraPlugin,
            player::PlayerPlugin,
            touch::TouchPlugin,
            mining::MiningPlugin,
            sky::SkyPlugin,
            fire::FirePlugin,
            hud::HudPlugin,
        ))
        .add_systems(Startup, spawn_camera);
    app.run();
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Bloom::NATURAL,
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        orbit::camera_transform(0.0),
        DistanceFog {
            color: Color::srgb(0.53, 0.72, 0.92),
            falloff: FogFalloff::Linear { start: 120.0, end: 300.0 },
            ..default()
        },
        player::MainCamera,
    ));
}
