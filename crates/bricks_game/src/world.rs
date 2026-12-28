//! Builds the block world chunk by chunk, spread over frames (wasm has a single thread).

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bricks_world::{CHUNK_SIZE, ChunkPos, Generator, MeshData, World, mesh_chunk};

use crate::config::Settings;

/// World size for this stage: WORLD_CHUNKS × WORLD_CHUNKS columns, WORLD_LAYERS chunks high.
pub const WORLD_CHUNKS: i32 = 6;
pub const WORLD_LAYERS: i32 = 4;
/// Time spent on generation per frame before handing back to rendering.
const FRAME_BUDGET: Duration = Duration::from_millis(8);

/// Centre of the generated area in world units.
pub fn world_center() -> Vec3 {
    let half = (WORLD_CHUNKS * CHUNK_SIZE as i32) as f32 / 2.0;
    Vec3::new(half, 60.0, half)
}

/// Block data of all built chunks.
#[derive(Resource, Default)]
pub struct Blocks(pub World);

impl Blocks {
    /// Whether a block cell stops the player. Below the world and outside its square area count as
    /// solid (invisible walls), above the built chunks as air.
    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        let size = WORLD_CHUNKS * CHUNK_SIZE as i32;
        if y < 0 || x < 0 || z < 0 || x >= size || z >= size {
            return true;
        }
        self.0.block(x, y, z).is_some_and(|b| b.is_solid())
    }
}

#[derive(Resource, Default, Debug)]
pub struct WorldProgress {
    pub done: usize,
    pub total: usize,
    /// Seconds from start until the world was complete.
    pub load_seconds: Option<f32>,
}

impl WorldProgress {
    pub fn ready(&self) -> bool {
        self.total > 0 && self.done == self.total
    }
}

#[derive(Resource)]
pub struct Terrain {
    pub generator: Generator,
    pending: VecDeque<ChunkPos>,
    /// Chunks whose blocks changed and need a new mesh.
    dirty: HashSet<ChunkPos>,
    entities: HashMap<ChunkPos, Entity>,
    material: Handle<StandardMaterial>,
}

impl Terrain {
    /// Remesh the chunk holding this block, and neighbours whose faces touch it.
    pub fn changed(&mut self, [x, y, z]: [i32; 3]) {
        for [dx, dy, dz] in [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            self.dirty.insert(World::split(x + dx, y + dy, z + dz).0);
        }
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldProgress>()
            .init_resource::<Blocks>()
            .add_systems(Startup, setup)
            .add_systems(Update, build_chunks);
    }
}

fn setup(
    mut commands: Commands,
    settings: Res<Settings>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut progress: ResMut<WorldProgress>,
) {
    // Nearest chunks to the centre first, so the middle appears first.
    let mut pending: Vec<ChunkPos> = (0..WORLD_LAYERS)
        .flat_map(|y| {
            (0..WORLD_CHUNKS).flat_map(move |z| (0..WORLD_CHUNKS).map(move |x| ChunkPos::new(x, y, z)))
        })
        .collect();
    let mid = (WORLD_CHUNKS - 1) as f32 / 2.0;
    pending.sort_by(|a, b| {
        let d = |p: &ChunkPos| (p.x as f32 - mid).powi(2) + (p.z as f32 - mid).powi(2) + p.y as f32 * 0.1;
        d(a).total_cmp(&d(b)).then(a.cmp(b))
    });
    progress.total = pending.len();

    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    commands.insert_resource(Terrain {
        generator: Generator::new(settings.seed),
        pending: pending.into(),
        dirty: HashSet::new(),
        entities: HashMap::new(),
        material,
    });
}

fn build_chunks(
    mut commands: Commands,
    mut terrain: ResMut<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut progress: ResMut<WorldProgress>,
    mut blocks: ResMut<Blocks>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
) {
    let terrain = &mut *terrain;
    let start = Instant::now();
    // Test mode builds a fixed number per frame so loading looks the same on every run.
    let max_per_frame = if settings.test { 24 } else { usize::MAX };
    let mut built = 0;
    while built < max_per_frame && (settings.test || start.elapsed() < FRAME_BUDGET) {
        let Some(pos) = terrain.pending.pop_front() else { break };
        blocks.0.insert(pos, terrain.generator.chunk(pos));
        remesh(pos, &blocks.0, terrain, &mut commands, &mut meshes);
        progress.done += 1;
        built += 1;
    }
    for pos in std::mem::take(&mut terrain.dirty) {
        remesh(pos, &blocks.0, terrain, &mut commands, &mut meshes);
    }
    if progress.ready() && progress.load_seconds.is_none() {
        progress.load_seconds = Some(time.elapsed_secs());
        info!("world ready: {} chunks in {:.2}s", progress.total, time.elapsed_secs());
    }
}

fn remesh(
    pos: ChunkPos,
    world: &World,
    terrain: &mut Terrain,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
) {
    let Some(chunk) = world.chunk(pos) else { return };
    let [ox, oy, oz] = pos.origin();
    let generator = terrain.generator;
    // Neighbouring chunks not built yet are still exactly what the generator says.
    let outside = |x: i32, y: i32, z: i32| {
        let (x, y, z) = (ox + x, oy + y, oz + z);
        world.block(x, y, z).unwrap_or_else(|| generator.block(x, y, z))
    };
    let data = mesh_chunk(chunk, outside);
    let old = terrain.entities.remove(&pos);
    if data.is_empty() {
        if let Some(e) = old {
            commands.entity(e).despawn();
        }
        return;
    }
    let mesh = Mesh3d(meshes.add(to_mesh(data)));
    let e = match old {
        Some(e) => commands.entity(e).insert(mesh).id(),
        None => commands
            .spawn((
                mesh,
                MeshMaterial3d(terrain.material.clone()),
                Transform::from_xyz(ox as f32, oy as f32, oz as f32),
            ))
            .id(),
    };
    terrain.entities.insert(pos, e);
}

fn to_mesh(data: MeshData) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    mesh.insert_indices(Indices::U32(data.indices));
    mesh
}
