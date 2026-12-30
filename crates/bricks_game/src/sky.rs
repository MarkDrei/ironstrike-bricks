//! Day and night. One shadow-casting directional light is the sun by day and the moon by night;
//! sky, fog and ambient colours follow the sun's height (warm and low at dawn and dusk).

use std::f32::consts::TAU;

use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bricks_world::CHUNK_SIZE;

use crate::boat::Ship;
use crate::config::Settings;
use crate::gfx::Graphics;
use crate::player::MainCamera;
use crate::save::Loaded;
use crate::shadows::{CASCADES, casts_all};
use crate::testhook::SimClock;
use crate::world::{Blocks, WorldProgress};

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
    /// Runs this many times faster than normal.
    pub speed: f32,
}

#[derive(Component)]
struct SkyLight;
/// Sphere around the camera, coloured per vertex as the sky gradient.
#[derive(Component)]
struct Dome;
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
    loaded: Res<Loaded>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(DayTime {
        hours: settings.start_hour.or(loaded.0.hours).unwrap_or(7.0),
        speed: settings.lapse,
    });
    commands.spawn((
        DirectionalLight::default(),
        CascadeShadowConfigBuilder {
            num_cascades: CASCADES,
            first_cascade_far_bound: 6.2,
            maximum_distance: 240.0,
            ..default()
        }
        .build(),
        casts_all(),
        SkyLight,
    ));
    let mut dome = Sphere::new(1.0).mesh().uv(48, 32);
    dome.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; dome.count_vertices()]);
    commands.spawn((
        Mesh3d(meshes.add(dome)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        Transform::from_scale(Vec3::splat(DISC_DISTANCE * 1.5)),
        NotShadowCaster,
        Dome,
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

/// Sky colour (sRGB) in a view direction: horizon to zenith gradient by daylight, plus a warm glow
/// around the horizon at dawn and dusk, strongest on the sun's side.
fn sky_color(dir: Vec3, sun: Vec3) -> Vec3 {
    let daylight = smoothstep(-0.25, 0.2, sun.y);
    let up = dir.y.max(0.0);
    let zenith = Vec3::new(0.008, 0.012, 0.035).lerp(Vec3::new(0.2, 0.43, 0.85), daylight);
    let horizon = Vec3::new(0.03, 0.045, 0.09).lerp(Vec3::new(0.62, 0.79, 0.96), daylight);
    let base = horizon.lerp(zenith, up.powf(0.6));
    let facing = (dir.xz().normalize_or_zero().dot(sun.xz().normalize_or_zero()) + 1.0) / 2.0;
    let glow = (1.0 - smoothstep(0.0, 0.35, sun.y.abs())) * (-up * 3.5).exp() * (0.2 + 0.8 * facing * facing);
    base.lerp(Vec3::new(1.0, 0.47, 0.2), glow * 0.9)
}

fn update(
    clock: Res<SimClock>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    gfx: Res<Graphics>,
    blocks: Res<Blocks>,
    progress: Res<WorldProgress>,
    ship: Res<Ship>,
    mut sight: Local<((i32, u32), f32)>,
    mut painted: Local<Option<[f32; 4]>>,
    mut day: ResMut<DayTime>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    light: Single<(&mut DirectionalLight, &mut Transform), With<SkyLight>>,
    camera: Single<(&Transform, &mut DistanceFog), (With<MainCamera>, Without<SkyLight>)>,
    dome: Single<
        (&Mesh3d, &mut Transform),
        (With<Dome>, Without<SkyLight>, Without<MainCamera>, Without<Disc>),
    >,
    mut discs: Query<(&Disc, &mut Transform, &mut Visibility), (Without<SkyLight>, Without<MainCamera>)>,
) {
    let speed = if keys.pressed(KeyCode::KeyT) { FAST_FORWARD } else { day.speed };
    day.hours = (day.hours + clock.dt * 24.0 / DAY_SECONDS * speed).rem_euclid(24.0);

    let sun = sun_direction(day.hours);
    let e = sun.y;
    let daylight = smoothstep(-0.3, 0.2, e);
    // 1 when the sun is near the horizon (dawn, dusk), 0 high up or deep below.
    let low = 1.0 - smoothstep(0.0, 0.3, e.abs());

    let (mut dl, mut tf) = light.into_inner();
    let (dir, lux, color) = if e > -0.03 {
        let warm = Vec3::new(1.0, 0.98, 0.92).lerp(Vec3::new(1.0, 0.5, 0.25), low);
        (sun, 11_000.0 * smoothstep(-0.03, 0.25, e), warm)
    } else {
        (-sun, 400.0 * smoothstep(0.03, 0.2, -e), Vec3::new(0.62, 0.72, 1.0))
    };
    dl.shadow_maps_enabled = gfx.sky_shadows();
    // How gloomy it is: the worlds below are, but not around sky trees. It changes slowly on the way.
    let below = blocks.0.generator.world < 0;
    let calm = blocks.0.peace.depth([camera.0.translation.x, camera.0.translation.z]);
    let gloom = if below { 1.0 - smoothstep(-16.0, 8.0, calm) } else { 0.0 };
    dl.illuminance = lux * (1.0 - 0.5 * gloom);
    dl.color = rgb(color);
    *tf = Transform::IDENTITY.looking_to(-dir, Vec3::Y);

    let (cam, mut fog) = camera.into_inner();
    // Fog hides what is not built yet; after a change of worlds it opens slowly.
    let view = (gfx.view_chunks() * CHUNK_SIZE as i32) as f32;
    let built = (progress.done as f32 / progress.total.max(1) as f32).sqrt();
    let number = blocks.0.generator.world;
    let place = (number, ship.lost);
    if settings.test {
        *sight = (place, 1.0);
    } else if sight.0 != place {
        *sight = (place, 0.0);
    }
    sight.1 += (built - sight.1) * (1.0 - (-clock.dt * 1.5).exp());
    let clear = sight.1;
    let ahead = cam.forward().with_y(0.0).normalize_or_zero();
    let sky = |dir: Vec3| {
        let c = sky_color(dir, sun);
        c.lerp(c * Vec3::new(0.5, 0.4, 0.52) + Vec3::new(0.02, 0.0, 0.03), gloom)
    };
    let mist = sky(ahead);
    let (dome_mesh, mut dome_tf) = dome.into_inner();
    dome_tf.translation = cam.translation;
    // Painted again only when the colours have changed enough to be seen (a few times per second).
    let open = (clear * 1.6).min(1.0);
    let look = [
        (day.hours * 100.0).floor(),
        (gloom * 60.0).floor(),
        open,
        if open < 1.0 { ahead.x + 2.0 * ahead.z } else { 0.0 },
    ];
    if *painted != Some(look)
        && let Some(mut mesh) = meshes.get_mut(&dome_mesh.0)
    {
        *painted = Some(look);
        let colors: Vec<[f32; 4]> = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .into_iter()
            .flatten()
            .map(|&p| rgb(mist.lerp(sky(p.into()), open)).to_linear().to_f32_array())
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    // Distant terrain fades into the sky behind it.
    fog.color = rgb(mist);
    fog.falloff = FogFalloff::Linear { start: view * 0.55 * clear, end: view * 0.95 * clear + 2.0 };
    if blocks.water_depth(cam.translation.to_array()) > 0.0 {
        fog.color = rgb(Vec3::new(0.03, 0.16, 0.24) * (0.15 + 0.85 * daylight));
        fog.falloff = FogFalloff::Linear { start: 0.0, end: 22.0 };
    }

    ambient.brightness = 50.0 + (600.0 - 270.0 * gloom) * daylight;
    ambient.color = rgb(Vec3::new(0.45, 0.55, 1.0)
        .lerp(Vec3::new(0.8, 0.85, 1.0), daylight)
        .lerp(Vec3::new(1.0, 0.6, 0.4), low * 0.4));

    for (disc, mut t, mut v) in &mut discs {
        let d = if disc.moon { -sun } else { sun };
        t.translation = cam.translation + d * DISC_DISTANCE;
        *v = if d.y > -0.1 { Visibility::Inherited } else { Visibility::Hidden };
    }
}
