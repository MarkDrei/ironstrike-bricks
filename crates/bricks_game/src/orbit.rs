//! Camera that circles the generated area, driven by the simulated clock (reproducible in test mode).

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::testhook::SimClock;
use crate::world::world_center;

const RADIUS: f32 = 125.0;
const HEIGHT: f32 = 70.0;
const SPEED: f32 = 0.12; // radians per second

#[derive(Component)]
struct OrbitCamera;

pub struct OrbitCameraPlugin;

impl Plugin for OrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, orbit);
    }
}

fn camera_transform(seconds: f32) -> Transform {
    let c = world_center();
    let a = 0.8 + seconds * SPEED;
    Transform::from_xyz(c.x + RADIUS * a.cos(), HEIGHT, c.z + RADIUS * a.sin()).looking_at(c, Vec3::Y)
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        camera_transform(0.0),
        DistanceFog {
            color: Color::srgb(0.53, 0.72, 0.92),
            falloff: FogFalloff::Linear { start: 140.0, end: 320.0 },
            ..default()
        },
        OrbitCamera,
    ));
}

fn orbit(clock: Res<SimClock>, mut cam: Single<&mut Transform, With<OrbitCamera>>) {
    **cam = camera_transform(clock.seconds);
}
