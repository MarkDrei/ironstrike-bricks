use crate::noise::{fbm2, hash2, value2, value3};
use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos};

/// Height-map terrain generator. Deterministic for a given seed.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    pub seed: u64,
}

/// Terrain heights stay within this band (world y in blocks). y = 0 is bedrock.
pub const MIN_HEIGHT: i32 = 40;
pub const MAX_HEIGHT: i32 = 120;
const SAND_LEVEL: i32 = 56;
const SNOW_LEVEL: i32 = 84;
/// Below about this height stone turns into slate.
const SLATE_LEVEL: i32 = 24;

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
        let h = 50.0 + hills * 18.0 + mountains * mountains * 70.0 * hills;
        (h as i32).clamp(MIN_HEIGHT, MAX_HEIGHT)
    }

    fn block_at(&self, x: i32, y: i32, z: i32, surface: i32) -> Block {
        if y > surface {
            return Block::Air;
        }
        if y <= 0 {
            return Block::Bedrock;
        }
        let sandy = surface <= SAND_LEVEL;
        if y == surface {
            return if sandy {
                Block::Sand
            } else if surface >= SNOW_LEVEL {
                Block::Snow
            } else {
                Block::Grass
            };
        }
        // 3 to 5 blocks of dirt (or sand) under the surface.
        let soil = 3 + (hash2(self.seed ^ 0x5011, x, z) * 3.0) as i32;
        if y > surface - soil {
            return if sandy { Block::Sand } else { Block::Dirt };
        }
        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
        if value3(self.seed ^ 0x6A4E, fx / 7.0, fy / 5.0, fz / 7.0) > 0.8 {
            return Block::Gravel;
        }
        let slate_level = SLATE_LEVEL + (value2(self.seed ^ 0x51A7, fx / 20.0, fz / 20.0) * 8.0) as i32 - 4;
        if y < slate_level {
            return Block::Slate;
        }
        if value3(self.seed ^ 0x6247, fx / 9.0, fy / 6.0, fz / 9.0) > 0.78 {
            return Block::Granite;
        }
        Block::Stone
    }

    /// Fill one chunk.
    pub fn chunk(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::default();
        let [ox, oy, oz] = pos.origin();
        if oy > MAX_HEIGHT {
            return chunk;
        }
        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let (x, z) = (ox + lx as i32, oz + lz as i32);
                let surface = self.height(x, z);
                for ly in 0..CHUNK_SIZE {
                    let y = oy + ly as i32;
                    if y > surface {
                        break;
                    }
                    chunk.set(lx, ly, lz, self.block_at(x, y, z, surface));
                }
            }
        }
        chunk.compact();
        chunk
    }

    /// Block at any world position, without building a chunk. Used for chunk borders.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Block {
        self.block_at(x, y, z, self.height(x, z))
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
        assert_eq!(g.block(5, 0, 5), Block::Bedrock);
        assert!(g.chunk(ChunkPos::new(0, 4, 0)).is_empty());
    }

    #[test]
    fn layers_from_top_to_bottom() {
        let g = Generator::new(1);
        let mut seen = std::collections::HashSet::new();
        for x in 0..64 {
            let h = g.height(x, 7);
            let top = g.block(x, h, 7);
            assert!(matches!(top, Block::Grass | Block::Sand | Block::Snow));
            assert!(matches!(g.block(x, h - 1, 7), Block::Dirt | Block::Sand));
            for y in 0..h {
                seen.insert(g.block(x, y, 7));
            }
        }
        for b in [Block::Stone, Block::Slate, Block::Granite, Block::Gravel, Block::Bedrock] {
            assert!(seen.contains(&b), "{b:?} never generated");
        }
    }
}
