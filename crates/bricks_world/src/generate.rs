use crate::noise::fbm2;
use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos};

/// Height-map terrain generator. Deterministic for a given seed.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    pub seed: u64,
}

/// Terrain heights stay within this band (world y in blocks).
pub const MIN_HEIGHT: i32 = 4;
pub const MAX_HEIGHT: i32 = 60;
const SAND_LEVEL: i32 = 16;
const SNOW_LEVEL: i32 = 44;

impl Generator {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Surface height at a world column: the topmost solid block has this y.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        let (fx, fz) = (x as f32, z as f32);
        // Broad hills plus a mountain mask that sharpens some regions.
        let hills = fbm2(self.seed, fx / 48.0, fz / 48.0, 4);
        let mask = fbm2(self.seed ^ 0xA5A5, fx / 160.0, fz / 160.0, 2);
        let mountains = (mask - 0.45).max(0.0) * 2.2;
        let h = 10.0 + hills * 18.0 + mountains * mountains * 70.0 * hills;
        (h as i32).clamp(MIN_HEIGHT, MAX_HEIGHT)
    }

    fn block_at(&self, y: i32, surface: i32) -> Block {
        if y > surface {
            Block::Air
        } else if y == surface {
            if surface <= SAND_LEVEL {
                Block::Sand
            } else if surface >= SNOW_LEVEL {
                Block::Snow
            } else {
                Block::Grass
            }
        } else if y > surface - 4 {
            if surface <= SAND_LEVEL { Block::Sand } else { Block::Dirt }
        } else {
            Block::Stone
        }
    }

    /// Fill one chunk.
    pub fn chunk(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::default();
        let [ox, oy, oz] = pos.origin();
        let s = CHUNK_SIZE as i32;
        if oy > MAX_HEIGHT {
            return chunk;
        }
        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let surface = self.height(ox + lx as i32, oz + lz as i32);
                let top = (surface - oy).min(s - 1);
                for ly in 0..=top.max(-1) {
                    let b = self.block_at(oy + ly, surface);
                    chunk.set(lx, ly as usize, lz, b);
                }
            }
        }
        chunk
    }

    /// Block at any world position, without building a chunk. Used for chunk borders.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Block {
        self.block_at(y, self.height(x, z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_chunk() {
        let g = Generator::new(99);
        let a = g.chunk(ChunkPos::new(2, 0, -3));
        let b = g.chunk(ChunkPos::new(2, 0, -3));
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    assert_eq!(a.get(x, y, z), b.get(x, y, z));
                }
            }
        }
    }

    #[test]
    fn chunk_matches_block_lookup() {
        let g = Generator::new(5);
        let pos = ChunkPos::new(-1, 0, 1);
        let c = g.chunk(pos);
        let [ox, oy, oz] = pos.origin();
        for y in 0..CHUNK_SIZE {
            for z in (0..CHUNK_SIZE).step_by(3) {
                for x in (0..CHUNK_SIZE).step_by(5) {
                    let w = g.block(ox + x as i32, oy + y as i32, oz + z as i32);
                    assert_eq!(c.get(x, y, z), w);
                }
            }
        }
    }

    #[test]
    fn heights_in_band_and_bottom_is_solid() {
        let g = Generator::new(1);
        for i in -200..200 {
            let h = g.height(i * 7, i * -3);
            assert!((MIN_HEIGHT..=MAX_HEIGHT).contains(&h));
        }
        assert!(g.chunk(ChunkPos::new(0, 0, 0)).get(0, 0, 0).is_solid());
        assert!(g.chunk(ChunkPos::new(0, 3, 0)).is_empty());
    }
}
