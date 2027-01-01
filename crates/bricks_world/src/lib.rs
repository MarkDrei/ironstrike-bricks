//! Block world without any engine dependency.
//!
//! Holds block data, chunks, terrain generation and chunk meshing. The game shell (Bevy) only
//! turns [`MeshData`] into GPU meshes; everything here can be tested on its own.

pub mod animals;
pub mod arrival;
pub mod beach;
pub mod block;
pub mod boat;
pub mod camp;
pub mod chest;
pub mod chunk;
pub mod combat;
pub mod console;
pub mod creatures;
pub mod dodge;
pub mod generate;
pub mod guard;
pub mod hunt;
pub mod iron;
pub mod items;
pub mod knut;
pub mod korbin;
pub mod mesh;
pub mod needs;
pub mod noise;
pub mod parts;
pub mod peace;
pub mod physics;
pub mod plans;
pub mod residents;
pub mod river;
pub mod rooms;
pub mod round;
pub mod ruins;
pub mod save;
pub mod showcase;
pub mod skills;
pub mod song;
pub mod sound;
pub mod spoken;
pub mod stamina;
pub mod store;
pub mod story;
pub mod wreck;

pub use block::Block;
pub use boat::Boat;
pub use chunk::{CHUNK_SIZE, Chunk, ChunkPos};
pub use generate::{Biome, Generator};
pub use items::{Inventory, Item};
pub use mesh::{ChunkMesh, MeshData, mesh_chunk};
pub use needs::Needs;
pub use parts::Parts;
pub use physics::{Body, MoveInput};
pub use skills::{Skill, Skills};
pub use store::World;
pub use story::Story;
