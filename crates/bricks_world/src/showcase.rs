//! A flat world of its own with finished buildings, from a hut to a castle: to look at, for pictures
//! and for tests. It is not saved but built again on every visit.

use crate::Block;
use crate::parts::{Kind, Layer, Part, Parts, STOREY, Slot, house, part};
use crate::round::{quarter, tower};

/// Number of its world, far away from those that boats reach.
pub const SHOWCASE: i32 = 5000;
/// Lowest free height.
pub const GROUND: i32 = 3;
/// Where visitors arrive (x, z), and the direction they look in.
pub const ENTRANCE: ([f32; 2], f32) = ([-7.5, 12.5], -0.95);

/// No trees here.
pub fn is_lawn(x: i32, z: i32) -> bool {
    (-14..120).contains(&x) && (-40..24).contains(&z)
}

type Blocks = Vec<([i32; 3], Block)>;

/// Collects parts of one colour.
struct Site<'a> {
    parts: &'a mut Parts,
    paint: u8,
}

impl Site<'_> {
    fn put(&mut self, at: [i32; 3], layer: Layer, kind: Kind, turn: u8) {
        self.all(vec![(Slot { at, layer }, Part { turn, ..part(kind) })]);
    }

    fn all(&mut self, mut list: Vec<(Slot, Part)>) {
        list.iter_mut().for_each(|(_, p)| p.paint = self.paint);
        self.parts.build(&list);
    }

    /// Floor over the cells from .. to.
    fn floor(&mut self, [x0, x1]: [i32; 2], [z0, z1]: [i32; 2], y: i32) {
        for x in (x0..x1).step_by(2) {
            (z0..z1).step_by(2).for_each(|z| self.put([x, y, z], Layer::Flat, Kind::Floor, 0));
        }
    }

    /// The same kind along all four sides.
    fn around(&mut self, [x0, x1]: [i32; 2], [z0, z1]: [i32; 2], y: i32, kind: impl Fn(i32) -> Kind) {
        for (i, x) in (x0..x1).step_by(2).enumerate() {
            [z0, z1].into_iter().for_each(|z| self.put([x, y, z], Layer::EdgeX, kind(i as i32), 0));
        }
        for (i, z) in (z0..z1).step_by(2).enumerate() {
            [x0, x1].into_iter().for_each(|x| self.put([x, y, z], Layer::EdgeZ, kind(i as i32), 0));
        }
    }

    /// Four round quarters.
    fn ring(&mut self, c: [i32; 3], layer: Layer, kind: Kind) {
        (0..4).for_each(|turn| self.put(quarter(c, turn), layer, kind, turn));
    }
}

fn torches(blocks: &mut Blocks, cells: &[[i32; 3]]) {
    blocks.extend(cells.iter().map(|&at| (at, Block::Torch)));
}

const G: i32 = GROUND;

pub fn build() -> (Parts, Blocks) {
    let (mut parts, mut blocks) = (Parts::default(), Vec::new());

    // A hut, as small as it gets.
    let mut wood = Site { parts: &mut parts, paint: 0 };
    wood.all(house([0, G, -4], [2, -2], [2.0, 2.0, 500.0]));

    // A cabin with a porch, torches beside the door and a bed.
    wood.all(house([10, G, -4], [14, -2], [13.0, 2.0, 500.0]));
    wood.floor([10, 16], [0, 2], G);
    for x in [10, 14] {
        wood.put([x, G, 2], Layer::EdgeX, Kind::Railing, 0);
    }
    for x in [10, 16] {
        wood.put([x, G, 0], Layer::EdgeZ, Kind::Railing, 0);
    }
    torches(&mut blocks, &[[11, G + 2, 0], [14, G + 2, 0], [12, G + 1, -4]]);
    blocks.extend([([10, G, -3], Block::BedFoot), ([10, G, -4], Block::BedHead)]);
    blocks.push(([15, G, -4], Block::Workbench));

    villa(&mut wood, &mut blocks);

    // Round towers: with a pointed roof, and to look out from.
    wood.all(tower([42, G, -4], 3, 3));
    torches(&mut blocks, &[[41, G + 2, -2], [44, G + 2, -5]]);
    wood.all(
        tower([52, G, -4], 4, 3)
            .into_iter()
            .filter(|(s, p)| s.at[1] < G + 9 || p.kind == Kind::RoundFloor)
            .collect(),
    );
    wood.ring([52, G + 9, -4], Layer::Arc, Kind::Crenel);

    let mut white = Site { parts: &mut parts, paint: 1 };
    castle(&mut white, &mut blocks);
    // Visitors may walk in everywhere.
    parts.0.values_mut().filter(|p| p.kind.is_door()).for_each(|p| p.open = true);
    (parts, blocks)
}

/// Two storeys, inner stairs, balcony.
fn villa(s: &mut Site, blocks: &mut Blocks) {
    let (x, z) = ([24, 32], [-8, -2]);
    for level in 0..2 {
        let y = G + level * STOREY;
        s.floor(x, z, y);
        s.around(x, z, y, |i| if i % 2 == 1 { Kind::Window } else { Kind::Wall });
        s.put([26, y, -2], Layer::EdgeX, Kind::Door, 0);
        s.put([24, y, -2], Layer::EdgeX, Kind::Window, 0);
        s.put([28, y, -2], Layer::EdgeX, Kind::Window, 0);
        s.floor([24, 30], [-2, 0], y);
        for x in [24, 26, 28] {
            // The way to the front door stays free.
            if level == 1 || x != 26 {
                s.put([x, y, 0], Layer::EdgeX, Kind::Railing, 0);
            }
        }
    }
    let up = G + STOREY;
    for x in [24, 30] {
        s.put([x, up, -2], Layer::EdgeZ, Kind::Railing, 0);
    }
    s.put([26, G, -8], Layer::Room, Kind::Stairs, 3);
    for x in [26, 28] {
        s.put([x, up, -6], Layer::EdgeX, Kind::Railing, 0);
    }
    s.put([26, up, -8], Layer::EdgeZ, Kind::Railing, 0);
    s.all(crate::parts::roof([(24, 32), (-8, -2)], G + 2 * STOREY));
    torches(blocks, &[[25, G + 2, -2], [28, G + 2, -2], [24, G + 2, -5], [31, up + 1, -5]]);
}

/// White walls, blue pointed roofs: a keep with towers of many heights behind a court.
fn castle(s: &mut Site, blocks: &mut Blocks) {
    let (x, z) = ([72, 84], [-26, -16]);
    let top = G + 3 * STOREY;
    for level in 0..3 {
        let y = G + level * STOREY;
        s.floor(x, z, y);
        s.around(x, z, y, |i| if i % 2 == 0 { Kind::Window } else { Kind::Wall });
    }
    s.floor(x, z, top);
    s.around(x, z, top, |_| Kind::Crenel);
    s.put([76, G, -16], Layer::EdgeX, Kind::Door, 0);
    s.put([78, G, -16], Layer::EdgeX, Kind::Door, 0);
    // Up through all storeys to the roof.
    for (level, at, turn) in [(0, [74, G, -22], 3), (1, [80, G, -20], 1), (2, [72, G, -20], 3)] {
        s.put([at[0], G + level * STOREY, at[2]], Layer::Room, Kind::Stairs, turn);
    }
    // Towers at the corners; the quarter inside the keep is left out.
    let corners = [([72, -16], 4, 3), ([84, -16], 4, 2), ([72, -26], 6, 0), ([84, -26], 5, 1)];
    for ([cx, cz], storeys, front) in corners {
        let inside = |s: &Slot| {
            (72..84).contains(&s.at[0])
                && (-26..-16).contains(&s.at[2])
                && s.at[1] <= top
                && s.layer != Layer::Top
        };
        let mut list = tower([cx, G, cz], storeys, front);
        list.retain(|(slot, p)| !inside(slot) && p.kind != Kind::Spiral);
        // No doors to nowhere.
        list.iter_mut()
            .filter(|(_, p)| p.kind == Kind::RoundDoor)
            .for_each(|(_, p)| p.kind = Kind::RoundWall);
        s.all(list);
    }
    // The highest tower stands on the roof, with slim ones on its walls.
    let mut list = tower([78, top, -22], 5, 3);
    list.retain(|(slot, _)| slot.layer != Layer::Flat || slot.at[1] > top);
    s.all(list);
    for (x, z, from, n) in [(76, -22, 3, 2), (80, -22, 2, 2), (78, -20, 4, 1)] {
        (from..from + n).for_each(|k| s.put([x, top + k * STOREY, z], Layer::Corner, Kind::Turret, 0));
    }
    for x in [76, 80] {
        (1..3).for_each(|k| s.put([x, G + k * STOREY, -16], Layer::Corner, Kind::Turret, 0));
        s.put([x, top, -16], Layer::Corner, Kind::Turret, 0);
    }
    // Court with a wall and a gate between two towers.
    let (left, right, front) = (68, 88, 0);
    for z in (-14..front).step_by(2) {
        for x in [left, right] {
            s.put([x, G, z], Layer::EdgeZ, Kind::Wall, 0);
            s.put([x, G + STOREY, z], Layer::EdgeZ, Kind::Crenel, 0);
        }
    }
    for x in (left..right).step_by(2) {
        if !(76..80).contains(&x) {
            s.put([x, G, front], Layer::EdgeX, Kind::Wall, 0);
        }
        s.put([x, G + STOREY, front], Layer::EdgeX, Kind::Crenel, 0);
    }
    for x in [left, right] {
        s.all(tower([x, G, front], 3, if x == left { 1 } else { 0 }));
    }
    for x in [76, 80] {
        (0..3).for_each(|k| s.put([x, G + k * STOREY, front], Layer::Corner, Kind::Turret, 0));
    }
    torches(
        blocks,
        &[
            [75, G + 2, 1],
            [80, G + 2, 1],
            [75, G + 2, -16],
            [80, G + 2, -16],
            [77, G + 1, -25],
            [73, G + 4, -20],
            [82, G + 7, -20],
            [68, G + 2, -6],
            [87, G + 2, -6],
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Generator, World};

    #[test]
    fn every_building_stands_and_is_not_saved() {
        let mut world = World::new(Generator::new(1, 0));
        world.enter(SHOWCASE);
        let parts = world.parts();
        let count = |k: Kind| parts.0.values().filter(|p| p.kind == k).count();
        assert!(crate::parts::KINDS.iter().all(|(k, ..)| count(*k) > 0), "shows every kind of part");
        assert!(parts.0.values().any(|p| p.paint == 1) && parts.0.values().any(|p| p.paint == 0));
        // Dry, level ground without trees; the torches hang where they were put.
        assert_eq!(world.generator.height(40, 0), GROUND - 1);
        world.load([0, 0]);
        assert_eq!(world.block(11, GROUND + 2, 0), Some(Block::Torch));
        assert_eq!(world.block(5, GROUND, 5), Some(Block::Air));
        let save = crate::save::Save { buildings: world.buildings.clone(), ..Default::default() };
        assert!(!save.write(&world.edits).contains("part "));
    }

    /// Nothing is hidden twice in the same place: floors never lie in a stairwell.
    #[test]
    fn stairs_are_open() {
        let (parts, _) = build();
        assert!(parts.0.iter().all(|(s, _)| s.layer != Layer::Flat || !parts.is_stairwell(s.at)));
    }
}
