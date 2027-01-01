//! The crown of a felled tree comes down leaf by leaf (user wish 2026-12-29).

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::sound::{Sound, Stuff};
use bricks_world::{Block, World};

use crate::player::Player;
use crate::sound::Sounds;
use crate::testhook::SimClock;
use crate::world::{Blocks, Terrain};

/// Until the last leaves of a crown let go.
const SECONDS: f32 = 30.0;
/// Blocks go in groups this far apart, as every change builds a chunk's mesh again.
const BEAT: f32 = 0.75;
/// Leaves that sail down from one block, and while several crowns fall at once.
const LEAVES: i32 = 10;
const FEW: i32 = 3;
/// So many in the air are enough; one crown has about 100.
const MANY: usize = 200;
const LYING_SECONDS: f32 = 1.5;

/// Blocks of leaves without a trunk, and when they fall.
#[derive(Resource, Default)]
pub struct Loose(Vec<(f32, [i32; 3])>);

impl Loose {
    /// Something was taken from this column: maybe the last of a trunk.
    pub fn check(&mut self, world: &World, column: [i32; 2], now: f32) {
        self.0.extend(world.loose_leaves(column).into_iter().map(|cell @ [x, y, z]| {
            let wait = BEAT + hash2(y as u64, x, z) * (SECONDS - BEAT);
            (now + (wait / BEAT).floor() * BEAT, cell)
        }));
    }
}

/// A single leaf in the air, then for a moment on the ground.
#[derive(Component)]
pub struct Leaf {
    /// Makes each one sail differently.
    own: f32,
    age: f32,
    lying: f32,
}

#[derive(Resource)]
struct LeafParts(Handle<Mesh>, [(Block, Handle<StandardMaterial>); 6]);

pub struct LeavesPlugin;

impl Plugin for LeavesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Loose>().add_systems(Startup, setup).add_systems(Update, (drop, sail).chain());
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let kinds = [
        Block::Leaves,
        Block::Needles,
        Block::GloomLeaves,
        Block::CherryLeaves,
        Block::PalmLeaves,
        Block::SilverLeaves,
    ];
    let kinds = kinds.map(|block| {
        // Stronger than the block, as the blue light of the sky takes the colour from single leaves.
        let [r, g, b] = block.srgb().map(|v| v as f32 / 255.0);
        let least = r.min(g).min(b);
        let base_color = Color::srgb_from_array([r, g, b].map(|v| 1.5 * v - 0.7 * least));
        let leaf = StandardMaterial { base_color, perceptual_roughness: 1.0, reflectance: 0.0, ..default() };
        (block, materials.add(leaf))
    });
    commands.insert_resource(LeafParts(meshes.add(Cuboid::new(0.3, 0.02, 0.2)), kinds));
}

fn drop(
    mut commands: Commands,
    clock: Res<SimClock>,
    player: Res<Player>,
    parts: Res<LeafParts>,
    mut loose: ResMut<Loose>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut sounds: ResMut<Sounds>,
    mut here: Local<Option<i32>>,
    flying: Query<(), With<Leaf>>,
) {
    let world = &mut blocks.0;
    let number = world.generator.world;
    // Goes on with what had not come down when the player left or stopped playing.
    if here.replace(number) != Some(number) {
        loose.0.clear();
        for column in world.changed_columns() {
            loose.check(world, column, clock.seconds);
        }
    }
    let mut nearest = f32::MAX;
    let leaves = if flying.iter().len() < MANY { LEAVES } else { FEW };
    let falling = !loose.0.is_empty();
    for (_, cell @ [x, y, z]) in loose.0.extract_if(.., |(at, _)| *at <= clock.seconds) {
        // Somebody was faster.
        if world.is_changed(cell) {
            continue;
        }
        let block = world.block(x, y, z).map(|b| match b {
            Block::AppleLeaves | Block::PickedApples => Block::Leaves,
            b => b,
        });
        let model = terrain.has_model(world, cell);
        if !world.shed(cell) {
            world.furnish(number, [(cell, Block::Air)]);
            continue;
        }
        if model {
            terrain.changed(cell);
        } else {
            terrain.shed(cell);
        }
        let corner = IVec3::from(cell).as_vec3();
        nearest = nearest.min(corner.distance(player.body.pos.into()));
        let Some((_, material)) = parts.1.iter().find(|(b, _)| Some(*b) == block) else { continue };
        for i in 0..leaves {
            let r = |salt: u64| hash2(salt ^ (y as u64) << 8, x * LEAVES + i, z);
            commands.spawn((
                Mesh3d(parts.0.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(corner + Vec3::new(r(1), r(2), r(3)))
                    .with_scale(Vec3::splat(0.8 + 0.6 * r(4))),
                Leaf { own: r(5) * 6.3, age: 0.0, lying: 0.0 },
                NotShadowCaster,
            ));
        }
    }
    if falling && loose.0.is_empty() {
        // Now it counts: saved, and seen by all who look at the world.
        world.changes += 1;
    }
    if nearest < 16.0 {
        sounds.play_as(Sound::Step(Stuff::Grass), 0.5 * (1.0 - nearest / 16.0), 1.3);
    }
}

fn sail(
    mut commands: Commands,
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    mut leaves: Query<(Entity, &mut Leaf, &mut Transform)>,
) {
    for (e, mut leaf, mut tf) in &mut leaves {
        leaf.age += clock.dt;
        let (t, own) = (leaf.age, leaf.own);
        let [x, y, z] = (tf.translation - Vec3::Y * 0.03).to_array().map(|v| v.floor() as i32);
        // Other leaves let it through.
        if leaf.lying > 0.0 || blocks.0.block(x, y, z).is_none_or(|b| b != Block::Air && !b.is_leaves()) {
            leaf.lying += clock.dt;
            tf.scale *= 1.0 - 2.0 * clock.dt * (leaf.lying > LYING_SECONDS - 0.7) as u8 as f32;
            if leaf.lying > LYING_SECONDS {
                commands.entity(e).despawn();
            }
            continue;
        }
        // Swings from side to side and is slowest at the ends of a swing.
        let swing = t * 2.6 + own;
        let along = Vec3::new(own.cos(), 0.0, own.sin());
        let speed = (t * 2.0).min(1.0) * (1.2 + 0.7 * swing.cos().abs());
        tf.translation += (along * swing.cos() * 1.1 - Vec3::Y * speed) * clock.dt;
        tf.rotation = Quat::from_rotation_y(own + t * 0.8)
            * Quat::from_euler(EulerRot::XZY, 0.6, swing.sin() * 0.9, 0.0);
    }
}
