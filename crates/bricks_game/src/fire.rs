//! Campfires near the start: glowing flames and a flickering, shadow-casting point light.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::noise::value2;
use bricks_world::{Block, Generator};

use crate::gfx::Graphics;
use crate::player::MainCamera;
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::world::{Blocks, Start};

/// Fire spots relative to the start point, in blocks (x, z).
const SPOTS: [(i32, i32); 3] = [(-5, -6), (3, -9), (-2, -15)];
const LUMENS: f32 = 400_000.0;
/// Fires cast shadows only this close to the camera (six shadow renders per fire and frame).
const SHADOW_DISTANCE: f32 = 40.0;

/// The fires stand in the home world only.
#[derive(Component)]
struct Campfire;

#[derive(Component)]
struct Flicker {
    seed: u64,
    base: Vec3,
}

#[derive(Component)]
struct Flame {
    seed: u64,
}

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, (flicker, home_only));
    }
}

fn spawn(
    mut commands: Commands,
    blocks: Res<Blocks>,
    start: Res<Start>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let generator = Generator::new(blocks.0.generator.seed, 0);
    let c = start.0;
    let log = meshes.add(Cuboid::new(1.0, 0.16, 0.16));
    let wood = materials.add(Color::srgb(0.25, 0.15, 0.08));
    let flame = meshes.add(Cuboid::from_length(0.22));
    let colors =
        [LinearRgba::rgb(12.0, 3.0, 0.4), LinearRgba::rgb(16.0, 7.0, 1.0), LinearRgba::rgb(10.0, 2.0, 0.2)];
    let flame_mats: Vec<_> = colors
        .map(|e| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: e, ..default() }))
        .into();

    for (i, (dx, dz)) in SPOTS.into_iter().enumerate() {
        let (x, z) = (c.x as i32 + dx, c.z as i32 + dz);
        let y = generator.height(x, z) + 1;
        if y < 0 || generator.block(x, y, z) != Block::Air {
            continue; // in the river or in a tree
        }
        let seed = i as u64 * 17;
        commands
            .spawn((
                Transform::from_xyz(x as f32 + 0.5, y as f32, z as f32 + 0.5),
                Visibility::default(),
                Campfire,
            ))
            .with_children(|fire| {
                for angle in [0.6f32, -0.6] {
                    fire.spawn((
                        Mesh3d(log.clone()),
                        MeshMaterial3d(wood.clone()),
                        Transform::from_xyz(0.0, 0.08, 0.0).with_rotation(Quat::from_rotation_y(angle)),
                        NotShadowCaster,
                    ));
                }
                for (k, m) in flame_mats.iter().enumerate() {
                    let off = Vec3::new((k as f32 - 1.0) * 0.12, 0.3, (k % 2) as f32 * 0.1 - 0.05);
                    fire.spawn((
                        Mesh3d(flame.clone()),
                        MeshMaterial3d(m.clone()),
                        Transform::from_translation(off),
                        NotShadowCaster,
                        Flame { seed: seed + k as u64 + 1 },
                    ));
                }
                let base = Vec3::new(0.0, 0.7, 0.0);
                fire.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.55, 0.2),
                        intensity: LUMENS,
                        range: 24.0,
                        radius: 0.15,
                        shadow_maps_enabled: true,
                        ..default()
                    },
                    Transform::from_translation(base),
                    Flicker { seed, base },
                ));
            });
    }
}

fn home_only(blocks: Res<Blocks>, mut fires: Query<&mut Visibility, With<Campfire>>) {
    let home = blocks.0.generator.world == 0;
    for mut v in &mut fires {
        v.set_if_neq(if home { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn flicker(
    clock: Res<SimClock>,
    day: Res<DayTime>,
    gfx: Res<Graphics>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut lights: Query<(&Flicker, &mut PointLight, &mut Transform, &GlobalTransform), Without<Flame>>,
    mut flames: Query<(&Flame, &mut Transform), Without<Flicker>>,
) {
    let t = clock.seconds;
    // In full daylight a fire's shadows are invisible anyway.
    let dim = gfx.fire_shadows() && sun_direction(day.hours).y < 0.35;
    for (f, mut light, mut tf, at) in &mut lights {
        light.shadow_maps_enabled = dim && at.translation().distance(camera.translation()) < SHADOW_DISTANCE;
        // Slow breathing plus fast crackle.
        let n = 0.6 * value2(f.seed, t * 5.0, 0.5) + 0.4 * value2(f.seed + 7, t * 17.0, 0.5);
        light.intensity = LUMENS * (0.55 + 0.7 * n);
        let jitter =
            Vec3::new(value2(f.seed + 3, t * 6.0, 0.0) - 0.5, 0.0, value2(f.seed + 5, t * 6.0, 0.0) - 0.5);
        tf.translation = f.base + jitter * 0.12;
    }
    for (f, mut tf) in &mut flames {
        let n = value2(f.seed, t * 9.0, 0.5);
        tf.scale = Vec3::new(1.0 - 0.3 * n, 0.7 + 1.3 * n, 1.0 - 0.3 * n);
    }
}
