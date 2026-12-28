use crate::Block;

/// Edge length of a cubic chunk in blocks.
pub const CHUNK_SIZE: usize = 32;
const VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;

/// Position of a chunk in chunk units (block position = chunk position * CHUNK_SIZE).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// World position of the chunk's minimum corner block.
    pub fn origin(self) -> [i32; 3] {
        let s = CHUNK_SIZE as i32;
        [self.x * s, self.y * s, self.z * s]
    }
}

/// A cube of CHUNK_SIZE³ blocks, indexed by local coordinates 0..CHUNK_SIZE.
#[derive(Clone)]
pub struct Chunk {
    blocks: Box<[Block]>,
}

impl Default for Chunk {
    fn default() -> Self {
        Self { blocks: vec![Block::Air; VOLUME].into_boxed_slice() }
    }
}

impl Chunk {
    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        debug_assert!(x < CHUNK_SIZE && y < CHUNK_SIZE && z < CHUNK_SIZE);
        (y * CHUNK_SIZE + z) * CHUNK_SIZE + x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        self.blocks[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block: Block) {
        self.blocks[Self::index(x, y, z)] = block;
    }

    /// Block at local coordinates that may lie outside the chunk; outside counts as air.
    #[inline]
    pub fn get_i(&self, x: i32, y: i32, z: i32) -> Block {
        let s = CHUNK_SIZE as i32;
        if (0..s).contains(&x) && (0..s).contains(&y) && (0..s).contains(&z) {
            self.get(x as usize, y as usize, z as usize)
        } else {
            Block::Air
        }
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|b| !b.is_solid())
    }

    pub fn solid_count(&self) -> usize {
        self.blocks.iter().filter(|b| b.is_solid()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_get() {
        let mut c = Chunk::default();
        assert!(c.is_empty());
        c.set(1, 2, 3, Block::Stone);
        assert_eq!(c.get(1, 2, 3), Block::Stone);
        assert_eq!(c.get(3, 2, 1), Block::Air);
        assert_eq!(c.solid_count(), 1);
        assert_eq!(c.get_i(-1, 0, 0), Block::Air);
        assert_eq!(c.get_i(1, 2, 3), Block::Stone);
    }

    #[test]
    fn origin() {
        assert_eq!(ChunkPos::new(1, -1, 2).origin(), [32, -32, 64]);
    }
}
