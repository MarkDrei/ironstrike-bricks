//! Sky trees make the land around them peaceful in the worlds below home (user wish 2026-12-30): it turns green, no
//! creatures come, the sky clears and residents move in. Trees close to each other form a grove, and every tree of
//! it reaches further, so a small wood does as much as trees spread over the land.

use crate::generate::{Biome, Tree};
use crate::noise::hash2;
use crate::parts::{Part, Slot, boxes};
use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos, World};

/// Metres that a single tree reaches; a grove of four reaches twice as far.
const REACH: f32 = 30.0;
/// Trees belong to the same grove up to this distance.
const GROVE: f32 = 20.0;
/// More trees do not reach further.
const MOST: usize = 25;
/// The edge of the green land is ragged by this much.
const RAGGED: f32 = 5.0;
/// The part of all grass that has a flower.
const FLOWERS: f32 = 0.035;
/// Trees that stand closer than this give way to a new sky tree.
const ROOM: i32 = 8;
/// Height of the trunk that nobody walks through.
const TRUNK: i32 = 4;

/// The sky trees of one world, with the reach of each.
#[derive(Clone, Debug, Default)]
pub struct Peace {
    pub trees: Vec<([i32; 3], f32)>,
    /// Above home there is nothing to make peaceful.
    below: bool,
}

impl Peace {
    pub fn new(world: i32, trees: Vec<[i32; 3]>) -> Self {
        let near = |a: &[i32; 3], b: &[i32; 3]| ((a[0] - b[0]) as f32).hypot((a[2] - b[2]) as f32) <= GROVE;
        let mut groves: Vec<Vec<[i32; 3]>> = Vec::new();
        for tree in trees {
            let (mine, others) = groves.into_iter().partition(|g: &Vec<_>| g.iter().any(|t| near(t, &tree)));
            groves = others;
            groves.push(mine.into_iter().flatten().chain([tree]).collect());
        }
        let reach = |grove: &[[i32; 3]]| REACH * (grove.len().min(MOST) as f32).sqrt();
        let trees = groves.iter().flat_map(|g| g.iter().map(|&t| (t, reach(g)))).collect();
        Self { trees, below: world < 0 }
    }

    /// How many metres a place is inside of the peaceful land; negative outside.
    pub fn depth(&self, [x, z]: [f32; 2]) -> f32 {
        let trees = self.trees.iter().filter(|_| self.below);
        let depth =
            trees.map(|([tx, _, tz], reach)| reach - (*tx as f32 + 0.5 - x).hypot(*tz as f32 + 0.5 - z));
        depth.fold(f32::NEG_INFINITY, f32::max)
    }

    fn is_green(&self, x: i32, z: i32) -> bool {
        self.depth([x as f32, z as f32]) > RAGGED * hash2(0x6E, x, z)
    }

    /// A trunk stands in this cell, above the block of the tree itself.
    pub fn is_trunk(&self, [x, y, z]: [i32; 3]) -> bool {
        self.trees.iter().any(|&([tx, ty, tz], _)| (tx, tz) == (x, z) && (ty + 1..ty + TRUNK).contains(&y))
    }
}

impl World {
    /// The number of the world and the kind of land that somebody at this place thinks to be in: peaceful land is like the
    /// woods at home.
    pub fn land(&self, x: i32, z: i32) -> (i32, Biome) {
        if self.peace.depth([x as f32, z as f32]) > 0.0 {
            return (0, Biome::Forest);
        }
        (self.generator.world, self.generator.column(x, z).biome)
    }

    /// Look for the sky trees again, after one came or went or in another world.
    pub(crate) fn find_trees(&mut self) {
        self.grove = self.edits.keys().any(|&w| w < 0 && !self.placed_in(w, Block::SkyTree).is_empty());
        self.peace = self.peace_in(self.generator.world);
    }

    /// The peaceful land of any world.
    pub(crate) fn peace_in(&self, world: i32) -> Peace {
        Peace::new(world, self.placed_in(world, Block::SkyTree))
    }

    /// All blocks of this kind that the player has put into a world.
    pub(crate) fn placed_in(&self, world: i32, block: Block) -> Vec<[i32; 3]> {
        let chunks = self.edits.get(&world).into_iter().flatten();
        let mut all: Vec<[i32; 3]> = chunks
            .flat_map(|(pos, edits)| {
                let [ox, oy, oz] = pos.origin();
                edits.iter().filter(move |(_, b)| **b == block).map(move |(&i, _)| {
                    let [x, y, z] = Chunk::local(i as usize);
                    [ox + x as i32, oy + y as i32, oz + z as i32]
                })
            })
            .collect();
        all.sort();
        all
    }

    /// Takes the wild trees away that would grow through the crown, for good, as if somebody had felled them.
    pub(crate) fn make_room(&mut self, [x, z]: [i32; 2]) {
        const R: i32 = 2 * ROOM;
        let wild = self.generator.trees([x - R, x + R], [z - R, z + R]);
        let close = |t: &&Tree| {
            let room = if t.leaves().next().is_some() { ROOM } else { 2 };
            (t.foot[0] - x).pow(2) + (t.foot[2] - z).pow(2) < room * room
        };
        let (gone, stay): (Vec<&Tree>, Vec<&Tree>) = wild.iter().partition(close);
        for t in gone {
            let [tx, ty, tz] = t.foot;
            for [bx, by, bz] in (ty..ty + t.trunk).map(|y| [tx, y, tz]).chain(t.leaves()) {
                if !self.is_changed([bx, by, bz]) && !stay.iter().any(|s| s.block(bx, by, bz).is_some()) {
                    self.set(bx, by, bz, Block::Air);
                }
            }
        }
    }

    /// The same after a change in this column; the land that looks different now waits in `stale`, nearest first.
    pub(crate) fn trees_changed(&mut self, x: i32, z: i32) {
        let before = std::mem::take(&mut self.peace);
        self.find_trees();
        let s = CHUNK_SIZE as f32;
        let middle = |[cx, cz]: [i32; 2]| [(cx as f32 + 0.5) * s, (cz as f32 + 0.5) * s];
        // From the middle of a column to its corner.
        let touches = |c: [i32; 2]| before.depth(middle(c)).max(self.peace.depth(middle(c))) > -0.71 * s;
        let mut stale: Vec<[i32; 2]> = self.loaded().filter(|&c| touches(c)).collect();
        stale.sort_by_key(|&c| {
            let [mx, mz] = middle(c);
            ((mx - x as f32).hypot(mz - z as f32) as i32, c)
        });
        self.stale = stale.into();
    }

    /// The natural land of a chunk as it looks in peace.
    pub(crate) fn turn_green(&self, pos: ChunkPos, chunk: &mut Chunk) {
        let [ox, oy, oz] = pos.origin();
        let s = CHUNK_SIZE as i32;
        let near = self.peace.depth([ox + s / 2, oz + s / 2].map(|v| v as f32)) > -0.71 * s as f32;
        if !near || matches!(chunk, Chunk::Uniform(_)) {
            return;
        }
        for (x, z) in (0..s).flat_map(|z| (0..s).map(move |x| (x, z))) {
            if !self.peace.is_green(ox + x, oz + z) {
                continue;
            }
            let top = self.generator.height(ox + x, oz + z);
            for y in 0..s {
                let [lx, ly, lz] = [x, y, z].map(|v| v as usize);
                let block = match chunk.get(lx, ly, lz) {
                    Block::GloomGrass | Block::Mud if oy + y == top => Block::Grass,
                    Block::Mud => Block::Dirt,
                    // A few trees bear apples now: whole crowns, about one in 8 m squares.
                    Block::GloomLeaves
                        if hash2(0xAA, (ox + x).div_euclid(8), (oz + z).div_euclid(8)) < 0.06
                            && hash2(0xA9, (ox + x) * 64 + oy + y, oz + z) < 0.3 =>
                    {
                        Block::AppleLeaves
                    }
                    Block::GloomLeaves => Block::Leaves,
                    _ => continue,
                };
                chunk.set(lx, ly, lz, block);
            }
        }
    }

    /// Takes the flowers away that stand where these parts were built.
    pub fn weed(&mut self, built: &[(Slot, Part)]) {
        for b in built.iter().flat_map(|&(slot, part)| boxes(slot, part)) {
            let [xs, ys, zs] = [0, 1, 2].map(|a| b.min[a].floor() as i32..b.max[a].ceil() as i32);
            for (x, y, z) in ys
                .flat_map(|y| zs.clone().map(move |z| (y, z)))
                .flat_map(|(y, z)| xs.clone().map(move |x| (x, y, z)))
            {
                if self.block(x, y, z) == Some(Block::Skyflower) && self.set(x, y, z, Block::Air) {
                    let pos = Self::split(x, y, z).0;
                    self.stale.push_back([pos.x, pos.z]);
                }
            }
        }
    }

    /// Flowers on the green land, but not where the player changed something, nor in a house.
    pub(crate) fn bloom(&self, pos: ChunkPos, chunk: &mut Chunk) {
        if self.peace.trees.is_empty() || matches!(chunk, Chunk::Uniform(_)) {
            return;
        }
        let [ox, oy, oz] = pos.origin();
        let changed = |x, y, z| self.is_changed([ox + x as i32, oy + y as i32, oz + z as i32]);
        for (x, z) in (0..CHUNK_SIZE).flat_map(|z| (0..CHUNK_SIZE).map(move |x| (x, z))) {
            let [wx, wz] = [ox + x as i32, oz + z as i32];
            if hash2(0xF1, wx, wz) > FLOWERS || !self.peace.is_green(wx, wz) {
                continue;
            }
            let y = self.generator.height(wx, wz) + 1 - oy;
            // Not at the lowest layer of a chunk: the ground is in another one.
            let Some(y) = (1..CHUNK_SIZE as i32).contains(&y).then_some(y as usize) else { continue };
            let free = chunk.get(x, y, z) == Block::Air && chunk.get(x, y - 1, z) == Block::Grass;
            let at = [wx as f32 + 0.5, (oy + y as i32) as f32 + 0.1, wz as f32 + 0.5];
            if free && !changed(x, y, z) && !changed(x, y - 1, z) && !self.parts().covers(at) {
                chunk.set(x, y, z, Block::Skyflower);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;
    use crate::parts::{Kind, Layer, part};

    #[test]
    fn a_small_wood_reaches_as_far_as_its_number_of_trees() {
        let reach = |world, trees: &[[i32; 3]]| Peace::new(world, trees.to_vec()).depth([0.5, 0.5]);
        assert_eq!(reach(-1, &[[0, 5, 0]]), 30.0);
        assert_eq!(reach(0, &[[0, 5, 0]]), f32::NEG_INFINITY, "home is peaceful anyway");
        // Close together, also when the last one joins two groups.
        assert_eq!(reach(-1, &[[0, 5, 0], [36, 5, 0], [5, 5, 0], [18, 5, 0]]), 60.0);
        assert_eq!(reach(-1, &[[0, 5, 0], [100, 5, 0]]), 30.0, "far apart each counts alone");
        let wood: Vec<_> = (0..40).map(|i| [i * 3, 5, 0]).collect();
        assert_eq!(reach(-1, &wood), 150.0);
    }

    #[test]
    fn the_land_turns_green_and_back() {
        let g = Generator::new(731, -1);
        // Woods all around.
        let gloomy = |x: i32, z: i32| g.column(x, z).biome == Biome::Gloomwood;
        let place = (0..40).flat_map(|i| (0..40).map(move |j| [i * 32, j * 32]));
        let woods = |[x, z]: &[i32; 2]| {
            (-1..2).all(|i| {
                (-1..2).all(|j| gloomy(x + i * 24, z + j * 24) && g.height(x + i * 24, z + j * 24) < 20)
            })
        };
        let [px, pz] = place.into_iter().find(woods).unwrap();
        let mut w = World::new(g);
        let columns = (-2..3).flat_map(|x| (-2..3).map(move |z| [px / 32 + x, pz / 32 + z]));
        columns.for_each(|c| w.load(c));
        let near = |r: i32| (px - r..px + r).flat_map(move |x| (pz - r..pz + r).map(move |z| (x, z)));
        let count = |w: &World, wanted: &[Block]| {
            let blocks = near(17).flat_map(|(x, z)| (0..32).map(move |y| (x, y, z)));
            blocks.filter(|&(x, y, z)| wanted.contains(&w.block(x, y, z).unwrap())).count()
        };
        let gloomy = [Block::GloomGrass, Block::GloomLeaves, Block::Mud];
        let before = count(&w, &gloomy);
        assert!(before > 300 && count(&w, &[Block::Grass, Block::Skyflower]) == 0, "{before}");
        // What the player placed stays as it is.
        let top = |w: &World, x: i32, z: i32| [x, w.generator.height(x, z) + 1, z];
        let [x, y, z] = top(&w, px + 3, pz + 3);
        w.set(x, y, z, Block::Slate);
        let [x, y, z] = top(&w, px, pz);
        w.set(x, y, z, Block::SkyTree);
        assert!(w.grove && w.peace.is_trunk([x, y + 2, z]) && !w.peace.is_trunk([x, y + 9, z]));
        assert!(w.stale.iter().take(4).any(|c| *c == [px / 32, pz / 32]), "the closest first");
        let turn = |w: &mut World| std::mem::take(&mut w.stale).into_iter().for_each(|c| w.load(c));
        turn(&mut w);
        assert_eq!((count(&w, &gloomy), count(&w, &[Block::Slate])), (0, 1));
        assert!(count(&w, &[Block::Grass]) > 300 && count(&w, &[Block::Skyflower]) > 10);
        let wild = (2..5).flat_map(|up| near(5).map(move |(x, z)| (x, up, z)));
        let mut wild = wild.map(|(bx, up, bz)| w.block(bx, y + up, bz).unwrap());
        assert!(wild.all(|b| b != Block::Wood), "room for the crown");
        // No flowers in a house.
        let mut tops = near(12).map(|(x, z)| top(&w, x, z));
        let at @ [fx, fy, fz] = tops.find(|&[x, y, z]| w.block(x, y, z) == Some(Block::Skyflower)).unwrap();
        w.weed(&[(Slot { at, layer: Layer::Flat }, part(Kind::Floor))]);
        assert_eq!((w.block(fx, fy, fz), w.stale.len()), (Some(Block::Air), 1));
        w.stale.clear();
        // Taken away again.
        w.dig([x, y, z]);
        turn(&mut w);
        let after = count(&w, &gloomy);
        assert!(after > before / 2 && after <= before && !w.grove, "{after} of {before}");
        assert_eq!(count(&w, &[Block::Skyflower]), 0);
    }

    #[test]
    fn trees_are_found_again_after_loading() {
        let mut w = World::new(Generator::new(731, 0));
        w.furnish(-1, [([5, 9, 5], Block::SkyTree)]);
        w.enter(0);
        assert!(w.grove && w.peace.trees.is_empty());
        w.enter(-1);
        assert_eq!(w.peace.depth([5.5, 5.5]), 30.0);
    }
}
