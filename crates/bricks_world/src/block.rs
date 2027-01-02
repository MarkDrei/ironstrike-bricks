use crate::Item;
use crate::items::Tool;

/// One block type. Stored as a single byte per block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air = 0,
    Grass,
    Dirt,
    Stone,
    Sand,
    Snow,
    Gravel,
    Granite,
    /// Dark stone deep down.
    Slate,
    /// World floor, cannot be broken.
    Bedrock,
    // Saves store the numbers: only append, never reorder.
    Water,
    DryGrass,
    Wood,
    Leaves,
    Needles,
    Cactus,
    Sandstone,
    Ice,
    Ash,
    Planks,
    /// Stands in its cell as a 3D model, not as a cube.
    Workbench,
    /// Bears berries; picked ones bear again the next morning.
    BerryBush,
    PickedBush,
    Torch,
    /// A bed takes two cells next to each other.
    BedHead,
    BedFoot,
    // Below home.
    GloomGrass,
    GloomLeaves,
    Mud,
    Glowcap,
    /// Glows like embers, grows where summer never ends.
    Emberflower,
    /// Half a bench; two next to each other make a whole one.
    Bench,
    Campfire,
    /// Clear, glittering sand from the banks of the first world above.
    Quartz,
    /// The foot of a tree that brings the sky back, see `peace.rs`. The rest of it is only drawn.
    SkyTree,
    /// Grows around sky trees.
    Skyflower,
    // Dressed stones of the old buildings below home (`ruins.rs`), all with calm joints.
    Ashlar,
    Sunstone,
    Mossstone,
    /// Only the star hammer breaks it (`seconds_with`); `Runestone` is the same with glowing signs.
    Nightstone,
    Runestone,
    /// The three seals, and the flame behind the gate that they open.
    SealFrost,
    SealSun,
    SealFlood,
    Darkflame,
    /// Large hewn blocks for plinths, corners and bands of the same buildings.
    Darkstone,
    Redstone,
    // Lands of the worlds above.
    CherryLeaves,
    /// Grass with fallen petals.
    PetalGrass,
    LavenderGrass,
    Lavender,
    MossGrass,
    Fern,
    Chalk,
    CrystalRose,
    CrystalBlue,
    CrystalMint,
    WhiteSand,
    PalmLeaves,
    // Veins in the rock, see `generate::ORES`.
    Coal,
    CopperOre,
    IronOre,
    SilverOre,
    DiamondOre,
    StarOre,
    /// One of the eight cells of Marla's board (`wreck.rs`).
    Board,
    // Food (`next_morning`, `harvest`). The crown of an apple tree, with and without apples.
    AppleLeaves,
    PickedApples,
    /// Becomes an apple tree.
    Sapling,
    Wheat,
    WheatGreen,
    WheatSprout,
    Carrots,
    CarrotSprout,
    /// Raked ground, the only place for grain and carrots.
    Field,
    /// Bread is baked in it. Bolko draws the plan. Four blocks for where its back is, this one to -z.
    Oven,
    OvenEast,
    OvenSouth,
    OvenWest,
    /// Meat is roasted on it. Bolko's mirror image draws the plan.
    Grill,
    /// The silver beech stands on the banks of the first world above; Bolko needs its ashes for clear glass.
    SilverWood,
    SilverLeaves,
    /// Trunks in the cherry groves; Knut Ballast lines the chest of the boat with it.
    CherryWood,
}

impl Block {
    /// The block with this number, the reverse of `block as u8`.
    pub fn from_number(n: u8) -> Option<Block> {
        const ALL: [Block; 83] = [
            Block::Air,
            Block::Grass,
            Block::Dirt,
            Block::Stone,
            Block::Sand,
            Block::Snow,
            Block::Gravel,
            Block::Granite,
            Block::Slate,
            Block::Bedrock,
            Block::Water,
            Block::DryGrass,
            Block::Wood,
            Block::Leaves,
            Block::Needles,
            Block::Cactus,
            Block::Sandstone,
            Block::Ice,
            Block::Ash,
            Block::Planks,
            Block::Workbench,
            Block::BerryBush,
            Block::PickedBush,
            Block::Torch,
            Block::BedHead,
            Block::BedFoot,
            Block::GloomGrass,
            Block::GloomLeaves,
            Block::Mud,
            Block::Glowcap,
            Block::Emberflower,
            Block::Bench,
            Block::Campfire,
            Block::Quartz,
            Block::SkyTree,
            Block::Skyflower,
            Block::Ashlar,
            Block::Sunstone,
            Block::Mossstone,
            Block::Nightstone,
            Block::Runestone,
            Block::SealFrost,
            Block::SealSun,
            Block::SealFlood,
            Block::Darkflame,
            Block::Darkstone,
            Block::Redstone,
            Block::CherryLeaves,
            Block::PetalGrass,
            Block::LavenderGrass,
            Block::Lavender,
            Block::MossGrass,
            Block::Fern,
            Block::Chalk,
            Block::CrystalRose,
            Block::CrystalBlue,
            Block::CrystalMint,
            Block::WhiteSand,
            Block::PalmLeaves,
            Block::Coal,
            Block::CopperOre,
            Block::IronOre,
            Block::SilverOre,
            Block::DiamondOre,
            Block::StarOre,
            Block::Board,
            Block::AppleLeaves,
            Block::PickedApples,
            Block::Sapling,
            Block::Wheat,
            Block::WheatGreen,
            Block::WheatSprout,
            Block::Carrots,
            Block::CarrotSprout,
            Block::Field,
            Block::Oven,
            Block::OvenEast,
            Block::OvenSouth,
            Block::OvenWest,
            Block::Grill,
            Block::SilverWood,
            Block::SilverLeaves,
            Block::CherryWood,
        ];
        ALL.get(n as usize).copied()
    }

    /// Whether the block is a cube that hides the faces of its neighbours.
    pub fn is_cube(self) -> bool {
        self.is_solid()
            && !matches!(
                self,
                Block::Workbench
                    | Block::BedHead
                    | Block::BedFoot
                    | Block::Bench
                    | Block::SkyTree
                    | Block::Grill
            )
            && !self.is_seal()
            && self.oven_back().is_none()
    }

    const OVENS: [(Block, [i32; 2]); 4] = [
        (Block::Oven, [0, -1]),
        (Block::OvenEast, [1, 0]),
        (Block::OvenSouth, [0, 1]),
        (Block::OvenWest, [-1, 0]),
    ];

    /// The oven with its back in this direction, and the other way round.
    pub fn oven(back: [i32; 2]) -> Block {
        Self::OVENS.iter().find(|o| o.1 == back).map_or(Block::Oven, |o| o.0)
    }

    pub fn oven_back(self) -> Option<[i32; 2]> {
        Self::OVENS.iter().find(|o| o.0 == self).map(|o| o.1)
    }

    pub fn is_seal(self) -> bool {
        matches!(self, Block::SealFrost | Block::SealSun | Block::SealFlood)
    }

    /// Whether something can be built here.
    pub fn is_free(self) -> bool {
        matches!(self, Block::Air | Block::Water)
    }

    /// What trunks are made of.
    pub fn is_log(self) -> bool {
        matches!(self, Block::Wood | Block::SilverWood | Block::CherryWood)
    }

    pub fn is_leaves(self) -> bool {
        matches!(
            self,
            Block::Leaves
                | Block::Needles
                | Block::GloomLeaves
                | Block::CherryLeaves
                | Block::PalmLeaves
                | Block::AppleLeaves
                | Block::PickedApples
                | Block::SilverLeaves
        )
    }

    /// Shown as a 3D model; apples hang on a cube of leaves.
    pub fn is_model(self) -> bool {
        !self.is_free() && !self.is_cube() || self == Block::AppleLeaves
    }

    /// Small plants for eating, and what becomes one.
    pub fn is_crop(self) -> bool {
        use Block::*;
        matches!(self, Sapling | Wheat | WheatGreen | WheatSprout | Carrots | CarrotSprout)
    }

    /// What a tap picks: the item, how many at least, and what stays.
    pub fn harvest(self) -> Option<(Item, u32, Block)> {
        Some(match self {
            Block::BerryBush => (Item::Berries, 2, Block::PickedBush),
            Block::AppleLeaves => (Item::Apple, 1, Block::PickedApples),
            Block::Wheat => (Item::Block(Block::Wheat), 2, Block::WheatSprout),
            Block::Carrots => (Item::Carrot, 1, Block::CarrotSprout),
            _ => return None,
        })
    }

    /// What a plant has become at the next sunrise.
    pub fn next_morning(self) -> Option<Block> {
        Some(match self {
            Block::PickedBush => Block::BerryBush,
            Block::PickedApples => Block::AppleLeaves,
            Block::WheatSprout => Block::WheatGreen,
            Block::WheatGreen => Block::Wheat,
            Block::CarrotSprout => Block::Carrots,
            _ => return None,
        })
    }

    /// Whether bushes and saplings grow on it, and whether it can be raked.
    pub fn is_soil(self) -> bool {
        use Block::*;
        matches!(self, Grass | DryGrass | Dirt | PetalGrass | LavenderGrass | MossGrass)
    }

    /// Grass that spreads over bare earth (`World::spread_grass`); the gloomy one does not.
    pub fn is_grass(self) -> bool {
        self.is_soil() && self != Block::Dirt
    }

    /// What the player gets for breaking it.
    pub fn drops(self) -> Block {
        match self {
            Block::PickedBush => Block::BerryBush,
            Block::BedFoot => Block::BedHead,
            Block::OvenEast | Block::OvenSouth | Block::OvenWest => Block::Oven,
            Block::AppleLeaves => Block::Sapling,
            Block::PickedApples => Block::Leaves,
            Block::WheatGreen | Block::WheatSprout => Block::Wheat,
            Block::Carrots => Block::CarrotSprout,
            Block::Field => Block::Dirt,
            b => b,
        }
    }

    /// Whether the block stops the player.
    pub fn is_solid(self) -> bool {
        !self.is_free()
            && !matches!(self, Block::BerryBush | Block::PickedBush | Block::Torch)
            && !matches!(self, Block::Glowcap | Block::Emberflower | Block::Campfire | Block::Skyflower)
            && !matches!(self, Block::Darkflame | Block::Lavender | Block::Fern | Block::Board)
            && !self.is_crystal()
            && !self.is_crop()
    }

    pub fn is_ore(self) -> bool {
        crate::generate::ORES.iter().any(|o| o.block == self)
    }

    pub fn is_crystal(self) -> bool {
        matches!(self, Block::CrystalRose | Block::CrystalBlue | Block::CrystalMint)
    }

    /// Base colour in sRGB, 0..=255.
    pub fn srgb(self) -> [u8; 3] {
        match self {
            Block::Air => [0, 0, 0],
            Block::Grass => [94, 157, 52],
            Block::Dirt => [134, 96, 67],
            Block::Field => [104, 71, 47],
            Block::Stone => [125, 125, 125],
            Block::Sand => [219, 207, 163],
            Block::Snow => [240, 244, 250],
            Block::Gravel => [131, 125, 119],
            Block::Granite => [154, 108, 92],
            Block::Slate => [72, 74, 84],
            Block::Bedrock => [40, 40, 44],
            Block::Water => [255, 255, 255],
            Block::DryGrass => [172, 164, 84],
            Block::Wood => [104, 76, 48],
            Block::Leaves => [62, 124, 44],
            Block::Needles => [38, 84, 58],
            Block::Cactus => [72, 132, 66],
            Block::Sandstone => [196, 170, 116],
            Block::Ice => [160, 204, 236],
            Block::Ash => [78, 72, 74],
            Block::Planks
            | Block::Workbench
            | Block::BedHead
            | Block::BedFoot
            | Block::Bench
            | Block::Board => [176, 130, 80],
            Block::BerryBush | Block::PickedBush => [70, 130, 52],
            Block::Torch | Block::Campfire => [255, 190, 90],
            Block::Oven | Block::OvenEast | Block::OvenSouth | Block::OvenWest => [200, 130, 90],
            Block::Grill => [96, 92, 86],
            Block::GloomGrass => [74, 88, 92],
            Block::GloomLeaves => [92, 58, 104],
            Block::Mud => [84, 72, 62],
            Block::Glowcap => [110, 220, 210],
            Block::Emberflower => [255, 130, 50],
            Block::Quartz => [186, 200, 226],
            Block::SkyTree => [70, 110, 210],
            Block::Skyflower => [240, 220, 235],
            Block::Ashlar => [122, 130, 144],
            Block::Sunstone => [214, 178, 122],
            Block::Mossstone => [112, 126, 110],
            Block::Nightstone | Block::Runestone => [46, 43, 64],
            Block::SealFrost => [128, 170, 215],
            Block::SealSun => [226, 170, 60],
            Block::SealFlood => [70, 160, 126],
            Block::Darkflame => [150, 80, 230],
            Block::Darkstone => [70, 74, 90],
            Block::Redstone => [168, 94, 64],
            Block::CherryLeaves => [246, 168, 196],
            Block::PetalGrass => [118, 172, 78],
            Block::LavenderGrass => [126, 142, 92],
            Block::Lavender => [150, 110, 214],
            Block::MossGrass => [66, 122, 48],
            Block::Fern => [74, 142, 52],
            Block::Chalk => [196, 186, 212],
            Block::CrystalRose => [250, 130, 190],
            Block::CrystalBlue => [110, 180, 250],
            Block::CrystalMint => [120, 240, 200],
            Block::WhiteSand => [248, 242, 226],
            Block::PalmLeaves => [92, 168, 58],
            Block::SilverWood => [198, 202, 210],
            Block::SilverLeaves => [160, 200, 172],
            Block::CherryWood => [134, 62, 50],
            Block::AppleLeaves | Block::PickedApples => [84, 146, 48],
            Block::Sapling | Block::CarrotSprout | Block::Carrots => [88, 160, 60],
            Block::Wheat => [222, 184, 88],
            Block::WheatGreen | Block::WheatSprout => [128, 176, 72],
            // The ore itself is drawn into the stone.
            Block::Coal
            | Block::CopperOre
            | Block::IronOre
            | Block::SilverOre
            | Block::DiamondOre
            | Block::StarOre => [125, 125, 125],
        }
    }

    /// How long it takes to break with this in the hand, before skill and the speed of a tool. None: not at all.
    pub fn seconds_with(self, held: Option<Item>) -> Option<f32> {
        let hard = matches!(self, Block::Nightstone | Block::Runestone);
        if hard && held == Some(Item::StarHammer) { Some(4.0) } else { self.hand_seconds() }
    }

    /// Seconds to break it with bare hands; `None` = unbreakable.
    pub fn hand_seconds(self) -> Option<f32> {
        Some(match self {
            Block::Air | Block::Bedrock | Block::Water => return None,
            // A tap takes seals and the flame.
            Block::SealFrost | Block::SealSun | Block::SealFlood | Block::Darkflame => return None,
            // Until there is a tool for it, from a deeper world.
            Block::Nightstone | Block::Runestone => return None,
            Block::Torch | Block::Skyflower | Block::Lavender | Block::Fern => 0.1,
            Block::CherryLeaves | Block::PalmLeaves | Block::SilverLeaves => 0.3,
            Block::CrystalRose | Block::CrystalBlue | Block::CrystalMint => 2.0,
            Block::WhiteSand => 0.8,
            Block::PetalGrass | Block::LavenderGrass | Block::MossGrass => 1.0,
            Block::Chalk => 4.0,
            Block::Leaves | Block::Needles | Block::GloomLeaves | Block::Glowcap => 0.3,
            Block::Emberflower | Block::AppleLeaves | Block::PickedApples => 0.3,
            Block::Sapling
            | Block::Wheat
            | Block::WheatGreen
            | Block::WheatSprout
            | Block::Carrots
            | Block::CarrotSprout => 0.3,
            Block::Campfire => 1.0,
            Block::Snow => 0.6,
            Block::Sand | Block::Ash | Block::Quartz => 0.8,
            Block::Dirt | Block::Field | Block::Cactus | Block::BerryBush | Block::PickedBush => 0.9,
            Block::Grass | Block::DryGrass | Block::GloomGrass | Block::Mud => 1.0,
            Block::Gravel => 1.3,
            Block::Workbench | Block::BedHead | Block::BedFoot | Block::Bench | Block::Board => 1.5,
            Block::Planks => 2.0,
            Block::Oven | Block::OvenEast | Block::OvenSouth | Block::OvenWest | Block::Grill => 2.0,
            Block::Wood | Block::SilverWood | Block::CherryWood | Block::Ice | Block::SkyTree => 3.0,
            Block::Sandstone => 4.0,
            Block::Stone | Block::Ashlar | Block::Sunstone | Block::Mossstone => 6.0,
            Block::Darkstone | Block::Redstone => 7.0,
            Block::Granite => 8.0,
            Block::Coal => 7.0,
            Block::CopperOre => 9.0,
            Block::IronOre => 12.0,
            Block::SilverOre => 15.0,
            Block::DiamondOre => 20.0,
            Block::StarOre => 28.0,
            Block::Slate => 9.0,
        })
    }

    /// The tool that helps, and the skill that breaking it trains.
    pub fn tool(self) -> Option<Tool> {
        match self {
            Block::Stone
            | Block::Granite
            | Block::Slate
            | Block::Sandstone
            | Block::Ice
            | Block::Ashlar
            | Block::Sunstone
            | Block::Mossstone
            | Block::Darkstone
            | Block::Redstone
            | Block::Chalk
            | Block::Coal
            | Block::CopperOre
            | Block::IronOre
            | Block::SilverOre
            | Block::DiamondOre
            | Block::StarOre
            | Block::CrystalRose
            | Block::CrystalBlue
            | Block::CrystalMint
            | Block::Oven
            | Block::OvenEast
            | Block::OvenSouth
            | Block::OvenWest
            | Block::Grill => Some(Tool::Pickaxe),
            Block::Dirt
            | Block::Field
            | Block::Grass
            | Block::DryGrass
            | Block::GloomGrass
            | Block::Mud
            | Block::Sand
            | Block::Snow
            | Block::Gravel
            | Block::Ash
            | Block::Quartz
            | Block::PetalGrass
            | Block::LavenderGrass
            | Block::MossGrass
            | Block::WhiteSand => Some(Tool::Shovel),
            Block::Wood
            | Block::SilverWood
            | Block::CherryWood
            | Block::Planks
            | Block::Workbench
            | Block::Cactus
            | Block::BedHead
            | Block::BedFoot
            | Block::Bench
            | Block::Board
            | Block::SkyTree => Some(Tool::Axe),
            _ => None,
        }
    }

    /// Base colour in linear RGB, as GPUs expect vertex colours.
    pub fn linear(self) -> [f32; 3] {
        self.srgb().map(|c| srgb_to_linear(c as f32 / 255.0))
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ovens_keep_their_direction_and_are_one_item() {
        for back in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
            let b = Block::oven(back);
            assert_eq!((b.oven_back(), b.drops()), (Some(back), Block::Oven));
            assert!(b.is_solid() && b.is_model() && b.tool() == Some(Tool::Pickaxe));
        }
    }

    #[test]
    fn numbers_round_trip() {
        let all: Vec<Block> = (0..=255).map_while(Block::from_number).collect();
        assert_eq!(all.last(), Some(&Block::CherryWood), "add new blocks to from_number");
        assert!(all.iter().enumerate().all(|(i, &b)| b as usize == i));
    }

    #[test]
    fn air_is_not_solid() {
        assert!(!Block::Air.is_solid());
        assert!(!Block::Water.is_solid());
        assert!(Block::Stone.is_solid());
    }

    #[test]
    fn linear_colour_range() {
        assert_eq!(Block::Air.linear(), [0.0; 3]);
        let snow = Block::Snow.linear();
        assert!(snow.iter().all(|&c| c > 0.8 && c <= 1.0));
    }
}
