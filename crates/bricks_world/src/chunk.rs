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
/// Chunks of a single block type (mostly the air above ground) take 1 byte
/// instead of 32 KiB; they turn dense on the first differing `set`.
#[derive(Clone)]
pub enum Chunk {
    Uniform(Block),
    Dense(Box<[Block]>),
}

impl Default for Chunk {
    fn default() -> Self {
        Chunk::Uniform(Block::Air)
    }
}

impl Chunk {
    #[inline]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        debug_assert!(x < CHUNK_SIZE && y < CHUNK_SIZE && z < CHUNK_SIZE);
        (y * CHUNK_SIZE + z) * CHUNK_SIZE + x
    }

    /// Local coordinates of an index, the reverse of [`Chunk::index`].
    pub fn local(i: usize) -> [usize; 3] {
        [i % CHUNK_SIZE, i / (CHUNK_SIZE * CHUNK_SIZE), i / CHUNK_SIZE % CHUNK_SIZE]
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> Block {
        match self {
            Chunk::Uniform(b) => *b,
            Chunk::Dense(blocks) => blocks[Self::index(x, y, z)],
        }
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, block: Block) {
        if let Chunk::Uniform(b) = *self {
            if b == block {
                return;
            }
            *self = Chunk::Dense(vec![b; VOLUME].into_boxed_slice());
        }
        if let Chunk::Dense(blocks) = self {
            blocks[Self::index(x, y, z)] = block;
        }
    }

    /// Turn a dense chunk of one block type back into a uniform one.
    pub fn compact(&mut self) {
        if let Chunk::Dense(blocks) = self
            && blocks.iter().all(|&b| b == blocks[0])
        {
            *self = Chunk::Uniform(blocks[0]);
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Chunk::Uniform(Block::Air))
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
        assert!(matches!(c, Chunk::Dense(_)));
        assert_eq!(c.get(1, 2, 3), Block::Stone);
        assert_eq!(c.get(3, 2, 1), Block::Air);
        c.set(1, 2, 3, Block::Air);
        c.compact();
        assert!(c.is_empty());
    }

    #[test]
    fn origin() {
        assert_eq!(Chunk::local(Chunk::index(3, 7, 30)), [3, 7, 30]);
        assert_eq!(ChunkPos::new(1, -1, 2).origin(), [32, -32, 64]);
    }
}
