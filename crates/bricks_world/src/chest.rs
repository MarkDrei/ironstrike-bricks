//! The chest in the boat: nothing else brings things from one world to another, every world keeps its own bag
//! (user decision 2027-01-01). So far it takes what once grew; more comes with the quest line of Knut Ballast.

use crate::Block;
use crate::items::{Inventory, Item, Material, SLOTS, Slot};

pub const CHEST: usize = 3;
/// Of one kind in a slot.
pub const ROOM: u32 = 20;
pub const RULE: &str = "Nimmt nur mit, was einmal gewachsen ist. 20 Stück je Fach.";
const FULL: &str = "So viel passt nicht in ein Fach.";

pub type Chest = [Slot; CHEST];

fn is_grown(item: Item) -> bool {
    use Block::*;
    match item {
        Item::Block(b) => matches!(
            b,
            Wood | SilverWood
                | SilverLeaves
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

/// Why the chest does not take this: how it feels to the one who tries.
pub fn refusal(item: Item) -> Option<&'static str> {
    Some(match item {
        _ if is_grown(item) => return None,
        // Quests need these from other worlds. To be removed when Knut Ballast can line the chest.
        Item::Block(Block::StarOre) | Item::StoneHeart | Item::StarHammer => return None,
        Item::Tool(..) | Item::Shield(_) | Item::Knife => {
            "Über der Truhe zieht es nach unten, als hätte der Fluss eine Hand danach ausgestreckt. Du hältst es gerade noch fest."
        }
        Item::SkyShard | Item::BogPearl | Item::Block(Block::SkyTree) => {
            "Dir wird kalt bis in die Ellbogen. Dann klappt der Deckel zu, ganz von allein."
        }
        _ => {
            "Je näher es der Truhe kommt, desto schwerer wird es. Das Boot ächzt und sinkt. Du nimmst es lieber zurück."
        }
    })
}

/// Moves a stack between two places; those from `SLOTS` on are in the chest. Returns why that does not work.
pub fn shift(bag: &mut Inventory, chest: &mut Chest, from: usize, to: usize) -> Option<&'static str> {
    if from.max(to) < SLOTS {
        bag.shift(from, to);
        return None;
    }
    let at = |i: usize| if i < SLOTS { bag.slots[i] } else { chest[i - SLOTS] };
    let why = |i: usize, item: Item| refusal(item).filter(|_| i >= SLOTS);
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
    fn takes_what_grew_and_what_quests_need() {
        for item in
            [PLANKS, Item::Berries, Item::Tool(Tool::Sword, Material::Wood), Item::Bread, Item::Hammer]
        {
            assert_eq!(refusal(item), None, "{item:?}");
        }
        // Without these there would be dead ends.
        let quests =
            [SILVER.0, DEBT.0, HEARTS.0, ORE.0, Item::StarHammer, Item::Carrot, Item::Block(Block::Wheat)];
        let meat = [Item::RawBoar, Item::RoastVenison, Item::RoastHare];
        assert!(quests.into_iter().chain(meat).all(|i| refusal(i).is_none()));
        let ore = Item::Block(Block::IronOre);
        for item in [STONE, ore, Item::Tool(Tool::Axe, Material::Stone), Item::SkyShard, Item::Knife] {
            assert!(refusal(item).is_some(), "{item:?}");
        }
    }

    #[test]
    fn stacks_move_in_and_out() {
        let (mut bag, mut chest) = (Inventory::default(), Chest::default());
        bag.slots[0] = Some((PLANKS, 50));
        bag.slots[1] = Some((STONE, 5));
        bag.slots[2] = Some((Item::Stick, 30));
        assert_eq!(shift(&mut bag, &mut chest, 0, SLOTS), None);
        assert_eq!((bag.slots[0], chest[0]), (Some((PLANKS, 30)), Some((PLANKS, ROOM))));
        assert_eq!(shift(&mut bag, &mut chest, 0, SLOTS), Some(FULL));
        assert_eq!(shift(&mut bag, &mut chest, 2, SLOTS), Some(FULL), "too many to change places");
        // Stone gets in neither by itself nor by changing places.
        assert!(shift(&mut bag, &mut chest, 1, SLOTS + 1).is_some());
        assert!(shift(&mut bag, &mut chest, SLOTS, 1).is_some());
        assert_eq!((bag.slots[1], chest[1]), (Some((STONE, 5)), None));
        assert_eq!(shift(&mut bag, &mut chest, SLOTS, SLOTS + 2), None);
        assert_eq!(shift(&mut bag, &mut chest, SLOTS + 2, 0), None);
        assert_eq!((bag.slots[0], chest), (Some((PLANKS, 50)), Chest::default()));
    }
}
