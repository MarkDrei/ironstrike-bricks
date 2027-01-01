//! Keeps the block world around the player built: loads, meshes and drops chunk columns, spread over
//! frames (wasm has a single thread).

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::parts::Kind;
use bricks_world::sound::{Sound, Stuff};
use bricks_world::{Biome, Block, Body, CHUNK_SIZE, ChunkPos, Generator, MeshData, World, mesh_chunk};

use crate::config::Settings;
use crate::fire::FireParts;
use crate::gfx::Graphics;
use crate::korbin::Prop;
use crate::perf::{LAND, Perf};
use crate::player::{Mode, Player};
use crate::save::{Loaded, load_game};
use crate::shadows::ONLY_SHADOW;
use crate::shapes::{self, Shape, Wood};
use crate::sound::Sounds;
use crate::surface::SurfaceMaterial;
use crate::testhook::SimClock;

/// Time spent on building per frame before handing back to rendering.
const FRAME_BUDGET: Duration = Duration::from_millis(8);

/// Models are drawn with fewer corners from these distances on (metres to their chunk).
const MODEL_DISTANCES: [f32; 2] = [24.0, 64.0];

pub fn model_level(distance: f32) -> usize {
    MODEL_DISTANCES.iter().filter(|&&d| distance > d).count()
}

/// Metres from a point to a chunk, 0 inside.
pub fn distance(pos: ChunkPos, eye: Vec3) -> f32 {
    let low = IVec3::from(pos.origin()).as_vec3();
    eye.distance(eye.clamp(low, low + CHUNK_SIZE as f32))
}

/// Block data of all loaded chunks.
#[derive(Resource)]
pub struct Blocks(pub World);

impl Blocks {
    /// Whether a block cell stops the player. Columns not loaded yet are invisible walls.
    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.0.block(x, y, z).is_none_or(|b| b.is_solid())
            || self.0.peace.is_trunk([x, y, z])
            || self.0.is_den([x, y, z])
    }

    /// Metres of water above a point, 0 when it is dry. The surface is always at y = 0.
    pub fn water_depth(&self, p: [f32; 3]) -> f32 {
        let [x, y, z] = p.map(|v| v.floor() as i32);
        if self.0.block(x, y, z) == Some(Block::Water) { -p[1] } else { 0.0 }
    }
}

/// Feet position where the game starts.
#[derive(Resource, Clone, Copy)]
pub struct Start(pub Vec3);

/// Progress of the columns in view.
#[derive(Resource, Default, Debug)]
pub struct WorldProgress {
    pub done: usize,
    pub total: usize,
    /// Seconds from start until everything in view was built for the first time.
    pub load_seconds: Option<f32>,
}

impl WorldProgress {
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn ready(&self) -> bool {
        self.load_seconds.is_some()
    }
}

#[derive(Resource)]
pub struct Terrain {
    /// Columns to build, as offsets from the player's column, nearest first.
    order: Vec<[i32; 2]>,
    radius: i32,
    centre: [i32; 2],
    meshed: HashSet<[i32; 2]>,
    /// Chunks whose blocks changed and need a new mesh.
    dirty: HashSet<ChunkPos>,
    /// The same where only leaves fell: one per frame, and their models stay as they are.
    shed: VecDeque<ChunkPos>,
    /// Ground mesh, water mesh, 3D models and the shadow of the ground of each chunk.
    entities: HashMap<ChunkPos, [Option<Entity>; 4]>,
    /// For the distances of `MODEL_DISTANCES`.
    models: HashMap<Block, [Shape; 3]>,
    /// With and without berries.
    bushes: [[Shape; 3]; 2],
    /// In several colours.
    flowers: [[Shape; 3]; 4],
    /// How finely the models of a chunk are drawn, for chunks that have some.
    pub levels: HashMap<ChunkPos, usize>,
    wood: Wood,
    /// The glowing parts of plants.
    glow: Vec<(Block, Shape, Handle<StandardMaterial>)>,
    materials: [Handle<SurfaceMaterial>; 2],
    /// Any opaque material: only depths are drawn with it.
    shadow: Handle<StandardMaterial>,
}

impl Terrain {
    /// Forget everything built, after a change of worlds.
    pub fn clear(&mut self, commands: &mut Commands) {
        for e in self.entities.drain().flat_map(|(_, slots)| slots).flatten() {
            commands.entity(e).despawn();
        }
        self.meshed.clear();
        self.levels.clear();
        self.dirty.clear();
        self.shed.clear();
        self.radius = 0;
    }

    /// Remesh the chunk holding this block, and neighbours whose faces touch it.
    pub fn changed(&mut self, cell: [i32; 3]) {
        self.dirty.extend(touching(cell).map(|[x, y, z]| World::split(x, y, z).0));
    }

    /// A leaf fell that no model is or leans on.
    pub fn shed(&mut self, cell: [i32; 3]) {
        for pos in touching(cell).map(|[x, y, z]| World::split(x, y, z).0) {
            if !self.shed.contains(&pos) {
                self.shed.push_back(pos);
            }
        }
    }

    /// Whether a block or one next to it is a model.
    pub fn has_model(&self, world: &World, cell: [i32; 3]) -> bool {
        touching(cell).iter().any(|&[x, y, z]| world.block(x, y, z).is_some_and(|b| b.is_model()))
    }
}

/// A cell and its neighbours.
fn touching([x, y, z]: [i32; 3]) -> [[i32; 3]; 7] {
    [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
        .map(|[dx, dy, dz]| [x + dx, y + dy, z + dz])
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        let (save, edits) = load_game(app.world().resource::<Settings>());
        let home = Generator::new(save.seed, 0);
        let [x, z] = home.start();
        let y = home.height(x, z) + 1;
        let mut world = World::new(Generator::new(save.seed, save.world));
        world.edits = edits;
        world.buildings = save.buildings.clone();
        // Builds the showcase if the player was there.
        world.enter(save.world);
        if save.story.is_none() {
            world.furnish(0, bricks_world::story::house(&home));
        }
        if save.story.is_none() || save.old {
            let built = world.edits.get(&0).cloned().unwrap_or_default();
            let free = |[x, y, z]: [i32; 3]| {
                let (pos, [x, y, z]) = World::split(x, y, z);
                built.get(&pos).is_none_or(|b| !b.contains_key(&(bricks_world::Chunk::index(x, y, z) as u16)))
            };
            world.furnish(0, bricks_world::beach::camp(&home).into_iter().filter(|(c, _)| free(*c)));
        }
        app.init_resource::<WorldProgress>()
            .insert_resource(Blocks(world))
            .insert_resource(Loaded(save))
            .insert_resource(Start(Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5)))
            .add_systems(Startup, setup)
            .add_systems(Update, build_chunks);
    }
}

fn setup(
    mut commands: Commands,
    wood: Res<Wood>,
    mut materials: ResMut<Assets<SurfaceMaterial>>,
    mut glow: ResMut<Assets<StandardMaterial>>,
) {
    let ground = StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    };
    let water = StandardMaterial {
        base_color: Color::srgba(0.04, 0.3, 0.46, 0.84),
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        alpha_mode: AlphaMode::Blend,
        // Also visible from below.
        cull_mode: None,
        ..default()
    };
    commands.insert_resource(Terrain {
        order: Vec::new(),
        radius: 0,
        centre: [i32::MAX; 2],
        meshed: HashSet::new(),
        dirty: HashSet::new(),
        shed: VecDeque::new(),
        entities: HashMap::new(),
        models: HashMap::from([
            (Block::Workbench, [0, 1, 2].map(shapes::workbench)),
            (Block::Torch, [0, 1, 2].map(shapes::torch)),
            (Block::BedHead, [0, 1, 2].map(shapes::bed)),
            (Block::Bench, [0, 1, 2].map(shapes::bench)),
            (Block::Campfire, [0, 1, 2].map(shapes::campfire)),
            (Block::Glowcap, [0, 1, 2].map(shapes::glowcap_stems)),
            (Block::Emberflower, [0, 1, 2].map(shapes::emberflower_stem)),
            (Block::Lavender, [0, 1, 2].map(shapes::lavender)),
            (Block::AppleLeaves, [0, 1, 2].map(shapes::apples)),
            (Block::Sapling, [0, 1, 2].map(shapes::sapling)),
            (Block::WheatSprout, [0, 1, 2].map(|level| shapes::wheat(0, level))),
            (Block::WheatGreen, [0, 1, 2].map(|level| shapes::wheat(1, level))),
            (Block::Wheat, [0, 1, 2].map(|level| shapes::wheat(2, level))),
            (Block::CarrotSprout, [0, 1, 2].map(|level| shapes::carrots(false, level))),
            (Block::Carrots, [0, 1, 2].map(|level| shapes::carrots(true, level))),
            (Block::Fern, [0, 1, 2].map(shapes::fern)),
            (Block::CrystalRose, [0, 1, 2].map(shapes::pebbles)),
            (Block::CrystalBlue, [0, 1, 2].map(shapes::pebbles)),
            (Block::CrystalMint, [0, 1, 2].map(shapes::pebbles)),
            (Block::SealFrost, [0, 1, 2].map(|level| shapes::seal(0, level))),
            (Block::SealSun, [0, 1, 2].map(|level| shapes::seal(1, level))),
            (Block::SealFlood, [0, 1, 2].map(|level| shapes::seal(2, level))),
        ]),
        bushes: [true, false].map(|berries| [0, 1, 2].map(|level| shapes::bush(berries, level))),
        flowers: [0, 1, 2, 3].map(|kind| [0, 1, 2].map(|level| shapes::skyflower(kind, level))),
        levels: HashMap::new(),
        wood: wood.clone(),
        shadow: glow.add(StandardMaterial::default()),
        glow: [
            (Block::Glowcap, shapes::glowcap_caps(), LinearRgba::rgb(0.25, 1.9, 1.7)),
            (Block::Emberflower, shapes::emberflower_petals(), LinearRgba::rgb(4.5, 0.95, 0.1)),
            (Block::CrystalRose, shapes::crystals(0), LinearRgba::rgb(0.75, 0.1, 0.34)),
            (Block::CrystalBlue, shapes::crystals(1), LinearRgba::rgb(0.07, 0.3, 0.9)),
            (Block::CrystalMint, shapes::crystals(2), LinearRgba::rgb(0.07, 0.68, 0.42)),
            (Block::SealFrost, shapes::seal_sign(0), LinearRgba::rgb(0.35, 1.3, 2.8)),
            (Block::SealSun, shapes::seal_sign(1), LinearRgba::rgb(3.2, 1.3, 0.2)),
            (Block::SealFlood, shapes::seal_sign(2), LinearRgba::rgb(0.3, 2.4, 1.4)),
        ]
        .map(|(block, shape, emissive)| {
            (block, shape, glow.add(StandardMaterial { emissive, cull_mode: None, ..default() }))
        })
        .into(),
        materials: [ground, water].map(|base| materials.add(SurfaceMaterial { base, extension: default() })),
    });
}

fn build_chunks(
    mut commands: Commands,
    mut terrain: ResMut<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut progress: ResMut<WorldProgress>,
    mut blocks: ResMut<Blocks>,
    settings: Res<Settings>,
    gfx: Res<Graphics>,
    player: Res<Player>,
    start: Res<Start>,
    fire: Res<FireParts>,
    time: Res<Time<Real>>,
    clock: Res<SimClock>,
    mut sounds: ResMut<Sounds>,
    (mut next, mut door): (Local<usize>, Local<f32>),
    perf: Res<Perf>,
) {
    let terrain = &mut *terrain;
    let world = &mut blocks.0;
    let begin = Instant::now();

    let focus = if settings.orbit_view { start.0.to_array() } else { player.body.pos };
    let eye = Vec3::from(focus);
    let centre = [focus[0], focus[2]].map(|v| (v / CHUNK_SIZE as f32).floor() as i32);
    let radius = gfx.view_chunks();
    if centre != terrain.centre || radius != terrain.radius {
        (terrain.centre, terrain.radius) = (centre, radius);
        *next = 0;
        terrain.order = (-radius..=radius).flat_map(|z| (-radius..=radius).map(move |x| [x, z])).collect();
        let d = |[x, z]: &[i32; 2]| x * x + z * z;
        terrain.order.retain(|o| d(o) <= radius * radius);
        terrain.order.sort_by_key(|o| (d(o), *o));
        progress.total = terrain.order.len();
        // Drop what is well out of view (the margin avoids rebuilding when walking back and forth).
        let far: Vec<_> = world
            .loaded()
            .filter(|c| (c[0] - centre[0]).abs().max((c[1] - centre[1]).abs()) > radius + 2)
            .collect();
        for c in far {
            for pos in world.column_chunks(c).collect::<Vec<_>>() {
                for e in terrain.entities.remove(&pos).into_iter().flatten().flatten() {
                    commands.entity(e).despawn();
                }
                terrain.levels.remove(&pos);
            }
            terrain.meshed.remove(&c);
            world.unload(c);
        }
    }

    // The door of the gate sinks row by row once all seals are in it.
    *door += clock.dt;
    if *door > 0.45 && !world.ruins.is_empty() {
        *door = 0.0;
        let gone = world.sink_door();
        if !gone.is_empty() {
            sounds.play_as(Sound::Break(Stuff::Stone), 0.9, 0.5);
        }
        gone.into_iter().for_each(|c| terrain.changed(c));
    }
    // Land that a sky tree changed, from the tree outwards.
    if let Some(c) = world.stale.pop_front().filter(|c| world.is_loaded(*c)) {
        world.load(c);
        if terrain.meshed.contains(&c) {
            terrain.dirty.extend(world.column_chunks(c));
        }
    }
    for pos in std::mem::take(&mut terrain.dirty) {
        world.ensure(pos);
        set_models(pos, world, terrain, eye, &mut commands, &mut meshes, &fire);
        remesh(pos, world, terrain, &mut commands, &mut meshes);
    }
    if let Some(pos) = terrain.shed.pop_front() {
        remesh(pos, world, terrain, &mut commands, &mut meshes);
    }
    // One chunk per frame gets finer or coarser models; the margin avoids switching back and forth.
    let other = terrain.levels.iter().find(|&(&pos, &level)| {
        let d = distance(pos, eye);
        model_level(d) < level || model_level(d - 4.0) > level
    });
    if let Some((&pos, _)) = other {
        set_models(pos, world, terrain, eye, &mut commands, &mut meshes, &fire);
    }

    // Test mode does a fixed amount per frame so loading looks the same on every run.
    let mut units = if settings.test { 60 } else { usize::MAX };
    while units > 0 && *next < terrain.order.len() && (settings.test || begin.elapsed() < FRAME_BUDGET) {
        let [dx, dz] = terrain.order[*next];
        let c = [centre[0] + dx, centre[1] + dz];
        if terrain.meshed.contains(&c) {
            *next += 1;
            continue;
        }
        units -= 1;
        // A mesh needs the blocks of all neighbours; load one missing column per unit.
        let missing =
            (-1..=1).flat_map(|z| (-1..=1).map(move |x| [c[0] + x, c[1] + z])).find(|n| !world.is_loaded(*n));
        if let Some(n) = missing {
            world.load(n);
            continue;
        }
        for pos in world.column_chunks(c).collect::<Vec<_>>() {
            set_models(pos, world, terrain, eye, &mut commands, &mut meshes, &fire);
            remesh(pos, world, terrain, &mut commands, &mut meshes);
        }
        terrain.meshed.insert(c);
        *next += 1;
    }
    progress.done = *next;
    if progress.done == progress.total && progress.load_seconds.is_none() {
        progress.load_seconds = Some(time.elapsed_secs());
        info!("world ready: {} columns in {:.2}s", progress.total, time.elapsed_secs());
    }
    perf.took(LAND, begin);
}

/// Where a model stands in its cell.
fn model_place(world: &World, [x, y, z]: [i32; 3], block: Block) -> Transform {
    let middle = Vec3::new(0.5, 0.0, 0.5);
    match block {
        Block::BerryBush | Block::PickedBush | Block::Glowcap | Block::Emberflower | Block::Skyflower => {
            let r = hash2(77, x, z);
            Transform::from_translation(middle)
                .with_rotation(Quat::from_rotation_y(r * 6.3))
                .with_scale(Vec3::splat(0.9 + 0.3 * r))
        }
        Block::AppleLeaves => {
            let quarters = (hash2(77, x * 64 + y, z) * 4.0).floor();
            Transform::from_translation(Vec3::splat(0.5))
                .with_rotation(Quat::from_rotation_y(quarters * std::f32::consts::FRAC_PI_2))
        }
        b if b.is_crop() => {
            let r = hash2(77, x, z);
            Transform::from_translation(middle)
                .with_rotation(Quat::from_rotation_y(r * 6.3))
                .with_scale(Vec3::splat(0.9 + 0.2 * r))
        }
        Block::Lavender | Block::Fern => {
            let r = hash2(77, x, z);
            let aside = Vec3::new(hash2(78, x, z) - 0.5, 0.0, hash2(79, x, z) - 0.5) * 0.5;
            Transform::from_translation(middle + aside)
                .with_rotation(Quat::from_rotation_y(r * 6.3))
                .with_scale(Vec3::splat(0.85 + 0.5 * r))
        }
        b if b.is_crystal() => {
            let r = hash2(77, x, z);
            Transform::from_translation(middle)
                .with_rotation(Quat::from_rotation_y(r * 40.0))
                .with_scale(Vec3::splat(0.6 + 3.2 * r.powi(4)))
        }
        Block::Torch => {
            let cube =
                |[dx, dy, dz]: [i32; 3]| world.block(x + dx, y + dy, z + dz).is_some_and(|b| b.is_solid());
            let p = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
            let part = |d: Vec3| world.parts().hit(p, d.to_array(), 0.95).map(|h| (h.far, d));
            if cube([0, -1, 0]) || part(Vec3::NEG_Y).is_some_and(|(far, _)| far < 0.6) {
                return Transform::from_translation(middle);
            }
            // Without ground below it leans out from a wall: of blocks, or of boards, also round.
            let blocks = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].into_iter().filter(|&d| cube(d));
            let blocks = blocks.map(|d| (0.5, IVec3::from(d).as_vec3()));
            let around =
                (0..8).map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X);
            match blocks.chain(around.filter_map(part)).min_by(|a, b| a.0.total_cmp(&b.0)) {
                Some((far, d)) => {
                    // Under the eaves it hangs lower, out of the roof.
                    let above = [p[0], p[1] + 1.0, p[2]];
                    let roof = world
                        .parts()
                        .hit(above, d.to_array(), 1.3)
                        .is_some_and(|h| h.part.kind == Kind::Roof);
                    let up = if roof { -0.35 } else { 0.2 };
                    Transform::from_translation(middle + d * (far - 0.04) + Vec3::Y * up)
                        .with_rotation(Quat::from_axis_angle(d.cross(Vec3::Y), 0.45))
                }
                None => Transform::from_translation(middle),
            }
        }
        _ if let Some([x, z]) = block.oven_back() => Transform::from_translation(middle)
            .with_rotation(Quat::from_rotation_y((x as f32).atan2(z as f32))),
        Block::Grill => Transform::from_translation(middle).with_scale(Vec3::splat(0.85)),
        Block::BedHead => {
            let [fx, _, fz] = world.bed_partner([x, y, z]).unwrap_or([x, y, z + 1]);
            let turn = Quat::from_rotation_y(((fx - x) as f32).atan2((fz - z) as f32));
            Transform::from_translation(middle - turn * middle).with_rotation(turn)
        }
        // On a stone it is as small as a plate, in the wide hollow of the gate it fills it.
        Block::SealFrost | Block::SealSun | Block::SealFlood => {
            let hangs = !world.block(x, y - 1, z).is_some_and(|b| b.is_solid());
            let size = if hangs { 3.1 } else { 1.0 };
            Transform::from_translation(Vec3::splat(0.5) * (1.0 - size)).with_scale(Vec3::splat(size))
        }
        // Along x, with its open end at the other half; half of one along z is turned.
        Block::Bench => {
            let next = |[dx, dz]: &[i32; 2]| world.block(x + dx, y, z + dz) == Some(Block::Bench);
            let [dx, dz] = [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().find(next).unwrap_or([1, 0]);
            let turn = Quat::from_rotation_y((-dz as f32).atan2(dx as f32));
            Transform::from_translation(middle - turn * middle).with_rotation(turn)
        }
        _ => Transform::IDENTITY,
    }
}

/// Everything that changes when the player is suddenly somewhere else.
#[derive(SystemParam)]
pub struct Travel<'w, 's> {
    pub player: ResMut<'w, Player>,
    pub blocks: ResMut<'w, Blocks>,
    pub start: Res<'w, Start>,
    terrain: ResMut<'w, Terrain>,
    commands: Commands<'w, 's>,
}

impl Travel<'_, '_> {
    /// Put the player at a place of a world: on the ground, or at height y in the air.
    pub fn go(&mut self, number: i32, [x, z]: [f32; 2], y: Option<f32>) {
        let world = &mut self.blocks.0;
        if world.generator.world != number {
            world.enter(number);
            self.terrain.clear(&mut self.commands);
        }
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let column = World::split(bx, 0, bz).0;
        if !world.is_loaded([column.x, column.z]) {
            world.load([column.x, column.z]);
        }
        let ground = world.generator.height(bx, bz).max(-1) + 1;
        let mut feet = y.unwrap_or(ground as f32);
        // Out of trees and whatever was built there.
        let solid = |y: i32| world.block(bx, y, bz).is_some_and(|b| b.is_solid());
        while (0..2).any(|up| solid(feet.floor() as i32 + up)) {
            feet = feet.floor() + 1.0;
        }
        // The middle of the block keeps clear of its neighbours.
        self.player.body = Body::new([bx as f32 + 0.5, feet, bz as f32 + 0.5]);
        if self.player.mode == Mode::Boat {
            self.player.mode = Mode::Walk;
        }
    }

    pub fn go_home(&mut self) {
        let home = self.start.0;
        self.go(0, [home.x, home.z], None);
    }
}

/// The 3D models in a chunk, as one mesh.
fn set_models(
    pos: ChunkPos,
    world: &World,
    terrain: &mut Terrain,
    eye: Vec3,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    fire: &FireParts,
) {
    let [ox, oy, oz] = pos.origin();
    let level = model_level(distance(pos, eye));
    terrain.levels.remove(&pos);
    let slots = terrain.entities.entry(pos).or_default();
    if let Some(e) = slots[2].take() {
        commands.entity(e).despawn();
    }
    let mut group = Shape::new();
    let mut glowing = vec![Shape::new(); terrain.glow.len()];
    let (mut torches, mut fires, mut dark, mut ovens) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for ([x, y, z], block) in world.models(pos) {
        let cell = [ox + x as i32, oy + y as i32, oz + z as i32];
        let at = Transform::from_xyz(x as f32, y as f32, z as f32) * model_place(world, cell, block);
        // The foot of a bed is drawn with the head.
        let model = match block {
            Block::BerryBush | Block::PickedBush => {
                Some(&terrain.bushes[(block == Block::PickedBush) as usize][level])
            }
            // The same colour grows in patches.
            Block::Skyflower => {
                let kind = hash2(3, cell[0].div_euclid(5), cell[2].div_euclid(5)) * 4.0;
                Some(&terrain.flowers[kind as usize % 4][level])
            }
            _ => terrain.models.get(&block).map(|levels| &levels[level]),
        };
        if let Some(model) = model {
            group.add(model, at);
        }
        if let Some(i) = terrain.glow.iter().position(|g| g.0 == block) {
            glowing[i].add(&terrain.glow[i].1, at);
        }
        if block == Block::Torch {
            torches.push((at * shapes::TORCH_TIP, IVec3::from(cell).as_vec3()));
        }
        if block == Block::Darkflame {
            dark.push((at * Vec3::new(0.5, 0.1, 0.5), IVec3::from(cell).as_vec3()));
        }
        if block.oven_back().is_some() {
            ovens.push((Prop::Oven, at));
        }
        if block == Block::Grill {
            ovens.push((Prop::Grill, at));
        }
        if block == Block::Campfire {
            fires.push((at * Vec3::new(0.5, 0.0, 0.5), IVec3::from(cell).as_vec3()));
        }
    }
    if !group.is_empty() || !dark.is_empty() || !ovens.is_empty() {
        terrain.levels.insert(pos, level);
        let mut group = commands.spawn((
            Mesh3d(meshes.add(group.build())),
            MeshMaterial3d(terrain.wood.0.clone()),
            Transform::from_xyz(ox as f32, oy as f32, oz as f32),
        ));
        group.with_children(|g| {
            for (shape, (.., glow)) in glowing.into_iter().zip(&terrain.glow).filter(|(s, _)| !s.is_empty()) {
                g.spawn((Mesh3d(meshes.add(shape.build())), MeshMaterial3d(glow.clone())));
            }
            for (tip, seed) in torches {
                fire.light_torch(g, tip, seed);
            }
            for (prop, at) in ovens {
                g.spawn((prop, at, Visibility::default()));
            }
            for (foot, seed) in fires {
                fire.light_campfire(g, foot, seed);
            }
            for (foot, seed) in dark {
                fire.light_dark(g, foot, seed);
            }
        });
        slots[2] = Some(group.id());
    }
}

/// Ground, water and their shadow.
fn remesh(
    pos: ChunkPos,
    world: &World,
    terrain: &mut Terrain,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
) {
    let Some(chunk) = world.chunk(pos) else { return };
    let [ox, oy, oz] = pos.origin();
    let mut data = mesh_chunk(chunk, |x, y, z| world.block(ox + x, oy + y, oz + z).unwrap_or(Block::Stone));
    // The pools of the lagoon are turquoise.
    for (p, c) in data.water.positions.iter().zip(&mut data.water.colors) {
        if world.generator.column(ox + p[0] as i32, oz + p[2] as i32).biome == Biome::Lagoon {
            c[0] *= 0.3;
            c[1] *= 2.7;
            c[2] *= 1.7;
        }
    }
    let slots = terrain.entities.entry(pos).or_default();
    let shadow = (!data.solid.is_empty()).then(|| shadow_mesh(&data.solid));
    match (shadow, slots[3]) {
        (Some(mesh), Some(e)) => {
            commands.entity(e).insert(Mesh3d(meshes.add(mesh)));
        }
        (Some(mesh), None) => {
            let e = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(terrain.shadow.clone()),
                Transform::from_xyz(ox as f32, oy as f32, oz as f32),
                ONLY_SHADOW,
            ));
            slots[3] = Some(e.id());
        }
        (None, old) => {
            old.into_iter().for_each(|e| commands.entity(e).despawn());
            slots[3] = None;
        }
    }
    for (i, data) in [data.solid, data.water].into_iter().enumerate() {
        if data.is_empty() {
            if let Some(e) = slots[i].take() {
                commands.entity(e).despawn();
            }
            continue;
        }
        let mesh = Mesh3d(meshes.add(to_mesh(data)));
        if let Some(e) = slots[i] {
            commands.entity(e).insert(mesh);
            continue;
        }
        let e = commands.spawn((
            mesh,
            MeshMaterial3d(terrain.materials[i].clone()),
            Transform::from_xyz(ox as f32, oy as f32, oz as f32),
            NotShadowCaster,
        ));
        slots[i] = Some(e.id());
    }
}

fn shadow_mesh(ground: &MeshData) -> Mesh {
    let (positions, indices) = ground.merged();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

fn to_mesh(data: MeshData) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    mesh.insert_indices(Indices::U32(data.indices));
    mesh
}
