//! Block world without any engine dependency.
//!
//! Holds block data, chunks, terrain generation and chunk meshing. The game shell (Bevy) only
//! turns [`MeshData`] into GPU meshes; everything here can be tested on its own.

pub mod block;
pub mod chunk;
pub mod generate;
pub mod mesh;
pub mod noise;

pub use block::Block;
pub use chunk::{CHUNK_SIZE, Chunk, ChunkPos};
pub use generate::Generator;
pub use mesh::{MeshData, mesh_chunk};
