//! Old buildings in the first world below home (user wish 2026-12-30): a fortress in the snow, a tomb in the desert and
//! a temple in the mire keep one seal each, and the three open the gate in the mountains. They follow from the seed like
//! the land, so only what the player changes is saved. The chambers of nightstone cannot be broken.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::creatures::Kind;
use crate::generate::{Biome, Generator};
use crate::knut;
use crate::noise::hash2;
use crate::residents::Who;
use crate::store::ChunkEdits;
use crate::{Block, Chunk, ChunkPos, World};
use Block::*;

/// All but the mine and the cave stand in this world.
pub const RUINS_WORLD: i32 = -1;
/// Here Lumm waits in the mine.
pub const MINE_WORLD: i32 = -2;
/// And here Fenn hides in the painted cave.
pub const CAVE_WORLD: i32 = -3;
/// Here Ilk hums in the ice.
pub const HALL_WORLD: i32 = -4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Fortress,
    Tomb,
    Temple,
    Gate,
    Mine,
    Cave,
    Crater,
    Hall,
    /// Korbin's house, and what he looks for (`korbin.rs`).
    Den,
    Grain,
    Carrots,
    /// The same place as the house, in world -1 (`hunt.rs`).
    Burrow,
    /// The ships of Knut Ballast above and below, in the same place on a bank (`knut.rs`).
    Keel,
    Hoard,
}

/// Drawn on a boulder that shows the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    /// Points along x or z, forwards or back.
    Arrow([i32; 2]),
    /// Of the siblings, where they came to the river.
    Hands,
}

/// What Fenn painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picture {
    /// The landmark to go to next (number in `Ruin::landmark`, one more is the cave), and how far to the side it lies.
    Way(usize, f32),
    /// A door with this many hands. Only one is real.
    Door(usize),
    /// Faded; the player paints them again (bits in `Story::painted`).
    Memory(usize),
    /// Nimm and the siblings run from those who eat the sky.
    Flight,
    /// Their hands, large, beside the way in.
    Four,
    /// Where it goes on: a hammer in a star.
    Star,
    /// Splashes along the walls, seen once all the memories are bright again. Half as long as this.
    Glow(i32),
}

/// A picture on a wall.
#[derive(Clone, Copy, Debug)]
pub struct Canvas {
    /// Block of the wall behind its middle.
    pub cell: [i32; 3],
    /// Where the wall looks to, along x or z.
    pub face: [i32; 2],
    pub picture: Picture,
}

impl Canvas {
    /// Whether this block of the wall is behind it.
    fn covers(&self, [x, y, z]: [i32; 3]) -> bool {
        let [cx, cy, cz] = self.cell;
        let along = if self.face[0] != 0 { (x - cx, z - cz) } else { (z - cz, x - cx) };
        along.0 == 0 && along.1.abs() <= 1 && (y - cy).abs() <= 1
    }
}

/// So many hands are on the real door: Nimm, Lumm, Fenn and Ilk.
pub const HANDS: usize = 4;
pub const MEMORIES: usize = 3;
const LANDMARKS: usize = 5;

impl Site {
    /// The ones with seals first, in the order of the bits in `Story::seals`.
    pub const ALL: [Site; 14] = [
        Site::Fortress,
        Site::Tomb,
        Site::Temple,
        Site::Gate,
        Site::Mine,
        Site::Cave,
        Site::Crater,
        Site::Hall,
        Site::Den,
        Site::Grain,
        Site::Carrots,
        Site::Burrow,
        Site::Keel,
        Site::Hoard,
    ];

    pub fn world(self) -> i32 {
        match self {
            Site::Mine => MINE_WORLD,
            Site::Cave | Site::Crater => CAVE_WORLD,
            Site::Hall => HALL_WORLD,
            Site::Den | Site::Keel => 0,
            Site::Grain => 1,
            Site::Carrots => 3,
            _ => RUINS_WORLD,
        }
    }

    fn biome(self) -> Biome {
        match self {
            Site::Fortress => Biome::Snow,
            Site::Tomb => Biome::Desert,
            Site::Temple | Site::Burrow => Biome::Mire,
            Site::Gate | Site::Mine => Biome::Mountains,
            Site::Cave | Site::Crater | Site::Hall => Biome::Ice,
            Site::Den => Biome::Forest,
            // Looked for in `knut.rs`.
            Site::Keel | Site::Hoard => Biome::Lowland,
            Site::Grain => Biome::Steppe,
            Site::Carrots => Biome::Lavender,
        }
    }

    /// Not closer to the middle of the world than this.
    fn far(self) -> f32 {
        match self {
            Site::Gate => 500.0,
            Site::Den => 170.0,
            Site::Grain | Site::Carrots => 0.0,
            _ => 300.0,
        }
    }

    /// Level ground around the middle, and how far the land bends towards it.
    fn room(self) -> [f32; 2] {
        match self {
            Site::Fortress => [29.0, 42.0],
            Site::Tomb => [26.0, 40.0],
            Site::Temple => [33.0, 44.0],
            Site::Gate | Site::Mine | Site::Cave | Site::Hall => [30.0, 44.0],
            Site::Crater => [22.0, 36.0],
            Site::Den | Site::Burrow => [6.0, 12.0],
            Site::Keel | Site::Hoard => [8.0, 13.0],
            Site::Grain | Site::Carrots => [7.0, 13.0],
        }
    }

    /// Where it is for this seed. The height is that of the ground, or of the water around the temple.
    pub fn place(self, seed: u64) -> [i32; 3] {
        if matches!(self, Site::Keel | Site::Hoard) {
            return knut::place(seed, self.world());
        }
        const SEARCHED: usize = Site::Keel as usize;
        // Looking for them takes a moment, and the log book asks often.
        static FOUND: Mutex<Vec<(u64, [[i32; 3]; SEARCHED])>> = Mutex::new(Vec::new());
        let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
        let places = match found.iter().find(|f| f.0 == seed) {
            Some((_, places)) => *places,
            None => {
                let worlds = [RUINS_WORLD, MINE_WORLD, CAVE_WORLD, HALL_WORLD, 0, 1, 3]
                    .map(|w| Generator::new(seed, w));
                let mut places: Vec<[i32; 3]> = Vec::new();
                for site in Site::ALL.into_iter().take(SEARCHED) {
                    let g = worlds.iter().find(|g| g.world == site.world()).unwrap();
                    if site == Site::Burrow {
                        let [x, _, z] = places[Site::Den as usize];
                        places.push([x, g.height(x, z), z]);
                        continue;
                    }
                    // A world without such a land has it somewhere else: nobody gets stuck.
                    let place = find(g, site, true, &places).or_else(|| find(g, site, false, &places));
                    places.push(place.unwrap_or([900 * (places.len() as i32 + 1), 5, 0]));
                }
                let places = std::array::from_fn(|i| places[i]);
                found.push((seed, places));
                places
            }
        };
        places[self as usize]
    }
}

/// The closest gentle place away from the rivers, in the right land or in any.
fn find(g: &Generator, site: Site, right: bool, others: &[[i32; 3]]) -> Option<[i32; 3]> {
    const WIDE: i32 = 96;
    let temple = site == Site::Temple;
    let ground = |x: i32, z: i32| {
        let c = g.column(x, z);
        let fits = if right { c.biome == site.biome() } else { c.biome != Biome::River };
        (fits && c.shore > 34.0).then_some(c)
    };
    let heights = if temple { 0..=7 } else { 3..=40 };
    let fits = |&[x, z]: &[i32; 2]| {
        let Some(c) = ground(x, z).filter(|c| c.shore < 220.0 && heights.contains(&c.height)) else {
            return false;
        };
        let near = |[ox, _, oz]: &[i32; 3]| ((x - ox) as f32).hypot((z - oz) as f32) < 200.0;
        if others.iter().any(near) || (x as f32).hypot(z as f32) < site.far() {
            return false;
        }
        let around =
            [[26, 0], [-26, 0], [0, 26], [0, -26], [0, -44], [22, 22], [-22, 22], [22, -22], [-22, -22]];
        let level = if matches!(site, Site::Gate | Site::Mine | Site::Cave | Site::Hall) { 12 } else { 7 };
        around
            .iter()
            .all(|[dx, dz]| ground(x + dx, z + dz).is_some_and(|n| (n.height - c.height).abs() <= level))
    };
    let rings = (1..48i32).flat_map(|r| {
        let side = (-r..r).flat_map(move |a| [[a, -r], [r, a], [-a, r], [-r, -a]]);
        side.map(|[x, z]| [x * WIDE, z * WIDE])
    });
    let land = rings.filter(|&[x, z]| g.column(x, z).biome == site.biome() || !right);
    let mut close =
        land.flat_map(|[x, z]| (0..36).map(move |i| [x + (i % 6) * 16 - 40, z + (i / 6) * 16 - 40]));
    let [x, z] = close.find(fits)?;
    Some([x, if temple { -1 } else { g.height(x, z) }, z])
}

/// The bank where the player comes to the river, the same in every world.
pub fn bank(g: &Generator) -> [i32; 2] {
    let [x, z] = Generator::new(g.seed, 0).start();
    let mut near = (0..60).flat_map(|r| [[x, z + 14 + r], [x + r, z + 14], [x - r, z + 14]]);
    near.find(|&[x, z]| (2.5..6.0).contains(&g.shore(x, z))).unwrap_or([x, z])
}

/// One of the buildings: its blocks, and who guards it.
pub struct Ruin {
    pub site: Site,
    pub at: [i32; 3],
    pub blocks: HashMap<ChunkPos, ChunkEdits>,
    pub guards: Vec<([i32; 3], Kind)>,
    /// The upper stones of the boulders with signs.
    pub signs: Vec<([i32; 3], Sign)>,
    /// From one end to the other, on this floor.
    pub rails: Vec<[[i32; 3]; 2]>,
    /// The load of a wagon that stands on them.
    pub wagon: Option<[i32; 3]>,
    /// Middle of the wheel in the winding tower, and how long its rope is.
    pub wheel: Option<([i32; 3], i32)>,
    pub pictures: Vec<Canvas>,
    /// The closed chamber, from corner to corner.
    pub vault: Option<[[i32; 3]; 2]>,
    /// The stone that the star hammer sticks in.
    pub hammer: Option<[i32; 3]>,
    /// What the singing crystals float above, from left to right, and the wall that breaks at the end of the song.
    pub crystals: Vec<[i32; 3]>,
    pub wall: Option<[[i32; 3]; 2]>,
}

/// In the mine: where Lumm is stuck, in the cave: where Fenn hides, in the hall: where Ilk sings, and the bench at the camp outside (from their place).
const STUCK: [i32; 3] = [-23, -13, -32];
const HIDDEN: [i32; 3] = [-32, -13, -37];
const SINGING: [i32; 3] = [0, 4, -33];
const BENCH: [i32; 3] = [-9, 1, 13];

/// Cells of the door behind the gate, from its place: an arch.
fn door() -> impl Iterator<Item = [i32; 3]> {
    (1..=9).rev().flat_map(|y| (-3i32..=3).map(move |x| [x, y, -3])).filter(|&[x, y, _]| is_arch(x, y))
}

fn is_arch(x: i32, y: i32) -> bool {
    x.abs() <= 3 && y <= 6 || (x as f32).hypot(y as f32 - 6.0) < 3.6
}

/// The second, darker stone of a building takes the place of its main one at plinths, corners, bands and frames
/// (user wish 2026-12-30: one colour is dull, mixed at random is restless).
fn trimmed(site: Site, [x, y, z]: [i32; 3], block: Block) -> Block {
    let ax = x.abs();
    let (second, here) = match (site, block) {
        // Not in what fell from the broken tower.
        (Site::Fortress, Ashlar) if ax <= 25 && (z <= 25 || y == 0) => {
            let keep = ax <= 10 && (-18..=-2).contains(&z);
            let frame = ax == 5 && z == -4 || ax == 8 && z % 5 == 0;
            let door = z == -4 && (ax == 2 && y <= 5 || ax < 2 && y == 5);
            let arch = z >= 19 && ax <= 3 && y <= 7;
            let corner = keep && (ax == 10 || z == -18 || z == -2) && y % 4 < 2;
            let bands = if keep { [8, 17] } else { [9, 15] };
            let paving = y == 0 && (ax == 2 || (z - 6).abs() == 2 && ax > 2 || z > 20 && ax == 3);
            let window = keep && frame && matches!(y, 3 | 6 | 10 | 14);
            (
                Darkstone,
                matches!(y, 1 | 2) || bands.contains(&y) || window || door || arch || corner || paving,
            )
        }
        (Site::Gate, Ashlar) => (Darkstone, z > 5 && (matches!(y, 1 | 10) || y == 0 && ax == 3)),
        (Site::Tomb, Sunstone) => {
            let hall = z <= -12 && (matches!(y, -19 | -18 | -14) || y == -20 && ax == 7);
            let way = (9..=17).contains(&z) && ax <= 6 && (y == 1 || ax == 6 && z == 17 && y % 2 == 0);
            (Redstone, y == 1 || hall || way || z == 27 && y == 3)
        }
        (Site::Temple, Mossstone) => {
            let edge = y == 1 && (ax == 11 || z == -17 || z == 9);
            let column = ax >= 9 && (y == 2 || y == 9 || y == 10) || ax == 5 && z == 7 && matches!(y, 2 | 9);
            let house = ax <= 6 && (-15..=2).contains(&z) && y > 1;
            let corner = ax == 6 && (z == 2 || z == -15);
            let door = z == 2 && (ax == 2 && y <= 7 || ax < 2 && y == 7);
            let pool = y == 1 && ax <= 4 && (-10..=-3).contains(&z);
            let below = matches!(y, -12 | -5) || y < -3 && ax == 6 && y % 3 == 0;
            (Darkstone, edge || column || house && (corner || door || matches!(y, 2 | 8)) || pool || below)
        }
        _ => return block,
    };
    if here { second } else { block }
}

/// Where the seals go, in the order of `Site::ALL`: the middle of a hollow of three by three.
const SOCKETS: [[i32; 3]; 3] = [[-8, 8, -3], [0, 14, -3], [8, 8, -3]];
pub const SEALS: [Block; 3] = [SealFrost, SealSun, SealFlood];

impl Ruin {
    pub fn new(g: &Generator, site: Site) -> Self {
        let at = site.place(g.seed);
        let mut ruin = Self {
            site,
            at,
            blocks: HashMap::new(),
            guards: Vec::new(),
            signs: Vec::new(),
            rails: Vec::new(),
            wagon: None,
            wheel: None,
            pictures: Vec::new(),
            vault: None,
            hammer: None,
            crystals: Vec::new(),
            wall: None,
        };
        ruin.level(g);
        match site {
            Site::Fortress => ruin.fortress(),
            Site::Tomb => ruin.tomb(),
            Site::Temple => ruin.temple(),
            Site::Gate => {
                ruin.gate();
                ruin.hands(g);
            }
            Site::Mine => {
                ruin.mine();
                ruin.arrows(g);
            }
            Site::Crater => ruin.crater(),
            Site::Den | Site::Burrow | Site::Keel | Site::Hoard => {}
            Site::Grain => ruin.sow(Wheat, 6, 0.4),
            Site::Carrots => ruin.sow(Carrots, 3, 0.5),
            Site::Hall => ruin.hall(),
            Site::Cave => {
                ruin.cave();
                ruin.landmarks(g);
            }
        }
        ruin
    }

    /// Whether this place belongs to it.
    pub fn covers(&self, [x, z]: [f32; 2]) -> bool {
        let far = (self.at[0] as f32 + 0.5 - x).hypot(self.at[2] as f32 + 0.5 - z);
        far < self.site.room()[1]
    }

    fn cell(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        [self.at[0] + x, self.at[1] + y, self.at[2] + z]
    }

    fn put(&mut self, at: [i32; 3], block: Block) {
        let block = trimmed(self.site, at, block);
        let [x, y, z] = self.cell(at);
        let (pos, [x, y, z]) = World::split(x, y, z);
        self.blocks.entry(pos).or_default().insert(Chunk::index(x, y, z) as u16, block);
    }

    /// All cells from one corner to the other, where the function gives a block.
    fn fill(&mut self, a: [i32; 3], b: [i32; 3], block: impl Fn(i32, i32, i32) -> Option<Block>) {
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                for x in a[0]..=b[0] {
                    if let Some(block) = block(x, y, z) {
                        self.put([x, y, z], block);
                    }
                }
            }
        }
    }

    fn solid(&mut self, a: [i32; 3], b: [i32; 3], block: Block) {
        self.fill(a, b, |_, _, _| Some(block));
    }

    /// A standing cylinder; the function also gets the distance from its middle.
    fn round(
        &mut self,
        [cx, cz]: [i32; 2],
        r: f32,
        [y0, y1]: [i32; 2],
        block: impl Fn(i32, i32, i32, f32) -> Option<Block>,
    ) {
        let n = r as i32 + 1;
        self.fill([cx - n, y0, cz - n], [cx + n, y1, cz + n], |x, y, z| {
            let d = ((x - cx) as f32).hypot((z - cz) as f32);
            if d <= r { block(x, y, z, d) } else { None }
        });
    }

    fn all(&mut self, cells: &[[i32; 3]], block: Block) {
        cells.iter().for_each(|&c| self.put(c, block));
    }

    /// Takes the trees away around a point.
    fn clear(&mut self, g: &Generator, [cx, cz]: [i32; 2], far: f32) {
        let [ox, base, oz] = self.at;
        let r = far as i32;
        for tree in g.trees([cx - r, cx + r], [cz - r, cz + r]) {
            let [x, y, z] = tree.foot;
            if ((x - cx) as f32).hypot((z - cz) as f32) < far {
                for [x, y, z] in (y..y + tree.trunk).map(|y| [x, y, z]).chain(tree.leaves()) {
                    self.put([x - ox, y - base, z - oz], Air);
                }
            }
        }
    }

    /// Bends the land to level ground around the place, and takes its trees away.
    fn level(&mut self, g: &Generator) {
        let [inner, outer] = self.site.room();
        let [ox, base, oz] = self.at;
        self.clear(g, [ox, oz], outer);
        let r = outer as i32;
        let far = |x: i32, z: i32| ((x - ox) as f32).hypot((z - oz) as f32);
        // The temple stands in a pond: its bank is a little higher.
        let floor = if self.site == Site::Temple { base + 1 } else { base };
        for (dx, dz) in (-r..=r).flat_map(|z| (-r..=r).map(move |x| (x, z))) {
            let (x, z) = (ox + dx, oz + dz);
            let t = ((far(x, z) - inner) / (outer - inner)).clamp(0.0, 1.0);
            if t >= 1.0 {
                continue;
            }
            let t = t * t * (3.0 - 2.0 * t);
            let c = g.column(x, z);
            let top = (floor as f32 + (c.height - floor) as f32 * t).round() as i32;
            let (skin, soil) = g.surface(x, z, &c);
            for y in top - 4..=top.max(c.height) {
                let block = match y - top {
                    1.. => Air,
                    0 => skin,
                    _ => soil,
                };
                self.put([dx, y - base, dz], block);
            }
        }
    }

    /// Wild plants in a circle on this part of its places (`korbin.rs`).
    fn sow(&mut self, plant: Block, r: i32, part: f32) {
        self.fill([-r, 1, -r], [r, 1, r], |x, _, z| {
            (x * x + z * z <= r * r && hash2(0x6B, x, z) < part).then_some(plant)
        });
    }

    /// A chamber of nightstone with a way in at its front (+z), and the seal on a stone inside. `low` is the corner of the
    /// walls, three cells deep behind the front.
    fn shrine(&mut self, [x, y, z]: [i32; 3], seal: Block, inside: Block) {
        self.solid([x - 3, y - 1, z - 5], [x + 3, y + 5, z], Nightstone);
        self.solid([x - 2, y, z - 4], [x + 2, y + 3, z - 1], inside);
        self.fill([x - 2, y, z], [x + 2, y + 3, z], |i, j, _| {
            let way = (i - x).abs() < 2 && j < y + 3;
            Some(if way { inside } else { Runestone })
        });
        self.put([x, y, z - 3], Runestone);
        self.put([x, y + 1, z - 3], seal);
    }

    /// A closed one with treasure along its walls, for whoever can break the stone. The signs are on its front (+z).
    fn vault(&mut self, [x, y, z]: [i32; 3], treasure: &[Block]) {
        self.solid([x - 3, y - 1, z - 4], [x + 3, y + 5, z], Nightstone);
        self.solid([x - 2, y, z - 3], [x + 2, y + 3, z - 1], Air);
        self.solid([x - 1, y, z], [x + 1, y + 2, z], Runestone);
        let places = [
            [0, 0, -3],
            [-1, 0, -3],
            [1, 0, -3],
            [-2, 0, -3],
            [2, 0, -3],
            [0, 1, -3],
            [-2, 0, -2],
            [2, 0, -2],
            [-2, 1, -3],
            [2, 1, -3],
        ];
        for (at, &block) in places.iter().zip(treasure) {
            self.put([x + at[0], y + at[1], z + at[2]], block);
        }
        self.all(&[[x - 2, y, z - 1], [x + 2, y, z - 1]], Glowcap);
        self.vault = Some([self.cell([x - 3, y - 1, z - 4]), self.cell([x + 3, y + 5, z])]);
    }

    fn fortress(&mut self) {
        const R: i32 = 20;
        // Yard: paved ways through the snow.
        self.fill([-R, 0, -R], [R, 0, R], |x, _, z| {
            Some(if x.abs() <= 2 || (z - 6).abs() <= 2 { Ashlar } else { Snow })
        });
        self.fill([-3, 0, R], [3, 0, R + 8], |_, _, _| Some(Ashlar));
        // Walls with a walk behind the battlements.
        self.fill([-R, 1, -R], [R, 10, R], |x, y, z| {
            let e = x.abs().max(z.abs());
            if e < R - 1 {
                return None;
            }
            if x.abs() <= 2 && z > 0 && y <= 6 - x.abs() / 2 {
                return Some(Air);
            }
            match y {
                10 if e < R || (x + z).rem_euclid(4) >= 2 => Some(Air),
                _ => Some(Ashlar),
            }
        });
        // Up to the walk.
        for i in 0..9 {
            self.solid([-18, 1, 9 - i], [-17, 1 + i, 9 - i], Ashlar);
        }
        for [cx, cz] in [[-R, -R], [R, -R], [-R, R], [R, R]] {
            let fallen = cx > 0 && cz > 0;
            self.round([cx, cz], 5.4, [1, 18], |x, y, z, d| {
                // One of them broke off, slanting to the outside.
                if fallen && y as f32 > 9.5 - 0.7 * ((x - cx) + (z - cz)) as f32 {
                    return Some(Air);
                }
                match y {
                    17.. => (d > 4.2 && y == 17 && (x + z).rem_euclid(2) == 0).then_some(Ashlar),
                    16 if d < 4.3 => Some(Planks),
                    _ if d < 3.4 => Some(if y == 9 { Planks } else { Air }),
                    7 | 8 | 12 | 13 if x == cx || z == cz => Some(Air),
                    _ => Some(Ashlar),
                }
            });
            // A way in from the yard, and onto the walk.
            let [ix, iz] = [-cx.signum(), -cz.signum()];
            for k in 2..=5 {
                self.solid([cx + ix * k, 1, cz + iz * k], [cx + ix * k, 3, cz + iz * k], Air);
                self.solid([cx + ix * k, 1, cz + iz * (k - 1)], [cx + ix * k, 3, cz + iz * (k - 1)], Air);
                self.solid([cx + ix * k, 10, cz + iz], [cx + ix * k, 12, cz + iz], Air);
                self.solid([cx + ix, 10, cz + iz * k], [cx + ix, 12, cz + iz * k], Air);
            }
            if fallen {
                // What fell lies outside, half in the snow.
                self.round([cx + 7, cz + 6], 6.0, [1, 4], |x, y, z, d| {
                    let high = 3.6 - 0.75 * d + 1.6 * hash2(5, x.div_euclid(2), z.div_euclid(2));
                    (y as f32 <= high).then_some(if y as f32 > high - 0.7 { Snow } else { Ashlar })
                });
                continue;
            }
            // Pointed roofs of slate, white on top.
            self.round([cx, cz], 6.4, [18, 26], |_, y, _, d| {
                let edge = 6.4 - (y - 18) as f32 * 0.78;
                (d <= edge).then_some(if y >= 22 || d > edge - 0.5 && y > 19 { Snow } else { Slate })
            });
        }
        // Gatehouse.
        for cx in [-5, 5] {
            self.round([cx, R], 2.9, [1, 14], |x, y, z, _| {
                Some(if y == 14 && (x + z) % 2 != 0 { Air } else { Ashlar })
            });
        }
        self.fill([-3, 7, R - 1], [3, 12, R], |x, y, _| {
            Some(if y == 12 && x % 2 != 0 { Air } else { Ashlar })
        });

        // The keep: hall below, the chamber of the seal above.
        self.fill([-8, 0, -16], [8, 20, -4], |x, y, z| {
            let e = (x.abs() - 8).max((z + 10).abs() - 6);
            let window =
                matches!(y, 4 | 5 | 11 | 12 | 13) && if x.abs() == 8 { z % 5 == 0 } else { x.abs() == 5 };
            Some(match y {
                0 => Ashlar,
                20 if e == 0 && (x + z).rem_euclid(4) < 2 => Ashlar,
                20 => Air,
                _ if e == 0 && z == -4 && x.abs() <= 1 && y <= 4 => Air,
                _ if e == 0 && window && z > -16 => Air,
                _ if e == 0 => Ashlar,
                8 | 17 => Planks,
                _ => Air,
            })
        });
        self.solid([-7, 18, -15], [7, 18, -5], Snow);
        for [x, z] in [[-9, -3], [9, -3], [-9, -17], [9, -17]] {
            self.solid([x - 1, 1, z - 1], [x + 1, 21, z + 1], Ashlar);
            self.solid([x, 22, z], [x, 23, z], Slate);
        }
        for z in [-12, -8] {
            for x in [-3, 3] {
                self.solid([x, 1, z], [x, 7, z], Ashlar);
            }
        }
        // Stairs along the western wall.
        for i in 0..8 {
            self.solid([-7, 1, -6 - i], [-6, 1 + i, -6 - i], Ashlar);
        }
        self.solid([-7, 8, -12], [-6, 8, -6], Air);
        self.vault([1, 1, -11], &[SilverOre; 10]);
        self.shrine([1, 9, -10], SealFrost, Air);
        self.all(&[[-3, 4, 22], [3, 4, 22], [-3, 4, -3], [3, 4, -3], [-1, 4, -7], [6, 11, -5]], Torch);
        self.put([0, 1, 6], Campfire);
        for at in [[4, 1, 13], [-9, 1, 6], [10, 1, 3], [5, 1, -7], [-3, 9, -7]] {
            self.guards.push((self.cell(at), Kind::Hooded));
        }
    }

    fn tomb(&mut self) {
        // Steps of a pyramid.
        for y in 1..=15 {
            let n = 18 - y;
            let band = if y % 5 == 0 { Redstone } else { Sunstone };
            self.solid([-n, y, -n - 2], [n, y, n - 2], band);
        }
        self.solid([-1, 16, -3], [1, 17, -1], Runestone);
        // The way in.
        self.fill([-6, 1, 9], [6, 9, 17], |x, y, z| {
            let open = x.abs() <= 1 && y <= 5 || x.abs() <= 3 && y <= 7 && z > 14;
            Some(if open {
                Air
            } else if y == 9 || y == 7 && z == 17 {
                Redstone
            } else {
                Sunstone
            })
        });
        // Obelisks, one broken, and a row of old columns.
        for (x, high) in [(-10, 13), (10, 7)] {
            self.solid([x - 1, 1, 20], [x + 1, 2, 22], Redstone);
            self.solid([x, 3, 21], [x, high, 21], Sunstone);
            if high > 9 {
                self.put([x, high, 21], Runestone);
            }
        }
        for (x, high) in [(-15, 4), (-8, 2), (7, 4), (14, 3)] {
            self.solid([x, 1, 27], [x, high, 27], Sunstone);
        }
        // A dune has buried one side.
        self.fill([5, 1, -20], [29, 9, 16], |x, y, z| {
            let q = 1.0 - ((x - 17) as f32 / 11.0).powi(2) - ((z + 2) as f32 / 18.0).powi(2);
            (y as f32 <= 9.0 * q).then_some(Sand)
        });
        // Stairs down into the dark, then the hall.
        const DEEP: i32 = -20;
        for i in 0..=20 {
            let (z, y) = (9 - i, -i);
            self.solid([-3, y - 2, z], [3, y + 6, z], Sunstone);
            self.solid([-1, y + 1, z], [1, y + 5, z], Air);
        }
        self.solid([-10, DEEP - 2, -44], [10, DEEP + 12, -12], Sunstone);
        self.solid([-8, DEEP + 1, -42], [8, DEEP + 9, -13], Air);
        self.solid([-1, DEEP + 1, -12], [1, DEEP + 5, -11], Air);
        self.fill([-8, DEEP, -42], [8, DEEP, -13], |x, _, _| {
            Some(if x.abs() <= 1 { Redstone } else { Sunstone })
        });
        for z in (-34..=-16).step_by(6) {
            for x in [-5, 5] {
                self.solid([x - 1, DEEP + 1, z - 1], [x + 1, DEEP + 1, z + 1], Redstone);
                self.solid([x, DEEP + 2, z], [x, DEEP + 8, z], Sunstone);
                self.solid([x - 1, DEEP + 9, z - 1], [x + 1, DEEP + 9, z + 1], Redstone);
            }
        }
        self.shrine([0, DEEP + 1, -38], SealSun, Air);
        self.vault([-6, DEEP + 1, -38], &[DiamondOre; 6]);
        self.all(&[[-1, 4, 16], [1, 4, 16], [1, -2, 5], [-1, -8, -1], [1, -14, -7]], Torch);
        let caps = [[-7, -15], [7, -20], [-7, -27], [7, -31], [3, -25], [-3, -18], [4, -36], [6, -40]];
        self.all(&caps.map(|[x, z]| [x, DEEP + 1, z]), Glowcap);
        // Away from the torches: they shun light.
        for [x, z] in [[2, -22], [-2, -28], [6, -31], [-7, -24], [2, -36]] {
            self.guards.push((self.cell([x, DEEP + 1, z]), Kind::Shade));
        }
    }

    fn temple(&mut self) {
        // The pond around it; y = 0 is its highest layer of water.
        self.fill([-34, -7, -34], [34, 1, 34], |x, y, z| {
            let uneven = 0.09 * (hash2(9, x.div_euclid(3), z.div_euclid(3)) - 0.5);
            let d = (x as f32 / 30.0).hypot(z as f32 / 31.0) + uneven;
            match y {
                _ if d >= 1.0 => None,
                1 => Some(Air),
                _ if y as f32 <= -6.5 + 5.0 * ((d - 0.75) * 4.0).max(0.0) => Some(Mud),
                _ => Some(Water),
            }
        });
        // The platform, with steps on one side.
        self.solid([-12, -12, -18], [12, 0, 10], Mossstone);
        self.solid([-11, 1, -17], [11, 1, 9], Mossstone);
        for i in 0..8 {
            self.solid([-4, -7, 10 + i], [4, 1 - i, 10 + i], Mossstone);
        }
        // A way of stones through the water.
        for (i, z) in (19..=31).step_by(3).enumerate() {
            let x = [0, 1, -1, 0, 1][i];
            self.solid([x - 1, -7, z], [x, 0, z + 1], Mossstone);
        }
        // Columns: some have fallen.
        for (i, z) in (-15..=7).step_by(4).enumerate() {
            for x in [-10, 10] {
                let high = if [1, 4, 8].contains(&(i * 2 + (x > 0) as usize)) { 3 + i as i32 % 3 } else { 9 };
                self.solid([x - 1, 2, z - 1], [x, 2, z], Mossstone);
                self.solid([x, 2, z], [x, high, z], Mossstone);
            }
        }
        for x in [-10, 10] {
            self.solid([x - 1, 10, -16], [x + 1, 10, -6], Mossstone);
        }
        self.solid([-11, 10, 6], [11, 11, 8], Mossstone);
        for i in 1..5 {
            self.solid([-11 + 2 * i, 11 + i, 6], [11 - 2 * i, 11 + i, 8], Mossstone);
        }
        for x in [-5, 5] {
            self.solid([x, 2, 7], [x, 9, 7], Mossstone);
        }
        // The house in the middle, a pool in its floor.
        self.fill([-6, 2, -15], [6, 9, 2], |x, y, z| {
            let wall = x.abs() == 6 || z == -15 || z == 2;
            let door = z == 2 && x.abs() <= 1 && y <= 6;
            // Light falls through the broken roof.
            let hole = y == 9 && (x as f32 - 2.0).hypot(z as f32 + 8.0) < 3.4;
            Some(if (wall || y == 9) && !door && !hole { Mossstone } else { Air })
        });
        self.solid([-3, 1, -9], [3, 1, -4], Air);
        self.solid([-3, -4, -9], [3, 0, -4], Water);
        // Below it the drowned chamber.
        self.solid([-10, -14, -17], [10, -3, 8], Mossstone);
        self.solid([-8, -12, -15], [8, -5, 6], Water);
        self.solid([-3, -4, -9], [3, -3, -4], Water);
        for z in [-10, -3, 4] {
            for x in [-6, 6] {
                self.solid([x, -12, z], [x, -5, z], Mossstone);
            }
        }
        self.shrine([0, -12, -10], SealFlood, Water);
        self.vault([5, -12, 0], &[StarOre; 3]);
        let caps = [[-3, 2, 5], [8, 2, 0], [-8, 2, -6], [4, 2, -2], [-4, 2, -11], [4, 2, -12], [8, 2, -12]];
        self.all(&caps, Glowcap);
        self.all(&[[-2, 5, 3], [2, 5, 3]], Torch);
        self.fill([-12, 5, -17], [12, 10, 9], |x, y, z| {
            // Climbing plants hang from the edges.
            let edge = x.abs() == 11 || z == 9;
            let long = 11 - (6.0 * hash2(12, x, z)) as i32;
            (edge && hash2(13, x, z) < 0.3 && y >= long && y < 11).then_some(GloomLeaves)
        });
        self.guards.push((self.cell([-1, -9, 0]), Kind::Spirit));
        self.guards.push((self.cell([-4, -9, 3]), Kind::Spirit));
        for at in [[-8, 2, 4], [8, 2, -8]] {
            self.guards.push((self.cell(at), Kind::Toad));
        }
    }

    /// The mountain that something is hewn into. Its front stands upright or leans back above the way in.
    fn mountain(&mut self, high: f32, slant: f32) {
        let site = self.site;
        self.fill([-34, 1, -34], [34, 38, 0], |x, y, z| {
            let rough =
                6.0 * hash2(21, x.div_euclid(5), z.div_euclid(5)) + 3.0 * hash2(22, x.div_euclid(2), z / 2);
            let [fx, fz] = [x.abs() as f32, (z + 10) as f32];
            let top = high - fx * fx * 0.028 - fz * fz * if z > -10 { 0.03 } else { 0.05 } + rough - 4.0;
            let back = slant * (y - 7).max(0) as f32 * (0.3 + 0.12 * rough);
            let side = (x.abs() - 15).max(0) as f32 * (0.2 + 0.05 * rough);
            (y as f32 <= top && (z as f32) < 1.0 - side - back).then_some(match site {
                Site::Cave | Site::Hall if y as f32 > top - 2.0 => Snow,
                Site::Cave | Site::Hall => Ice,
                _ => Stone,
            })
        });
    }

    /// A drift between two points on one floor, along x or z, five wide, with props of timber.
    fn drift(&mut self, a: [i32; 3], b: [i32; 3], rails: bool) {
        let along_x = a[2] == b[2];
        let [low, high] = [[a[0].min(b[0]), a[1], a[2].min(b[2])], [a[0].max(b[0]), a[1], a[2].max(b[2])]];
        // Rock around it, whatever the land is like there.
        let [wx, wz] = if along_x { [0, 1] } else { [1, 0] };
        self.solid(
            [low[0] - 3 * wx, low[1], low[2] - 3 * wz],
            [high[0] + 3 * wx, high[1] + 6, high[2] + 3 * wz],
            Stone,
        );
        self.fill(
            [low[0] - 2 * wx, low[1] + 1, low[2] - 2 * wz],
            [high[0] + 2 * wx, high[1] + 5, high[2] + 2 * wz],
            |x, y, z| {
                let (along, off) = if along_x { (x - low[0], z - low[2]) } else { (z - low[2], x - low[0]) };
                let y = y - low[1];
                let prop = along % 5 == 2;
                match y {
                    5 if prop => Some(Wood),
                    // The roof is a little arched.
                    5 if off.abs() == 2 => None,
                    _ if prop && off.abs() == 2 => Some(Wood),
                    _ => Some(Air),
                }
            },
        );
        if rails {
            self.rails.push([self.cell([a[0], a[1] + 1, a[2]]), self.cell([b[0], b[1] + 1, b[2]])]);
        }
    }

    /// Where Lumm and the siblings came down: an abandoned mine. Its last drift has fallen in.
    fn mine(&mut self) {
        const DEEP: i32 = -14;
        self.mountain(29.0, 0.7);
        // The way in, then down.
        self.drift([0, 0, -1], [0, 0, -11], true);
        self.solid([-2, 1, 0], [2, 4, 1], Air);
        for x in [-3, 3] {
            self.solid([x, 1, 0], [x, 5, 1], Wood);
        }
        self.solid([-4, 6, 0], [4, 6, 1], Wood);
        self.solid([-3, 5, 0], [3, 5, 0], Planks);
        for i in 0..=-DEEP {
            let z = -12 - i;
            self.solid([-3, -i - 1, z], [3, 6 - i, z], Stone);
            self.solid([-1, 1 - i, z], [1, 5 - i, z], Air);
            self.solid([-1, -i, z], [1, -i, z], Slate);
        }
        // A hall where most of the ore was, with a pillar of rock left standing.
        self.round([0, -36], 11.0, [DEEP - 1, DEEP + 10], |_, _, _, _| Some(Stone));
        self.round([0, -36], 10.0, [DEEP + 1, DEEP + 9], |x, y, z, d| {
            let rough = 1.6 * hash2(31, x.div_euclid(2), z.div_euclid(2));
            let roof = 8.5 - d * d * 0.045 - rough;
            let pillar = ((x - 5) as f32).hypot((z + 38) as f32) < 1.6;
            (d < 9.0 + 0.6 * rough && ((y - DEEP) as f32) < roof && !pillar).then_some(Air)
        });
        self.solid([-1, DEEP + 1, -26], [1, DEEP + 5, -26], Air);
        // Westwards to where it fell in, with Lumm behind it.
        self.drift([-8, DEEP, -32], [-25, DEEP, -32], true);
        self.fill([-20, DEEP + 1, -34], [-16, DEEP + 5, -30], |x, y, z| {
            Some(match hash2(33, x * 3 + y, z) {
                _ if x == -18 && y == DEEP + 3 => Wood,
                r if r < 0.3 => Stone,
                _ => Gravel,
            })
        });
        self.fill([-15, DEEP + 1, -34], [-13, DEEP + 3, -30], |x, y, z| {
            (y - DEEP <= x.abs() - 12 - (hash2(34, x, z) * 1.6) as i32).then_some(Gravel)
        });
        // Eastwards to the shaft, whose winding tower stands outside. There is water at its bottom.
        self.drift([8, DEEP, -36], [20, DEEP, -36], true);
        self.drift([18, DEEP, -36], [18, DEEP, 9], false);
        self.solid([14, DEEP - 3, 9], [22, 0, 17], Stone);
        self.solid([16, DEEP + 1, 9], [20, DEEP + 5, 10], Air);
        self.solid([16, DEEP + 1, 11], [20, 1, 15], Air);
        self.solid([16, DEEP - 2, 11], [20, DEEP, 15], Water);
        self.solid([15, 0, 10], [21, 0, 16], Planks);
        self.solid([16, 0, 11], [20, 0, 15], Air);
        for [x, z] in [[15, 10], [21, 10], [15, 16], [21, 16]] {
            self.solid([x, 1, z], [x, 12, z], Wood);
        }
        for y in [5, 12] {
            for z in [10, 16] {
                self.solid([15, y, z], [21, y, z], Wood);
            }
            for x in [15, 21] {
                self.solid([x, y, 10], [x, y, 16], Wood);
            }
        }
        self.wheel = Some((self.cell([18, 10, 13]), 21));
        self.solid([14, 13, 9], [22, 13, 17], Planks);
        self.solid([16, 14, 11], [20, 14, 15], Planks);
        self.solid([18, 15, 13], [18, 15, 13], Planks);
        // A short drift that never led to anything, with the wagon.
        self.drift([0, DEEP, -45], [0, DEEP, -53], true);
        self.put([0, DEEP + 1, -51], Slate);
        self.wagon = Some(self.cell([0, DEEP + 1, -51]));
        // The yard: a heap of what was dug out, a paved way, a camp.
        self.solid([-2, 0, 1], [2, 0, 9], Gravel);
        self.round([-22, 6], 7.0, [1, 5], |x, y, z, d| {
            (y as f32 <= 5.4 - 0.75 * d + hash2(35, x.div_euclid(2), z.div_euclid(2))).then_some(Gravel)
        });
        let [bx, by, bz] = BENCH;
        self.all(&[BENCH, [bx - 1, by, bz]], Bench);
        self.put([bx, by, bz - 3], Campfire);
        self.all(&[[-2, 4, 2], [2, 4, 2], [-2, 3, -6], [2, 3, -10], [1, -5, -20], [3, DEEP + 3, -38]], Torch);
        let caps = [[-6, -40], [7, -33], [3, -43], [16, -20], [20, -4], [-7, -30]];
        self.all(&caps.map(|[x, z]| [x, DEEP + 1, z]), Glowcap);
        for [x, z] in [[-4, -37], [2, -40], [18, -26]] {
            self.guards.push((self.cell([x, DEEP + 1, z]), Kind::Golem));
        }
    }

    /// A room in the ice, with a rough roof and flat walls. The corners are those of its air.
    fn hollow(&mut self, a: [i32; 3], b: [i32; 3]) {
        self.solid([a[0] - 2, a[1] - 2, a[2] - 2], [b[0] + 2, b[1] + 3, b[2] + 2], Ice);
        self.fill([a[0], a[1] - 1, a[2]], [b[0], b[1], b[2]], |x, y, z| {
            let edge = (x - a[0]).min(b[0] - x).min(z - a[2]).min(b[2] - z);
            let rough = (2.4 * hash2(41, x.div_euclid(2), z.div_euclid(2))) as i32 + (edge == 0) as i32;
            match y {
                _ if y < a[1] => Some(Snow),
                _ if y > b[1] - rough => None,
                _ => Some(Air),
            }
        });
    }

    /// Fenn hid deep in the ice and painted against the fear.
    fn cave(&mut self) {
        const FLOOR: i32 = HIDDEN[1];
        self.mountain(27.0, 0.7);
        self.hollow([-2, 1, -11], [2, 6, 0]);
        self.fill([-4, 1, 0], [4, 7, 3], |x, y, _| {
            ((x as f32 / 3.4).hypot((y as f32 - 1.0) / 5.4) < 1.0).then_some(Air)
        });
        // A hall with five doors.
        self.hollow([-8, FLOOR, -44], [8, FLOOR + 7, -26]);
        self.solid([-1, FLOOR, -27], [1, FLOOR + 4, -25], Air);
        // The way down, hewn through the ice around both.
        for i in 0..=-FLOOR {
            let z = -12 - i;
            self.solid([-3, -i - 1, z], [3, 6 - i, z], Ice);
            self.solid([-1, 1 - i, z], [1, 5 - i, z], Air);
            self.solid([-1, -i, z], [1, -i, z], Slate);
        }
        for [x, z] in [[3, -32], [3, -39]] {
            self.solid([x, FLOOR, z], [x + 1, FLOOR + 7, z + 1], Ice);
        }
        // Behind the real one a gallery, and at its end Fenn.
        self.hollow([-27, FLOOR, -39], [-11, FLOOR + 5, -35]);
        self.hollow([-36, FLOOR, -41], [-28, FLOOR + 6, -33]);
        self.solid([-28, FLOOR, -38], [-26, FLOOR + 3, -36], Air);
        let canvas = |cell, face, picture| Canvas { cell, face, picture };
        let doors = [(-28, 3), (-31, 5), (-34, 2), (-37, HANDS), (-41, 6)];
        self.pictures = vec![
            canvas([-3, 3, -6], [1, 0], Picture::Flight),
            canvas([-8, 4, 0], [0, 1], Picture::Four),
            canvas([8, 4, 0], [0, 1], Picture::Four),
        ];
        self.pictures.extend(doors.map(|(z, n)| canvas([-9, FLOOR + 1, z], [1, 0], Picture::Door(n))));
        for (i, (x, side)) in [(-15, 1), (-19, -1), (-23, 1)].into_iter().enumerate() {
            let z = if side > 0 { -40 } else { -34 };
            self.pictures.push(canvas([x, FLOOR + 1, z], [0, side], Picture::Memory(i)));
        }
        self.pictures.push(canvas([-37, FLOOR + 2, -37], [1, 0], Picture::Star));
        for (cell, face, half) in [
            ([-19, FLOOR, -40], [0, 1], 7),
            ([-19, FLOOR, -34], [0, -1], 7),
            ([0, FLOOR, -45], [0, 1], 7),
            ([9, FLOOR, -35], [-1, 0], 8),
            ([3, 1, -6], [-1, 0], 5),
        ] {
            self.pictures.push(canvas(cell, face, Picture::Glow(half)));
        }
        for c in &mut self.pictures {
            c.cell = std::array::from_fn(|a| self.at[a] + c.cell[a]);
        }
        // The camp in front of it, light on the way down, and mushrooms to paint with.
        let [bx, by, bz] = BENCH;
        self.all(&[BENCH, [bx - 1, by, bz]], Bench);
        self.put([bx, by, bz - 3], Campfire);
        self.all(&[[-2, 3, -10], [1, -4, -19]], Torch);
        let caps = [
            [-7, -43],
            [7, -27],
            [6, -43],
            [-7, -26],
            [0, -36],
            [-12, -35],
            [-26, -39],
            [-35, -34],
            [-34, -41],
        ];
        self.all(&caps.map(|[x, z]| [x, FLOOR, z]), Glowcap);
        for [x, z] in [[-3, -40], [5, -30]] {
            self.guards.push((self.cell([x, FLOOR, z]), Kind::Shade));
        }
        self.guards.push((self.cell([-14, 1, 24]), Kind::Golem));
    }

    /// A dome in the ice that rings: five crystals in a half circle, and behind the wall above them Ilk.
    fn hall(&mut self) {
        const MIDDLE: i32 = -20;
        self.mountain(27.0, 0.7);
        let far = |x: i32, z: i32| (x as f32).hypot((z - MIDDLE) as f32);
        self.fill([-14, -1, -37], [14, 16, -6], |x, y, z| {
            (y == 0 || far(x, z) < 13.5 || x.abs() < 5 && z < -26 && y < 9).then_some(Ice)
        });
        // Rings in the floor, and icicles where the roof is high enough.
        self.round([0, MIDDLE], 10.4, [0, 0], |_, _, _, d| {
            Some(if (4..=6).contains(&(d.round() as i32)) { Snow } else { Ice })
        });
        self.round([0, MIDDLE], 10.5, [1, 13], |x, y, z, d| {
            let roof = 12.5 * (1.0 - (d / 11.5).powi(2)).max(0.0).sqrt();
            let long = 4.5 * (hash2(61, x, z) - 0.72).max(0.0) / 0.28;
            (y as f32 <= roof - if d > 5.5 { long } else { 0.0 }).then_some(Air)
        });
        self.fill([-4, 1, -11], [4, 7, 3], |x, y, _| {
            ((x as f32 / 3.4).hypot((y as f32 - 1.0) / 5.4) < 1.0).then_some(Air)
        });
        // Steps up to Ilk, who is seen through a gap.
        self.solid([-3, 1, -31], [3, 6, -28], Air);
        self.solid([-3, 1, -28], [3, 1, -28], Snow);
        self.solid([-3, 1, -34], [3, 2, -29], Snow);
        self.solid([-3, 3, -31], [3, 7, -31], Ice);
        self.solid([-2, 4, -31], [2, 4, -31], Air);
        self.solid([-2, 3, -34], [2, 6, -32], Air);
        self.put([0, 3, -33], Snow);
        self.wall = Some([self.cell([-2, 3, -31]), self.cell([2, 6, -31])]);
        let stones = [[-4, MIDDLE], [-3, MIDDLE - 3], [0, MIDDLE - 4], [3, MIDDLE - 3], [4, MIDDLE]];
        for [x, z] in stones {
            // The one in the middle hangs lower, so Ilk is seen above it.
            let y = (x != 0) as i32;
            self.put([x, y, z], Slate);
            self.crystals.push(self.cell([x, y, z]));
        }
        let [bx, by, bz] = BENCH;
        self.all(&[BENCH, [bx - 1, by, bz]], Bench);
        self.put([bx, by, bz - 3], Campfire);
        self.all(&[[-3, 2, -4], [3, 2, -4]], Torch);
        self.all(&[[-2, 3, -34], [2, 3, -34], [-8, 1, -25], [8, 1, -25], [-9, 1, -16], [9, 1, -17]], Glowcap);
        self.guards.push((self.cell([15, 1, 24]), Kind::Golem));
        self.guards.push((self.cell([-20, 1, 24]), Kind::Shade));
    }

    /// Where a star fell into the ice: burnt ground, and in the middle what is left of it, with the hammer.
    fn crater(&mut self) {
        const R: f32 = 15.0;
        self.round([0, 0], 20.0, [-10, 6], |x, y, z, d| {
            let rough = 1.2 * hash2(51, x.div_euclid(2), z.div_euclid(2));
            // A bowl with a raised rim.
            let top = if d < R {
                -7.0 * (1.0 - (d / R).powi(2)) + 2.0 * (d / R).powi(4)
            } else {
                2.0 * (1.0 - (d - R) / 5.0)
            };
            let y = y as f32;
            Some(match () {
                _ if y > top.round() => Air,
                _ if d < 5.0 + rough => Ash,
                _ if d < R + 1.0 + rough => Slate,
                _ => Ice,
            })
        });
        // Its rays run into points, the longest one is half in the ground behind it.
        const RAYS: [[f32; 3]; 6] = [
            [6.0, 5.0, -2.0],
            [-5.5, 7.0, -2.5],
            [-7.0, 1.5, 3.5],
            [1.0, 9.0, -6.0],
            [7.0, 0.5, 4.0],
            [-1.0, 1.0, -9.0],
        ];
        self.fill([-9, -8, -10], [9, 3, 6], |x, y, z| {
            let p = [x as f32, y as f32 + 6.0, z as f32];
            RAYS.iter().find_map(|r| {
                let long = r.iter().map(|v| v * v).sum::<f32>();
                let t = (0..3).map(|i| p[i] * r[i]).sum::<f32>() / long;
                let off = (0..3).map(|i| (p[i] - r[i] * t).powi(2)).sum::<f32>().sqrt();
                ((0.0..1.0).contains(&t) && off < 2.0 * (1.0 - t) + 0.35)
                    .then_some(if (0.45..0.62).contains(&t) { Runestone } else { Nightstone })
            })
        });
        // Room to stand in front of the hammer.
        self.solid([-1, -8, -1], [1, -6, 1], Nightstone);
        self.solid([-1, -4, 0], [1, 0, 3], Air);
        self.put([0, -5, 0], Runestone);
        self.hammer = Some(self.cell([0, -5, 0]));
        for [x, z] in [[7, 6], [-8, 3], [1, -9]] {
            let high = (-6..3).find(|&y| {
                y as f32
                    > (-7.0 * (1.0 - (x as f32).hypot(z as f32).powi(2) / R / R)
                        + 2.0 * ((x as f32).hypot(z as f32) / R).powi(4))
                    .round()
            });
            self.guards.push((self.cell([x, high.unwrap_or(1), z]), Kind::Golem));
        }
    }

    /// Stones that nobody forgets: an arch, two needles, three balancing stones, a claw and a face.
    fn landmark(&mut self, kind: usize, [x0, y0, z0]: [i32; 3]) {
        let ball = |x: f32, y: f32, z: f32, r: [f32; 2]| {
            (x / r[0]).powi(2) + (y / r[1]).powi(2) + (z / r[0]).powi(2) < 1.0
        };
        self.fill([x0 - 8, y0 - 4, z0 - 3], [x0 + 8, y0 + 15, z0 + 3], |x, y, z| {
            let [x, y, z] = [x - x0, y - y0, z - z0].map(|v| v as f32);
            let is = match kind {
                0 => (4.0..6.6).contains(&x.hypot(y.max(0.0) * 0.72)) && z.abs() < 2.0,
                1 => [(-3.0, 14.0, 2.9), (3.5, 9.0, 2.4)]
                    .into_iter()
                    .any(|(at, high, wide)| (x - at - y * 0.1).hypot(z) < wide * (1.0 - y / high)),
                2 => {
                    ball(x, y - 1.0, z, [3.3, 3.0])
                        || ball(x - 0.6, y - 5.5, z, [2.0, 2.2])
                        || ball(x + 0.5, y - 10.0, z, [3.6, 2.8])
                }
                3 => [-5.0, 0.0, 5.0].into_iter().enumerate().any(|(i, at)| {
                    let high = [9.0, 13.0, 8.0][i];
                    let bend = 3.0 * (y.max(0.0) / high).powi(2);
                    (x - at - bend).hypot(z) < 2.0 * (1.1 - y / high)
                }),
                _ => {
                    let head = (x / 4.6).powi(2) + ((y - 5.0) / 7.5).powi(4) < 1.0 && z.abs() < 2.4;
                    let eye = (x.abs() - 2.0).hypot(y - 7.5) < 1.3;
                    let mouth = x.abs() < 2.6 && (2.0..3.5).contains(&y);
                    head && !eye && !mouth
                }
            };
            is.then_some(if y > 1.0 { Slate } else { Darkstone })
        });
    }

    /// From the bank to the cave: a picture in front of every landmark shows the next one.
    fn landmarks(&mut self, g: &Generator) {
        let bank = bank(g);
        let [x1, _, z1] = self.cell([6, 0, 26]);
        let [dx, dz] = [(x1 - bank[0]) as f32, (z1 - bank[1]) as f32];
        let far = dx.hypot(dz);
        let n = (far / 62.0).ceil() as i32;
        let dry = |[x, z]: [i32; 2]| (-1..=1).all(|a| (-1..=1).all(|b| g.shore(x + a * 9, z + b * 9) > 3.0));
        let near = (0..n).map(|i| {
            let t = i as f32 / n as f32;
            [bank[0] + (dx * t) as i32, bank[1] + (dz * t) as i32]
        });
        // Those that would stand in a river move a little, or are left out.
        let around = |[x, z]: [i32; 2]| {
            (0..5)
                .flat_map(move |r| [[x + r * 8, z], [x - r * 8, z], [x, z + r * 8], [x, z - r * 8]])
                .find(|&c| dry(c))
        };
        let mut stops = vec![bank];
        stops.extend(near.skip(1).filter_map(around));
        let along_x = dx.abs() > dz.abs();
        let ahead = if along_x { [dx.signum() as i32, 0] } else { [0, dz.signum() as i32] };
        let [ox, oy, oz] = self.at;
        for (i, &[x, z]) in stops.iter().enumerate() {
            // The picture stands beside the way, a little in front of the landmark.
            let [px, pz] = if i == 0 {
                [x, z]
            } else {
                [x - ahead[0] * 7 + ahead[1] * 5, z - ahead[1] * 7 + ahead[0] * 5]
            };
            self.clear(g, [x, z], if i == 0 { 7.0 } else { 14.0 });
            if i > 0 {
                self.landmark((i - 1) % LANDMARKS, [x - ox, g.height(x, z) + 1 - oy, z - oz]);
            }
            let next = stops.get(i + 1).copied().unwrap_or([x1, z1]);
            let [nx, nz] = [(next[0] - px) as f32, (next[1] - pz) as f32];
            // To the right of who looks at the picture.
            let (forth, side) = if along_x {
                (nx * ahead[0] as f32, nz * ahead[0] as f32)
            } else {
                (nz * ahead[1] as f32, -nx * ahead[1] as f32)
            };
            let kind = if i + 1 < stops.len() { i % LANDMARKS } else { LANDMARKS };
            let y = g.height(px, pz) + 1 - oy;
            let wide = if along_x { [0, 1] } else { [1, 0] };
            let corner = |s: i32, y: i32| [px - ox + wide[0] * s, y, pz - oz + wide[1] * s];
            self.solid(corner(-2, y), corner(2, y + 5), Air);
            self.solid(corner(-2, y - 4), corner(2, y + 3), Slate);
            let cell = [px, oy + y + 2, pz];
            let picture = Picture::Way(kind, side.atan2(forth.max(1.0)));
            self.pictures.push(Canvas { cell, face: ahead.map(|v| -v), picture });
        }
    }

    /// Two stones on each other, with a sign on the upper one.
    fn boulder(&mut self, g: &Generator, [x, z]: [i32; 2], sign: Sign) {
        let y = g.height(x, z) + 1;
        let [ox, oy, oz] = self.at;
        for up in 0..4 {
            self.put([x - ox, y + up - oy, z - oz], if up < 2 { Slate } else { Air });
        }
        self.signs.push(([x, y + 1, z], sign));
    }

    /// The first trace of the siblings: four small hands.
    fn hands(&mut self, g: &Generator) {
        self.boulder(g, bank(g), Sign::Hands);
    }

    /// Lumm marked the way from the same bank to the mine.
    fn arrows(&mut self, g: &Generator) {
        let [x0, z0] = bank(g);
        let [x1, _, z1] = self.cell([4, 0, 22]);
        let [dx, dz] = [(x1 - x0) as f32, (z1 - z0) as f32];
        let sign = if dx.abs() > dz.abs() { [dx.signum() as i32, 0] } else { [0, dz.signum() as i32] };
        let n = (dx.hypot(dz) / 32.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n.max(1) as f32;
            let at = [x0 + (dx * t) as i32, z0 + (dz * t) as i32];
            if g.shore(at[0], at[1]) > 1.5 {
                self.boulder(g, at, Sign::Arrow(sign));
            }
        }
    }

    fn gate(&mut self) {
        self.mountain(33.0, 0.0);
        // All of it is nightstone, also below: nobody digs around.
        self.fill([-16, -5, -17], [16, 27, 0], |x, y, _| {
            (y as f32 <= 27.5 - (x as f32 / 16.0).powi(2) * 9.0).then_some(Nightstone)
        });
        // A round hollow in the front, with a ring of signs around the door.
        self.fill([-13, 1, -2], [13, 21, 0], |x, y, z| {
            let r = (x as f32).hypot(y as f32 - 8.0);
            match r {
                _ if r < 11.2 => Some(Air),
                _ if r < 12.4 && z == 0 => Some(Runestone),
                _ => None,
            }
        });
        for [x, y, z] in SOCKETS {
            self.solid([x - 2, y - 2, z], [x + 2, y + 2, z], Ashlar);
            for [i, j] in [[-2, -2], [2, -2], [-2, 2], [2, 2]] {
                self.put([x + i, y + j, z], Runestone);
            }
            self.solid([x - 1, y - 1, z], [x + 1, y + 1, z], Air);
        }
        // The chamber behind the door.
        self.fill([-3, 1, -5], [3, 9, -4], |x, y, _| is_arch(x, y).then_some(Air));
        self.solid([-6, 1, -14], [6, 9, -6], Air);
        for x in [-5, 5] {
            for z in [-13, -7] {
                self.solid([x, 1, z], [x, 9, z], Runestone);
            }
        }
        self.solid([-1, 1, -12], [1, 1, -10], Nightstone);
        self.put([0, 2, -11], Runestone);
        self.put([0, 3, -11], Darkflame);
        for cell in door() {
            self.put(cell, Runestone);
        }
        // Terrace, a paved way and two rows of pillars whose fires went out long ago.
        self.solid([-15, 0, 1], [15, 0, 5], Nightstone);
        self.solid([-3, 0, 6], [3, 0, 34], Ashlar);
        for z in [10, 18, 26] {
            for x in [-8, 8] {
                let high = if z == 18 && x > 0 { 4 } else { 9 };
                self.solid([x - 1, 0, z - 1], [x + 1, 1, z + 1], Ashlar);
                self.solid([x, 2, z], [x, high, z], Ashlar);
                if high == 9 {
                    self.solid([x - 1, 10, z - 1], [x + 1, 10, z + 1], Ashlar);
                    self.put([x, 10, z], Ash);
                }
            }
        }
        self.solid([5, 1, 19], [7, 1, 19], Ashlar);
        self.all(&[[-12, 4, 1], [12, 4, 1], [-4, 1, 3], [4, 1, 3]], Torch);
    }
}

impl World {
    /// The old building at this place.
    pub fn ruin_at(&self, at: [f32; 2]) -> Option<&Ruin> {
        self.ruins.iter().find(|r| r.covers(at))
    }

    /// Who of Nimm's siblings is lost in this world: where, and the bench outside.
    pub fn sibling(&self) -> Option<(Who, [[i32; 3]; 2])> {
        self.ruins.iter().find_map(|r| {
            let (who, lost) = match r.site {
                Site::Mine => (Who::Lumm, STUCK),
                Site::Cave => (Who::Fenn, HIDDEN),
                Site::Hall => (Who::Ilk, SINGING),
                _ => return None,
            };
            Some((who, [lost, BENCH].map(|c| r.cell(c))))
        })
    }

    /// Whether the star hammer sticks here.
    pub fn is_hammer(&self, cell: [i32; 3]) -> bool {
        self.ruins.iter().filter_map(|r| r.hammer).any(|h| (0..3).all(|a| (h[a] - cell[a]).abs() <= 1))
    }

    /// The singing crystal that somebody looks at, and how far away it is.
    pub fn crystal_at(&self, o: [f32; 3], d: [f32; 3]) -> Option<(usize, f32)> {
        let crystals = self.ruins.iter().flat_map(|r| &r.crystals).enumerate();
        let near = crystals.filter_map(|(i, c)| {
            // An egg of 1.1 by 2 m, squeezed to a ball.
            let to = [c[0] as f32 + 0.5 - o[0], (c[1] as f32 + 2.0 - o[1]) * 0.55, c[2] as f32 + 0.5 - o[2]];
            let d = [d[0], d[1] * 0.55, d[2]];
            let dot = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f32>();
            let along = dot(to, d) / dot(d, d);
            (along > 0.0 && dot(to, to) - along * along * dot(d, d) < 0.55 * 0.55).then_some((i, along))
        });
        near.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The wall in front of Ilk breaks; gives the changed cells.
    pub fn break_wall(&mut self) -> Vec<[i32; 3]> {
        let Some([a, b]) = self.ruins.iter().find_map(|r| r.wall) else { return Vec::new() };
        let cells = (a[0]..=b[0]).flat_map(|x| (a[1]..=b[1]).map(move |y| [x, y, a[2]]));
        cells.filter(|&[x, y, z]| self.set(x, y, z, Air)).collect()
    }

    /// Number of the closed chamber that this block belongs to, in the order of `Site::ALL`.
    pub fn vault_at(&self, cell: [i32; 3]) -> Option<usize> {
        let inside =
            |r: &Ruin| r.vault.is_some_and(|[a, b]| (0..3).all(|i| (a[i]..=b[i]).contains(&cell[i])));
        self.ruins.iter().find(|r| inside(r)).map(|r| r.site as usize)
    }

    /// The picture on this block of a wall.
    pub fn picture(&self, cell: [i32; 3]) -> Option<Canvas> {
        self.ruins
            .iter()
            .flat_map(|r| &r.pictures)
            .find(|c| !matches!(c.picture, Picture::Glow(_)) && c.covers(cell))
            .copied()
    }

    /// Whether every memory is bright again (`painted` has a bit for each). One whose wall was taken away does not count.
    pub fn remembers(&self, painted: u32) -> bool {
        self.ruins.iter().flat_map(|r| &r.pictures).all(|c| match c.picture {
            Picture::Memory(i) => {
                let [x, y, z] = c.cell;
                painted & 1 << i != 0 || self.block(x, y, z) == Some(Air)
            }
            _ => true,
        })
    }

    /// The real door opens where a picture of it is; gives the changed cells.
    pub fn open_door(&mut self, [x, y, z]: [i32; 3]) -> Vec<[i32; 3]> {
        let cells =
            (0..2).flat_map(|d| (-1..=2).flat_map(move |up| (-1..=1).map(move |s| [x - d, y + up, z + s])));
        cells.filter(|&[x, y, z]| self.set(x, y, z, Air)).collect()
    }

    fn gate_cells(&self, cells: impl Iterator<Item = [i32; 3]>) -> Vec<[i32; 3]> {
        let gate = self.ruins.iter().find(|r| r.site == Site::Gate);
        gate.map(|g| cells.map(|c| g.cell(c)).collect()).unwrap_or_default()
    }

    /// Puts these seals (bits) into the gate; gives the changed cells.
    pub fn set_seals(&mut self, seals: u32) -> Vec<[i32; 3]> {
        let sockets = self.gate_cells(SOCKETS.into_iter());
        let new = |(i, [x, y, z]): &(usize, [i32; 3])| {
            seals & 1 << i != 0 && self.block(*x, *y, *z).is_some_and(|b| b != SEALS[*i])
        };
        let new: Vec<_> = sockets.into_iter().enumerate().filter(new).collect();
        new.into_iter().filter(|&(i, [x, y, z])| self.set(x, y, z, SEALS[i])).map(|(_, c)| c).collect()
    }

    /// While all seals are in their places the door sinks: its highest row that is left goes away.
    pub fn sink_door(&mut self) -> Vec<[i32; 3]> {
        let is = |w: &Self, [x, y, z]: [i32; 3], b: Block| w.block(x, y, z) == Some(b);
        let sockets = self.gate_cells(SOCKETS.into_iter());
        if sockets.len() < 3 || !sockets.iter().zip(SEALS).all(|(&c, seal)| is(self, c, seal)) {
            return Vec::new();
        }
        let mut left = self.gate_cells(door());
        left.retain(|&c| is(self, c, Runestone));
        let row = left.first().map(|c| c[1]);
        left.retain(|c| Some(c[1]) == row);
        left.into_iter().filter(|&[x, y, z]| self.set(x, y, z, Air)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Item;
    use std::collections::{HashSet, VecDeque};

    /// The world around one of them.
    fn visit(site: Site) -> World {
        let mut w = World::new(Generator::new(731, 0));
        w.enter(site.world());
        let [x, y, z] = site.place(731);
        let (pos, _) = World::split(x, y, z);
        (0..25).for_each(|i| w.load([pos.x + i % 5 - 2, pos.z + i / 5 - 2]));
        w
    }

    /// Where somebody gets to on foot or swimming, jumping up one block.
    fn reached(w: &World, from: [i32; 3]) -> HashSet<[i32; 3]> {
        let free = |[x, y, z]: [i32; 3]| w.block(x, y, z).is_some_and(|b| !b.is_solid());
        let wet = |[x, y, z]: [i32; 3]| w.block(x, y, z) == Some(Water);
        let near = |c: [i32; 3]| (0..3).all(|a| (c[a] - from[a]).abs() < 80);
        let (mut seen, mut open) = (HashSet::from([from]), VecDeque::from([from]));
        while let Some(c @ [x, y, z]) = open.pop_front() {
            let mut next = vec![[x, y - 1, z], [x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1]];
            if !free([x, y - 1, z]) || wet(c) || wet([x, y - 1, z]) {
                next.push([x, y + 1, z]);
            }
            for n @ [x, y, z] in next {
                if near(n) && free(n) && free([x, y + 1, z]) && seen.insert(n) {
                    open.push_back(n);
                }
            }
        }
        seen
    }

    #[test]
    fn everything_has_a_place_in_the_right_land() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let places = Site::ALL.map(|s| s.place(seed));
            let far = places.map(|[x, _, z]| (x as f32).hypot(z as f32) as i32);
            println!("{seed}: {places:?} {far:?}");
            for (i, site) in Site::ALL.into_iter().enumerate() {
                let [x, y, z] = places[i];
                let c = Generator::new(seed, site.world()).column(x, z);
                let bank = matches!(site, Site::Keel | Site::Hoard);
                assert!((c.shore > 34.0 || bank) && y < 45, "{seed} {site:?} {places:?}");
                // The burrow is in the place of the den.
                for [ox, _, oz] in places[..i].iter().filter(|_| site != Site::Burrow && !bank) {
                    assert!(((x - ox) as f32).hypot((z - oz) as f32) >= 88.0, "{seed} {site:?} apart");
                }
            }
        }
    }

    #[test]
    fn every_seal_can_be_reached_and_the_gate_only_through_its_door() {
        let check = |i: usize, site: Site| {
            let mut w = visit(site);
            let wanted = if i < 3 { SEALS[i] } else { Darkflame };
            let [ox, oy, oz] = site.place(731);
            let touches = |w: &World| {
                let all = reached(w, [ox, oy + 3, oz + if site == Site::Temple { 27 } else { 29 }]);
                assert!(all.len() > 500, "{site:?}: {}", all.len());
                let near = |[x, y, z]: [i32; 3]| {
                    let mut around = (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| [x + dx, y + 1, z + dz]));
                    around.any(|[x, y, z]| w.block(x, y, z) == Some(wanted))
                };
                all.into_iter().any(near)
            };
            assert_eq!(touches(&w), i < 3, "{site:?}");
            let posts = w.ruins[i].guards.iter().map(|(post, _)| *post);
            for [x, y, z] in posts {
                assert!(
                    (0..2).all(|up| w.block(x, y + up, z).is_some_and(|b| !b.is_solid())),
                    "{site:?} {x} {y} {z}"
                );
            }
            if site == Site::Gate {
                w.set_seals(7);
                while !w.sink_door().is_empty() {}
                assert!(touches(&w));
            }
        };
        std::thread::scope(|all| {
            for (i, site) in Site::ALL.into_iter().enumerate().take(4) {
                all.spawn(move || check(i, site));
            }
        });
    }

    #[test]
    fn lumm_is_stuck_behind_what_fell_in_until_somebody_digs() {
        let mut w = visit(Site::Mine);
        let [ox, oy, oz] = Site::Mine.place(731);
        let [stuck, bench] = w.sibling().unwrap().1;
        let from = [ox, oy + 2, oz + 24];
        let all = reached(&w, from);
        assert!(!all.contains(&stuck) && all.contains(&[bench[0], bench[1], bench[2] + 1]));
        for (post, _) in w.ruins[0].guards.clone() {
            assert!(all.contains(&post), "{post:?}");
        }
        // Down the shaft one falls into water and gets out on foot.
        let shaft = [ox + 18, oy - 14, oz + 13];
        assert_eq!(w.block(shaft[0], shaft[1], shaft[2]), Some(Water));
        assert!(reached(&w, shaft).contains(&from));
        // A way of two blocks through the rubble.
        for x in stuck[0]..stuck[0] + 13 {
            for up in 0..2 {
                w.set(x, stuck[1] + up, stuck[2], Air);
            }
        }
        assert!(reached(&w, from).contains(&stuck));
        assert!(w.ruins[0].signs.len() > 5, "{:?}", w.ruins[0].signs);
    }

    #[test]
    fn three_seals_open_the_gate_and_it_stays_open() {
        let mut w = visit(Site::Gate);
        let [x, y, z] = Site::Gate.place(731);
        assert_eq!(w.block(x, y + 2, z - 3), Some(Runestone));
        assert_eq!((w.set_seals(0b101).len(), w.set_seals(0b101).len()), (2, 0));
        assert!(w.sink_door().is_empty());
        assert_eq!(w.set_seals(0b111).len(), 1);
        let rows = std::iter::from_fn(|| Some(w.sink_door()).filter(|r| !r.is_empty())).count();
        assert_eq!((rows, w.block(x, y + 2, z - 3)), (9, Some(Air)));
        // Only this is kept in a save.
        let mut later = World::new(Generator::new(731, 0));
        later.edits = w.edits;
        later.enter(RUINS_WORLD);
        later.load({
            let pos = World::split(x, y, z - 3).0;
            [pos.x, pos.z]
        });
        assert_eq!(later.block(x, y + 2, z - 3), Some(Air));
        assert!(later.ruin_at([x as f32, z as f32]).is_some_and(|r| r.site == Site::Gate));
    }

    #[test]
    fn fenn_is_behind_the_door_with_four_hands_and_the_way_there_is_painted() {
        let mut w = visit(Site::Cave);
        let [ox, oy, oz] = Site::Cave.place(731);
        let (who, [hidden, bench]) = w.sibling().unwrap();
        assert_eq!(who, Who::Fenn);
        let from = [ox, oy + 2, oz + 24];
        let all = reached(&w, from);
        assert!(!all.contains(&hidden) && all.contains(&[bench[0], bench[1], bench[2] + 1]));
        let pictures = w.ruins[0].pictures.clone();
        let doors: Vec<_> = pictures.iter().filter(|c| matches!(c.picture, Picture::Door(_))).collect();
        let real: Vec<_> = doors.iter().filter(|c| c.picture == Picture::Door(HANDS)).collect();
        assert_eq!((doors.len(), real.len()), (5, 1));
        assert_eq!(w.picture(real[0].cell).unwrap().picture, Picture::Door(HANDS));
        // Everybody can stand in front of a picture, before or after the door opens.
        let front = |c: &Canvas| [c.cell[0] + c.face[0], c.cell[1], c.cell[2] + c.face[1]];
        assert!(doors.iter().all(|c| all.contains(&front(c))
            || all.contains(&{
                let [x, y, z] = front(c);
                [x, y - 1, z]
            })));
        assert!(!w.open_door(real[0].cell).is_empty());
        let all = reached(&w, from);
        assert!(all.contains(&hidden));
        for c in pictures.iter().filter(|c| matches!(c.picture, Picture::Memory(_) | Picture::Star)) {
            let [x, y, z] = front(c);
            assert!((0..3).any(|down| all.contains(&[x, y - down, z])), "{c:?}");
            assert!((-1..=1).all(|up| w.block(c.cell[0], c.cell[1] + up, c.cell[2]) == Some(Ice)), "{c:?}");
        }
        for (post, _) in w.ruins[0].guards.clone() {
            assert!(all.contains(&post), "{post:?}");
        }
        // Three to paint, or the wall is gone.
        assert!(!w.remembers(0b011) && w.remembers(0b111));
        let last = pictures.iter().find(|c| c.picture == Picture::Memory(2)).unwrap().cell;
        w.set(last[0], last[1], last[2], Air);
        assert!(w.remembers(0b011));
        let way: Vec<_> = pictures.iter().filter(|c| matches!(c.picture, Picture::Way(..))).collect();
        println!("{way:?}");
        assert!(way.len() > 3 && matches!(way.last().unwrap().picture, Picture::Way(LANDMARKS, _)));
        let steps = way
            .windows(2)
            .map(|p| ((p[0].cell[0] - p[1].cell[0]) as f32).hypot((p[0].cell[2] - p[1].cell[2]) as f32));
        assert!(steps.fold(0.0, f32::max) < 200.0);
    }

    #[test]
    fn ilk_sings_behind_a_wall_and_all_crystals_are_in_reach() {
        let mut w = visit(Site::Hall);
        let [ox, oy, oz] = Site::Hall.place(731);
        let (who, [ilk, bench]) = w.sibling().unwrap();
        assert_eq!(who, Who::Ilk);
        let from = [ox, oy + 2, oz + 24];
        let all = reached(&w, from);
        assert!(!all.contains(&ilk) && all.contains(&[bench[0], bench[1], bench[2] + 1]));
        for (post, _) in &w.ruins[0].guards {
            assert!(all.contains(post), "{post:?}");
        }
        // From one place in the middle every crystal can be touched, and Ilk is seen above them.
        let stand = [ox, oy + 1, oz - 20];
        assert!(all.contains(&stand));
        let eye = [stand[0] as f32 + 0.5, stand[1] as f32 + 1.6, stand[2] as f32 + 0.5];
        let look = |at: [f32; 3]| {
            let d: [f32; 3] = std::array::from_fn(|a| at[a] - eye[a]);
            let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
            d.map(|v| v / long)
        };
        for (i, c) in w.ruins[0].crystals.clone().into_iter().enumerate() {
            let hit = w.crystal_at(eye, look([c[0] as f32 + 0.5, c[1] as f32 + 2.0, c[2] as f32 + 0.5]));
            assert!(hit.is_some_and(|(k, far)| k == i && far < 4.8), "{i} {hit:?}");
        }
        let head = look([ilk[0] as f32 + 0.5, ilk[1] as f32 + 0.9, ilk[2] as f32 + 0.5]);
        assert!(w.crystal_at(eye, head).is_none());
        let solid = |x, y, z| w.block(x, y, z).is_some_and(|b| b.is_solid());
        let wall = crate::physics::raycast(eye, head, 12.5, solid);
        assert!(wall.is_none(), "{wall:?}");
        assert!(!w.break_wall().is_empty() && reached(&w, from).contains(&ilk));
    }

    #[test]
    fn the_star_hammer_can_be_reached_and_opens_the_vaults() {
        let w = visit(Site::Crater);
        let [ox, oy, oz] = Site::Crater.place(731);
        let crater = w.ruins.iter().find(|r| r.site == Site::Crater).unwrap();
        let [x, y, z] = crater.hammer.unwrap();
        assert!(w.is_hammer([x, y - 1, z]) && !w.is_hammer([x, y + 3, z]));
        let all = reached(&w, [ox, oy + 4, oz + 24]);
        assert!((-3..=3).any(|a| (-3..=3).any(|b| (-2..=1).any(|c| all.contains(&[x + a, y + c, z + b])))));
        for (post, _) in &crater.guards {
            assert!(all.contains(post), "{post:?}");
        }
        for (i, site, ore) in
            [(0, Site::Fortress, SilverOre), (1, Site::Tomb, DiamondOre), (2, Site::Temple, StarOre)]
        {
            let mut w = visit(site);
            let [a, b] = w.ruins[i].vault.unwrap();
            let front = [(a[0] + b[0]) / 2, a[1] + 1, b[2]];
            assert_eq!(
                (w.vault_at(front), w.block(front[0], front[1], front[2])),
                (Some(i), Some(Runestone))
            );
            assert!(
                Runestone.hand_seconds().is_none()
                    && Runestone.seconds_with(Some(Item::StarHammer)).is_some()
            );
            // Two blocks taken out, and one stands in front of the treasure.
            let ([ox, oy, oz], up) = (site.place(731), if site == Site::Temple { 27 } else { 29 });
            for y in 0..2 {
                w.set(front[0], front[1] + y, front[2], Air);
            }
            let all = reached(&w, [ox, oy + 3, oz + up]);
            assert!(all.contains(&[front[0], front[1], front[2] - 1]), "{site:?}");
            assert_eq!(w.block(front[0], front[1], front[2] - 3), Some(ore), "{site:?}");
        }
    }
}
