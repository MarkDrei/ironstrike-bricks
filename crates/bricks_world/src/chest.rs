//! The chest in the boat: nothing else brings things from one world to another, every world keeps its own bag
//! (user decision 2027-01-01). At first it takes what once grew, and more with each lining of Knut Ballast (`knut.rs`).

use crate::Block;
use crate::items::{Inventory, Item, Material, SLOTS, Slot};
use crate::knut::{self, LININGS};

pub const CHEST: usize = 3;
/// Of one kind in a slot.
pub const ROOM: u32 = 20;
const FULL: &str = "So viel passt nicht in ein Fach.";

pub type Chest = [Slot; CHEST];

/// What it takes with these linings.
pub fn rule(linings: u32) -> String {
    let more: Vec<_> =
        LININGS.iter().enumerate().filter(|(i, _)| linings & 1 << i != 0).map(|(_, l)| l.takes).collect();
    match more.is_empty() {
        true => "Nimmt nur mit, was einmal gewachsen ist. 20 Stück je Fach.".into(),
        false => format!("Nimmt mit: was gewachsen ist, {}. 20 Stück je Fach.", more.join(", ")),
    }
}

fn is_grown(item: Item) -> bool {
    use Block::*;
    match item {
        Item::Block(b) => matches!(
            b,
            Wood | SilverWood
                | SilverLeaves
                | CherryWood
                | Planks
                | Leaves
                | CherryLeaves
                | Needles
                | PalmLeaves
                | GloomLeaves
                | AppleLeaves
                | PickedApples
                | Cactus
                | Fern
                | Lavender
                | Skyflower
                | Glowcap
                | Emberflower
                | BerryBush
                | Sapling
                | Wheat
                | CarrotSprout
                | Torch
                | BedHead
                | Board
                | Bench
                | Campfire
                | Workbench
        ),
        Item::Tool(_, m) | Item::Shield(m) => m == Material::Wood,
        Item::Stick | Item::Boat | Item::Hammer | Item::Rake | Item::Tallow | Item::ToughRoot => true,
        Item::RawHare | Item::RawVenison | Item::RawBoar => true,
        _ => item.food().is_some(),
    }
}

/// Why the chest with these linings does not take this: how it feels to the one who tries.
pub fn refusal(item: Item, linings: u32) -> Option<&'static str> {
    use Block::*;
    let (lining, words) = match item {
        _ if is_grown(item) => return None,
        Item::Tool(..) | Item::Shield(_) | Item::Knife | Item::StarHammer => (
            knut::TOOLS,
            "Über der Truhe zieht es nach unten, als hätte der Fluss eine Hand danach ausgestreckt. Du hältst es gerade noch fest.",
        ),
        Item::SkyShard | Item::BogPearl | Item::StoneHeart | Item::Block(SkyTree) => {
            (knut::LOOT, "Dir wird kalt bis in die Ellbogen. Dann klappt der Deckel zu, ganz von allein.")
        }
        _ => (
            match item {
                Item::Block(Coal | CopperOre | IronOre) => knut::METAL,
                Item::Block(SilverOre | DiamondOre | StarOre) => knut::TREASURE,
                _ => knut::STONE,
            },
            "Je näher es der Truhe kommt, desto schwerer wird es. Das Boot ächzt und sinkt. Du nimmst es lieber zurück.",
        ),
    };
    (linings & lining == 0).then_some(words)
}

/// Moves a stack between two places; those from `SLOTS` on are in the chest. Returns why that does not work.
pub fn shift(
    bag: &mut Inventory,
    chest: &mut Chest,
    linings: u32,
    from: usize,
    to: usize,
) -> Option<&'static str> {
    if from.max(to) < SLOTS {
        bag.shift(from, to);
        return None;
    }
    let at = |i: usize| if i < SLOTS { bag.slots[i] } else { chest[i - SLOTS] };
    let why = |i: usize, item: Item| refusal(item, linings).filter(|_| i >= SLOTS);
    let room = |i: usize, item: Item| if i < SLOTS { item.stack() } else { item.stack().min(ROOM) };
    let (item, n) = at(from).filter(|_| from != to)?;
    if let Some(words) = why(to, item) {
        return Some(words);
    }
    let (left, put) = match at(to) {
        // They change places.
        Some((other, m)) if other != item => {
            if let Some(words) = why(from, other) {
                return Some(words);
            }
            if n > room(to, item) || m > room(from, other) {
                return Some(FULL);
            }
            (Some((other, m)), n)
        }
        there => {
            let have = there.map_or(0, |(_, m)| m);
            let goes = n.min(room(to, item).saturating_sub(have));
            if goes == 0 {
                return Some(FULL);
            }
            ((n > goes).then_some((item, n - goes)), have + goes)
        }
    };
    for (i, slot) in [(from, left), (to, Some((item, put)))] {
        *if i < SLOTS { &mut bag.slots[i] } else { &mut chest[i - SLOTS] } = slot;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Tool;
    use crate::story::{DEBT, HEARTS, ORE, SILVER};

    const PLANKS: Item = Item::Block(Block::Planks);
    const STONE: Item = Item::Block(Block::Stone);

    #[test]
    fn every_lining_lets_more_through() {
        let grown =
            [PLANKS, Item::Berries, Item::Tool(Tool::Sword, Material::Wood), Item::Bread, Item::Hammer];
        // Quests need these before Knut has done anything.
        let quests =
            [SILVER.0, DEBT.0, Item::Carrot, Item::Block(Block::Wheat), Item::RawBoar, Item::RoastHare];
        for item in grown.into_iter().chain(quests) {
            assert_eq!(refusal(item, 0), None, "{item:?}");
        }
        let block = Item::Block;
        let taken: [&[Item]; 5] = [
            &[STONE, block(Block::Quartz), block(Block::CrystalMint)],
            &[block(Block::IronOre), block(Block::Coal)],
            &[ORE.0, block(Block::DiamondOre)],
            &[HEARTS.0, Item::SkyShard],
            &[Item::Tool(Tool::Axe, Material::Stone), Item::Knife, Item::StarHammer],
        ];
        for (i, items) in taken.iter().enumerate() {
            for item in items.iter() {
                assert!(
                    refusal(*item, 31 & !(1 << i)).is_some() && refusal(*item, 1 << i).is_none(),
                    "{item:?}"
                );
            }
        }
        assert!(rule(0).contains("nur") && rule(9).contains("ist, Stein, Beute."));
    }

    #[test]
    fn stacks_move_in_and_out() {
        let (mut bag, mut chest) = (Inventory::default(), Chest::default());
        bag.slots[0] = Some((PLANKS, 50));
        bag.slots[1] = Some((STONE, 5));
        bag.slots[2] = Some((Item::Stick, 30));
        assert_eq!(shift(&mut bag, &mut chest, 0, 0, SLOTS), None);
        assert_eq!((bag.slots[0], chest[0]), (Some((PLANKS, 30)), Some((PLANKS, ROOM))));
        assert_eq!(shift(&mut bag, &mut chest, 0, 0, SLOTS), Some(FULL));
        assert_eq!(shift(&mut bag, &mut chest, 0, 2, SLOTS), Some(FULL), "too many to change places");
        // Stone gets in neither by itself nor by changing places.
        assert!(shift(&mut bag, &mut chest, 0, 1, SLOTS + 1).is_some());
        assert!(shift(&mut bag, &mut chest, 0, SLOTS, 1).is_some());
        assert_eq!((bag.slots[1], chest[1]), (Some((STONE, 5)), None));
        assert_eq!(shift(&mut bag, &mut chest, 0, SLOTS, SLOTS + 2), None);
        assert_eq!(shift(&mut bag, &mut chest, 0, SLOTS + 2, 0), None);
        assert_eq!((bag.slots[0], chest), (Some((PLANKS, 50)), Chest::default()));
    }
}
