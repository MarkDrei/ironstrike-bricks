//! Finds houses made of board parts: which cells belong to a room, whether it is closed all around,
//! and whether somebody could live there. Later residents move in here.

use std::collections::{BTreeMap, BTreeSet};

use crate::parts::{Kind, Layer, Parts, STOREY, Slot, edge, moved};
use crate::round::{RADIUS, centre, quarter};
use crate::{Block, World};

type Cell = [i32; 3];

/// Square metres that a resident needs; the smallest house and one storey of a tower have them.
const SPACE: f32 = 12.0;
/// No room is larger; also stops the search on endless floors.
const MOST_CELLS: usize = 500;

/// What keeps residents away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lack {
    Wall,
    Floor,
    Roof,
    Door,
    Space,
    Bed,
    Light,
}

impl Lack {
    pub fn name(self) -> &'static str {
        match self {
            Lack::Wall => "Wand",
            Lack::Floor => "Boden",
            Lack::Roof => "Dach",
            Lack::Door => "Tür nach draußen",
            Lack::Space => "Platz",
            Lack::Bed => "Bett",
            Lack::Light => "Licht",
        }
    }
}

/// All rooms that are connected by doors and stairs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    pub cells: BTreeSet<Cell>,
    /// Square metres of floor.
    pub area: f32,
    pub beds: usize,
    pub lights: usize,
    pub lacks: BTreeSet<Lack>,
}

impl Home {
    /// Walls, floor and roof are complete.
    pub fn is_closed(&self) -> bool {
        self.lacks.iter().all(|l| *l > Lack::Roof)
    }

    pub fn is_livable(&self) -> bool {
        self.lacks.is_empty()
    }

    /// One line for the player.
    pub fn text(&self) -> String {
        let lacks = self.lacks.iter().map(|l| l.name()).collect::<Vec<_>>().join(", ");
        if !self.is_closed() {
            return format!("Noch kein Haus, es fehlt: {lacks}");
        }
        let beds = if self.beds == 1 { "Bett" } else { "Betten" };
        let lights = if self.lights == 1 { "Licht" } else { "Lichter" };
        let state = if lacks.is_empty() { "bewohnbar".into() } else { format!("es fehlt: {lacks}") };
        format!("Haus: {:.0} m², {} {beds}, {} {lights}, {state}", self.area, self.beds, self.lights)
    }
}

/// What stands between two cells.
enum Border {
    Open,
    Shut,
    Door(Slot),
}

/// Cells without a door or stairs between them.
#[derive(Default)]
struct Room {
    cells: BTreeSet<Cell>,
    /// Doors, and the cells behind them.
    doors: BTreeMap<Slot, Vec<Cell>>,
    /// Cells above and below that stairs lead to.
    stairs: Vec<Cell>,
    lacks: BTreeSet<Lack>,
}

fn up([x, y, z]: Cell, storeys: i32) -> Cell {
    [x, y + storeys * STOREY, z]
}

impl Parts {
    fn border(&self, a: Cell, side: u8) -> Border {
        let b = moved(a, side, 1);
        let straight = edge(a, side);
        let bent = [(a, b), (b, a)].into_iter().filter_map(|(at, other)| {
            let slot = Slot { at, layer: Layer::Arc };
            let c = centre(at, self.0.get(&slot)?.turn);
            // Inside a tower the way around its centre is free.
            (0..4).all(|u| quarter(c, u) != other).then_some(slot)
        });
        let mut found = Border::Open;
        for slot in bent.chain([straight]) {
            match self.0.get(&slot).map(|p| p.kind) {
                Some(k) if k.is_door() => found = Border::Door(slot),
                Some(k) if k.is_wall() || k.is_round_wall() => return Border::Shut,
                _ => {}
            }
        }
        found
    }

    /// A floor or roof above, however high the room is.
    fn is_covered(&self, at: Cell) -> bool {
        let [x, y, z] = at;
        self.is_stairwell(up(at, 1))
            || (y + STOREY..y + 30)
                .any(|y| [Layer::Flat, Layer::Top].iter().any(|&l| self.get([x, y, z], l).is_some()))
    }

    fn room(&self, start: Cell) -> Room {
        let mut room = Room::default();
        let mut todo = vec![start];
        while let Some(at) = todo.pop() {
            if !room.cells.insert(at) {
                continue;
            }
            if room.cells.len() > MOST_CELLS {
                room.lacks.insert(Lack::Wall);
                break;
            }
            if !self.is_covered(at) {
                room.lacks.insert(Lack::Roof);
            }
            if self.is_stairwell(at) {
                room.stairs.push(up(at, -1));
            }
            if self.has_stairs(at) && self.is_stairwell(up(at, 1)) {
                room.stairs.push(up(at, 1));
            }
            for side in 0..4 {
                let next = moved(at, side, 1);
                match self.border(at, side) {
                    Border::Shut => {}
                    Border::Door(slot) => room.doors.entry(slot).or_default().push(next),
                    Border::Open => match self.indoors(next) {
                        2 => todo.push(next),
                        1 => _ = room.lacks.insert(Lack::Floor),
                        _ => _ = room.lacks.insert(Lack::Wall),
                    },
                }
            }
        }
        room
    }

    /// The house around a cell that has a floor. Rooms behind doors and stairs belong to it when
    /// they are closed themselves; terraces do not.
    fn house_around(&self, start: Cell) -> Home {
        let first = self.room(start);
        let mut home = Home { lacks: first.lacks.clone(), cells: first.cells.clone(), ..Default::default() };
        if home.is_closed() {
            let mut seen = home.cells.clone();
            let mut doors = Vec::new();
            let mut todo = vec![first];
            while let Some(room) = todo.pop() {
                let behind = room.doors.values().flatten().chain(&room.stairs);
                for &cell in behind {
                    if self.indoors(cell) == 2 && !seen.contains(&cell) {
                        let next = self.room(cell);
                        seen.extend(&next.cells);
                        if next.lacks.is_empty() {
                            home.cells.extend(&next.cells);
                            todo.push(next);
                        }
                    }
                }
                doors.extend(room.doors.into_values().flatten());
            }
            if doors.iter().all(|cell| home.cells.contains(cell)) {
                home.lacks.insert(Lack::Door);
            }
        }
        let floor = |at: &Cell| match self.get(*at, Layer::Flat).map(|p| p.kind) {
            Some(Kind::RoundFloor) => std::f32::consts::PI,
            Some(_) => 4.0,
            None => 0.0,
        };
        home.area = home.cells.iter().map(floor).sum();
        home
    }

    /// Cells on both sides of a part, as far as they are inside a building.
    fn cells_beside(&self, slot: Slot) -> Vec<Cell> {
        let beside = match slot.layer {
            Layer::EdgeX => vec![slot.at, moved(slot.at, 0, 1)],
            Layer::EdgeZ => vec![slot.at, moved(slot.at, 1, 1)],
            Layer::Corner => (0..4).map(|u| quarter(slot.at, u)).collect(),
            _ => vec![slot.at],
        };
        beside.into_iter().filter(|at| self.indoors(*at) == 2).collect()
    }
}

impl World {
    /// The house at these feet, or else the one that a part belongs to which is looked at.
    pub fn home(&self, feet: [f32; 3], seen: Option<Slot>) -> Option<Home> {
        let parts = self.parts();
        let here = parts.room_at(feet);
        let mut found: Option<Home> = None;
        for cell in here.into_iter().chain(seen.into_iter().flat_map(|s| parts.cells_beside(s))) {
            let home = parts.house_around(cell);
            if home.is_closed() {
                found = Some(home);
                break;
            }
            found = found.or(Some(home));
        }
        let mut home = found?;
        (home.beds, home.lights) = self.furniture(&home.cells);
        // First the walls, then the rest.
        if home.is_closed() {
            let lacks = [
                (Lack::Space, home.area < SPACE),
                (Lack::Bed, home.beds == 0),
                (Lack::Light, home.lights == 0),
            ];
            home.lacks.extend(lacks.into_iter().filter(|l| l.1).map(|l| l.0));
        }
        Some(home)
    }

    /// Beds and lights in these cells.
    fn furniture(&self, cells: &BTreeSet<Cell>) -> (usize, usize) {
        let (mut beds, mut lights) = (0, 0);
        for &at in cells {
            // A torch outside on a round wall hangs in the same cell.
            let round = self.parts().get(at, Layer::Arc).map(|p| centre(at, p.turn));
            let inside = |x: i32, z: i32| {
                round.is_none_or(|[cx, _, cz]| ((x - cx) as f32 + 0.5).hypot((z - cz) as f32 + 0.5) < RADIUS)
            };
            for (dx, dy, dz) in (0..12).map(|i| (i % 2, i / 4, i / 2 % 2)) {
                let [x, y, z] = [at[0] + dx, at[1] + dy, at[2] + dz];
                match self.block(x, y, z).filter(|_| inside(x, z)) {
                    Some(Block::BedHead) => beds += 1,
                    Some(Block::Torch | Block::Glowcap) => lights += 1,
                    _ => {}
                }
            }
        }
        (beds, lights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;
    use crate::parts::{Part, house, part};
    use crate::round::tower;
    use crate::showcase::{GROUND, SHOWCASE};

    fn world(list: Vec<(Slot, Part)>) -> World {
        let mut w = World::new(Generator::new(1, SHOWCASE));
        w.load([0, 0]);
        w.parts_mut().build(&list);
        w
    }

    /// 4 x 4 m around the origin, its door to +z.
    fn hut() -> Vec<(Slot, Part)> {
        house([0, GROUND, 0], [2, 2], [1.0, 5.0, 50.0])
    }

    const FEET: [f32; 3] = [1.0, GROUND as f32 + 0.1, 1.0];

    fn lacks(w: &World) -> Vec<Lack> {
        w.home(FEET, None).unwrap().lacks.into_iter().collect()
    }

    #[test]
    fn a_hut_becomes_livable() {
        let mut w = world(hut());
        let home = w.home(FEET, None).unwrap();
        assert_eq!((home.cells.len(), home.area), (4, 16.0));
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        assert_eq!(home.text(), "Haus: 16 m², 0 Betten, 0 Lichter, es fehlt: Bett, Licht");
        w.set(0, GROUND, 0, Block::BedHead);
        w.set(0, GROUND, 1, Block::BedFoot);
        // Outside it does not count.
        w.set(4, GROUND + 1, 0, Block::Torch);
        assert_eq!(lacks(&w), [Lack::Light]);
        w.set(3, GROUND + 1, 0, Block::Torch);
        let home = w.home(FEET, None).unwrap();
        assert!(home.is_livable());
        assert_eq!(home.text(), "Haus: 16 m², 1 Bett, 1 Licht, bewohnbar");
        // Seen from outside: the wall that is looked at. Beside the house is no house.
        let outside = [1.0, GROUND as f32, 9.0];
        let wall = Slot { at: [0, GROUND, 4], layer: Layer::EdgeX };
        assert_eq!(w.home(outside, Some(wall)), Some(home));
        assert_eq!(w.home(outside, None), None);
    }

    #[test]
    fn whatever_is_missing_is_named() {
        let without = |gone: &dyn Fn(&Slot, &Part) -> bool| {
            let mut w = world(hut());
            w.parts_mut().0.retain(|s, p| !gone(s, p));
            lacks(&w)
        };
        assert_eq!(without(&|s, _| *s == Slot { at: [0, GROUND, 0], layer: Layer::EdgeX }), [Lack::Wall]);
        assert_eq!(without(&|s, _| *s == Slot { at: [2, GROUND, 2], layer: Layer::Flat }), [Lack::Floor]);
        assert_eq!(without(&|s, _| s.layer == Layer::Top), [Lack::Roof]);
        let mut w = world(hut());
        w.parts_mut().0.values_mut().filter(|p| p.kind == Kind::Door).for_each(|p| p.kind = Kind::Wall);
        assert!(lacks(&w).contains(&Lack::Door));
        // A railing is no wall.
        w.parts_mut().0.insert(Slot { at: [0, GROUND, 0], layer: Layer::EdgeX }, part(Kind::Railing));
        assert_eq!(lacks(&w), [Lack::Wall]);
    }

    #[test]
    fn inner_doors_and_stairs_connect_rooms() {
        // Two rooms with a door between them; the second one has no other way out.
        let mut list = house([0, GROUND, 0], [6, 2], [1.0, 5.0, 50.0]);
        let inner = |z| Slot { at: [4, GROUND, z], layer: Layer::EdgeZ };
        list.extend([(inner(0), part(Kind::Door)), (inner(2), part(Kind::Wall))]);
        let mut w = world(list);
        assert_eq!(w.home(FEET, None).unwrap().cells.len(), 8);
        w.parts_mut().0.insert(inner(0), part(Kind::Wall));
        assert_eq!(w.home(FEET, None).unwrap().cells.len(), 4);
        // A tower is one home from the door to its top, for every direction of its door.
        for front in 0..4u8 {
            let w = world(tower([2, GROUND, 2], 3, front));
            let home = w.home([2.5, GROUND as f32 + 0.1, 2.5], None).unwrap();
            assert_eq!(home.cells.len(), 12, "front {front}: {:?}", home.lacks);
            assert!(home.is_closed() && !home.lacks.contains(&Lack::Door));
            assert!((home.area - 6.0 * std::f32::consts::PI).abs() < 0.01);
        }
    }

    #[test]
    fn homes_of_the_showcase() {
        let mut w = World::new(Generator::new(1, 0));
        w.enter(SHOWCASE);
        for x in -1..7 {
            (-3..1).for_each(|z| w.load([x, z]));
        }
        let g = GROUND as f32 + 0.1;
        let at = |x: f32, storey: f32, z: f32| w.home([x, g + storey * 3.0, z], None).unwrap();
        assert_eq!(at(1.0, 0.0, -1.0).lacks.into_iter().collect::<Vec<_>>(), [Lack::Bed, Lack::Light]);
        for (name, home) in [
            ("cabin", at(13.0, 0.0, -1.0)),
            ("villa", at(29.0, 0.0, -5.0)),
            ("villa above", at(31.0, 1.0, -3.0)),
            ("castle", at(77.0, 0.0, -18.0)),
        ] {
            assert!(home.is_livable(), "{name}: {}", home.text());
        }
        // The roof of the castle is a terrace, not a room.
        assert!(!at(73.0, 3.0, -21.0).is_closed());
        // On the porch, looking at the front wall.
        let wall = Slot { at: [10, GROUND, 0], layer: Layer::EdgeX };
        assert!(w.home([13.0, g, 1.0], None).is_some_and(|h| !h.is_closed()));
        assert!(w.home([13.0, g, 1.0], Some(wall)).unwrap().is_livable());
    }
}
