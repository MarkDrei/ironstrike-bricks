//! Things the player carries, and what can be made from them.

use crate::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Pickaxe,
    Shovel,
    Axe,
    Sword,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    Wood,
    Stone,
    /// Only from Bolko.
    Granite,
    // From ores, each better than the one before.
    Copper,
    Iron,
    Silver,
    Diamond,
    Star,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Block(Block),
    Stick,
    Tool(Tool, Material),
    /// In the bar it hangs on the left arm.
    Shield(Material),
    Boat,
    Berries,
    Apple,
    Carrot,
    Bread,
    /// From Korbin below: who has it gets meat from game (`hunt.rs`).
    Knife,
    Maggot,
    RawHare,
    RawVenison,
    RawBoar,
    RoastHare,
    RoastVenison,
    DriedBoar,
    /// Fat of creatures, burns well.
    Tallow,
    /// In the hand: build with board parts.
    Hammer,
    /// Makes fields; a quest will teach its recipe.
    Rake,
    /// Only creatures of the worlds below carry these; a sky tree is made from them.
    SkyShard,
    ToughRoot,
    BogPearl,
    /// Of a golem, for a light that reaches deeper.
    StoneHeart,
    /// From a fallen star. Nothing else breaks nightstone.
    StarHammer,
}

use Item::{Berries, Boat, BogPearl, Hammer, SkyShard, Stick, Tallow, ToughRoot};
use Material as M;
use Tool as T;

/// Every item with the word used in saves and the console, and its display name.
pub const ITEMS: [(Item, &str, &str); 128] = [
    (Item::Block(Block::Wood), "wood", "Holz"),
    (Item::Block(Block::Planks), "planks", "Bretter"),
    (Stick, "stick", "Stock"),
    (Item::Block(Block::Workbench), "workbench", "Werkbank"),
    (Item::Tool(T::Pickaxe, M::Wood), "wood_pickaxe", "Holzspitzhacke"),
    (Item::Tool(T::Shovel, M::Wood), "wood_shovel", "Holzschaufel"),
    (Item::Tool(T::Axe, M::Wood), "wood_axe", "Holzaxt"),
    (Item::Tool(T::Pickaxe, M::Stone), "stone_pickaxe", "Steinspitzhacke"),
    (Item::Tool(T::Shovel, M::Stone), "stone_shovel", "Steinschaufel"),
    (Item::Tool(T::Axe, M::Stone), "stone_axe", "Steinaxt"),
    (Item::Tool(T::Sword, M::Wood), "wood_sword", "Holzschwert"),
    (Item::Tool(T::Sword, M::Stone), "stone_sword", "Steinschwert"),
    (Item::Tool(T::Pickaxe, M::Granite), "granite_pickaxe", "Granitspitzhacke"),
    (Item::Tool(T::Shovel, M::Granite), "granite_shovel", "Granitschaufel"),
    (Item::Tool(T::Axe, M::Granite), "granite_axe", "Granitaxt"),
    (Item::Tool(T::Sword, M::Granite), "granite_sword", "Granitschwert"),
    (Item::Tool(T::Pickaxe, M::Copper), "copper_pickaxe", "Kupferspitzhacke"),
    (Item::Tool(T::Shovel, M::Copper), "copper_shovel", "Kupferschaufel"),
    (Item::Tool(T::Axe, M::Copper), "copper_axe", "Kupferaxt"),
    (Item::Tool(T::Sword, M::Copper), "copper_sword", "Kupferschwert"),
    (Item::Tool(T::Pickaxe, M::Iron), "iron_pickaxe", "Eisenspitzhacke"),
    (Item::Tool(T::Shovel, M::Iron), "iron_shovel", "Eisenschaufel"),
    (Item::Tool(T::Axe, M::Iron), "iron_axe", "Eisenaxt"),
    (Item::Tool(T::Sword, M::Iron), "iron_sword", "Eisenschwert"),
    (Item::Tool(T::Pickaxe, M::Silver), "silver_pickaxe", "Silberspitzhacke"),
    (Item::Tool(T::Shovel, M::Silver), "silver_shovel", "Silberschaufel"),
    (Item::Tool(T::Axe, M::Silver), "silver_axe", "Silberaxt"),
    (Item::Tool(T::Sword, M::Silver), "silver_sword", "Silberschwert"),
    (Item::Tool(T::Pickaxe, M::Diamond), "diamond_pickaxe", "Diamantspitzhacke"),
    (Item::Tool(T::Shovel, M::Diamond), "diamond_shovel", "Diamantschaufel"),
    (Item::Tool(T::Axe, M::Diamond), "diamond_axe", "Diamantaxt"),
    (Item::Tool(T::Sword, M::Diamond), "diamond_sword", "Diamantschwert"),
    (Item::Tool(T::Pickaxe, M::Star), "star_pickaxe", "Sternspitzhacke"),
    (Item::Tool(T::Shovel, M::Star), "star_shovel", "Sternschaufel"),
    (Item::Tool(T::Axe, M::Star), "star_axe", "Sternaxt"),
    (Item::Tool(T::Sword, M::Star), "star_sword", "Sternschwert"),
    (Item::Shield(M::Wood), "wood_shield", "Holzschild"),
    (Item::Shield(M::Copper), "copper_shield", "Kupferschild"),
    (Item::Shield(M::Iron), "iron_shield", "Eisenschild"),
    (Item::Shield(M::Silver), "silver_shield", "Silberschild"),
    (Item::Shield(M::Diamond), "diamond_shield", "Diamantschild"),
    (Item::Shield(M::Star), "star_shield", "Sternschild"),
    (Item::Block(Block::Coal), "coal", "Kohle"),
    (Item::Block(Block::CopperOre), "copper_ore", "Kupfererz"),
    (Item::Block(Block::IronOre), "iron_ore", "Eisenerz"),
    (Item::Block(Block::SilverOre), "silver_ore", "Silbererz"),
    (Item::Block(Block::DiamondOre), "diamond_ore", "Diamanterz"),
    (Item::Block(Block::StarOre), "star_ore", "Sternerz"),
    (Boat, "boat", "Ruderboot"),
    (Hammer, "hammer", "Bauhammer"),
    (Item::Rake, "rake", "Harke"),
    (Item::Block(Block::Field), "field", "Acker"),
    (Tallow, "tallow", "Talgklumpen"),
    (SkyShard, "sky_shard", "Himmelssplitter"),
    (ToughRoot, "tough_root", "Zähe Wurzel"),
    (BogPearl, "bog_pearl", "Moorperle"),
    (Item::StoneHeart, "stone_heart", "Steinherz"),
    (Item::StarHammer, "star_hammer", "Sternhammer"),
    (Item::Block(Block::SkyTree), "sky_tree", "Himmelsbaum"),
    (Item::Block(Block::Skyflower), "skyflower", "Himmelsblume"),
    (Item::Block(Block::GloomGrass), "gloom_grass", "Dämmergras"),
    (Item::Block(Block::GloomLeaves), "gloom_leaves", "Dämmerlaub"),
    (Item::Block(Block::Mud), "mud", "Schlamm"),
    (Item::Block(Block::Glowcap), "glowcap", "Leuchtpilz"),
    (Item::Block(Block::Emberflower), "emberflower", "Glutblume"),
    (Berries, "berries", "Beeren"),
    (Item::Apple, "apple", "Apfel"),
    (Item::Carrot, "carrot", "Karotte"),
    (Item::Bread, "bread", "Brot"),
    (Item::Block(Block::Wheat), "grain", "Getreide"),
    (Item::Block(Block::CarrotSprout), "carrot_seeds", "Karottensamen"),
    (Item::Block(Block::Sapling), "apple_sapling", "Apfelsetzling"),
    (Item::Block(Block::AppleLeaves), "apple_leaves", "Apfellaub"),
    (Item::Block(Block::PickedApples), "picked_apple_leaves", "Apfellaub ohne Äpfel"),
    (Item::Block(Block::Torch), "torch", "Fackel"),
    (Item::Block(Block::BedHead), "bed", "Bett"),
    (Item::Block(Block::Board), "board", "Wandtafel"),
    (Item::Block(Block::Bench), "bench", "Sitzbank"),
    (Item::Block(Block::Campfire), "campfire", "Lagerfeuer"),
    (Item::Block(Block::Oven), "oven", "Ofen"),
    (Item::Block(Block::Grill), "grill", "Grill"),
    (Item::Knife, "knife", "Jagdmesser"),
    (Item::Maggot, "maggot", "Made"),
    (Item::RawHare, "raw_hare", "Hasenfleisch"),
    (Item::RawVenison, "raw_venison", "Hirschfleisch"),
    (Item::RawBoar, "raw_boar", "Schweinefleisch"),
    (Item::RoastHare, "roast_hare", "Hasenbraten"),
    (Item::RoastVenison, "roast_venison", "Hirschbraten"),
    (Item::DriedBoar, "dried_boar", "Dörrfleisch"),
    (Item::Block(Block::BerryBush), "berry_bush", "Beerenstrauch"),
    (Item::Block(Block::Stone), "stone", "Stein"),
    (Item::Block(Block::Dirt), "dirt", "Erde"),
    (Item::Block(Block::Grass), "grass", "Gras"),
    (Item::Block(Block::DryGrass), "dry_grass", "Steppengras"),
    (Item::Block(Block::Sand), "sand", "Sand"),
    (Item::Block(Block::Quartz), "quartz", "Quarzsand"),
    (Item::Block(Block::Sandstone), "sandstone", "Sandstein"),
    (Item::Block(Block::Gravel), "gravel", "Kies"),
    (Item::Block(Block::Granite), "granite", "Granit"),
    (Item::Block(Block::Slate), "slate", "Schiefer"),
    (Item::Block(Block::Ashlar), "ashlar", "Mauerstein"),
    (Item::Block(Block::Sunstone), "sunstone", "Sonnenstein"),
    (Item::Block(Block::Mossstone), "mossstone", "Moosstein"),
    (Item::Block(Block::Darkstone), "darkstone", "Dunkelstein"),
    (Item::Block(Block::Redstone), "redstone", "Rotstein"),
    (Item::Block(Block::Nightstone), "nightstone", "Nachtstein"),
    (Item::Block(Block::Runestone), "runestone", "Runenstein"),
    (Item::Block(Block::Snow), "snow", "Schnee"),
    (Item::Block(Block::Ice), "ice", "Eis"),
    (Item::Block(Block::Ash), "ash", "Asche"),
    (Item::Block(Block::Leaves), "leaves", "Laub"),
    (Item::Block(Block::CherryLeaves), "cherry_leaves", "Kirschblüten"),
    (Item::Block(Block::PetalGrass), "petal_grass", "Blütengras"),
    (Item::Block(Block::LavenderGrass), "lavender_grass", "Hügelgras"),
    (Item::Block(Block::Lavender), "lavender", "Lavendel"),
    (Item::Block(Block::MossGrass), "moss_grass", "Moos"),
    (Item::Block(Block::Fern), "fern", "Farn"),
    (Item::Block(Block::Chalk), "chalk", "Kreidefels"),
    (Item::Block(Block::CrystalRose), "crystal_rose", "Rosenkristall"),
    (Item::Block(Block::CrystalBlue), "crystal_blue", "Himmelskristall"),
    (Item::Block(Block::CrystalMint), "crystal_mint", "Minzkristall"),
    (Item::Block(Block::WhiteSand), "white_sand", "Weißer Sand"),
    (Item::Block(Block::SilverWood), "silver_wood", "Silberholz"),
    (Item::Block(Block::SilverLeaves), "silver_leaves", "Silberlaub"),
    (Item::Block(Block::CherryWood), "cherry_wood", "Kirschholz"),
    (Item::Block(Block::PalmLeaves), "palm_leaves", "Palmwedel"),
    (Item::Block(Block::Needles), "needles", "Nadeln"),
    (Item::Block(Block::Cactus), "cactus", "Kaktus"),
];

impl Item {
    fn entry(self) -> &'static (Item, &'static str, &'static str) {
        ITEMS.iter().find(|(i, ..)| *i == self).unwrap_or(&ITEMS[0])
    }

    pub fn id(self) -> &'static str {
        self.entry().1
    }

    pub fn name(self) -> &'static str {
        self.entry().2
    }

    /// Damage of one blow with this in the hand.
    pub fn damage(item: Option<Item>) -> f32 {
        match item {
            Some(Item::Tool(T::Sword, M::Wood)) => 16.0,
            Some(Item::Tool(T::Sword, M::Stone)) => 24.0,
            Some(Item::Tool(T::Sword, M::Granite)) => 34.0,
            Some(Item::Tool(T::Sword, M::Copper)) => 40.0,
            Some(Item::Tool(T::Sword, M::Iron)) => 48.0,
            Some(Item::Tool(T::Sword, M::Silver)) => 57.0,
            Some(Item::Tool(T::Sword, M::Diamond)) => 68.0,
            Some(Item::Tool(T::Sword, M::Star)) => 82.0,
            Some(Item::StarHammer) => 40.0,
            Some(Item::Knife) => 20.0,
            Some(Item::Tool(T::Axe, _)) => 12.0,
            Some(Item::Tool(..)) => 9.0,
            _ => 6.0,
        }
    }

    /// How much eating it fills.
    pub fn food(self) -> Option<f32> {
        Some(match self {
            Berries => 6.0,
            Item::Carrot => 10.0,
            Item::Apple => 12.0,
            Item::Bread => 40.0,
            Item::Maggot => 4.0,
            Item::RoastHare => 50.0,
            Item::RoastVenison => 90.0,
            Item::DriedBoar => 40.0,
            _ => return None,
        })
    }

    /// Seconds for which eating it makes strong. Game is rare, so its meat does a lot (user decision 2027-01-01).
    pub fn strengthens(self) -> f32 {
        match self {
            Item::RoastHare => 120.0,
            Item::RoastVenison => 300.0,
            Item::DriedBoar => 600.0,
            _ => 0.0,
        }
    }

    pub fn from_id(id: &str) -> Option<Item> {
        ITEMS.iter().find(|(_, i, _)| *i == id).map(|(i, ..)| *i)
    }

    /// How many fit into one slot.
    pub fn stack(self) -> u32 {
        if matches!(self, Item::Tool(..) | Item::Shield(_) | Boat | Hammer | Item::StarHammer | Item::Knife) {
            1
        } else {
            99
        }
    }
}

impl Material {
    /// How many times faster than bare hands.
    pub fn speed(self) -> f32 {
        match self {
            Material::Wood => 2.5,
            Material::Stone => 4.5,
            Material::Granite => 7.0,
            Material::Copper => 9.0,
            Material::Iron => 12.0,
            Material::Silver => 15.0,
            Material::Diamond => 20.0,
            Material::Star => 28.0,
        }
    }

    /// sRGB colour of metals and gems.
    pub fn shine(self) -> Option<[f32; 3]> {
        Some(match self {
            Material::Wood | Material::Stone | Material::Granite => return None,
            Material::Copper => [0.86, 0.5, 0.32],
            Material::Iron => [0.74, 0.76, 0.8],
            Material::Silver => [0.93, 0.95, 1.0],
            Material::Diamond => [0.45, 0.9, 0.96],
            Material::Star => [0.72, 0.5, 1.0],
        })
    }
}

pub struct Recipe {
    pub result: Item,
    pub count: u32,
    pub needs: &'static [(Item, u32)],
    /// Only next to this block.
    pub at: Option<Block>,
}

impl Recipe {
    fn is_plan(&self) -> bool {
        matches!(self.result, Item::Block(Block::Oven | Block::Grill))
    }

    /// Whether the menu shows it: what is made of ore, grain or meat appears with it.
    pub fn is_listed(&self, bag: &Inventory) -> bool {
        let ore = |item| match item {
            Item::Block(b) => b.is_ore() || b == Block::Wheat,
            item => matches!(item, Item::RawHare | Item::RawVenison | Item::RawBoar),
        };
        // Whoever knows the plans of oven and grill asked for them.
        let first = self.needs.iter().find(|(i, _)| ore(*i) && !self.is_plan());
        first.is_none_or(|(i, _)| bag.count(*i) > 0)
    }
}

const COAL: Item = Item::Block(Block::Coal);
const WOOD: Item = Item::Block(Block::Wood);
const CHERRY: Item = Item::Block(Block::CherryWood);
const PLANKS: Item = Item::Block(Block::Planks);
const STONE: Item = Item::Block(Block::Stone);
const BED: Item = Item::Block(Block::BedHead);

const fn hand(result: Item, count: u32, needs: &'static [(Item, u32)]) -> Recipe {
    Recipe { result, count, needs, at: None }
}

const fn bench(result: Item, needs: &'static [(Item, u32)]) -> Recipe {
    Recipe { result, count: 1, needs, at: Some(Block::Workbench) }
}

const fn grill(result: Item, needs: &'static [(Item, u32)]) -> Recipe {
    Recipe { result, count: 1, needs, at: Some(Block::Grill) }
}

pub const RECIPES: [Recipe; 56] = [
    hand(PLANKS, 4, &[(WOOD, 1)]),
    hand(Stick, 4, &[(PLANKS, 2)]),
    hand(Hammer, 1, &[(PLANKS, 1), (Stick, 2)]),
    hand(Item::Block(Block::Workbench), 1, &[(PLANKS, 6), (WOOD, 1)]),
    hand(Item::Block(Block::Torch), 4, &[(WOOD, 1), (Stick, 2)]),
    hand(Item::Block(Block::Campfire), 1, &[(WOOD, 2), (Stick, 4)]),
    hand(Item::Block(Block::Bench), 2, &[(PLANKS, 4)]),
    bench(Item::Block(Block::Oven), &[(STONE, 12), (COAL, 2)]),
    Recipe { at: Some(Block::Oven), ..bench(Item::Bread, &[(Item::Block(Block::Wheat), 3)]) },
    hand(Item::Rake, 1, &[(PLANKS, 1), (Stick, 3)]),
    bench(Item::Block(Block::Grill), &[(STONE, 8), (Stick, 4), (COAL, 2)]),
    grill(Item::RoastHare, &[(Item::RawHare, 1)]),
    grill(Item::RoastVenison, &[(Item::RawVenison, 1)]),
    grill(Item::DriedBoar, &[(Item::RawBoar, 1), (COAL, 1)]),
    hand(Item::Knife, 1, &[(STONE, 2), (Stick, 1)]),
    // Stuffed with whatever grows nearby.
    bench(BED, &[(PLANKS, 6), (Item::Block(Block::Leaves), 8)]),
    bench(BED, &[(PLANKS, 6), (Item::Block(Block::Needles), 8)]),
    bench(Item::Tool(T::Pickaxe, M::Wood), &[(PLANKS, 3), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Wood), &[(PLANKS, 2), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Wood), &[(PLANKS, 3), (Stick, 2)]),
    bench(Item::Tool(T::Pickaxe, M::Stone), &[(STONE, 3), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Stone), &[(STONE, 2), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Stone), &[(STONE, 3), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Wood), &[(PLANKS, 2), (Stick, 1)]),
    bench(Item::Tool(T::Sword, M::Stone), &[(STONE, 2), (Stick, 1)]),
    bench(Item::Shield(M::Wood), &[(PLANKS, 5), (Stick, 2)]),
    hand(Item::Block(Block::Torch), 6, &[(Tallow, 1), (Stick, 2)]),
    bench(Boat, &[(PLANKS, 16), (Stick, 4)]),
    // Loot from below and warmth from above (user wish 2026-12-30).
    bench(
        Item::Block(Block::SkyTree),
        &[(SkyShard, 3), (ToughRoot, 2), (BogPearl, 1), (Item::Block(Block::Emberflower), 1)],
    ),
    bench(Item::Block(Block::Board), &[(PLANKS, 16), (Stick, 4)]),
    // Forged with coal; only listed while the ore is in the bag.
    hand(Item::Block(Block::Torch), 8, &[(COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Pickaxe, M::Copper), &[(Item::Block(Block::CopperOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Copper), &[(Item::Block(Block::CopperOre), 2), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Copper), &[(Item::Block(Block::CopperOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Copper), &[(Item::Block(Block::CopperOre), 2), (COAL, 1), (Stick, 1)]),
    bench(Item::Tool(T::Pickaxe, M::Iron), &[(Item::Block(Block::IronOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Iron), &[(Item::Block(Block::IronOre), 2), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Iron), &[(Item::Block(Block::IronOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Iron), &[(Item::Block(Block::IronOre), 2), (COAL, 1), (Stick, 1)]),
    bench(Item::Tool(T::Pickaxe, M::Silver), &[(Item::Block(Block::SilverOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Silver), &[(Item::Block(Block::SilverOre), 2), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Silver), &[(Item::Block(Block::SilverOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Silver), &[(Item::Block(Block::SilverOre), 2), (COAL, 1), (Stick, 1)]),
    bench(Item::Tool(T::Pickaxe, M::Diamond), &[(Item::Block(Block::DiamondOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Diamond), &[(Item::Block(Block::DiamondOre), 2), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Diamond), &[(Item::Block(Block::DiamondOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Diamond), &[(Item::Block(Block::DiamondOre), 2), (COAL, 1), (Stick, 1)]),
    bench(Item::Tool(T::Pickaxe, M::Star), &[(Item::Block(Block::StarOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Shovel, M::Star), &[(Item::Block(Block::StarOre), 2), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Axe, M::Star), &[(Item::Block(Block::StarOre), 3), (COAL, 1), (Stick, 2)]),
    bench(Item::Tool(T::Sword, M::Star), &[(Item::Block(Block::StarOre), 2), (COAL, 1), (Stick, 1)]),
    bench(Item::Shield(M::Copper), &[(Item::Block(Block::CopperOre), 3), (COAL, 1), (PLANKS, 4)]),
    bench(Item::Shield(M::Iron), &[(Item::Block(Block::IronOre), 3), (COAL, 1), (PLANKS, 4)]),
    bench(Item::Shield(M::Silver), &[(Item::Block(Block::SilverOre), 3), (COAL, 1), (PLANKS, 4)]),
    bench(Item::Shield(M::Diamond), &[(Item::Block(Block::DiamondOre), 3), (COAL, 1), (PLANKS, 4)]),
    bench(Item::Shield(M::Star), &[(Item::Block(Block::StarOre), 3), (COAL, 1), (PLANKS, 4)]),
];

/// Slots of the bar at the bottom of the screen; they are the first ones of the inventory.
pub const BAR: usize = 9;
pub const SLOTS: usize = 4 * BAR;

pub type Slot = Option<(Item, u32)>;

#[derive(Clone, Debug, PartialEq)]
pub struct Inventory {
    pub slots: [Slot; SLOTS],
}

impl Default for Inventory {
    fn default() -> Self {
        Self { slots: [None; SLOTS] }
    }
}

impl Inventory {
    pub fn count(&self, item: Item) -> u32 {
        self.slots.iter().flatten().filter(|(i, _)| *i == item).map(|(_, n)| n).sum()
    }

    /// Put items away: first onto equal ones, then into free slots. Returns how many did not fit.
    pub fn add(&mut self, item: Item, mut n: u32) -> u32 {
        for fresh in [false, true] {
            for slot in &mut self.slots {
                let have = match slot {
                    Some((i, have)) if *i == item && !fresh => *have,
                    None if fresh => 0,
                    _ => continue,
                };
                let put = n.min(item.stack().saturating_sub(have));
                if put > 0 {
                    *slot = Some((item, have + put));
                    n -= put;
                }
            }
        }
        n
    }

    /// Take one item out of a slot.
    pub fn take_one(&mut self, slot: usize) {
        if let Some((item, n)) = self.slots[slot] {
            self.slots[slot] = (n > 1).then_some((item, n - 1));
        }
    }

    pub fn remove(&mut self, item: Item, mut n: u32) {
        // From the back, so the bar keeps its things longest.
        for slot in self.slots.iter_mut().rev() {
            if let Some((i, have)) = *slot
                && i == item
            {
                let gone = n.min(have);
                *slot = (have > gone).then_some((item, have - gone));
                n -= gone;
            }
        }
    }

    /// Move a stack: joins equal items, otherwise the slots change places.
    pub fn shift(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        if let (Some((a, n)), Some((b, m))) = (self.slots[from], self.slots[to])
            && a == b
            && m < a.stack()
        {
            let put = n.min(a.stack() - m);
            self.slots[to] = Some((a, m + put));
            self.slots[from] = (n > put).then_some((a, n - put));
            return;
        }
        self.slots.swap(from, to);
    }

    /// `at`: what stands within reach.
    pub fn can_craft(&self, recipe: &Recipe, at: &[Block]) -> bool {
        recipe.at.is_none_or(|b| at.contains(&b)) && recipe.needs.iter().all(|&(i, n)| self.stock(i) >= n)
    }

    /// How many there are for crafting: cherry wood is as good as any.
    pub fn stock(&self, item: Item) -> u32 {
        self.count(item) + if item == WOOD { self.count(CHERRY) } else { 0 }
    }

    /// Make a recipe once; false if something is missing or the result does not fit.
    pub fn craft(&mut self, recipe: &Recipe, at: &[Block]) -> bool {
        if !self.can_craft(recipe, at) {
            return false;
        }
        let mut after = self.clone();
        for &(item, n) in recipe.needs {
            after.remove(item, n);
            // What was missing of the other wood.
            if item == WOOD {
                after.remove(CHERRY, n.saturating_sub(self.count(WOOD)));
            }
        }
        if after.add(recipe.result, recipe.count) > 0 {
            return false;
        }
        *self = after;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_is_listed_once_and_every_breakable_block_can_be_carried() {
        for (item, id, name) in ITEMS {
            assert_eq!(Item::from_id(id), Some(item));
            assert_eq!((item.id(), item.name()), (id, name));
        }
        for b in (0..=255).map_while(Block::from_number).filter(|b| b.hand_seconds().is_some()) {
            assert!(ITEMS.iter().any(|(i, ..)| *i == Item::Block(b.drops())), "{b:?}");
        }
        for r in &RECIPES {
            assert!(r.needs.iter().chain([&(r.result, 1)]).all(|(i, _)| ITEMS.iter().any(|(k, ..)| k == i)));
        }
    }

    #[test]
    fn cherry_wood_is_used_when_the_other_runs_out() {
        let mut inv = Inventory::default();
        inv.add(WOOD, 1);
        inv.add(CHERRY, 3);
        let fire = RECIPES.iter().find(|r| r.result == Item::Block(Block::Campfire)).unwrap();
        inv.add(Stick, 8);
        assert!(inv.craft(fire, &[]) && inv.count(WOOD) == 0 && inv.count(CHERRY) == 2);
        assert!(inv.craft(fire, &[]) && inv.count(CHERRY) == 0 && !inv.can_craft(fire, &[]));
    }

    #[test]
    fn stacks_fill_up_and_overflow() {
        let mut inv = Inventory::default();
        assert_eq!(inv.add(STONE, 150), 0);
        assert_eq!(inv.slots[..3], [Some((STONE, 99)), Some((STONE, 51)), None]);
        assert_eq!(inv.add(Boat, 40), 40 - (SLOTS as u32 - 2));
        assert_eq!(inv.add(STONE, 50), 2);
        assert_eq!(inv.count(STONE), 198);
    }

    #[test]
    fn moving_stacks_joins_or_swaps() {
        let mut inv = Inventory::default();
        inv.slots[0] = Some((STONE, 60));
        inv.slots[1] = Some((STONE, 60));
        inv.slots[2] = Some((Stick, 1));
        inv.shift(0, 1);
        assert_eq!(inv.slots[..2], [Some((STONE, 21)), Some((STONE, 99))]);
        inv.shift(0, 2);
        assert_eq!(inv.slots[0], Some((Stick, 1)));
        inv.shift(0, 0);
        assert_eq!(inv.slots[0], Some((Stick, 1)));
        inv.take_one(0);
        assert_eq!(inv.slots[0], None);
    }

    #[test]
    fn from_a_few_logs_to_stone_tools() {
        let mut inv = Inventory::default();
        let make = |inv: &mut Inventory, id: &str, bench: bool| {
            let r = RECIPES.iter().find(|r| r.result.id() == id).unwrap();
            inv.craft(r, if bench { &[Block::Workbench] } else { &[] })
        };
        inv.add(WOOD, 5);
        for _ in 0..4 {
            assert!(make(&mut inv, "planks", false));
        }
        assert!(make(&mut inv, "stick", false));
        assert!(make(&mut inv, "workbench", false));
        assert_eq!(inv.count(WOOD), 0);
        assert!(!make(&mut inv, "wood_pickaxe", false), "needs the workbench");
        assert!(make(&mut inv, "wood_pickaxe", true));
        assert!(!make(&mut inv, "stone_axe", true), "no stone yet");
        inv.add(STONE, 3);
        assert!(make(&mut inv, "stone_axe", true));
        assert_eq!((inv.count(Stick), inv.count(STONE)), (0, 0));
    }

    #[test]
    fn ore_and_coal_become_tools() {
        let recipe = RECIPES.iter().find(|r| r.result.id() == "iron_pickaxe").unwrap();
        let mut inv = Inventory::default();
        inv.add(COAL, 1);
        inv.add(Stick, 2);
        assert!(!recipe.is_listed(&inv) && RECIPES[0].is_listed(&inv));
        inv.add(Item::Block(Block::IronOre), 3);
        assert!(recipe.is_listed(&inv) && inv.craft(recipe, &[Block::Workbench]));
        assert_eq!(inv.slots.iter().flatten().count(), 1, "all used up");
        // Every kind is better than the one before.
        let kinds = [M::Wood, M::Stone, M::Granite, M::Copper, M::Iron, M::Silver, M::Diamond, M::Star];
        let sword = |m| Item::damage(Some(Item::Tool(T::Sword, m)));
        assert!(kinds.windows(2).all(|k| k[0].speed() < k[1].speed() && sword(k[0]) < sword(k[1])));
    }

    #[test]
    fn bread_needs_an_oven() {
        let recipe = RECIPES.iter().find(|r| r.result == Item::Bread).unwrap();
        let mut inv = Inventory::default();
        inv.add(Item::Block(Block::Wheat), 3);
        assert!(!inv.craft(recipe, &[Block::Workbench]) && inv.craft(recipe, &[Block::Oven]));
    }

    #[test]
    fn a_full_inventory_loses_nothing() {
        let mut inv = Inventory { slots: [Some((Boat, 1)); SLOTS] };
        inv.slots[3] = Some((WOOD, 2));
        let before = inv.clone();
        assert!(!inv.craft(&RECIPES[0], &[]));
        assert_eq!(inv, before);
    }
}
