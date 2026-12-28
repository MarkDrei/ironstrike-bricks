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
}

impl Block {
    /// The block with this number, the reverse of `block as u8`.
    pub fn from_number(n: u8) -> Option<Block> {
        const ALL: [Block; 19] = [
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
        ];
        ALL.get(n as usize).copied()
    }

    /// Whether the block fills its cell and hides the faces of its neighbours.
    pub fn is_solid(self) -> bool {
        !matches!(self, Block::Air | Block::Water)
    }

    /// Base colour in sRGB, 0..=255.
    pub fn srgb(self) -> [u8; 3] {
        match self {
            Block::Air => [0, 0, 0],
            Block::Grass => [94, 157, 52],
            Block::Dirt => [134, 96, 67],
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
        }
    }

    /// Name shown to the player.
    pub fn name(self) -> &'static str {
        match self {
            Block::Air => "Luft",
            Block::Grass => "Gras",
            Block::Dirt => "Erde",
            Block::Stone => "Stein",
            Block::Sand => "Sand",
            Block::Snow => "Schnee",
            Block::Gravel => "Kies",
            Block::Granite => "Granit",
            Block::Slate => "Schiefer",
            Block::Bedrock => "Grundgestein",
            Block::Water => "Wasser",
            Block::DryGrass => "Steppengras",
            Block::Wood => "Holz",
            Block::Leaves => "Laub",
            Block::Needles => "Nadeln",
            Block::Cactus => "Kaktus",
            Block::Sandstone => "Sandstein",
            Block::Ice => "Eis",
            Block::Ash => "Asche",
        }
    }

    /// Seconds of holding to break it; `None` = unbreakable.
    pub fn break_seconds(self) -> Option<f32> {
        match self {
            Block::Air | Block::Bedrock | Block::Water => None,
            Block::Snow | Block::Leaves | Block::Needles => Some(0.3),
            Block::Dirt | Block::Sand | Block::Ash | Block::Cactus => Some(0.5),
            Block::Grass | Block::DryGrass | Block::Gravel => Some(0.6),
            Block::Wood | Block::Ice => Some(1.0),
            Block::Sandstone => Some(1.2),
            Block::Stone => Some(1.5),
            Block::Granite => Some(1.8),
            Block::Slate => Some(2.2),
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
    fn numbers_round_trip() {
        let all: Vec<Block> = (0..=255).map_while(Block::from_number).collect();
        assert_eq!(all.last(), Some(&Block::Ash), "add new blocks to from_number");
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
