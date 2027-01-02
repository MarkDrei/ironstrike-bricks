use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::generate::{BEDROCK_Y, MAX_LAYER, MIN_LAYER, TREE_RADIUS, Tree};
use crate::noise::hash2;
use crate::parts::{NOTHING, Parts};
use crate::peace::Peace;
use crate::ruins::{Ruin, Site};
use crate::save::Edits;
use crate::showcase::SHOWCASE;
use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos, Generator};

/// Changed blocks of one chunk: local index (see [`Chunk`]) to block.
pub type ChunkEdits = HashMap<u16, Block>;

/// The loaded part of one parallel world plus every change the player made in it.
pub struct World {
    pub generator: Generator,
    chunks: HashMap<ChunkPos, Chunk>,
    /// Loaded chunk columns with the layer of their lowest surface. Chunks that were left out are
    /// rock below that layer and air above.
    columns: HashMap<[i32; 2], i32>,
    /// Of all parallel worlds. Kept when chunks are unloaded; this is what a save needs.
    pub edits: Edits,
    /// Counts block changes, to notice when to save.
    pub changes: u64,
    /// Board parts of all parallel worlds, and how often they changed.
    pub buildings: BTreeMap<i32, Parts>,
    pub rebuilt: u64,
    /// The sky trees of this world, and whether any stands in a world below home.
    pub peace: Peace,
    pub grove: bool,
    /// Loaded columns that a sky tree changed: `load` them again.
    pub stale: VecDeque<[i32; 2]>,
    /// The old buildings of this world.
    pub ruins: Vec<Ruin>,
}

impl World {
    pub fn new(generator: Generator) -> Self {
        Self {
            generator,
            chunks: HashMap::new(),
            columns: HashMap::new(),
            edits: Edits::new(),
            changes: 0,
            buildings: BTreeMap::new(),
            rebuilt: 0,
            peace: Peace::default(),
            grove: false,
            stale: VecDeque::new(),
            ruins: Vec::new(),
        }
    }

    /// Go to a parallel world. Everything must be loaded again.
    pub fn enter(&mut self, world: i32) {
        self.generator = Generator::new(self.generator.seed, world);
        self.chunks.clear();
        self.columns.clear();
        self.stale.clear();
        self.find_trees();
        self.ruins.clear();
        let here = Site::ALL.into_iter().filter(|s| s.world() == world);
        self.ruins.extend(here.map(|site| Ruin::new(&self.generator, site)));
        if world == SHOWCASE && !self.buildings.contains_key(&world) {
            let (parts, blocks) = crate::showcase::build();
            self.buildings.insert(world, parts);
            self.furnish(world, blocks);
        }
    }

    /// Put blocks into a world, as if somebody had built there.
    pub fn furnish(&mut self, world: i32, blocks: impl IntoIterator<Item = ([i32; 3], Block)>) {
        let edits = self.edits.entry(world).or_default();
        for ([x, y, z], block) in blocks {
            let (pos, [lx, ly, lz]) = Self::split(x, y, z);
            edits.entry(pos).or_default().insert(Chunk::index(lx, ly, lz) as u16, block);
        }
    }

    /// Whether a boat can float in this cell: water with room for people above.
    pub fn navigable(&self, x: i32, z: i32) -> bool {
        self.block(x, -1, z) == Some(Block::Water)
            && (0..2).all(|y| self.block(x, y, z).is_some_and(|b| !b.is_solid()))
    }

    /// Whether nothing was built in the way on this natural water in another world.
    pub fn is_clear_in(&self, world: i32, x: i32, z: i32) -> bool {
        const R: i32 = 2;
        let Some(edits) = self.edits.get(&world) else { return true };
        (-1..2).all(|y| {
            (-R..=R).all(|dz| {
                (-R..=R).all(|dx| {
                    let (pos, [lx, ly, lz]) = Self::split(x + dx, y, z + dz);
                    let edit = edits.get(&pos).and_then(|e| e.get(&(Chunk::index(lx, ly, lz) as u16)));
                    edit.is_none_or(|b| !b.is_solid())
                })
            })
        })
    }

    /// Blocks of a chunk that are shown as 3D models, by local position.
    pub fn models(&self, pos: ChunkPos) -> impl Iterator<Item = ([usize; 3], Block)> + '_ {
        let blocks = match self.chunk(pos) {
            Some(Chunk::Dense(blocks)) => &**blocks,
            _ => &[],
        };
        blocks.iter().enumerate().filter(|(_, b)| b.is_model()).map(|(i, &b)| (Chunk::local(i), b))
    }

    /// A new morning: picked plants bear again and crops grow in all worlds, below home only in peaceful land. Saplings
    /// become trees where the player is. Returns the changed cells of this world.
    pub fn regrow(&mut self) -> Vec<[i32; 3]> {
        let mut here = Vec::new();
        let peace: BTreeMap<i32, Peace> = self.edits.keys().map(|&w| (w, self.peace_in(w))).collect();
        for (&world, chunks) in &mut self.edits {
            for (pos, edits) in chunks {
                let [ox, oy, oz] = pos.origin();
                for (&i, block) in edits.iter_mut() {
                    let Some(next) = block.next_morning() else { continue };
                    let [x, y, z] = Chunk::local(i as usize);
                    let [x, y, z] = [ox + x as i32, oy + y as i32, oz + z as i32];
                    if world < 0 && peace[&world].depth([x, z].map(|v| v as f32 + 0.5)) <= 0.0 {
                        continue;
                    }
                    *block = next;
                    if world == self.generator.world {
                        here.push(([x, y, z], next));
                    }
                }
            }
        }
        for &([x, y, z], block) in &here {
            // Only where it is loaded; elsewhere the change above is enough.
            if self.block(x, y, z).is_some() {
                self.set(x, y, z, block);
            }
        }
        let mut here: Vec<_> = here.into_iter().map(|(cell, _)| cell).collect();
        for cell in self.placed(Block::Sapling) {
            here.extend(self.grow_tree(cell));
        }
        here
    }

    /// Grass creeps over bare earth next to it, also one block up or down, where nothing but leaves is above. To be called
    /// ten times a second with a counter: each chunk has its turn every 5 s, a block waits a minute on average. Only earth
    /// the player placed or uncovered can be bare. Returns the changed cells; like `shed` no change to look at homes for.
    pub fn spread_grass(&mut self, turn: u64) -> Vec<[i32; 3]> {
        const TURNS: u64 = 50;
        const CHANCE: f32 = 1.0 / 12.0;
        let Some(edits) = self.edits.get(&self.generator.world) else { return Vec::new() };
        let mut grown = Vec::new();
        for (pos, edits) in edits {
            let own = (hash2(pos.y as u64, pos.x, pos.z) * TURNS as f32) as u64;
            if !(own + turn).is_multiple_of(TURNS) || !self.chunks.contains_key(pos) {
                continue;
            }
            let [ox, oy, oz] = pos.origin();
            for (&i, &block) in edits {
                let [x, y, z] = Chunk::local(i as usize);
                let [x, y, z] = [ox + x as i32, oy + y as i32, oz + z as i32];
                // Placed earth, or what lies under something taken away.
                let y = if block == Block::Dirt { y } else { y - 1 };
                if self.block(x, y, z) == Some(Block::Dirt)
                    && hash2(turn ^ (y as u64) << 32, x, z) < CHANCE
                    && let Some(grass) = self.grass_beside([x, y, z])
                    && self.is_open([x, y, z])
                {
                    grown.push(([x, y, z], grass));
                }
            }
        }
        // Earth can be found twice; the map has no fixed order.
        grown.sort_by_key(|(cell, _)| *cell);
        grown.dedup_by_key(|(cell, _)| *cell);
        let changes = self.changes;
        for &([x, y, z], grass) in &grown {
            self.set(x, y, z, grass);
        }
        self.changes = changes;
        grown.into_iter().map(|(cell, _)| cell).collect()
    }

    fn grass_beside(&self, [x, y, z]: [i32; 3]) -> Option<Block> {
        [[1, 0], [-1, 0], [0, 1], [0, -1]]
            .into_iter()
            .flat_map(|[dx, dz]| [0, 1, -1].map(|dy| [x + dx, y + dy, z + dz]))
            .filter_map(|[x, y, z]| self.block(x, y, z))
            .find(|b| b.is_grass())
    }

    /// Whether light reaches the top of this block: no water on it, and no roof but leaves.
    fn is_open(&self, [x, y, z]: [i32; 3]) -> bool {
        self.block(x, y + 1, z) != Some(Block::Water)
            && (y + 1..y + 32).all(|y| self.block(x, y, z).is_none_or(|b| !b.is_solid() || b.is_leaves()))
            && !self.parts().covers([x, y, z].map(|v| v as f32 + 0.5))
    }

    /// A sapling becomes a tree, if there is room; otherwise it waits.
    fn grow_tree(&mut self, cell @ [x, y, z]: [i32; 3]) -> Vec<[i32; 3]> {
        let tree = Tree::apple(cell);
        let is_room = |b: Block| b == Block::Air || b.is_leaves();
        let room = (1..=tree.trunk + 1).all(|up| self.block(x, y + up, z).is_some_and(is_room));
        if !room
            || self.parts().covers([x, y, z].map(|v| v as f32 + 0.5))
            || self.can_grow(cell, Block::Sapling).is_err()
        {
            return Vec::new();
        }
        let trunk = (0..tree.trunk).map(|up| [x, y + up, z]);
        let leaves: Vec<_> =
            tree.leaves().filter(|&[x, y, z]| self.block(x, y, z) == Some(Block::Air)).collect();
        let all: Vec<_> = trunk.chain(leaves).collect();
        for &[x, y, z] in &all {
            self.set(x, y, z, tree.block(x, y, z).unwrap());
        }
        all
    }

    /// Turns ground into a field and an empty field into ground again.
    pub fn rake(&mut self, [x, y, z]: [i32; 3]) -> Result<(), &'static str> {
        if self.block(x, y + 1, z) != Some(Block::Air) {
            return Err("Hier steht noch etwas darauf");
        }
        let next = match self.block(x, y, z) {
            Some(Block::Field) => {
                Some(self.generator.block(x, y, z)).filter(|b| b.is_soil()).unwrap_or(Block::Grass)
            }
            _ => {
                self.can_grow([x, y + 1, z], Block::Sapling)?;
                Block::Field
            }
        };
        self.set(x, y, z, next);
        Ok(())
    }

    /// Whether a plant for eating grows in this cell, or why not.
    pub fn can_grow(&self, [x, y, z]: [i32; 3], plant: Block) -> Result<(), &'static str> {
        if self.generator.world < 0 && self.peace.depth([x, z].map(|v| v as f32 + 0.5)) <= 0.0 {
            return Err("Hier unten wächst nichts Essbares, außer unter einem Himmelsbaum");
        }
        let ground = self.block(x, y - 1, z);
        let field = plant.is_crop() && plant != Block::Sapling;
        match field {
            true if ground != Some(Block::Field) => {
                Err("Das wächst nur auf einem Acker. Den macht man mit der Harke")
            }
            false if !ground.is_some_and(|b| b.is_soil()) => Err("Das geht nur auf Gras oder Erde"),
            _ => Ok(()),
        }
    }

    /// The other half of a bed.
    pub fn bed_partner(&self, [x, y, z]: [i32; 3]) -> Option<[i32; 3]> {
        let other = match self.block(x, y, z)? {
            Block::BedHead => Block::BedFoot,
            Block::BedFoot => Block::BedHead,
            _ => return None,
        };
        [[1, 0], [-1, 0], [0, 1], [0, -1]]
            .map(|[dx, dz]| [x + dx, y, z + dz])
            .into_iter()
            .find(|&[x, y, z]| self.block(x, y, z) == Some(other))
    }

    /// The buildings of this world.
    pub fn parts(&self) -> &Parts {
        self.buildings.get(&self.generator.world).unwrap_or(&NOTHING)
    }

    /// Change the buildings of this world.
    pub fn parts_mut(&mut self) -> &mut Parts {
        self.changes += 1;
        self.rebuilt += 1;
        self.buildings.entry(self.generator.world).or_default()
    }

    /// Whether anything solid is above this point.
    pub fn has_roof(&self, at: [f32; 3]) -> bool {
        let [x, y, z] = at.map(|v| v.floor() as i32);
        (y + 2..y + 32).any(|y| self.block(x, y, z).is_some_and(|b| b.is_solid())) || self.parts().covers(at)
    }

    /// Whether this block stands within `reach` cells.
    pub fn is_near(&self, [x, y, z]: [f32; 3], block: Block, reach: i32) -> bool {
        let [x, y, z] = [x, y, z].map(|v| v.floor() as i32);
        let around = |c: i32| c - reach..=c + reach;
        around(y).any(|y| {
            around(z).any(|z| around(x).any(|x| self.block(x, y, z).map(Block::drops) == Some(block)))
        })
    }

    /// Closest dry place to stand within `reach` metres of a point at the water, as feet position.
    pub fn landing(&self, [px, pz]: [f32; 2], reach: f32) -> Option<[f32; 3]> {
        let r = reach.ceil() as i32;
        let free = |x, y, z| self.block(x, y, z) == Some(Block::Air);
        let mut best: Option<(f32, [f32; 3])> = None;
        for z in pz.floor() as i32 - r..=pz.floor() as i32 + r {
            for x in px.floor() as i32 - r..=px.floor() as i32 + r {
                let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
                let d = (cx - px).hypot(cz - pz);
                if d > reach || best.is_some_and(|(b, _)| b <= d) {
                    continue;
                }
                let ground = (-1..4).find(|&y| {
                    self.block(x, y - 1, z).is_some_and(|b| b.is_solid())
                        && free(x, y, z)
                        && free(x, y + 1, z)
                });
                if let Some(y) = ground {
                    best = Some((d, [cx, y as f32, cz]));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    fn chunk_edits(&self, pos: ChunkPos) -> Option<&ChunkEdits> {
        self.edits.get(&self.generator.world)?.get(&pos)
    }

    pub fn is_loaded(&self, column: [i32; 2]) -> bool {
        self.columns.contains_key(&column)
    }

    /// Build the chunks of a column that can show a surface, with the player's changes.
    pub fn load(&mut self, [cx, cz]: [i32; 2]) {
        let chunks = self.generator.surface_chunks(cx, cz);
        self.columns.insert([cx, cz], chunks[0].0.y);
        for (pos, chunk) in chunks {
            self.insert(pos, chunk);
        }
        for y in MIN_LAYER..=MAX_LAYER {
            let pos = ChunkPos::new(cx, y, cz);
            if self.chunk_edits(pos).is_some() || self.ruins.iter().any(|r| r.blocks.contains_key(&pos)) {
                self.ensure(pos);
            }
        }
    }

    pub fn unload(&mut self, [cx, cz]: [i32; 2]) {
        self.columns.remove(&[cx, cz]);
        for y in MIN_LAYER..=MAX_LAYER {
            self.chunks.remove(&ChunkPos::new(cx, y, cz));
        }
    }

    pub fn loaded(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        self.columns.keys().copied()
    }

    fn insert(&mut self, pos: ChunkPos, mut chunk: Chunk) {
        self.turn_green(pos, &mut chunk);
        let ruins = self.ruins.iter().filter_map(|r| r.blocks.get(&pos));
        for (&i, &b) in ruins.chain(self.chunk_edits(pos)).flatten() {
            let [x, y, z] = Chunk::local(i as usize);
            chunk.set(x, y, z, b);
        }
        self.bloom(pos, &mut chunk);
        self.chunks.insert(pos, chunk);
    }

    /// Make sure a chunk of a loaded column exists (rock deep down is only built when needed).
    pub fn ensure(&mut self, pos: ChunkPos) {
        if (MIN_LAYER..=MAX_LAYER).contains(&pos.y)
            && self.is_loaded([pos.x, pos.z])
            && !self.chunks.contains_key(&pos)
        {
            self.insert(pos, self.generator.chunk(pos));
        }
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Existing chunks of a column, lowest first.
    pub fn column_chunks(&self, [cx, cz]: [i32; 2]) -> impl Iterator<Item = ChunkPos> + '_ {
        (MIN_LAYER..=MAX_LAYER).map(move |y| ChunkPos::new(cx, y, cz)).filter(|p| self.chunks.contains_key(p))
    }

    /// Chunk position and local coordinates of a world block position.
    pub fn split(x: i32, y: i32, z: i32) -> (ChunkPos, [usize; 3]) {
        let s = CHUNK_SIZE as i32;
        let pos = ChunkPos::new(x.div_euclid(s), y.div_euclid(s), z.div_euclid(s));
        (pos, [x.rem_euclid(s) as usize, y.rem_euclid(s) as usize, z.rem_euclid(s) as usize])
    }

    /// Change a block; returns false outside the loaded columns or the world's height.
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        let (pos, [lx, ly, lz]) = Self::split(x, y, z);
        self.ensure(pos);
        let Some(chunk) = self.chunks.get_mut(&pos) else { return false };
        let trees = block == Block::SkyTree || chunk.get(lx, ly, lz) == Block::SkyTree;
        chunk.set(lx, ly, lz, block);
        self.changes += 1;
        let edits = self.edits.entry(self.generator.world).or_default();
        edits.entry(pos).or_default().insert(Chunk::index(lx, ly, lz) as u16, block);
        if trees {
            if block == Block::SkyTree && self.generator.world < 0 {
                self.make_room([x, z]);
            }
            self.trees_changed(x, z);
        }
        true
    }

    /// A leaf lets go. Not counted as a change: homes and fires would be looked through again for every one of a crown.
    pub fn shed(&mut self, [x, y, z]: [i32; 3]) -> bool {
        let changes = self.changes;
        let gone = self.set(x, y, z, Block::Air);
        self.changes = changes;
        gone
    }

    /// Take a block away. Below the water level, water next to it flows in and fills connected
    /// hollows. Returns all changed cells.
    pub fn dig(&mut self, [x, y, z]: [i32; 3]) -> Vec<[i32; 3]> {
        /// Keeps a breach into a huge cave from stalling a frame.
        const MAX_FLOOD: usize = 4096;
        if !self.set(x, y, z, Block::Air) {
            return Vec::new();
        }
        let mut changed = vec![[x, y, z]];
        let is = |w: &Self, [x, y, z]: [i32; 3], b: Block| w.block(x, y, z) == Some(b);
        let wet = y < 0
            && [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]]
                .iter()
                .any(|d| is(self, [x + d[0], y + d[1], z + d[2]], Block::Water));
        let mut open = VecDeque::from_iter(wet.then_some([x, y, z]));
        while let Some([x, y, z]) = open.pop_front() {
            if changed.len() > MAX_FLOOD {
                break;
            }
            if !is(self, [x, y, z], Block::Air) || !self.set(x, y, z, Block::Water) {
                continue;
            }
            changed.push([x, y, z]);
            open.extend(
                [[x + 1, y, z], [x - 1, y, z], [x, y - 1, z], [x, y, z + 1], [x, y, z - 1]]
                    .into_iter()
                    .filter(|&c| is(self, c, Block::Air)),
            );
        }
        changed
    }

    /// What the player made of this cell.
    fn edit(&self, [x, y, z]: [i32; 3]) -> Option<Block> {
        let (pos, [lx, ly, lz]) = Self::split(x, y, z);
        self.chunk_edits(pos)?.get(&(Chunk::index(lx, ly, lz) as u16)).copied()
    }

    pub fn is_changed(&self, cell: [i32; 3]) -> bool {
        self.edit(cell).is_some()
    }

    /// Columns of blocks that were changed above the water, where trees may have been.
    pub fn changed_columns(&self) -> HashSet<[i32; 2]> {
        let chunks = self.edits.get(&self.generator.world).into_iter().flatten();
        let cells = chunks.filter(|(pos, _)| pos.y >= 0).flat_map(|(pos, edits)| {
            let [ox, _, oz] = pos.origin();
            edits.keys().map(move |&i| {
                let [x, _, z] = Chunk::local(i as usize);
                [ox + x as i32, oz + z as i32]
            })
        });
        cells.collect()
    }

    /// The leaves left of the tree in this column if nothing of its trunk remains; the thick trunk of a giant
    /// only has to be cut through at one height. Those that other
    /// trees hold too stay, and so do leaves that somebody placed. Needs no loaded chunks.
    pub fn loose_leaves(&self, [x, z]: [i32; 2]) -> Vec<[i32; 3]> {
        const R: i32 = 2 * TREE_RADIUS;
        let grown = |[x, y, z]: [i32; 3]| self.generator.block(x, y, z);
        let stands = |t: &Tree| {
            let [x, y, z] = t.foot;
            let wide = t.thick();
            if wide > 0 {
                let across = (-wide..=wide).flat_map(|a| (-wide..=wide).map(move |b| [x + a, z + b]));
                let whole =
                    |y: i32| across.clone().any(|[x, z]| self.edit([x, y, z]).is_none_or(Block::is_log));
                return (y..y + t.trunk).all(whole);
            }
            let mut trunk = (y..y + t.trunk).map(|y| [x, y, z]);
            trunk.any(|c| self.edit(c).unwrap_or_else(|| grown(c)).is_log())
        };
        let trees = self.generator.trees([x, x], [z, z]);
        let here = |t: &&Tree| {
            (t.foot[0] - x).abs().max((t.foot[2] - z).abs()) <= t.thick() && t.leaves().next().is_some()
        };
        let Some(tree) = trees.iter().find(here).filter(|t| !stands(t)) else { return Vec::new() };
        let mut others = self.generator.trees([x - R, x + R], [z - R, z + R]);
        others.retain(|t| stands(t));
        tree.leaves()
            .filter(|&c| self.edit(c).is_none())
            .filter(|&[x, y, z]| !others.iter().any(|t| t.block(x, y, z).is_some()))
            .filter(|&c| grown(c).is_leaves())
            .collect()
    }

    /// Block at a world position; `None` outside the loaded columns. Below the world is bedrock.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        if y < BEDROCK_Y {
            return Some(Block::Bedrock);
        }
        let (pos, [lx, ly, lz]) = Self::split(x, y, z);
        match self.chunks.get(&pos) {
            Some(c) => Some(c.get(lx, ly, lz)),
            // Stone stands for whatever rock is there; digging next to it builds the real chunk.
            None => {
                let low = *self.columns.get(&[pos.x, pos.z])?;
                Some(if pos.y < low { Block::Stone } else { Block::Air })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with(columns: &[[i32; 2]]) -> World {
        let mut w = World::new(Generator::new(4, 0));
        for &c in columns {
            w.load(c);
        }
        w
    }

    /// A river column whose west neighbour is land: (x of the water, z).
    fn shore_line(g: &Generator) -> [i32; 2] {
        (0..2000).map(|x| [x, 5]).find(|&[x, z]| g.shore(x, z) < 0.0 && g.shore(x - 1, z) >= 0.0).unwrap()
    }

    #[test]
    fn negative_coordinates_map_to_the_right_chunk() {
        assert_eq!(World::split(-1, 0, 31), (ChunkPos::new(-1, 0, 0), [31, 0, 31]));
        assert_eq!(World::split(32, -33, 0), (ChunkPos::new(1, -2, 0), [0, 31, 0]));
    }

    #[test]
    fn lookup_and_heights() {
        let mut w = world_with(&[[0, 0]]);
        assert_eq!(w.block(40, 0, 0), None);
        assert_eq!(w.block(3, -500, 3), Some(Block::Bedrock));
        assert_eq!(w.block(3, 150, 3), Some(Block::Air));
        assert!(w.block(3, -60, 3).unwrap().is_solid());
        assert!(!w.set(40, 0, 0, Block::Dirt));
        assert!(!w.set(3, 400, 3, Block::Dirt));
        assert!(w.set(3, 150, 3, Block::Dirt));
        assert_eq!(w.block(3, 150, 3), Some(Block::Dirt));
        // The gap between the ground and that high block stays air.
        assert_eq!(w.block(3, 126, 3), Some(Block::Air));
    }

    #[test]
    fn edits_survive_unloading() {
        let mut w = world_with(&[[2, -1]]);
        assert!(w.set(70, -50, -9, Block::Snow));
        w.unload([2, -1]);
        assert_eq!(w.block(70, -50, -9), None);
        w.load([2, -1]);
        assert_eq!(w.block(70, -50, -9), Some(Block::Snow));
    }

    #[test]
    fn worlds_keep_their_own_changes_and_built_up_water_blocks_passage() {
        let mut w = world_with(&[]);
        let [x, z] = shore_line(&w.generator);
        let (x, column) = (x + 8, [(x + 8).div_euclid(32), 0]);
        w.load(column);
        assert!(w.is_clear_in(0, x, z));
        assert!(w.set(x, 0, z, Block::Wood));
        w.enter(1);
        w.load(column);
        assert_eq!(w.block(x, 0, z), Some(Block::Air));
        assert_eq!(w.block(x, -1, z), Some(Block::Water));
        assert!(!w.is_clear_in(0, x, z) && w.is_clear_in(2, x, z));
        w.enter(0);
        w.load(column);
        assert_eq!(w.block(x, 0, z), Some(Block::Wood));
    }

    #[test]
    fn finds_the_workbench() {
        let mut w = world_with(&[[0, 0]]);
        assert!(w.set(5, 100, 6, Block::Workbench) && w.set(5, 101, 6, Block::Stone));
        let models: Vec<_> = w.models(ChunkPos::new(0, 3, 0)).collect();
        assert_eq!(models, [([5, 4, 6], Block::Workbench)]);
        assert!(w.has_roof([5.5, 99.0, 6.5]) && !w.has_roof([6.5, 99.0, 6.5]));
        assert!(w.is_near([8.5, 99.0, 6.5], Block::Workbench, 3));
        assert!(!w.is_near([9.5, 99.0, 6.5], Block::Workbench, 3));
    }

    #[test]
    fn picked_berries_grow_again_in_every_world() {
        let mut w = world_with(&[[0, 0]]);
        w.set(5, 100, 6, Block::PickedBush);
        w.set(7, 100, 6, Block::WheatSprout);
        w.edits.entry(7).or_default().entry(ChunkPos::new(0, 3, 0)).or_default().insert(9, Block::PickedBush);
        w.edits
            .entry(-1)
            .or_default()
            .entry(ChunkPos::new(0, 3, 0))
            .or_default()
            .insert(9, Block::PickedApples);
        assert_eq!(w.regrow().len(), 2);
        assert_eq!(w.block(7, 100, 6), Some(Block::WheatGreen));
        w.regrow();
        assert_eq!(w.block(7, 100, 6), Some(Block::Wheat));
        assert_eq!(w.edits[&-1][&ChunkPos::new(0, 3, 0)][&9], Block::PickedApples, "not without a sky tree");
        assert_eq!(w.block(5, 100, 6), Some(Block::BerryBush));
        assert_eq!(w.edits[&7][&ChunkPos::new(0, 3, 0)][&9], Block::BerryBush);
    }

    #[test]
    fn a_sapling_becomes_an_apple_tree_where_there_is_room() {
        let around: Vec<_> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| [x, z])).collect();
        let mut w = world_with(&around);
        for x in [5, 20] {
            w.set(x, 99, 6, Block::Dirt);
            w.set(x, 100, 6, Block::Sapling);
        }
        w.set(20, 102, 6, Block::Planks);
        let can = |w: &World, x, plant| w.can_grow([x, 100, 6], plant).is_ok();
        assert!(can(&w, 5, Block::Sapling) && !can(&w, 6, Block::Sapling) && !can(&w, 5, Block::Wheat));
        // A field and back again, but not under a plant.
        w.set(9, 99, 6, Block::Dirt);
        assert!(w.rake([5, 99, 6]).is_err() && w.rake([9, 99, 6]).is_ok());
        assert!(can(&w, 9, Block::Wheat) && !can(&w, 9, Block::Sapling));
        assert!(w.rake([9, 99, 6]).is_ok() && w.block(9, 99, 6) == Some(Block::Grass));
        assert!(w.regrow().len() > 20);
        assert_eq!([5, 20].map(|x| w.block(x, 100, 6)), [Some(Block::Wood), Some(Block::Sapling)]);
        let apples = w.placed_in(0, Block::AppleLeaves);
        assert!(apples.len() > 4 && apples.iter().any(|c| c[1] < 104), "{apples:?}");
    }

    #[test]
    fn grass_creeps_over_bare_earth_under_the_sky() {
        let mut w = world_with(&[[0, 0]]);
        // A row of earth with grass at one end, high above the land.
        for x in 2..14 {
            w.set(x, 100, 6, Block::Dirt);
        }
        w.set(1, 101, 6, Block::MossGrass);
        w.set(5, 101, 6, Block::BerryBush);
        w.set(6, 110, 6, Block::Leaves);
        w.set(9, 110, 6, Block::Stone);
        // No grass beside it.
        w.set(4, 100, 12, Block::Dirt);
        let changes = w.changes;
        let green = |w: &World| (2..14).filter(|&x| w.block(x, 100, 6) == Some(Block::MossGrass)).count();
        for turn in 0..600 {
            w.spread_grass(turn);
        }
        assert!(green(&w) < 7, "takes its time");
        for turn in 600..20_000 {
            w.spread_grass(turn);
        }
        assert_eq!(green(&w), 7, "up to the roof");
        assert_eq!(w.block(9, 100, 6), Some(Block::Dirt));
        assert_eq!(w.block(4, 100, 12), Some(Block::Dirt));
        assert_eq!(w.changes, changes);
    }

    #[test]
    fn a_dug_meadow_closes_again() {
        let mut w = world_with(&[[0, 0]]);
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            w.set(x, 99, z, Block::Dirt);
            w.set(x, 100, z, Block::Grass);
        }
        // As if all this were natural land.
        w.edits.clear();
        w.set(8, 100, 8, Block::Air);
        assert!((0..20_000).any(|turn| w.spread_grass(turn) == [[8, 99, 8]]));
        assert_eq!(w.block(8, 99, 8), Some(Block::Grass));
    }

    #[test]
    fn a_bed_knows_its_other_half() {
        let mut w = world_with(&[[0, 0]]);
        w.set(5, 100, 6, Block::BedHead);
        w.set(5, 100, 7, Block::BedFoot);
        assert_eq!(w.bed_partner([5, 100, 6]), Some([5, 100, 7]));
        assert_eq!(w.bed_partner([5, 100, 7]), Some([5, 100, 6]));
        assert_eq!(w.bed_partner([5, 101, 7]), None);
    }

    #[test]
    fn landing_is_dry_ground() {
        let mut w = world_with(&[]);
        let [x, z] = shore_line(&w.generator);
        for d in -1..=1 {
            w.load([x.div_euclid(32) + d, 0]);
        }
        let [lx, ly, lz] = w.landing([x as f32 + 1.0, z as f32], 5.0).unwrap();
        let below = w.block(lx.floor() as i32, ly as i32 - 1, lz.floor() as i32).unwrap();
        assert!(below.is_solid() && lx < x as f32 + 1.0);
    }

    #[test]
    fn a_crown_is_loose_when_the_whole_trunk_is_gone() {
        let mut w = world_with(&[]);
        // In a forest, where crowns touch.
        let trees = w.generator.trees([0, 200], [0, 200]);
        let mut shared = 0;
        for tree in trees.iter().filter(|t| t.leaves().next().is_some()).take(60) {
            let [x, y, z] = tree.foot;
            assert!(w.loose_leaves([x, z]).is_empty(), "stands");
            let all: Vec<_> = tree.leaves().collect();
            w.furnish(0, [(all[0], Block::Leaves)]);
            for up in 0..tree.trunk {
                // The crown of a neighbour may have taken the place of the upper trunk.
                let wood = (up..tree.trunk).any(|up| w.generator.block(x, y + up, z) == Block::Wood);
                assert!(!wood || w.loose_leaves([x, z]).is_empty(), "{up} of {} blocks gone", tree.trunk);
                w.furnish(0, [([x, y + up, z], Block::Air)]);
            }
            let loose = w.loose_leaves([x, z]);
            assert!(!loose.contains(&all[0]), "placed by the player");
            assert!(loose.iter().all(|&[x, y, z]| w.generator.block(x, y, z).is_leaves()));
            shared += (loose.len() + 1 < all.len()) as u32;
            assert!(w.changed_columns().contains(&[x, z]));
            w.furnish(0, loose.into_iter().map(|c| (c, Block::Air)));
            assert!(w.loose_leaves([x, z]).is_empty(), "all down");
        }
        assert!(shared > 3, "neighbours hold some: {shared}");
    }

    #[test]
    fn a_giant_loses_its_crown_when_it_is_cut_through() {
        let mut w = World::new(Generator::new(731, 4));
        let giant = |t: &Tree| t.thick() > 0;
        let [x, y, z] = w.generator.trees([600, 700], [540, 640]).into_iter().find(giant).unwrap().foot;
        let trunk: Vec<_> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| [x + a, y + 1, z + b])).collect();
        w.furnish(4, trunk[1..].iter().map(|&c| (c, Block::Air)));
        assert!(w.loose_leaves([x, z]).is_empty(), "one block holds it");
        w.furnish(4, [(trunk[0], Block::Air)]);
        // Whichever block was the last one.
        assert!(w.loose_leaves([x + 1, z - 1]).len() > 100);
        assert_eq!(w.loose_leaves([x, z]).len(), w.loose_leaves([x + 1, z - 1]).len());
    }

    #[test]
    fn water_flows_into_holes_next_to_it() {
        let g = Generator::new(4, 0);
        let [x, z] = shore_line(&g);
        let near: Vec<_> = (-1..=1).map(|d| [x.div_euclid(32) + d, 0]).collect();
        let mut w = world_with(&near);
        assert_eq!(w.block(x, -1, z), Some(Block::Water));
        // A dry pit two blocks inland stays dry until the wall to the river goes.
        assert_eq!(w.dig([x - 2, -1, z]).len(), 1);
        assert_eq!(w.block(x - 2, -1, z), Some(Block::Air));
        assert_eq!(w.dig([x - 1, -1, z]).len(), 3);
        assert_eq!(w.block(x - 1, -1, z), Some(Block::Water));
        assert_eq!(w.block(x - 2, -1, z), Some(Block::Water));
    }
}
