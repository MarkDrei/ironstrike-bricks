use std::collections::HashMap;

use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos};

/// All chunks that exist so far, addressable by world block coordinates.
#[derive(Default)]
pub struct World {
    chunks: HashMap<ChunkPos, Chunk>,
}

impl World {
    pub fn insert(&mut self, pos: ChunkPos, chunk: Chunk) {
        self.chunks.insert(pos, chunk);
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Chunk position and local coordinates of a world block position.
    pub fn split(x: i32, y: i32, z: i32) -> (ChunkPos, [usize; 3]) {
        let s = CHUNK_SIZE as i32;
        let pos = ChunkPos::new(x.div_euclid(s), y.div_euclid(s), z.div_euclid(s));
        (pos, [x.rem_euclid(s) as usize, y.rem_euclid(s) as usize, z.rem_euclid(s) as usize])
    }

    /// Change a block; returns false where no chunk is loaded.
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        let (pos, [lx, ly, lz]) = Self::split(x, y, z);
        self.chunks.get_mut(&pos).map(|c| c.set(lx, ly, lz, block)).is_some()
    }

    /// Block at a world position; `None` where no chunk is loaded.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        let (pos, [lx, ly, lz]) = Self::split(x, y, z);
        self.chunks.get(&pos).map(|c| c.get(lx, ly, lz))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_coordinates_map_to_the_right_chunk() {
        assert_eq!(World::split(-1, 0, 31), (ChunkPos::new(-1, 0, 0), [31, 0, 31]));
        assert_eq!(World::split(32, -33, 0), (ChunkPos::new(1, -2, 0), [0, 31, 0]));
    }

    #[test]
    fn lookup() {
        let mut w = World::default();
        let mut c = Chunk::default();
        c.set(31, 0, 0, Block::Sand);
        w.insert(ChunkPos::new(-1, 0, 0), c);
        assert_eq!(w.block(-1, 0, 0), Some(Block::Sand));
        assert_eq!(w.block(-2, 0, 0), Some(Block::Air));
        assert_eq!(w.block(0, 0, 0), None);
        assert!(w.set(-2, 0, 0, Block::Dirt));
        assert_eq!(w.block(-2, 0, 0), Some(Block::Dirt));
        assert!(!w.set(0, 0, 0, Block::Dirt));
    }
}
