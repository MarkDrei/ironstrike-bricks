//! Campfires near the start and torches: glowing flames and flickering, shadow-casting point lights.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::noise::value2;
use bricks_world::{Block, Generator};

use crate::gfx::Graphics;
use crate::player::MainCamera;
use crate::shadows::{Turns, casts_all};
use crate::shapes::{self, Wood};
use crate::sky::{DayTime, sun_direction};
use crate::testhook::SimClock;
use crate::world::{Blocks, Start};

/// Fire spots relative to the start point, in blocks (x, z).
const SPOTS: [(i32, i32); 3] = [(-5, -6), (3, -9), (-2, -15)];
const LUMENS: f32 = 400_000.0;
const TORCH_LUMENS: f32 = 140_000.0;
/// Fires cast shadows only this close to the camera (six shadow renders per fire and frame).
const SHADOW_DISTANCE: f32 = 40.0;
const TORCH_SHADOW_DISTANCE: f32 = 14.0;

/// Stands in this parallel world only.
#[derive(Component)]
struct Campfire(i32);

/// The light of a fire or torch.
#[derive(Component)]
pub struct Flicker {
    seed: u64,
    lumens: f32,
    base: Vec3,
}

#[derive(Component)]
struct Flame {
    seed: u64,
}

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, (flicker, only_in_its_world));
    }
}

/// Meshes and materials of a campfire.
#[derive(Resource)]
pub struct FireParts {
    log: Handle<Mesh>,
    flame: Handle<Mesh>,
    glow: [Handle<StandardMaterial>; 3],
}

fn seed_at(at: Vec3) -> u64 {
    (at.x * 31.0 + at.y * 53.0 + at.z * 17.0) as i64 as u64
}

impl FireParts {
    /// Flame and light at the tip of a torch, as children of its chunk.
    pub fn light_torch(&self, chunk: &mut ChildSpawnerCommands, tip: Vec3, world: Vec3) {
        let seed = seed_at(world);
        chunk.spawn((
            Mesh3d(self.flame.clone()),
            MeshMaterial3d(self.glow[1].clone()),
            Transform::from_translation(tip),
            NotShadowCaster,
            Flame { seed },
        ));
        let base = tip + Vec3::Y * 0.12;
        chunk.spawn((
            PointLight { color: Color::srgb(1.0, 0.62, 0.28), range: 18.0, radius: 0.05, ..default() },
            casts_all(),
            Transform::from_translation(base),
            Flicker { seed, lumens: TORCH_LUMENS, base },
        ));
    }

    /// Put a fire on the ground at this point of a parallel world.
    pub fn spawn(&self, commands: &mut Commands, wood: &Wood, at: Vec3, world: i32) {
        let seed = seed_at(at);
        commands
            .spawn((Transform::from_translation(at), Visibility::default(), Campfire(world)))
            .with_children(|fire| {
                for angle in [0.6f32, -0.6] {
                    fire.spawn((
                        Mesh3d(self.log.clone()),
                        MeshMaterial3d(wood.0.clone()),
                        Transform::from_xyz(0.0, 0.08, 0.0).with_rotation(Quat::from_rotation_y(angle)),
                        NotShadowCaster,
                    ));
                }
                for (k, m) in self.glow.iter().enumerate() {
                    let off = Vec3::new((k as f32 - 1.0) * 0.13, 0.28, (k % 2) as f32 * 0.12 - 0.05);
                    fire.spawn((
                        Mesh3d(self.flame.clone()),
                        MeshMaterial3d(m.clone()),
                        Transform::from_translation(off),
                        NotShadowCaster,
                        Flame { seed: seed.wrapping_add(k as u64 + 1) },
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
                    casts_all(),
                    Transform::from_translation(base),
                    Flicker { seed, lumens: LUMENS, base },
                ));
            });
    }
}

fn spawn(
    mut commands: Commands,
    blocks: Res<Blocks>,
    start: Res<Start>,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let colors =
        [LinearRgba::rgb(12.0, 3.0, 0.4), LinearRgba::rgb(16.0, 7.0, 1.0), LinearRgba::rgb(10.0, 2.0, 0.2)];
    let parts = FireParts {
        log: meshes.add(shapes::log()),
        flame: meshes.add(shapes::flame()),
        glow: colors
            .map(|e| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: e, ..default() })),
    };
    let generator = Generator::new(blocks.0.generator.seed, 0);
    for (dx, dz) in SPOTS {
        let (x, z) = (start.0.x.floor() as i32 + dx, start.0.z.floor() as i32 + dz);
        let y = generator.height(x, z) + 1;
        // Not in the river or in a tree.
        if y >= 0 && generator.block(x, y, z) == Block::Air {
            parts.spawn(&mut commands, &wood, Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5), 0);
        }
    }
    commands.insert_resource(parts);
}

fn only_in_its_world(blocks: Res<Blocks>, mut fires: Query<(&Campfire, &mut Visibility)>) {
    for (fire, mut v) in &mut fires {
        let here = fire.0 == blocks.0.generator.world;
        v.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn flicker(
    clock: Res<SimClock>,
    day: Res<DayTime>,
    gfx: Res<Graphics>,
    turns: Res<Turns>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut lights: Query<(Entity, &Flicker, &mut PointLight, &mut Transform, &GlobalTransform), Without<Flame>>,
    mut flames: Query<(&Flame, &mut Transform), Without<Flicker>>,
) {
    let t = clock.seconds;
    // In full daylight a fire's shadows are invisible anyway.
    let dim = gfx.fire_shadows() && sun_direction(day.hours).y < 0.35;
    for (e, f, mut light, mut tf, at) in &mut lights {
        let reach = if f.lumens < LUMENS { TORCH_SHADOW_DISTANCE } else { SHADOW_DISTANCE };
        light.shadow_maps_enabled = dim && at.translation().distance(camera.translation()) < reach;
        // Slow breathing plus fast crackle.
        let n = 0.6 * value2(f.seed, t * 5.0, 0.5) + 0.4 * value2(f.seed + 7, t * 17.0, 0.5);
        light.intensity = f.lumens * (0.55 + 0.7 * n);
        if !turns.is_due(e) {
            continue;
        }
        let jitter =
            Vec3::new(value2(f.seed + 3, t * 6.0, 0.0) - 0.5, 0.0, value2(f.seed + 5, t * 6.0, 0.0) - 0.5);
        tf.translation = f.base + jitter * 0.12;
    }
    for (f, mut tf) in &mut flames {
        let n = value2(f.seed, t * 9.0, 0.5);
        tf.scale = Vec3::new(1.0 - 0.3 * n, 0.7 + 1.3 * n, 1.0 - 0.3 * n);
    }
}
