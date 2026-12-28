//! Camera that circles the start point, driven by the simulated clock (reproducible test view).

use bevy::prelude::*;

use crate::config::Settings;
use crate::player::MainCamera;
use crate::testhook::SimClock;
use crate::world::Start;

const RADIUS: f32 = 125.0;
const HEIGHT: f32 = 70.0;
const SPEED: f32 = 0.12; // radians per second

pub struct OrbitCameraPlugin;

impl Plugin for OrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, orbit.run_if(|s: Res<Settings>| s.orbit_view));
    }
}

fn camera_transform(seconds: f32, c: Vec3) -> Transform {
    let a = 0.8 + seconds * SPEED;
    Transform::from_xyz(c.x + RADIUS * a.cos(), c.y + HEIGHT, c.z + RADIUS * a.sin()).looking_at(c, Vec3::Y)
}

fn orbit(clock: Res<SimClock>, start: Res<Start>, mut cam: Single<&mut Transform, With<MainCamera>>) {
    **cam = camera_transform(clock.seconds, start.0);
}
