//! Builds the block world chunk by chunk, spread over frames (wasm has a single thread).

use std::collections::VecDeque;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bricks_world::{CHUNK_SIZE, ChunkPos, Generator, MeshData, World, mesh_chunk};

use crate::config::Settings;

/// World size for this stage: WORLD_CHUNKS × WORLD_CHUNKS columns, WORLD_LAYERS chunks high.
pub const WORLD_CHUNKS: i32 = 6;
pub const WORLD_LAYERS: i32 = 2;
/// Time spent on generation per frame before handing back to rendering.
const FRAME_BUDGET: Duration = Duration::from_millis(8);

/// Centre of the generated area in world units.
pub fn world_center() -> Vec3 {
    let half = (WORLD_CHUNKS * CHUNK_SIZE as i32) as f32 / 2.0;
    Vec3::new(half, 20.0, half)
}

/// Block data of all built chunks (for collision now, editing later).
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
struct BuildQueue {
    generator: Generator,
    pending: VecDeque<ChunkPos>,
    material: Handle<StandardMaterial>,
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
    commands.insert_resource(BuildQueue {
        generator: Generator::new(settings.seed),
        pending: pending.into(),
        material,
    });
}

fn build_chunks(
    mut commands: Commands,
    mut queue: ResMut<BuildQueue>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut progress: ResMut<WorldProgress>,
    mut blocks: ResMut<Blocks>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
) {
    let start = Instant::now();
    // Test mode builds a fixed number per frame so loading looks the same on every run.
    let max_per_frame = if settings.test { 4 } else { usize::MAX };
    let mut built = 0;
    while built < max_per_frame && (settings.test || start.elapsed() < FRAME_BUDGET) {
        let Some(pos) = queue.pending.pop_front() else { break };
        let generator = queue.generator;
        let chunk = generator.chunk(pos);
        let [ox, oy, oz] = pos.origin();
        let data = mesh_chunk(&chunk, |x, y, z| generator.block(ox + x, oy + y, oz + z));
        if !data.is_empty() {
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(data))),
                MeshMaterial3d(queue.material.clone()),
                Transform::from_xyz(ox as f32, oy as f32, oz as f32),
                Name::new(format!("chunk {} {} {}", pos.x, pos.y, pos.z)),
            ));
        }
        blocks.0.insert(pos, chunk);
        progress.done += 1;
        built += 1;
    }
    if progress.ready() && progress.load_seconds.is_none() {
        progress.load_seconds = Some(time.elapsed_secs());
        info!("world ready: {} chunks in {:.2}s", progress.total, time.elapsed_secs());
    }
}

fn to_mesh(data: MeshData) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    mesh.insert_indices(Indices::U32(data.indices));
    mesh
}
