//! Terrain: rivers (same in all parallel worlds), land shape and biomes (different per world).
//! Deterministic for a seed and world number. The water surface is the plane y = 0.

use crate::noise::{fbm2, hash2, hash64, value2, value3};
use crate::river::Rivers;
use crate::showcase::SHOWCASE;
use crate::{Block, CHUNK_SIZE, Chunk, ChunkPos};

/// Chunk layers that exist: y from -64 (bedrock) to 159 (build limit).
pub const MIN_LAYER: i32 = -2;
pub const MAX_LAYER: i32 = 4;
pub const BEDROCK_Y: i32 = MIN_LAYER * CHUNK_SIZE as i32;
/// Highest natural ground.
pub const MAX_HEIGHT: i32 = 110;
/// Around this height stone turns into slate.
const SLATE_LEVEL: i32 = -36;
/// Trees reach at most this far sideways and upwards from their foot.
pub(crate) const TREE_RADIUS: i32 = 5;
/// Nothing grows on mountains above.
const TREE_LINE: i32 = 34;
/// Hills of the lowland are flattened above.
const LOW: f32 = 5.0;
/// One possible tree per cell of this size.
const TREE_CELL: i32 = 6;
/// The same for berry bushes.
const BUSH_CELL: i32 = 5;
/// Around the start of the home world so many berries grow that nobody starves.
const HOME_RADIUS: f32 = 70.0;
const HOME_BUSHES: f32 = 0.3;
/// Emberflowers grow in the warm lands of these worlds, on this part of all places for bushes.
const EMBERS: (std::ops::RangeInclusive<i32>, f32) = (2..=3, 0.05);
/// Quartz and silver beeches are only on the banks of this world: one beech on this part of all places for trees.
const QUARTZ_WORLD: i32 = 1;
const SILVER_BEECHES: f32 = 0.13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    River,
    /// Flat, with many trees and bushes; the land around the start always is.
    Lowland,
    Steppe,
    Forest,
    Mountains,
    Snow,
    Desert,
    /// Only in far, cold worlds.
    Ice,
    /// Only below home.
    Gloomwood,
    Mire,
    // Only above home, from the world in `HIGH_LANDS` on.
    Cherry,
    Lavender,
    Giants,
    Crystal,
    Lagoon,
}

/// Something that lies in veins in the rock. User wish 2026-12-30: the higher the world, the more valuable; every ore
/// gets more from world to world, and is a little more frequent deep down.
pub struct Ore {
    pub block: Block,
    /// The first world that has it. Worlds below home have the same as home.
    first: i32,
    /// Part of the cells with a vein there, and the factor for each world further up.
    share: f32,
    growth: f32,
    /// Half the width of the largest veins.
    radius: f32,
}

/// The rarest first, so that common ones never take their place.
pub const ORES: [Ore; 6] = [
    Ore { block: Block::StarOre, first: 6, share: 0.008, growth: 1.7, radius: 1.1 },
    Ore { block: Block::DiamondOre, first: 4, share: 0.015, growth: 1.7, radius: 1.3 },
    Ore { block: Block::SilverOre, first: 4, share: 0.06, growth: 1.25, radius: 1.6 },
    Ore { block: Block::IronOre, first: 2, share: 0.08, growth: 1.2, radius: 1.8 },
    Ore { block: Block::CopperOre, first: 0, share: 0.09, growth: 1.08, radius: 1.8 },
    Ore { block: Block::Coal, first: 0, share: 0.12, growth: 1.06, radius: 2.0 },
];
/// At most one vein in a cube of rock of this size.
const VEIN_CELL: i32 = 6;
/// The provisional upper end; further up it does not get more.
const RICHEST: i32 = 7;

impl Ore {
    fn share_in(&self, world: i32) -> f32 {
        let up = world.clamp(0, RICHEST) - self.first;
        if up < 0 { 0.0 } else { self.share * self.growth.powi(up) }
    }
}

/// Biomes of the worlds above, and the first world that has them.
const HIGH_LANDS: [(i32, Biome); 5] =
    [(2, Biome::Cherry), (3, Biome::Lavender), (4, Biome::Giants), (5, Biome::Crystal), (6, Biome::Lagoon)];

impl Biome {
    pub fn name(self) -> &'static str {
        match self {
            Biome::River => "Fluss",
            Biome::Lowland => "Flachland",
            Biome::Steppe => "Steppe",
            Biome::Forest => "Wald",
            Biome::Mountains => "Berge",
            Biome::Snow => "Schneeland",
            Biome::Desert => "Sandmeer",
            Biome::Ice => "Eisfeld",
            Biome::Gloomwood => "Dämmerwald",
            Biome::Mire => "Moor",
            Biome::Cherry => "Kirschhain",
            Biome::Lavender => "Lavendelhügel",
            Biome::Giants => "Riesenwald",
            Biome::Crystal => "Kristallland",
            Biome::Lagoon => "Blaue Lagune",
        }
    }
}

/// What grows in a biome: the part of all possible places that is taken.
struct Growth {
    trees: f32,
    /// Shortest trunk.
    trunk: i32,
    bushes: f32,
    /// Glowing mushrooms.
    glowcaps: f32,
}

impl Biome {
    fn growth(self) -> Growth {
        let g = |trees, trunk, bushes| Growth { trees, trunk, bushes, glowcaps: 0.0 };
        match self {
            Biome::Gloomwood => Growth { glowcaps: 0.06, ..g(0.55, 5, 0.0) },
            Biome::Mire => Growth { glowcaps: 0.16, ..g(0.05, 4, 0.0) },
            Biome::Forest => g(0.7, 4, 0.1),
            Biome::Lowland => g(0.5, 4, 0.2),
            Biome::Steppe => g(0.03, 3, 0.05),
            Biome::Mountains => g(0.25, 5, 0.03),
            Biome::Snow => g(0.2, 5, 0.01),
            Biome::Desert => g(0.06, 2, 0.0),
            Biome::Cherry => g(0.42, 4, 0.04),
            Biome::Lavender => g(0.07, 8, 0.02),
            Biome::Giants => g(0.3, 17, 0.04),
            Biome::Lagoon => g(0.12, 7, 0.02),
            Biome::Crystal => g(0.0, 0, 0.0),
            Biome::River | Biome::Ice => g(0.0, 0, 0.0),
        }
    }

    /// Small plants that cover the ground, and the part of places (2 x 2 m) with one.
    fn cover(self, r: f32) -> Option<(Block, f32)> {
        match self {
            Biome::Lavender => Some((Block::Lavender, 0.85)),
            Biome::Giants => Some((Block::Fern, 0.2)),
            Biome::Crystal if r < 0.4 => Some((Block::CrystalRose, 0.15)),
            Biome::Crystal if r < 0.75 => Some((Block::CrystalBlue, 0.15)),
            Biome::Crystal => Some((Block::CrystalMint, 0.15)),
            _ => None,
        }
    }

    /// The part of all trees that bear apples: rare (user wish 2027-01-01).
    fn apples(self) -> f32 {
        match self {
            Biome::Lowland => 0.03,
            Biome::Steppe => 0.1,
            Biome::Forest => 0.015,
            _ => 0.0,
        }
    }

    /// Whether the air is cold.
    pub fn is_cold(self) -> bool {
        matches!(self, Biome::Snow | Biome::Ice | Biome::Mountains)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// Topmost ground block (river bed under water).
    pub height: i32,
    pub biome: Biome,
    /// Metres to the shore, negative in water.
    pub shore: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Generator {
    pub seed: u64,
    /// Number of the parallel world: 0 is home, positive worlds are as mild, negative ones colder and
    /// darker, with creatures.
    pub world: i32,
    /// Seed of everything on land.
    land: u64,
    rivers: Rivers,
    /// Part of the cells with a vein, for each of `ORES`.
    ores: [f32; ORES.len()],
    /// The land around the start of the home world, and the start.
    lowland: Option<[i32; 2]>,
    home: Option<[i32; 2]>,
}

#[derive(Clone, Copy)]
enum TreeKind {
    Oak,
    Spruce,
    Cactus,
    /// With dark leaves.
    Gloom,
    Cherry,
    Cypress,
    Giant,
    Palm,
    Apple,
    SilverBeech,
    /// A berry bush or mushroom counts as a tree of one block.
    Plant(Block),
}

#[derive(Clone, Copy)]
pub(crate) struct Tree {
    /// Lowest trunk block.
    pub foot: [i32; 3],
    pub trunk: i32,
    kind: TreeKind,
}

impl Tree {
    fn radius(&self) -> i32 {
        match self.kind {
            TreeKind::Plant(_) | TreeKind::Cactus => 0,
            TreeKind::Cypress => 1,
            TreeKind::Oak | TreeKind::Spruce | TreeKind::Gloom | TreeKind::Apple | TreeKind::SilverBeech => 3,
            TreeKind::Cherry | TreeKind::Palm => 4,
            TreeKind::Giant => 5,
        }
    }

    /// Half the width of the trunk.
    pub fn thick(&self) -> i32 {
        matches!(self.kind, TreeKind::Giant) as i32
    }

    /// All cells of leaves, as far as nothing else was there first.
    pub fn leaves(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        let [fx, fy, fz] = self.foot;
        let across = -TREE_RADIUS..=TREE_RADIUS;
        let cells = (0..=self.trunk + 1)
            .flat_map(move |y| across.clone().map(move |z| [y, z]))
            .flat_map(|[y, z]| (-TREE_RADIUS..=TREE_RADIUS).map(move |x| [x, y, z]));
        cells
            .map(move |[x, y, z]| [fx + x, fy + y, fz + z])
            .filter(|&[x, y, z]| self.block(x, y, z).is_some_and(|b| b.is_leaves()))
    }

    pub fn bears(&self) -> bool {
        matches!(self.kind, TreeKind::Apple)
    }

    /// What grows from a sapling.
    pub fn apple(foot: [i32; 3]) -> Self {
        Self { foot, trunk: 3 + (hash2(0xA8, foot[0], foot[2]) * 2.0) as i32, kind: TreeKind::Apple }
    }

    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        let (dx, dz) = ((x - self.foot[0]).abs(), (z - self.foot[2]).abs());
        let up = y - self.foot[1];
        if up < 0 || dx > self.radius() || dz > self.radius() {
            return None;
        }
        // Giants stand on three blocks, with roots around the foot.
        if self.thick() > 0
            && up < self.trunk
            && (dx.max(dz) <= 1 || up < 2 && dx + dz <= 3 - up && dx.min(dz) == 0)
        {
            return Some(Block::Wood);
        }
        if dx + dz == 0 && up < self.trunk {
            return Some(match self.kind {
                TreeKind::Cactus => Block::Cactus,
                TreeKind::Plant(b) => b,
                TreeKind::SilverBeech => Block::SilverWood,
                TreeKind::Cherry => Block::CherryWood,
                _ => Block::Wood,
            });
        }
        // Layers counted down from the tip.
        let down = self.trunk + 1 - up;
        let far = ((dx * dx + dz * dz) as f32).sqrt();
        // Uneven edges.
        let ragged = hash2(self.foot[0] as u64 ^ (self.foot[2] as u64) << 20, x * 64 + y, z);
        match self.kind {
            TreeKind::Cherry => {
                let reach = *[1.6, 3.0, 3.9, 3.4].get(usize::try_from(down).ok()?)?;
                (far <= reach - 0.8 * ragged).then_some(Block::CherryLeaves)
            }
            TreeKind::Cypress => {
                let reach = match down {
                    0 | 1 => 0.0,
                    _ if up < 1 => return None,
                    _ => 1.0,
                };
                (down >= 0 && far <= reach).then_some(Block::Needles)
            }
            TreeKind::Giant => {
                // A wide crown, and a smaller one further down.
                let ball = |middle: i32, wide: f32, tall: f32| {
                    (far / wide).hypot((down - middle) as f32 / tall) <= 1.0 - 0.17 * ragged
                };
                (ball(3, 5.4, 4.2) || ball(9, 4.2, 1.8)).then_some(Block::Leaves)
            }
            TreeKind::Palm => {
                // Four long fronds, and four short ones between them.
                let frond = match (dx.max(dz), dx.min(dz)) {
                    (long, 0) => down == 1 && long < 3 || down == 2 && long == 3 || down == 3 && long == 4,
                    (1, 1) => down == 1,
                    (2, 2) => down == 2,
                    _ => false,
                };
                frond.then_some(Block::PalmLeaves)
            }
            TreeKind::Apple => {
                // Round and low, so that the apples can be reached.
                let reach = *[1.5, 2.3, 2.3, 1.5].get(usize::try_from(down).ok()?)?;
                // Not inside the crown, where nobody sees or reaches them.
                let bears = far > reach - 1.0 && hash2(0xA9, x * 64 + y, z) < 0.3;
                (far <= reach).then_some(if bears { Block::AppleLeaves } else { Block::Leaves })
            }
            TreeKind::SilverBeech => {
                // Like an egg, high above the smooth trunk.
                let reach = *[1.5, 2.5, 3.2, 3.5, 3.0, 1.7].get(usize::try_from(down).ok()?)?;
                (far <= reach - 0.4 * ragged).then_some(Block::SilverLeaves)
            }
            TreeKind::Oak | TreeKind::Gloom => {
                let reach = match down {
                    0 => 1,
                    1 => 2,
                    2 | 3 => 3,
                    _ => return None,
                };
                let leaves =
                    if matches!(self.kind, TreeKind::Gloom) { Block::GloomLeaves } else { Block::Leaves };
                (dx + dz <= reach).then_some(leaves)
            }
            TreeKind::Spruce => {
                if down < 0 || up < 2 {
                    return None;
                }
                // Tapering tiers: every second layer is wider.
                let reach = if down == 0 { 0 } else { ((down + 1) / 3).min(2) + down % 2 };
                (dx + dz <= reach).then_some(Block::Needles)
            }
            TreeKind::Cactus | TreeKind::Plant(_) => None,
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Generator {
    pub fn new(seed: u64, world: i32) -> Self {
        let land = hash64(seed ^ hash64(world as u32 as u64));
        let ores = ORES.map(|o| o.share_in(world));
        let mut g = Self { seed, world, land, rivers: Rivers::new(seed), ores, lowland: None, home: None };
        if world == 0 {
            let [x, z] = g.banks().next().unwrap_or_default();
            g.lowland = Some(g.rivers.plot(x, z).0);
            g.home = Some(g.start());
        }
        g
    }

    /// Metres to the nearest shore, negative in natural water. Equal in all worlds.
    pub fn shore(&self, x: i32, z: i32) -> f32 {
        self.rivers.shore(x, z)
    }

    /// River current in m/s.
    pub fn current(&self, x: i32, z: i32) -> [f32; 2] {
        const STRENGTH: f32 = 1.5;
        self.rivers.flow(x, z).map(|v| v * STRENGTH)
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        if self.world == SHOWCASE {
            return Column { height: crate::showcase::GROUND - 1, biome: Biome::Forest, shore: 99.0 };
        }
        let (fx, fz) = (x as f32, z as f32);
        let shore = self.shore(x, z);
        if shore < 0.0 {
            let depth = 1.0 + 6.0 * smoothstep(0.0, 9.0, -shore) + 8.0 * smoothstep(20.0, 80.0, -shore);
            return Column { height: -1 - depth as i32, biome: Biome::River, shore };
        }
        // Climate fields, spread to use most of 0..1; worlds further below get colder. The middle of the land between
        // the rivers decides for all of it.
        let (plot, [mx, mz]) = self.rivers.plot(x, z);
        let field = |salt: u64, size: f32| {
            let v = fbm2(self.land ^ salt, mx / size, mz / size, 2);
            ((v - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0)
        };
        // The first world below is about as mild as home.
        let shift = (self.world + 1).min(0);
        let temperature = field(0x7E39, 900.0) + shift as f32 * 0.22;
        let humidity = field(0x4183, 700.0);
        let biome = if self.lowland == Some(plot) {
            Biome::Lowland
        } else if field(0xA5A5, 600.0) > 0.7 {
            Biome::Mountains
        } else if temperature < -0.1 {
            Biome::Ice
        } else if temperature < 0.28 {
            Biome::Snow
        } else if temperature > 0.72 {
            Biome::Desert
        } else if self.world < 0 {
            if humidity > 0.45 { Biome::Gloomwood } else { Biome::Mire }
        } else if humidity > 0.58 {
            Biome::Forest
        } else if humidity > 0.4 {
            Biome::Lowland
        } else {
            Biome::Steppe
        };

        // Half of the land in the worlds above looks like nowhere at home.
        let own = |salt: u64| hash2(self.land ^ salt, plot[0], plot[1]);
        let high = HIGH_LANDS.iter().filter(|h| h.0 <= self.world).count();
        let biome = if high > 0 && biome != Biome::Mountains && own(0xB10) < 0.55 {
            HIGH_LANDS[((own(0xB11) * high as f32) as usize).min(high - 1)].1
        } else {
            biome
        };

        let hills = fbm2(self.land, fx / 56.0, fz / 56.0, 4);
        let peak = match biome {
            Biome::Mountains => 0.35 + 0.65 * value2(self.land ^ 0xA5A5, fx / 240.0, fz / 240.0),
            _ => 0.0,
        };
        let dunes =
            if biome == Biome::Desert { 7.0 * value2(self.land ^ 0xD0, fx / 22.0, fz / 45.0) } else { 0.0 };
        let h = (hills * 20.0 + dunes) * smoothstep(-4.0, 70.0, shore)
            + peak * peak * 130.0 * (0.25 + hills) * smoothstep(10.0, 160.0, shore);
        // Gentle everywhere, but low ground stays as it is.
        let h = if biome == Biome::Lowland && h > LOW { LOW + (h - LOW) * 0.25 } else { h };
        let h = match biome {
            // Steep pale rocks.
            Biome::Crystal => {
                let rock = value2(self.land ^ 0xC4, fx / 17.0, fz / 17.0);
                h * 0.7 + 17.0 * smoothstep(0.58, 0.72, rock) * smoothstep(8.0, 40.0, shore)
            }
            Biome::Cherry if h > LOW => LOW + (h - LOW) * 0.55,
            // Flat, with round pools.
            Biome::Lagoon => {
                let pool = value2(self.land ^ 0x1A6, fx / 23.0, fz / 23.0);
                let deep = smoothstep(0.5, 0.75, pool) * smoothstep(9.0, 22.0, shore);
                if deep > 0.0 {
                    return Column { height: -1 - (deep * 4.0).ceil() as i32, biome, shore };
                }
                1.0 + h * 0.16
            }
            _ => h,
        };
        let height = (h as i32 - 1).clamp(-1, MAX_HEIGHT);
        Column { height, biome, shore }
    }

    /// Topmost ground block at a world column.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        self.column(x, z).height
    }

    /// Surface block and the soil below it.
    pub(crate) fn surface(&self, x: i32, z: i32, c: &Column) -> (Block, Block) {
        let ragged = c.height + (hash2(self.land ^ 0x3A, x, z) * 5.0) as i32;
        let (top, soil) = match c.biome {
            Biome::River if value2(self.seed ^ 0xBED, x as f32 / 9.0, z as f32 / 9.0) > 0.6 => {
                (Block::Gravel, Block::Gravel)
            }
            Biome::River => (Block::Sand, Block::Sand),
            Biome::Steppe => (Block::DryGrass, Block::Dirt),
            Biome::Forest | Biome::Lowland => (Block::Grass, Block::Dirt),
            Biome::Mountains if ragged > 58 => (Block::Snow, Block::Stone),
            Biome::Mountains if ragged > 34 => (Block::Stone, Block::Stone),
            Biome::Mountains => (Block::Grass, Block::Dirt),
            Biome::Snow => (Block::Snow, Block::Dirt),
            Biome::Desert => (Block::Sand, Block::Sandstone),
            Biome::Ice => (Block::Ice, Block::Ice),
            Biome::Gloomwood => (Block::GloomGrass, Block::Dirt),
            Biome::Mire if value2(self.land ^ 0x33, x as f32 / 7.0, z as f32 / 7.0) > 0.55 => {
                (Block::GloomGrass, Block::Mud)
            }
            Biome::Mire => (Block::Mud, Block::Mud),
            Biome::Cherry => (Block::PetalGrass, Block::Dirt),
            Biome::Lavender => (Block::LavenderGrass, Block::Dirt),
            Biome::Giants => (Block::MossGrass, Block::Dirt),
            Biome::Crystal => (Block::Chalk, Block::Chalk),
            Biome::Lagoon
                if c.height > 0 && value2(self.land ^ 0x6A, x as f32 / 9.0, z as f32 / 9.0) > 0.62 =>
            {
                (Block::Grass, Block::WhiteSand)
            }
            Biome::Lagoon => (Block::WhiteSand, Block::WhiteSand),
        };
        if self.world == QUARTZ_WORLD
            && (0.0..5.0).contains(&c.shore)
            && value2(self.land ^ 0x9C, x as f32 / 8.0, z as f32 / 8.0) > 0.6
        {
            return (Block::Quartz, Block::Quartz);
        }
        if c.shore < 5.0 && matches!(top, Block::Grass | Block::DryGrass) {
            return (Block::Sand, Block::Sand);
        }
        (top, soil)
    }

    /// The ore at a place in the rock, `depth` below the surface.
    fn ore(&self, x: i32, y: i32, z: i32, depth: i32) -> Option<Block> {
        let [cx, cy, cz] = [x, y, z].map(|v| v.div_euclid(VEIN_CELL));
        let r = |salt: u64| hash2(self.land ^ hash64(salt << 32 | cy as u32 as u64), cx, cz);
        let mut left = r(0x0E) / (0.7 + 0.6 * (depth as f32 / 50.0).min(1.0));
        let i = self.ores.iter().position(|share| {
            left -= share;
            left < 0.0
        })?;
        let ore = &ORES[i];
        let radius = ore.radius * (0.7 + 0.3 * r(0x0F));
        let from = |v: i32, salt: u64| {
            let middle = 1.5 + r(salt) * (VEIN_CELL - 3) as f32;
            v.rem_euclid(VEIN_CELL) as f32 + 0.5 - middle
        };
        let [dx, dy, dz] = [from(x, 0x10), from(y, 0x11), from(z, 0x12)];
        (dx * dx + dy * dy + dz * dz < radius * radius).then_some(ore.block)
    }

    /// Ground, water or air, without trees.
    fn ground(&self, x: i32, y: i32, z: i32, c: &Column) -> Block {
        if y > c.height {
            return if y < 0 && matches!(c.biome, Biome::River | Biome::Lagoon) {
                Block::Water
            } else {
                Block::Air
            };
        }
        if y <= BEDROCK_Y {
            return Block::Bedrock;
        }
        // 3 to 5 blocks of soil under the surface.
        let depth = c.height - y;
        if depth < 5 {
            let (top, soil) = self.surface(x, z, c);
            if depth == 0 {
                return top;
            }
            if depth < 3 + (hash2(self.land ^ 0x5011, x, z) * 3.0) as i32 {
                return soil;
            }
        }
        if c.biome == Biome::Crystal && y > 0 {
            return Block::Chalk;
        }
        if let Some(ore) = self.ore(x, y, z, depth) {
            return ore;
        }
        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
        if value3(self.land ^ 0x6A4E, fx / 7.0, fy / 5.0, fz / 7.0) > 0.8 {
            return Block::Gravel;
        }
        if y < SLATE_LEVEL + (value2(self.land ^ 0x51A7, fx / 20.0, fz / 20.0) * 8.0) as i32 {
            return Block::Slate;
        }
        if value3(self.land ^ 0x6247, fx / 9.0, fy / 6.0, fz / 9.0) > 0.78 {
            return Block::Granite;
        }
        Block::Stone
    }

    /// Trees that may reach into the columns x0..=x1, z0..=z1, always in the same order.
    pub(crate) fn trees(&self, [x0, x1]: [i32; 2], [z0, z1]: [i32; 2]) -> Vec<Tree> {
        let cells = |a: i32, b: i32| {
            (a - TREE_RADIUS).div_euclid(TREE_CELL)..=(b + TREE_RADIUS).div_euclid(TREE_CELL)
        };
        let mut found = Vec::new();
        for cz in cells(z0, z1) {
            for cx in cells(x0, x1) {
                let r = |salt: u64| hash2(self.land ^ salt, cx, cz);
                // Cheap test first: no biome has more trees than this.
                let chance = r(0x71);
                if chance > 0.7 {
                    continue;
                }
                let x = cx * TREE_CELL + (r(0x72) * TREE_CELL as f32) as i32;
                let z = cz * TREE_CELL + (r(0x73) * TREE_CELL as f32) as i32;
                if self.world == SHOWCASE && crate::showcase::is_lawn(x, z) {
                    continue;
                }
                let c = self.column(x, z);
                let kind = match c.biome {
                    Biome::Forest if r(0x74) < 0.8 => TreeKind::Oak,
                    Biome::Steppe | Biome::Lowland => TreeKind::Oak,
                    Biome::Desert => TreeKind::Cactus,
                    Biome::Gloomwood | Biome::Mire => TreeKind::Gloom,
                    Biome::Mountains if c.height >= TREE_LINE => continue,
                    Biome::Lagoon if c.height < 0 => continue,
                    Biome::Cherry => TreeKind::Cherry,
                    Biome::Lavender => TreeKind::Cypress,
                    Biome::Giants => TreeKind::Giant,
                    Biome::Lagoon => TreeKind::Palm,
                    _ => TreeKind::Spruce,
                };
                let bears = self.world >= 0 && r(0x76) < c.biome.apples();
                let growth = c.biome.growth();
                let banks = self.world == QUARTZ_WORLD && (6.5..20.0).contains(&c.shore);
                if banks && r(0x77) < SILVER_BEECHES {
                    let trunk = 6 + (r(0x75) * 3.0) as i32;
                    found.push(Tree { foot: [x, c.height + 1, z], trunk, kind: TreeKind::SilverBeech });
                } else if bears && chance < growth.trees.max(0.1) && c.shore > 6.0 {
                    found.push(Tree::apple([x, c.height + 1, z]));
                } else if chance < growth.trees && c.shore > 6.0 {
                    let more = if matches!(kind, TreeKind::Giant) { 8.0 } else { 4.0 };
                    let trunk = growth.trunk + (r(0x75) * more) as i32;
                    found.push(Tree { foot: [x, c.height + 1, z], trunk, kind });
                }
            }
        }
        // Bushes last: where a tree stands, the tree wins.
        for cz in z0.div_euclid(BUSH_CELL)..=z1.div_euclid(BUSH_CELL) {
            for cx in x0.div_euclid(BUSH_CELL)..=x1.div_euclid(BUSH_CELL) {
                let r = |salt: u64| hash2(self.land ^ salt, cx, cz);
                let chance = r(0x81);
                if chance > HOME_BUSHES {
                    continue;
                }
                let x = cx * BUSH_CELL + (r(0x82) * BUSH_CELL as f32) as i32;
                let z = cz * BUSH_CELL + (r(0x83) * BUSH_CELL as f32) as i32;
                let c = self.column(x, z);
                let far = self.home.map_or(f32::MAX, |[hx, hz]| ((x - hx) as f32).hypot((z - hz) as f32));
                let bare = matches!(c.biome, Biome::River | Biome::Lagoon)
                    || c.biome == Biome::Mountains && c.height >= TREE_LINE;
                let growth = c.biome.growth();
                // Below home nothing grows that fills the stomach, except under sky trees.
                let bushes = match self.world {
                    ..0 => 0.0,
                    _ if far < HOME_RADIUS => HOME_BUSHES,
                    _ => growth.bushes,
                };
                let hot = EMBERS.0.contains(&self.world) && !c.biome.is_cold();
                let (glowing, others) =
                    if hot { (Block::Emberflower, EMBERS.1) } else { (Block::Glowcap, growth.glowcaps) };
                let plant = if chance < bushes { Block::BerryBush } else { glowing };
                // The start itself stays free.
                if !bare && c.shore > 3.0 && far > 3.0 && chance < bushes + others {
                    found.push(Tree { foot: [x, c.height + 1, z], trunk: 1, kind: TreeKind::Plant(plant) });
                }
            }
        }
        // What covers the ground.
        if self.world >= HIGH_LANDS[0].0 {
            for cz in z0.div_euclid(2)..=z1.div_euclid(2) {
                for cx in x0.div_euclid(2)..=x1.div_euclid(2) {
                    let r = |salt: u64| hash2(self.land ^ salt, cx, cz);
                    let chance = r(0x91);
                    if chance > 0.85 {
                        continue;
                    }
                    let (x, z) = (cx * 2 + (r(0x92) * 2.0) as i32, cz * 2 + (r(0x93) * 2.0) as i32);
                    let c = self.column(x, z);
                    if c.biome.cover(r(0x94)).is_some_and(|(_, part)| chance < part) && c.shore > 6.0 {
                        let plant = c.biome.cover(r(0x94)).unwrap().0;
                        found.push(Tree {
                            foot: [x, c.height + 1, z],
                            trunk: 1,
                            kind: TreeKind::Plant(plant),
                        });
                    }
                }
            }
        }
        found
    }

    fn fill(&self, pos: ChunkPos, column: impl Fn(usize, usize) -> Column, trees: &[Tree]) -> Chunk {
        let mut chunk = Chunk::default();
        let s = CHUNK_SIZE as i32;
        let [ox, oy, oz] = pos.origin();
        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let c = column(lx, lz);
                for ly in 0..CHUNK_SIZE {
                    let y = oy + ly as i32;
                    if y > c.height && y >= 0 {
                        break;
                    }
                    chunk.set(lx, ly, lz, self.ground(ox + lx as i32, y, oz + lz as i32, &c));
                }
            }
        }
        for t in trees {
            let [fx, fy, fz] = t.foot;
            let wide = t.radius();
            for y in fy.max(oy)..(fy + t.trunk + 2).min(oy + s) {
                for z in (fz - wide).max(oz)..(fz + wide + 1).min(oz + s) {
                    for x in (fx - wide).max(ox)..(fx + wide + 1).min(ox + s) {
                        let [lx, ly, lz] = [x - ox, y - oy, z - oz].map(|v| v as usize);
                        if chunk.get(lx, ly, lz) == Block::Air
                            && let Some(b) = t.block(x, y, z)
                        {
                            chunk.set(lx, ly, lz, b);
                        }
                    }
                }
            }
        }
        chunk.compact();
        chunk
    }

    /// The chunks of one chunk column that can show a surface, lowest first. Everything below
    /// them is solid rock and everything above is air, so those chunks need not exist.
    pub fn surface_chunks(&self, cx: i32, cz: i32) -> Vec<(ChunkPos, Chunk)> {
        let s = CHUNK_SIZE as i32;
        let (ox, oz) = (cx * s, cz * s);
        // One more column on every side: a lower neighbour exposes this column's flank.
        let wide = CHUNK_SIZE + 2;
        let columns: Vec<Column> = (0..wide * wide)
            .map(|i| self.column(ox + (i % wide) as i32 - 1, oz + (i / wide) as i32 - 1))
            .collect();
        let trees = self.trees([ox, ox + s - 1], [oz, oz + s - 1]);
        let low = columns.iter().map(|c| c.height).min().unwrap_or(0);
        let ground = columns.iter().map(|c| c.height).max().unwrap_or(0).max(-1);
        let high = trees.iter().map(|t| t.foot[1] + t.trunk + 1).fold(ground, i32::max);
        (low.div_euclid(s)..=high.div_euclid(s))
            .map(|y| {
                let pos = ChunkPos::new(cx, y, cz);
                (pos, self.fill(pos, |x, z| columns[(z + 1) * wide + x + 1], &trees))
            })
            .collect()
    }

    /// Any single chunk.
    pub fn chunk(&self, pos: ChunkPos) -> Chunk {
        let s = CHUNK_SIZE as i32;
        let [ox, _, oz] = pos.origin();
        let trees = self.trees([ox, ox + s - 1], [oz, oz + s - 1]);
        self.fill(pos, |x, z| self.column(ox + x as i32, oz + z as i32), &trees)
    }

    /// Block at any world position, without building a chunk.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Block {
        match self.ground(x, y, z, &self.column(x, z)) {
            Block::Air => {
                self.trees([x, x], [z, z]).iter().find_map(|t| t.block(x, y, z)).unwrap_or_default()
            }
            b => b,
        }
    }

    /// Places on the bank of a river that goes on to the south, as the story does; from the origin outwards.
    fn banks(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        (0..200i32)
            .flat_map(|r| (-r..=r).flat_map(move |a| [[a, -r], [a, r], [-r, a], [r, a]]))
            .map(|p| p.map(|v| v * 12))
            .filter(|&[x, z]| {
                let wet = |z: i32| (-5..=5).any(|a| self.shore(x + a * 12, z) < -3.0);
                (12.0..22.0).contains(&self.shore(x, z)) && (-2..=5).all(|k| wet(z + k * 20))
            })
    }

    /// A friendly place to start: flat land close to a river, near the origin.
    pub fn start(&self) -> [i32; 2] {
        self.home
            .or_else(|| {
                self.banks().find(|&[x, z]| {
                    self.lowland.is_none_or(|l| l == self.rivers.plot(x, z).0)
                        && self.block(x, self.height(x, z) + 1, z) == Block::Air
                })
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn cells() -> impl Iterator<Item = [usize; 3]> {
        (0..CHUNK_SIZE)
            .flat_map(|y| (0..CHUNK_SIZE).flat_map(move |z| (0..CHUNK_SIZE).map(move |x| [x, y, z])))
    }

    #[test]
    fn chunks_match_block_lookup_including_trees() {
        let g = Generator::new(5, 0);
        let mut seen = HashSet::new();
        for (cx, cz) in [(0, 0), (-9, 4), (13, -7)] {
            for (pos, c) in g.surface_chunks(cx, cz) {
                let [ox, oy, oz] = pos.origin();
                let again = g.chunk(pos);
                for [x, y, z] in cells() {
                    assert_eq!(c.get(x, y, z), again.get(x, y, z));
                    if (x + z * 3) % 7 == 0 {
                        assert_eq!(c.get(x, y, z), g.block(ox + x as i32, oy + y as i32, oz + z as i32));
                    }
                    seen.insert(c.get(x, y, z));
                }
            }
        }
        assert!(
            seen.contains(&Block::Wood) || seen.contains(&Block::Cactus),
            "no tree in the sample: {seen:?}"
        );
    }

    #[test]
    fn beyond_the_surface_chunks_is_only_rock_and_air() {
        let g = Generator::new(8, 0);
        for (cx, cz) in [(3, 3), (-20, 11)] {
            let chunks = g.surface_chunks(cx, cz);
            let (low, high) = (chunks[0].0.y, chunks[chunks.len() - 1].0.y);
            let above = g.chunk(ChunkPos::new(cx, high + 1, cz));
            let below = g.chunk(ChunkPos::new(cx, low - 1, cz));
            assert!(above.is_empty());
            assert!(cells().all(|[x, y, z]| below.get(x, y, z).is_solid()));
        }
    }

    #[test]
    fn water_is_the_same_in_every_world_and_at_height_zero() {
        let (a, b) = (Generator::new(4, 0), Generator::new(4, 3));
        let (mut water, mut land_differs) = (0, false);
        for i in 0..160 {
            for k in 0..160 {
                let (x, z) = (i * 11 - 700, k * 11 - 500);
                let (ca, cb) = (a.column(x, z), b.column(x, z));
                assert_eq!(ca.biome == Biome::River, cb.biome == Biome::River);
                if ca.biome == Biome::River {
                    water += 1;
                    assert_eq!(ca.height, cb.height);
                    assert_eq!(a.block(x, -1, z), Block::Water);
                    assert_eq!(a.block(x, 0, z), Block::Air);
                } else {
                    assert!((-1..=MAX_HEIGHT).contains(&ca.height));
                    land_differs |= ca.height != cb.height;
                }
            }
        }
        assert!(water > 100 && land_differs);
    }

    #[test]
    fn home_and_the_worlds_above_have_all_mild_biomes() {
        let biomes = |world: i32| -> HashSet<Biome> {
            let g = Generator::new(1234, world);
            (0..10_000).map(|i| g.column((i % 100) * 120, (i / 100) * 120).biome).collect()
        };
        let home = biomes(0);
        for world in [0, 1, 4, 7, 30] {
            let here = biomes(world);
            for b in
                [Biome::Steppe, Biome::Forest, Biome::Lowland, Biome::Mountains, Biome::Snow, Biome::Desert]
            {
                assert!(here.contains(&b), "{b:?} missing in world {world}");
            }
            let more = HIGH_LANDS.iter().filter(|h| h.0 <= world).map(|h| h.1);
            assert_eq!(here, home.iter().copied().chain(more).collect(), "world {world}");
        }
        assert!(!home.contains(&Biome::Ice));
        assert!(biomes(-3).contains(&Biome::Ice));
        let below = biomes(-1);
        assert!(below.contains(&Biome::Gloomwood) && below.contains(&Biome::Mire));
        assert!(!below.contains(&Biome::Forest) && !biomes(1).contains(&Biome::Mire));
    }

    #[test]
    fn a_biome_ends_only_at_a_river() {
        for (seed, world) in [(731, 0), (1234, 0), (7, 2), (7, -1), (3, -3)] {
            let g = Generator::new(seed, world);
            let mut changes = 0;
            for line in 0..12 {
                let mut last: Option<Biome> = None;
                let mut other = None;
                for along in 0..1500 {
                    // Half of the lines go east, half south; steps are smaller than any river.
                    let (a, b) = (along * 4 - 3000, line * 431 - 2500);
                    let c = if line % 2 == 0 { g.column(a, b) } else { g.column(b, a) };
                    let here = (c.shore >= 0.0).then_some(c.biome);
                    assert!(
                        here.is_none() || last.is_none() || here == last,
                        "seed {seed} at {a} {b}: {last:?} {here:?}"
                    );
                    if let Some(biome) = here {
                        changes += (other.replace(biome) != Some(biome)) as i32;
                    }
                    last = here;
                }
            }
            assert!(changes > 20, "seed {seed} world {world}: {changes}");
        }
    }

    #[test]
    fn the_start_lies_in_flat_land_with_trees_and_bushes() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let g = Generator::new(seed, 0);
            let [x, z] = g.start();
            assert_eq!(g.column(x, z).biome, Biome::Lowland, "seed {seed}");
            let plot = g.rivers.plot(x, z).0;
            let around = (-40..40).flat_map(|a| (-40..40).map(move |b| [x + a * 12, z + b * 12]));
            let land: Vec<_> = around.filter(|&[x, z]| g.rivers.plot(x, z).0 == plot).collect();
            let top = land.iter().map(|&[x, z]| g.height(x, z)).max().unwrap();
            assert!(land.len() > 500 && top < 11, "seed {seed}: {top} m high");
            let all = g.trees([x - 60, x + 60], [z - 60, z + 60]);
            let bushes = all.iter().filter(|t| matches!(t.kind, TreeKind::Plant(_))).count();
            assert!(bushes > 30 && all.len() - bushes > 60, "seed {seed}: {bushes} of {}", all.len());
        }
    }

    #[test]
    fn ores_get_more_from_world_to_world_and_deeper_down() {
        let count = |world: i32, depth: i32| {
            let g = Generator::new(1234, world);
            let mut found = [0; ORES.len()];
            for x in 0..150 {
                for y in -40..0 {
                    for z in 0..150 {
                        if let Some(b) = g.ore(x, y, z, depth) {
                            found[ORES.iter().position(|o| o.block == b).unwrap()] += 1;
                        }
                    }
                }
            }
            found
        };
        let worlds: Vec<_> = (0..=RICHEST).map(|w| count(w, 25)).collect();
        for (i, ore) in ORES.iter().enumerate() {
            let of: Vec<_> = worlds.iter().map(|w| w[i]).collect();
            assert!(of[..ore.first as usize].iter().all(|&n| n == 0), "{:?}: {of:?}", ore.block);
            assert!(of[ore.first as usize] > 0, "{:?}: {of:?}", ore.block);
            // Neighbouring worlds may differ by chance, two steps never do.
            assert!(of[ore.first as usize..].windows(3).all(|w| w[2] > w[0]), "{:?}: {of:?}", ore.block);
        }
        assert!(count(3, 60).iter().sum::<i32>() > count(3, 5).iter().sum::<i32>() * 5 / 4);
        assert_eq!(count(-2, 25)[..4], [0; 4], "below as at home");
    }

    #[test]
    fn layers_from_top_to_bottom() {
        let g = Generator::new(1, 0);
        let mut seen = HashSet::new();
        for x in 0..64 {
            for y in BEDROCK_Y..=g.height(x, 7) {
                seen.insert(g.block(x, y, 7));
            }
            assert_eq!(g.block(x, BEDROCK_Y, 7), Block::Bedrock);
        }
        for b in [Block::Stone, Block::Slate, Block::Granite, Block::Gravel] {
            assert!(seen.contains(&b), "{b:?} never generated");
        }
    }

    #[test]
    fn berries_grow_around_the_start_and_are_rarer_elsewhere() {
        for seed in [1, 2, 1234] {
            let g = Generator::new(seed, 0);
            let [hx, hz] = g.start();
            let count = |x: i32, z: i32| {
                let around = g.trees([x - 40, x + 40], [z - 40, z + 40]);
                around.iter().filter(|t| matches!(t.kind, TreeKind::Plant(_))).count()
            };
            assert!(count(hx, hz) > 15, "seed {seed}: {}", count(hx, hz));
            assert!(count(hx + 400, hz) < count(hx, hz));
            assert_eq!(g.block(hx, g.height(hx, hz) + 1, hz), Block::Air);
        }
    }

    #[test]
    fn start_is_dry_land_near_water() {
        for seed in 0..5 {
            let g = Generator::new(seed, 0);
            let [x, z] = g.start();
            assert!((12.0..22.0).contains(&g.shore(x, z)), "seed {seed}");
        }
    }

    #[test]
    fn emberflowers_grow_only_in_two_worlds() {
        let count = |world| {
            let g = Generator::new(731, world);
            let plants = g.trees([-150, 150], [-150, 150]);
            plants.iter().filter(|t| matches!(t.kind, TreeKind::Plant(Block::Emberflower))).count()
        };
        assert_eq!([-3, 0, 1, 4, 6].map(count), [0; 5]);
        for world in EMBERS.0 {
            assert!(count(world) > 25, "world {world}: {}", count(world));
        }
    }

    #[test]
    fn silver_beeches_stand_on_the_banks_of_the_first_world() {
        for seed in [1, 2, 3, 42, 731, 1234] {
            let [x, z] = crate::story::ferryman_place(&Generator::new(seed, 0)).map(|v| v as i32);
            let logs = |world| -> i32 {
                let trees = Generator::new(seed, world).trees([x - 150, x + 150], [z - 150, z + 150]);
                let silver = trees.iter().filter(|t| matches!(t.kind, TreeKind::SilverBeech));
                silver.map(|t| t.trunk).sum()
            };
            assert_eq!([-1, 0, 2].map(logs), [0; 3]);
            assert!(logs(1) >= 2 * crate::story::SILVER.1 as i32, "seed {seed}: {}", logs(1));
        }
    }

    #[test]
    fn quartz_lies_on_the_banks_of_the_first_world() {
        for seed in [1, 2, 3, 42, 731, 1234] {
            let [x, z] = crate::story::ferryman_place(&Generator::new(seed, 0)).map(|v| v as i32);
            let count = |world| {
                let g = Generator::new(seed, world);
                let around = (x - 60..x + 60).flat_map(|x| (z - 60..z + 60).map(move |z| (x, z)));
                around.filter(|&(x, z)| g.surface(x, z, &g.column(x, z)).0 == Block::Quartz).count()
            };
            assert_eq!([-1, 0, 2].map(count), [0; 3]);
            assert!(count(1) > 20, "seed {seed}: {}", count(1));
        }
    }
}
