//! Day and night. One shadow-casting directional light is the sun by day and the moon by night;
//! sky, fog and ambient colours follow the sun's height (warm and low at dawn and dusk).

use std::f32::consts::TAU;

use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;

use crate::config::Settings;
use crate::player::MainCamera;
use crate::testhook::SimClock;

/// Real seconds for one full day.
pub const DAY_SECONDS: f32 = 600.0;
/// Holding T runs time this much faster.
const FAST_FORWARD: f32 = 60.0;
/// Distance of the sun and moon discs from the camera (inside the camera's far plane).
const DISC_DISTANCE: f32 = 400.0;

#[derive(Resource)]
pub struct DayTime {
    /// 0.0..24.0
    pub hours: f32,
}

#[derive(Component)]
struct SkyLight;
#[derive(Component)]
struct Disc {
    moon: bool,
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, update);
    }
}

fn spawn(
    mut commands: Commands,
    settings: Res<Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(DayTime { hours: settings.start_hour });
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 16.0,
            maximum_distance: 120.0,
            ..default()
        }
        .build(),
        SkyLight,
    ));
    // Black base and strong emission: the discs glow (bloom) and ignore scene light and fog.
    for (moon, radius, glow) in
        [(false, 16.0, LinearRgba::rgb(40.0, 30.0, 18.0)), (true, 11.0, LinearRgba::rgb(3.0, 3.3, 4.0))]
    {
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(radius))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: glow,
                fog_enabled: false,
                ..default()
            })),
            Transform::default(),
            NotShadowCaster,
            Disc { moon },
        ));
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}

/// Direction towards the sun: rises in the east (+x) at 6:00, highest at 12:00 (tilted south, +z).
pub fn sun_direction(hours: f32) -> Vec3 {
    let a = (hours - 6.0) / 24.0 * TAU;
    Vec3::new(a.cos(), a.sin(), 0.35).normalize()
}

fn update(
    clock: Res<SimClock>,
    keys: Res<ButtonInput<KeyCode>>,
    mut day: ResMut<DayTime>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    light: Single<(&mut DirectionalLight, &mut Transform), With<SkyLight>>,
    camera: Single<(&Transform, &mut DistanceFog), (With<MainCamera>, Without<SkyLight>)>,
    mut discs: Query<(&Disc, &mut Transform, &mut Visibility), (Without<SkyLight>, Without<MainCamera>)>,
) {
    let speed = if keys.pressed(KeyCode::KeyT) { FAST_FORWARD } else { 1.0 };
    day.hours = (day.hours + clock.dt * 24.0 / DAY_SECONDS * speed).rem_euclid(24.0);

    let sun = sun_direction(day.hours);
    let e = sun.y;
    let daylight = smoothstep(-0.12, 0.15, e);
    // 1 when the sun is near the horizon (dawn, dusk), 0 high up or deep below.
    let low = 1.0 - smoothstep(0.0, 0.3, e.abs());

    let (mut dl, mut tf) = light.into_inner();
    let (dir, lux, color) = if e > -0.03 {
        let warm = Vec3::new(1.0, 0.98, 0.92).lerp(Vec3::new(1.0, 0.5, 0.25), low);
        (sun, 11_000.0 * smoothstep(-0.03, 0.25, e), warm)
    } else {
        (-sun, 400.0 * smoothstep(0.0, 0.2, -e), Vec3::new(0.62, 0.72, 1.0))
    };
    dl.illuminance = lux;
    dl.color = rgb(color);
    *tf = Transform::IDENTITY.looking_to(-dir, Vec3::Y);

    let night = Vec3::new(0.012, 0.018, 0.045);
    let sky_day = Vec3::new(0.45, 0.66, 0.92);
    let sunset = Vec3::new(0.95, 0.48, 0.28);
    let sky = night.lerp(sky_day, daylight).lerp(sunset, low * 0.65 * smoothstep(-0.25, 0.0, e));
    clear.0 = rgb(sky);
    let (cam, mut fog) = camera.into_inner();
    fog.color = rgb(sky);

    ambient.brightness = 30.0 + 670.0 * daylight;
    ambient.color =
        rgb(Vec3::new(0.45, 0.55, 1.0).lerp(Vec3::new(0.8, 0.85, 1.0), daylight).lerp(sunset, low * 0.3));

    for (disc, mut t, mut v) in &mut discs {
        let d = if disc.moon { -sun } else { sun };
        t.translation = cam.translation + d * DISC_DISTANCE;
        *v = if d.y > -0.1 { Visibility::Inherited } else { Visibility::Hidden };
    }
}
