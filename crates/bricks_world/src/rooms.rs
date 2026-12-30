//! Finds rooms, no matter what closes them: blocks, rock, board parts or a mixture. Tells whether a
//! room is closed all around and whether somebody could live there. Later residents move in here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::parts::{Kind, Layer, Part, Parts, REACH, STOREY, Slot, edge, moved, turned};
use crate::physics::raycast;
use crate::round::{RADIUS, centre, stairwell};
use crate::{Block, World};

/// One cubic metre.
type Cell = [i32; 3];

/// Square metres that a resident needs; the smallest house and one storey of a tower have them.
const SPACE: f32 = 12.0;
/// No room is larger; also stops the search in endless caves.
const MOST_CELLS: usize = 8000;
/// Board parts this far away belong to the same house.
const HOUSE: f32 = 48.0;
/// Walls this far around a place without a roof still make it a room.
const YARD: i32 = 12;
/// Nothing is built above.
const SKY: i32 = 170;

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
            Lack::Door => "Tür oder Durchgang nach draußen",
            Lack::Space => "Platz",
            Lack::Bed => "Bett",
            Lack::Light => "Licht",
        }
    }
}

/// All rooms that are connected by doors and stairs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// Every free cubic metre.
    pub cells: HashSet<Cell>,
    /// Square metres of floor to stand on.
    pub area: f32,
    pub beds: usize,
    pub lights: usize,
    /// Where one steps outside through a doorway without a door.
    pub doorways: BTreeSet<Cell>,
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
            return format!("Noch kein Zuhause, es fehlt: {lacks}");
        }
        let beds = if self.beds == 1 { "Bett" } else { "Betten" };
        let lights = if self.lights == 1 { "Licht" } else { "Lichter" };
        let state = if lacks.is_empty() { "bewohnbar".into() } else { format!("es fehlt: {lacks}") };
        format!("Zuhause: {:.0} m², {} {beds}, {} {lights}, {state}", self.area, self.beds, self.lights)
    }
}

/// What board parts put between two neighbouring cells.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Shut,
    Door(Slot),
    /// A hole in the floor that stairs lead through.
    Stairs,
}

/// Cells without a door or stairs between them.
#[derive(Default)]
struct Room {
    cells: HashSet<Cell>,
    /// Doors, and the free cells behind them.
    doors: BTreeMap<Slot, BTreeSet<Cell>>,
    /// The free cells behind doorways without a door.
    doorways: BTreeSet<Cell>,
    /// Cells above and below that stairs lead to.
    stairs: BTreeSet<Cell>,
    lacks: BTreeSet<Lack>,
}

fn to([x, y, z]: Cell, axis: usize, by: i32) -> Cell {
    let mut cell = [x, y, z];
    cell[axis] += by;
    cell
}

/// The world as the search sees it.
struct Plan<'a> {
    world: &'a World,
    /// Between a cell and its lower neighbour on an axis.
    sides: HashMap<(Cell, usize), Side>,
    /// Cells taken by sloping roofs.
    full: HashSet<Cell>,
    covered: HashMap<Cell, bool>,
}

impl<'a> Plan<'a> {
    fn new(world: &'a World, around: Cell) -> Self {
        let mut plan = Self { world, sides: HashMap::new(), full: HashSet::new(), covered: HashMap::new() };
        let parts = world.parts();
        for (slot, part) in parts.beside(around.map(|v| v as f32), HOUSE) {
            plan.add(parts, slot, part);
        }
        plan
    }

    fn add(&mut self, parts: &Parts, slot: Slot, part: Part) {
        let square = |[x, y, z]: Cell| (0..4).map(move |i| [x + i % 2, y, z + i / 2]);
        let [cx, _, cz] = centre(slot.at, part.turn);
        let in_tower = |[x, _, z]: Cell| ((x - cx) as f32 + 0.5).hypot((z - cz) as f32 + 0.5) < RADIUS;
        let side = if part.kind.is_door() { Side::Door(slot) } else { Side::Shut };
        match part.kind {
            Kind::Floor => self.sides.extend(square(slot.at).map(|c| ((c, 1), side))),
            Kind::RoundFloor | Kind::Cone => {
                self.sides.extend(square(slot.at).filter(|c| in_tower(*c)).map(|c| ((c, 1), side)));
            }
            Kind::Wall | Kind::Window | Kind::Door => self.wall(slot, 0..STOREY, side),
            Kind::RoundWall | Kind::RoundWindow | Kind::RoundDoor => {
                for cell in square(slot.at).filter(|c| in_tower(*c)) {
                    for (axis, by) in [(0, 0), (0, 1), (2, 0), (2, 1)] {
                        if !in_tower(to(cell, axis, by * 2 - 1)) {
                            let low = to(cell, axis, by);
                            self.sides.extend((0..STOREY).map(|h| ((to(low, 1, h), axis), side)));
                        }
                    }
                }
            }
            Kind::Stairs | Kind::Spiral => {
                let above: Vec<Cell> = if part.kind == Kind::Spiral {
                    stairwell(slot, part.turn).collect()
                } else {
                    [0, 1].map(|k| to(moved(slot.at, part.turn, k), 1, STOREY)).into()
                };
                for cell in above.into_iter().filter(|c| parts.get(*c, Layer::Flat).is_none()) {
                    self.sides.extend(square(cell).map(|c| ((c, 1), Side::Stairs)));
                }
            }
            Kind::Roof | Kind::Ridge => {
                for i in 0..4 {
                    let (right, ahead) = ((i % 2) as f32, (i / 2) as f32);
                    let high = if part.kind == Kind::Roof { ahead } else { 0.0 };
                    let b = turned(
                        slot.at,
                        part.turn,
                        [right, right + 1.0],
                        [high, high + 1.0],
                        [ahead, ahead + 1.0],
                    );
                    self.full.insert(b.min.map(|v| v.round() as i32));
                }
                for gable in parts.ends(slot, part) {
                    self.wall(edge(slot.at, gable.side), -gable.below..2, Side::Shut);
                }
            }
            Kind::Railing | Kind::Crenel | Kind::Turret => {}
        }
    }

    fn wall(&mut self, slot: Slot, heights: std::ops::Range<i32>, side: Side) {
        let (along, axis) = if slot.layer == Layer::EdgeX { (0, 2) } else { (2, 0) };
        for h in heights {
            self.sides.extend([0, 1].map(|i| ((to(to(slot.at, along, i), 1, h), axis), side)));
        }
    }

    fn is_block(&self, [x, y, z]: Cell) -> bool {
        self.world.block(x, y, z).is_none_or(|b| b.is_cube())
    }

    fn is_full(&self, cell: Cell) -> bool {
        self.full.contains(&cell) || self.is_block(cell)
    }

    fn side(&self, cell: Cell, axis: usize, by: i32) -> Option<Side> {
        self.sides.get(&(if by > 0 { to(cell, axis, 1) } else { cell }, axis)).copied()
    }

    fn is_shut(&self, cell: Cell, axis: usize, by: i32) -> bool {
        self.side(cell, axis, by).is_some() || self.is_full(to(cell, axis, by))
    }

    /// A hole of one block with a frame all around, seen along an axis: air comes in, nobody else.
    fn is_window(&self, cell @ [x, y, z]: Cell, axis: usize) -> bool {
        axis != 1
            && self.world.block(x, y, z) == Some(Block::Air)
            && [1, 2 - axis].into_iter().all(|a| self.is_shut(cell, a, 1) && self.is_shut(cell, a, -1))
    }

    /// A hole of 1 x 2 blocks with a frame all around, its lower edge on the floor beneath (user wish: as good
    /// as a door). Asked for either of its cells.
    fn is_doorway(&self, cell: Cell, axis: usize) -> bool {
        let low = if self.is_shut(cell, 1, -1) { cell } else { to(cell, 1, -1) };
        let high = to(low, 1, 1);
        let free = |[x, y, z]: Cell| self.world.block(x, y, z).is_some_and(|b| b != Block::Water);
        axis != 1
            && self.is_shut(low, 1, -1)
            && self.is_shut(high, 1, 1)
            && !self.is_shut(low, 1, 1)
            && [low, high].into_iter().all(|c| {
                free(c) && !self.is_full(c) && self.is_shut(c, 2 - axis, 1) && self.is_shut(c, 2 - axis, -1)
            })
    }

    /// Whether a step leads out of a doorway, coming from a floor of the same height.
    fn leaves_doorway(&self, cell: Cell, axis: usize, by: i32) -> bool {
        self.is_doorway(cell, axis) && {
            let low = if self.is_shut(cell, 1, -1) { cell } else { to(cell, 1, -1) };
            let before = to(low, axis, -by);
            !self.is_shut(low, axis, -by) && self.is_shut(before, 1, -1)
        }
    }

    /// Anything above, however high the room is.
    fn is_covered(&mut self, cell: Cell) -> bool {
        if let Some(&known) = self.covered.get(&cell) {
            return known;
        }
        let covered = cell[1] < SKY && (self.is_shut(cell, 1, 1) || self.is_covered(to(cell, 1, 1)));
        self.covered.insert(cell, covered);
        covered
    }

    fn ground(&self, mut cell: Cell) -> Cell {
        while !self.is_shut(cell, 1, -1) {
            cell[1] -= 1;
        }
        cell
    }

    /// Walls on all four sides, higher than one block.
    fn is_walled(&self, ground: Cell) -> bool {
        let eye = to(ground, 1, 1);
        [(0, 1), (0, -1), (2, 1), (2, -1)].into_iter().all(|(axis, by)| {
            (0..YARD).map(|k| to(eye, axis, k * by)).any(|cell| {
                let next = to(cell, axis, by);
                self.is_shut(cell, axis, by) || self.is_window(next, axis) || self.is_doorway(next, axis)
            })
        })
    }

    /// Everything that can be reached from a cell without passing doors and stairs.
    fn room(&mut self, start: Cell) -> Room {
        let mut room = Room::default();
        // Cells, and whether the way there led through a hole in the boards of the floor.
        let mut todo = VecDeque::from([(start, false)]);
        while let Some((mut cell, fell)) = todo.pop_front() {
            if room.cells.contains(&cell) {
                continue;
            }
            let gap = if fell { Lack::Floor } else { Lack::Wall };
            let covered = self.is_covered(cell);
            if !covered {
                cell = self.ground(cell);
                if !self.is_walled(cell) {
                    room.lacks.insert(gap);
                    continue;
                }
                room.lacks.insert(Lack::Roof);
            }
            if !room.cells.insert(cell) {
                continue;
            }
            if room.cells.len() > MOST_CELLS {
                room.lacks.insert(gap);
                break;
            }
            for (axis, by) in [(0, 1), (0, -1), (2, 1), (2, -1), (1, -1), (1, 1)] {
                let next = to(cell, axis, by);
                if self.is_full(next) || (axis, by, covered) == (1, 1, false) {
                    continue;
                }
                match self.side(cell, axis, by) {
                    Some(Side::Shut) => {}
                    None if self.is_window(next, axis) => {}
                    None if self.leaves_doorway(cell, axis, by) => _ = room.doorways.insert(next),
                    Some(Side::Door(slot)) => _ = room.doors.entry(slot).or_default().insert(next),
                    Some(Side::Stairs) => _ = room.stairs.insert(next),
                    None => {
                        // A missing floor part is two metres wide.
                        let boards = |k: i32| {
                            [0, 2].iter().any(|&a| self.side(to(cell, a, k), 1, -1) == Some(Side::Shut))
                        };
                        let hole = (axis, by) == (1, -1) && [-2, -1, 1, 2].into_iter().any(boards);
                        todo.push_back((next, fell || hole));
                    }
                }
            }
        }
        room
    }

    /// The house around a cell. Rooms behind doors and stairs belong to it when they are closed
    /// themselves; terraces do not.
    fn house(&mut self, start: Cell) -> Home {
        let first = self.room(start);
        let mut home = Home { lacks: first.lacks.clone(), cells: first.cells.clone(), ..Default::default() };
        if home.is_closed() {
            let mut seen = home.cells.clone();
            let mut doors = Vec::new();
            let mut todo = vec![first];
            while let Some(room) = todo.pop() {
                for &cell in room.doors.values().flatten().chain(&room.stairs).chain(&room.doorways) {
                    if !seen.contains(&cell) {
                        let next = self.room(cell);
                        seen.extend(&next.cells);
                        if next.lacks.is_empty() {
                            home.cells.extend(&next.cells);
                            todo.push(next);
                        }
                    }
                }
                doors.extend(room.doors);
                home.doorways.extend(room.doorways);
            }
            // The opening is in the middle, so both metres behind it must be free.
            let leads_out = |(slot, behind): &(Slot, BTreeSet<Cell>)| {
                let free = |y| behind.iter().filter(|c| c[1] == y && !home.cells.contains(*c)).count() > 1;
                free(slot.at[1]) && free(slot.at[1] + 1)
            };
            let leads_out = doors.iter().any(leads_out);
            // Room for a whole person behind it.
            let behind = std::mem::take(&mut home.doorways);
            let free = |c: &Cell| behind.contains(c) && !home.cells.contains(c);
            home.doorways = behind.iter().filter(|c| free(c) && free(&to(**c, 1, 1))).copied().collect();
            if !leads_out && home.doorways.is_empty() {
                home.lacks.insert(Lack::Door);
            }
        }
        for &cell @ [x, y, z] in &home.cells {
            let block = self.world.block(x, y, z);
            let floor = self.side(cell, 1, -1) == Some(Side::Shut) || self.is_block(to(cell, 1, -1));
            if floor && block != Some(Block::Water) && home.cells.contains(&to(cell, 1, 1)) {
                home.area += 1.0;
            }
            match block {
                Some(Block::BedHead) => home.beds += 1,
                Some(Block::Torch | Block::Glowcap | Block::Emberflower | Block::Campfire) => {
                    home.lights += 1
                }
                _ => {}
            }
        }
        // First the walls, then the rest.
        if home.is_closed() {
            let lacks = [
                (Lack::Space, home.area < SPACE),
                (Lack::Bed, home.beds == 0),
                (Lack::Light, home.lights == 0),
            ];
            home.lacks.extend(lacks.into_iter().filter(|l| l.1).map(|l| l.0));
        }
        home
    }

    /// The bare sky, trees and overhangs of a wood are no start of a house.
    fn is_wild(&mut self, start: Cell) -> bool {
        let leaves = |[x, y, z]: Cell| {
            let above = (y + 1..SKY).filter_map(|y| self.world.block(x, y, z)).find(|b| b.is_cube());
            above.is_none_or(|b| b.is_leaves())
        };
        self.side(self.ground(start), 1, -1).is_none() && leaves(start)
    }
}

impl World {
    /// Free cells behind the first wall that is looked at, of blocks or boards.
    pub fn behind(&self, eye: [f32; 3], dir: [f32; 3]) -> Vec<Cell> {
        let full = |x, y, z| self.block(x, y, z).is_none_or(|b| b.is_cube());
        let on = |far: f32| -> [f32; 3] { std::array::from_fn(|i| eye[i] + dir[i] * far) };
        let boards = self.parts().hit(eye, dir, REACH).map(|h| h.far);
        let block =
            raycast(eye, dir, REACH, full).and_then(|(c, _)| crate::parts::cell_distance(c, eye, dir));
        let Some(wall) = boards.into_iter().chain(block).min_by(f32::total_cmp) else { return Vec::new() };
        let mut cells: Vec<Cell> =
            (1..10).map(|i| on(wall + i as f32 * 0.25).map(|v| v.floor() as i32)).collect();
        cells.retain(|&[x, y, z]| !full(x, y, z));
        cells.dedup();
        cells
    }

    /// The house around these feet, or else the one that the cells of `behind` belong to.
    pub fn home(&self, feet: [f32; 3], behind: &[Cell]) -> Option<Home> {
        let here = [feet[0], feet[1] + 0.05, feet[2]].map(|v| v.floor() as i32);
        let mut plan = Plan::new(self, here);
        let here = [here, to(here, 1, 1)].into_iter().find(|c| !plan.is_full(*c));
        let mut found: Option<Home> = None;
        let mut seen: HashSet<Cell> = HashSet::new();
        for start in here.into_iter().chain(behind.iter().copied()) {
            if plan.is_full(start) || seen.contains(&start) {
                continue;
            }
            let mut home = plan.house(start);
            if home.is_closed() {
                return Some(home);
            }
            seen.extend(&home.cells);
            let boards = plan.side(plan.ground(start), 1, -1).is_some();
            let hopeless = if Some(start) == here {
                home.lacks.contains(&Lack::Wall) && plan.is_wild(start)
            } else {
                !boards
            };
            if !hopeless && found.is_none() {
                if !plan.is_covered(start) {
                    home.lacks.insert(Lack::Roof);
                }
                found = Some(home);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;
    use crate::parts::{Part, house, part};
    use crate::residents::{Who, newcomer};
    use crate::round::tower;
    use crate::showcase::{GROUND, SHOWCASE};

    fn world(list: Vec<(Slot, Part)>) -> World {
        let mut w = World::new(Generator::new(1, SHOWCASE));
        for x in -1..2 {
            (-1..2).for_each(|z| w.load([x, z]));
        }
        w.parts_mut().build(&list);
        w
    }

    /// 4 x 4 m around the origin, its door to +z.
    fn hut() -> Vec<(Slot, Part)> {
        house([0, GROUND, 0], [2, 2], [1.0, 5.0, 50.0])
    }

    const FEET: [f32; 3] = [1.0, GROUND as f32 + 0.1, 1.0];

    fn lacks(w: &World) -> Vec<Lack> {
        w.home(FEET, &[]).unwrap().lacks.into_iter().collect()
    }

    #[test]
    fn a_hut_becomes_livable() {
        let mut w = world(hut());
        let home = w.home(FEET, &[]).unwrap();
        assert_eq!(home.area, 16.0);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        assert_eq!(home.text(), "Zuhause: 16 m², 0 Betten, 0 Lichter, es fehlt: Bett, Licht");
        w.set(0, GROUND, 0, Block::BedHead);
        w.set(0, GROUND, 1, Block::BedFoot);
        // Outside it does not count.
        w.set(4, GROUND + 1, 0, Block::Torch);
        assert_eq!(lacks(&w), [Lack::Light]);
        w.set(3, GROUND + 1, 0, Block::Torch);
        let home = w.home(FEET, &[]).unwrap();
        assert!(home.is_livable());
        assert_eq!(home.text(), "Zuhause: 16 m², 1 Bett, 1 Licht, bewohnbar");
        // Seen from outside: the wall that is looked at. Beside the house is no house.
        let outside = [1.0, GROUND as f32, 9.0];
        let wall = w.behind([1.0, GROUND as f32 + 1.6, 9.0], [0.0, 0.0, -1.0]);
        assert_eq!(w.home(outside, &wall), Some(home));
        assert_eq!(w.home(outside, &[]), None);
    }

    #[test]
    fn whatever_is_missing_is_named() {
        let without = |gone: &dyn Fn(&Slot, &Part) -> bool| {
            let mut w = world(hut());
            w.parts_mut().0.retain(|s, p| !gone(s, p));
            lacks(&w)
        };
        assert_eq!(without(&|s, _| *s == Slot { at: [0, GROUND, 0], layer: Layer::EdgeX }), [Lack::Wall]);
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
        // Without ceilings the rooms meet under the roof.
        let mut w = world(list);
        w.parts_mut().0.insert(inner(0), part(Kind::Wall));
        assert_eq!(w.home(FEET, &[]).unwrap().area, 32.0);
        w.parts_mut().0.insert(inner(0), part(Kind::Door));
        for i in 0..8 {
            let at = [i % 4 * 2, GROUND + STOREY, i / 4 * 2];
            w.parts_mut().0.insert(Slot { at, layer: Layer::Flat }, part(Kind::Floor));
        }
        assert_eq!(w.home(FEET, &[]).unwrap().area, 32.0);
        w.parts_mut().0.insert(inner(0), part(Kind::Wall));
        assert_eq!(w.home(FEET, &[]).unwrap().area, 16.0);
        // A tower is one home from the door to its top, for every direction of its door.
        for front in 0..4u8 {
            let w = world(tower([2, GROUND, 2], 3, front));
            let home = w.home([2.5, GROUND as f32 + 0.1, 2.5], &[]).unwrap();
            assert!(home.is_closed() && !home.lacks.contains(&Lack::Door), "front {front}: {:?}", home.lacks);
            assert_eq!(home.area, 18.0);
        }
    }

    fn fill(w: &mut World, from: Cell, to: Cell, block: Block) {
        for x in from[0]..to[0] {
            for y in from[1]..to[1] {
                (from[2]..to[2]).for_each(|z| _ = w.set(x, y, z, block));
            }
        }
    }

    fn door(at: Cell) -> (Slot, Part) {
        (Slot { at, layer: Layer::EdgeX }, part(Kind::Door))
    }

    /// 4 x 4 m of room around the same place, its walls of stone; the door of boards towards +z.
    fn stone_house() -> World {
        let (mut w, g) = (world(vec![door([0, GROUND, 5])]), GROUND);
        fill(&mut w, [-1, g, -1], [5, g + 4, 5], Block::Stone);
        fill(&mut w, [0, g, 0], [4, g + 3, 4], Block::Air);
        fill(&mut w, [0, g, 4], [2, g + 3, 5], Block::Air);
        w
    }

    #[test]
    fn houses_of_blocks_count_too() {
        let mut w = stone_house();
        // The place in the doorway belongs to the room.
        assert_eq!(w.home(FEET, &[]).unwrap().area, 18.0);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        w.set(3, GROUND, 0, Block::BedHead);
        w.set(3, GROUND, 1, Block::BedFoot);
        w.set(0, GROUND + 1, 0, Block::Torch);
        assert!(w.home(FEET, &[]).unwrap().is_livable());
        // From outside, looking at the stones.
        let outside = [2.5, GROUND as f32, -4.0];
        let wall = w.behind([2.5, GROUND as f32 + 1.6, -4.0], [0.0, 0.0, 1.0]);
        assert_eq!(w.home(outside, &[]), None);
        assert!(w.home(outside, &wall).unwrap().is_livable());
        // One free block is a window (user wish), two are a hole.
        w.set(-1, GROUND + 1, 2, Block::Air);
        assert_eq!(lacks(&w), []);
        w.set(-1, GROUND + 2, 2, Block::Air);
        assert_eq!(lacks(&w), [Lack::Wall]);
        w.set(-1, GROUND + 1, 2, Block::Planks);
        w.set(-1, GROUND + 2, 2, Block::Planks);
        w.set(2, GROUND + 3, 2, Block::Air);
        assert_eq!(lacks(&w), [Lack::Roof]);
        // Boards close the hole as well.
        w.parts_mut().0.insert(Slot { at: [2, GROUND + 3, 2], layer: Layer::Flat }, part(Kind::Floor));
        assert!(w.home(FEET, &[]).unwrap().is_livable());
        // Without a door it is closed, but nobody gets in; the same with a wall right behind the door.
        w.set(1, GROUND + 1, 5, Block::Stone);
        assert_eq!(lacks(&w), [Lack::Door]);
    }

    #[test]
    fn a_doorway_of_two_blocks_is_a_door() {
        // Stones all around, one way out of 1 x 2 blocks.
        let (mut w, g) = (world(Vec::new()), GROUND);
        fill(&mut w, [-1, g, -1], [5, g + 4, 5], Block::Stone);
        fill(&mut w, [0, g, 0], [4, g + 3, 4], Block::Air);
        assert_eq!(lacks(&w), [Lack::Door, Lack::Bed, Lack::Light]);
        fill(&mut w, [1, g, 4], [2, g + 2, 5], Block::Air);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        // The same from the place in the doorway, and nothing from outside.
        let home = w.home(FEET, &[]).unwrap();
        assert_eq!(home.doorways.iter().collect::<Vec<_>>(), [&[1, g, 5]]);
        assert_eq!(w.home([1.5, g as f32 + 0.1, 4.5], &[]).unwrap().cells, home.cells);
        assert_eq!(w.home([1.5, g as f32 + 0.1, 6.5], &[]), None);
        // Blocked right behind it.
        w.set(1, g + 1, 5, Block::Stone);
        assert_eq!(lacks(&w), [Lack::Door, Lack::Bed, Lack::Light]);
        w.set(1, g + 1, 5, Block::Air);
        // Wider, higher or above the floor it is a hole in the wall.
        for (from, to) in [([2, g, 4], [3, g + 2, 5]), ([1, g + 2, 4], [2, g + 3, 5])] {
            fill(&mut w, from, to, Block::Air);
            assert_eq!(lacks(&w), [Lack::Wall]);
            fill(&mut w, from, to, Block::Stone);
        }
        w.set(1, g, 4, Block::Stone);
        w.set(1, g + 2, 4, Block::Air);
        assert_eq!(lacks(&w), [Lack::Wall]);
        w.set(1, g, 4, Block::Air);
        w.set(1, g + 2, 4, Block::Stone);
        // Inside, it leads to the next room; a long passage is fine too.
        fill(&mut w, [-1, g, 5], [5, g + 4, 12], Block::Stone);
        fill(&mut w, [1, g, 5], [2, g + 2, 7], Block::Air);
        fill(&mut w, [0, g, 7], [4, g + 3, 11], Block::Air);
        assert_eq!(lacks(&w), [Lack::Door, Lack::Bed, Lack::Light]);
        fill(&mut w, [2, g, 11], [3, g + 2, 12], Block::Air);
        let home = w.home(FEET, &[]).unwrap();
        assert_eq!((home.area, home.lacks.contains(&Lack::Door)), (36.0, false));
    }

    #[test]
    fn boards_and_blocks_mix() {
        // One wall of the hut is replaced by stones.
        let mut w = world(hut());
        w.parts_mut().0.retain(|s, _| (s.at[2], s.layer) != (0, Layer::EdgeX) || s.at[1] != GROUND);
        assert_eq!(lacks(&w), [Lack::Wall]);
        fill(&mut w, [0, GROUND, -1], [4, GROUND + 3, 0], Block::Stone);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        // The lawn is a floor too, but not when the house stands on stilts.
        let gone = Slot { at: [2, GROUND, 2], layer: Layer::Flat };
        w.parts_mut().0.remove(&gone);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        let mut w = world(house([0, GROUND + 2, 0], [2, 2], [1.0, 5.0, 50.0]));
        w.parts_mut().0.remove(&Slot { at: gone.at.map(|v| if v == GROUND { v + 2 } else { v }), ..gone });
        let home = w.home([1.0, GROUND as f32 + 2.1, 1.0], &[]).unwrap();
        assert_eq!(home.lacks.into_iter().collect::<Vec<_>>(), [Lack::Floor]);
    }

    #[test]
    fn a_cave_behind_a_door_is_a_home() {
        // Dug into a hill: a passage of 2 x 3 m, then an uneven cave.
        let (mut w, g) = (world(Vec::new()), GROUND);
        fill(&mut w, [-3, g, -3], [9, g + 8, 9], Block::Stone);
        fill(&mut w, [0, g, 0], [5, g + 3, 4], Block::Air);
        fill(&mut w, [1, g + 3, 1], [4, g + 5, 3], Block::Air);
        fill(&mut w, [0, g, 4], [2, g + 3, 9], Block::Air);
        assert_eq!(lacks(&w), [Lack::Wall]);
        w.parts_mut().build(&[door([0, g, 6])]);
        assert_eq!(lacks(&w), [Lack::Bed, Lack::Light]);
        w.set(4, g, 0, Block::BedHead);
        w.set(4, g, 1, Block::BedFoot);
        w.set(1, g, 0, Block::Glowcap);
        let home = w.home(FEET, &[]).unwrap();
        assert_eq!(home.text(), "Zuhause: 24 m², 1 Bett, 1 Licht, bewohnbar");
    }

    /// The house that is found at the start, as soon as somebody has closed its roof.
    #[test]
    fn the_house_of_the_writer_can_be_repaired() {
        for seed in [731, 1234, 5] {
            let g = Generator::new(seed, 0);
            let mut w = World::new(g);
            w.furnish(0, crate::story::house(&g));
            let [x, y, z] = crate::story::house_place(&g);
            for (cx, cz) in (-1..2).flat_map(|a| (-1..2).map(move |b| (a, b))) {
                w.load([x.div_euclid(32) + cx, z.div_euclid(32) + cz]);
            }
            let feet = [x as f32 + 3.5, y as f32 + 1.1, z as f32 + 3.5];
            // The gable below the roof is gone too.
            let lacks: Vec<_> = w.home(feet, &[]).unwrap().lacks.into_iter().collect();
            assert_eq!(lacks, [Lack::Wall, Lack::Roof]);
            // The missing rows of the roof, and the gable below them.
            for dz in 0..=6 {
                let ridge = y + 5 + i32::min(dz, 6 - dz);
                (0..3).for_each(|dx| _ = w.set(x + dx, ridge, z + dz, Block::Planks));
                (y + 5..ridge).for_each(|y| _ = w.set(x, y, z + dz, Block::Planks));
            }
            let home = w.home(feet, &[]).unwrap();
            // With a workbench the one who gives the first hammer moves in: no part had to be built.
            let bed = [x + 5, y + 1, z + 1];
            _ = w.set(x + 1, y + 1, z + 1, Block::Workbench);
            let place = w.place(bed).expect("a way to the bed");
            assert_eq!(newcomer(0, bed, &place, &[], u32::MAX), Some(Who::Bolko), "seed {seed}");
            assert_eq!(home.text(), "Zuhause: 31 m², 1 Bett, 1 Licht, bewohnbar", "seed {seed}");
        }
    }

    #[test]
    fn the_wild_is_no_house() {
        let (mut w, g) = (world(Vec::new()), GROUND);
        assert_eq!(w.home(FEET, &[]), None);
        fill(&mut w, [-1, g + 4, -1], [4, g + 6, 4], Block::Leaves);
        assert_eq!(w.home(FEET, &[]), None);
        // Looking at the ground.
        let ground = w.behind([1.0, g as f32 + 1.6, 1.0], [0.0, -1.0, 0.0]);
        assert_eq!(w.home(FEET, &ground), None);
    }

    #[test]
    fn homes_of_the_showcase() {
        let mut w = World::new(Generator::new(1, 0));
        w.enter(SHOWCASE);
        for x in -1..7 {
            (-4..1).for_each(|z| w.load([x, z]));
        }
        let g = GROUND as f32 + 0.1;
        let at = |x: f32, storey: f32, z: f32| w.home([x, g + storey * 3.0, z], &[]).unwrap();
        assert_eq!(at(1.0, 0.0, -1.0).lacks.into_iter().collect::<Vec<_>>(), [Lack::Bed, Lack::Light]);
        for (name, home) in [
            ("cabin", at(13.0, 0.0, -1.0)),
            ("villa", at(29.0, 0.0, -5.0)),
            ("villa above", at(31.0, 1.0, -3.0)),
            ("castle", at(77.0, 0.0, -18.0)),
            ("stone house", at(3.0, 0.0, -15.0)),
            ("stones and boards", at(16.5, 0.0, -13.0)),
            ("stones and boards above", at(16.5, 1.0, -11.0)),
            ("cave", at(10.0, 0.0, -33.0)),
        ] {
            assert!(home.is_livable(), "{name}: {}", home.text());
        }
        // The roof of the castle is a terrace, not a room.
        assert!(!at(73.0, 3.0, -21.0).is_closed());
        // On the porch, looking at the front wall.
        assert!(w.home([13.0, g, 1.0], &[]).is_some_and(|h| !h.is_closed()));
        let wall = w.behind([11.0, g + 1.5, 1.0], [0.0, 0.0, -1.0]);
        assert!(w.home([13.0, g, 1.0], &wall).unwrap().is_livable());
    }
}
