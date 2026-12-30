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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Block(Block),
    Stick,
    Tool(Tool, Material),
    Boat,
    Berries,
    /// Fat of creatures, burns well.
    Tallow,
    /// In the hand: build with board parts.
    Hammer,
    /// Only creatures of the worlds below carry these; a sky tree is made from them.
    SkyShard,
    ToughRoot,
    BogPearl,
}

use Item::{Berries, Boat, BogPearl, Hammer, SkyShard, Stick, Tallow, ToughRoot};
use Material as M;
use Tool as T;

/// Every item with the word used in saves and the console, and its display name.
pub const ITEMS: [(Item, &str, &str); 70] = [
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
    (Boat, "boat", "Ruderboot"),
    (Hammer, "hammer", "Bauhammer"),
    (Tallow, "tallow", "Talgklumpen"),
    (SkyShard, "sky_shard", "Himmelssplitter"),
    (ToughRoot, "tough_root", "Zähe Wurzel"),
    (BogPearl, "bog_pearl", "Moorperle"),
    (Item::Block(Block::SkyTree), "sky_tree", "Himmelsbaum"),
    (Item::Block(Block::Skyflower), "skyflower", "Himmelsblume"),
    (Item::Block(Block::GloomGrass), "gloom_grass", "Dämmergras"),
    (Item::Block(Block::GloomLeaves), "gloom_leaves", "Dämmerlaub"),
    (Item::Block(Block::Mud), "mud", "Schlamm"),
    (Item::Block(Block::Glowcap), "glowcap", "Leuchtpilz"),
    (Item::Block(Block::Emberflower), "emberflower", "Glutblume"),
    (Berries, "berries", "Beeren"),
    (Item::Block(Block::Torch), "torch", "Fackel"),
    (Item::Block(Block::BedHead), "bed", "Bett"),
    (Item::Block(Block::Bench), "bench", "Sitzbank"),
    (Item::Block(Block::Campfire), "campfire", "Lagerfeuer"),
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
            Some(Item::Tool(T::Axe, _)) => 12.0,
            Some(Item::Tool(..)) => 9.0,
            _ => 6.0,
        }
    }

    /// How much eating it fills.
    pub fn food(self) -> Option<f32> {
        (self == Berries).then_some(6.0)
    }

    pub fn from_id(id: &str) -> Option<Item> {
        ITEMS.iter().find(|(_, i, _)| *i == id).map(|(i, ..)| *i)
    }

    /// How many fit into one slot.
    pub fn stack(self) -> u32 {
        if matches!(self, Item::Tool(..) | Boat | Hammer) { 1 } else { 99 }
    }
}

impl Material {
    /// How many times faster than bare hands.
    pub fn speed(self) -> f32 {
        match self {
            Material::Wood => 2.5,
            Material::Stone => 4.5,
            Material::Granite => 7.0,
        }
    }
}

pub struct Recipe {
    pub result: Item,
    pub count: u32,
    pub needs: &'static [(Item, u32)],
    /// Only next to a workbench.
    pub workbench: bool,
}

const WOOD: Item = Item::Block(Block::Wood);
const PLANKS: Item = Item::Block(Block::Planks);
const STONE: Item = Item::Block(Block::Stone);
const BED: Item = Item::Block(Block::BedHead);

const fn hand(result: Item, count: u32, needs: &'static [(Item, u32)]) -> Recipe {
    Recipe { result, count, needs, workbench: false }
}

const fn bench(result: Item, needs: &'static [(Item, u32)]) -> Recipe {
    Recipe { result, count: 1, needs, workbench: true }
}

pub const RECIPES: [Recipe; 20] = [
    hand(PLANKS, 4, &[(WOOD, 1)]),
    hand(Stick, 4, &[(PLANKS, 2)]),
    hand(Hammer, 1, &[(PLANKS, 1), (Stick, 2)]),
    hand(Item::Block(Block::Workbench), 1, &[(PLANKS, 6), (WOOD, 1)]),
    hand(Item::Block(Block::Torch), 4, &[(WOOD, 1), (Stick, 2)]),
    hand(Item::Block(Block::Campfire), 1, &[(WOOD, 2), (Stick, 4)]),
    hand(Item::Block(Block::Bench), 2, &[(PLANKS, 4)]),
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
    hand(Item::Block(Block::Torch), 6, &[(Tallow, 1), (Stick, 2)]),
    bench(Boat, &[(PLANKS, 16), (Stick, 4)]),
    // Loot from below and warmth from above (user wish 2026-12-30).
    bench(
        Item::Block(Block::SkyTree),
        &[(SkyShard, 3), (ToughRoot, 2), (BogPearl, 1), (Item::Block(Block::Emberflower), 1)],
    ),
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

    pub fn can_craft(&self, recipe: &Recipe, at_workbench: bool) -> bool {
        (at_workbench || !recipe.workbench) && recipe.needs.iter().all(|&(i, n)| self.count(i) >= n)
    }

    /// Make a recipe once; false if something is missing or the result does not fit.
    pub fn craft(&mut self, recipe: &Recipe, at_workbench: bool) -> bool {
        if !self.can_craft(recipe, at_workbench) {
            return false;
        }
        let mut after = self.clone();
        for &(item, n) in recipe.needs {
            after.remove(item, n);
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
            inv.craft(r, bench)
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
    fn a_full_inventory_loses_nothing() {
        let mut inv = Inventory { slots: [Some((Boat, 1)); SLOTS] };
        inv.slots[3] = Some((WOOD, 2));
        let before = inv.clone();
        assert!(!inv.craft(&RECIPES[0], false));
        assert_eq!(inv, before);
    }
}
