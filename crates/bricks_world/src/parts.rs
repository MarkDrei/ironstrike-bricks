//! Buildings of board parts: floors, walls, windows, doors, stairs and roofs. They stand next to the
//! blocks on a grid of their own: cells of 2 x 2 m, storeys of 3 m. The first part of a building
//! decides where its grid lies. This file knows where a part goes when the player points somewhere,
//! what it costs, and which boxes it blocks; the game draws it.

use std::collections::BTreeMap;

use crate::round::tower_plan;

pub const CELL: i32 = 2;
pub const STOREY: i32 = 3;
/// A roof part rises as much as it is deep.
pub const RISE: i32 = 2;
/// Parts are placed up to this far away.
pub const REACH: f32 = 10.0;
/// Parts this close together share their grid.
const SAME_BUILDING: f32 = 12.0;
/// The top of a floor lies this much above its level.
pub const DECK: f32 = 0.1;
pub const DOOR: [f32; 3] = [0.5, 1.5, 2.2];
pub const STEPS: i32 = 12;
/// Stairs leave this much room at their foot, so there is a way onto them beside a wall.
pub const FOOT: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Floor,
    Wall,
    Window,
    Door,
    Railing,
    /// Two cells long, one storey up.
    Stairs,
    Roof,
    /// Closes the roof of a house with an odd number of cells.
    Ridge,
    /// Quarters of a tower, see `round.rs`.
    RoundFloor,
    RoundWall,
    RoundWindow,
    RoundDoor,
    /// Battlements, straight or round.
    Crenel,
    Spiral,
    Cone,
    /// A slim tower on a corner of the grid; it gets its pointed roof by itself.
    Turret,
}

/// Every kind with the word used in saves, its name, and how many boards it takes.
pub const KINDS: [(Kind, &str, &str, u32); 16] = [
    (Kind::Floor, "floor", "Boden", 4),
    (Kind::Wall, "wall", "Wand", 6),
    (Kind::Window, "window", "Fenster", 6),
    (Kind::Door, "door", "Tür", 6),
    (Kind::Railing, "railing", "Geländer", 2),
    (Kind::Stairs, "stairs", "Treppe", 8),
    (Kind::Roof, "roof", "Dach", 4),
    (Kind::Ridge, "ridge", "First", 4),
    (Kind::RoundFloor, "round_floor", "Runder Boden", 4),
    (Kind::RoundWall, "round_wall", "Runde Wand", 8),
    (Kind::RoundWindow, "round_window", "Rundes Fenster", 8),
    (Kind::RoundDoor, "round_door", "Runde Tür", 8),
    (Kind::Crenel, "crenel", "Zinnen", 4),
    (Kind::Spiral, "spiral", "Wendeltreppe", 12),
    (Kind::Cone, "cone", "Turmspitze", 6),
    (Kind::Turret, "turret", "Ecktürmchen", 12),
];

impl Kind {
    fn entry(self) -> &'static (Kind, &'static str, &'static str, u32) {
        KINDS.iter().find(|(k, ..)| *k == self).unwrap_or(&KINDS[0])
    }

    pub fn id(self) -> &'static str {
        self.entry().1
    }

    pub fn name(self) -> &'static str {
        self.entry().2
    }

    pub fn cost(self) -> u32 {
        self.entry().3
    }

    pub fn from_id(id: &str) -> Option<Kind> {
        KINDS.iter().find(|(_, i, ..)| *i == id).map(|(k, ..)| *k)
    }

    /// Straight and up to the next storey, so something can stand on it.
    pub fn is_wall(self) -> bool {
        matches!(self, Kind::Wall | Kind::Window | Kind::Door)
    }

    pub fn is_round_wall(self) -> bool {
        matches!(self, Kind::RoundWall | Kind::RoundWindow | Kind::RoundDoor)
    }

    /// Bends around a corner of its cell.
    pub fn is_round(self) -> bool {
        self.is_round_wall() || matches!(self, Kind::RoundFloor | Kind::Crenel)
    }

    pub fn is_door(self) -> bool {
        matches!(self, Kind::Door | Kind::RoundDoor)
    }
}

/// Which part of a cell something takes. Edges are those at the low x and low z side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    Flat,
    /// Along x.
    EdgeX,
    /// Along z.
    EdgeZ,
    Room,
    Top,
    /// Bent wall inside the cell.
    Arc,
    /// Around the low corner of the cell.
    Corner,
}

impl Layer {
    pub(crate) fn is_edge(self) -> bool {
        matches!(self, Layer::EdgeX | Layer::EdgeZ)
    }
}

const LAYERS: [Layer; 7] =
    [Layer::Flat, Layer::EdgeX, Layer::EdgeZ, Layer::Room, Layer::Top, Layer::Arc, Layer::Corner];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    /// Low corner of the cell.
    pub at: [i32; 3],
    pub layer: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    pub kind: Kind,
    /// Stairs and roofs: where they lead up to, in quarter turns to the left from north (-z).
    pub turn: u8,
    /// Doors only.
    pub open: bool,
    /// Colours: 0 = wood, 1 = white with blue roofs.
    pub paint: u8,
}

/// Directions of the turns, (x, z).
pub const DIRS: [[i32; 2]; 4] = [[0, -1], [-1, 0], [0, 1], [1, 0]];

/// A solid box in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn new(a: [f32; 3], b: [f32; 3]) -> Self {
        Self { min: std::array::from_fn(|i| a[i].min(b[i])), max: std::array::from_fn(|i| a[i].max(b[i])) }
    }

    pub fn overlaps(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        (0..3).all(|a| self.min[a] < max[a] && self.max[a] > min[a])
    }

    /// Distance along a ray, and the axis of the side that it meets.
    pub fn hit(&self, from: [f32; 3], dir: [f32; 3]) -> Option<(f32, usize)> {
        let (mut near, mut far, mut side) = (0.0f32, f32::MAX, 3);
        for a in 0..3 {
            if dir[a].abs() < 1e-6 {
                if from[a] < self.min[a] || from[a] > self.max[a] {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((self.min[a] - from[a]) / dir[a], (self.max[a] - from[a]) / dir[a]);
            if t0.min(t1) > near {
                (near, side) = (t0.min(t1), a);
            }
            far = far.min(t0.max(t1));
        }
        (near <= far && side < 3).then_some((near, side))
    }
}

/// How far away a block is along a ray.
pub fn cell_distance(cell: [i32; 3], eye: [f32; 3], dir: [f32; 3]) -> Option<f32> {
    let min = cell.map(|v| v as f32);
    Aabb { min, max: min.map(|v| v + 1.0) }.hit(eye, dir).map(|(far, _)| far)
}

/// Where the player points: eye, direction of length 1, and how far away the ground is there.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub eye: [f32; 3],
    pub dir: [f32; 3],
    pub ground: Option<f32>,
    /// Colours of new parts.
    pub paint: u8,
    /// Quarter turns of stairs and finished buildings, away from how they face the viewer.
    pub turn: u8,
}

impl Look {
    pub fn point(&self, far: f32) -> [f32; 3] {
        std::array::from_fn(|i| self.eye[i] + self.dir[i] * far)
    }

    /// Where the ray crosses a height.
    pub(crate) fn crossing(&self, y: f32) -> Option<f32> {
        let t = (y - self.eye[1]) / self.dir[1];
        (t > 0.0 && t < REACH * 2.0).then_some(t)
    }
}

/// What the ray meets first.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub far: f32,
    pub slot: Slot,
    pub part: Part,
    /// Points back to the viewer: axis and sign.
    pub side: (usize, i32),
}

/// A place for a part, and the exact point that was meant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub slot: Slot,
    pub part: Part,
    pub point: [f32; 3],
}

/// What can be chosen for building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Part(Kind),
    /// A roof over the whole house.
    WholeRoof,
    /// Floor, walls, door, windows and roof at once.
    House,
    /// The same for a round tower.
    Tower,
    /// More finished buildings, see `plans`.
    Porch,
    Storeys,
    Terrace,
    Lookout,
    Castle,
    Remove,
}

/// Colours of parts, in the order of `Part::paint`. The third has to be learned.
pub const PAINTS: [&str; 3] = ["Holz", "Weiß", "Eisen"];

/// Straight parts, round parts and finished buildings.
pub const CHOICES: [&[Choice]; 3] = [
    &[
        Choice::Part(Kind::Floor),
        Choice::Part(Kind::Wall),
        Choice::Part(Kind::Window),
        Choice::Part(Kind::Door),
        Choice::Part(Kind::Railing),
        Choice::Part(Kind::Stairs),
        Choice::Part(Kind::Roof),
        Choice::WholeRoof,
        Choice::House,
        Choice::Remove,
    ],
    &[
        Choice::Part(Kind::RoundFloor),
        Choice::Part(Kind::RoundWall),
        Choice::Part(Kind::RoundWindow),
        Choice::Part(Kind::RoundDoor),
        Choice::Part(Kind::Crenel),
        Choice::Part(Kind::Spiral),
        Choice::Part(Kind::Cone),
        Choice::Part(Kind::Turret),
        Choice::Tower,
        Choice::Remove,
    ],
    &[
        Choice::House,
        Choice::Porch,
        Choice::Terrace,
        Choice::Storeys,
        Choice::Tower,
        Choice::Lookout,
        Choice::Castle,
        Choice::Remove,
    ],
];
pub const SETS: [&str; 3] = ["Eckige Teile", "Runde Teile", "Fertige Gebäude"];

impl Choice {
    /// Whether the player can turn it by quarters.
    pub fn turns(self) -> bool {
        match self {
            Choice::Part(kind) => kind == Kind::Stairs,
            Choice::WholeRoof | Choice::Remove => false,
            _ => true,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Choice::Part(kind) => kind.name(),
            Choice::WholeRoof => "Ganzes Dach",
            Choice::House => "Haus",
            Choice::Porch => "Haus mit Veranda",
            Choice::Terrace => "Haus mit Dachterrasse",
            Choice::Storeys => "Haus mit zwei Stockwerken und Balkon",
            Choice::Tower => "Turm",
            Choice::Lookout => "Aussichtsturm",
            Choice::Castle => "Kleine Burg",
            Choice::Remove => "Abreißen",
        }
    }
}

/// The triangle that closes a roof at its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gable {
    /// The roof part it belongs to.
    pub slot: Slot,
    pub part: Part,
    /// On the side of this direction.
    pub side: u8,
    /// Metres of straight wall below the triangle.
    pub below: i32,
}

/// All parts of one parallel world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts(pub BTreeMap<Slot, Part>);

pub static NOTHING: Parts = Parts(BTreeMap::new());

pub(crate) fn part(kind: Kind) -> Part {
    Part { kind, turn: 0, open: false, paint: 0 }
}

pub(crate) fn moved(at: [i32; 3], turn: u8, steps: i32) -> [i32; 3] {
    let [dx, dz] = DIRS[turn as usize % 4];
    [at[0] + dx * CELL * steps, at[1], at[2] + dz * CELL * steps]
}

/// The edge of a cell on the side of a direction.
pub(crate) fn edge([x, y, z]: [i32; 3], side: u8) -> Slot {
    match side % 4 {
        0 => Slot { at: [x, y, z], layer: Layer::EdgeX },
        1 => Slot { at: [x, y, z], layer: Layer::EdgeZ },
        2 => Slot { at: [x, y, z + CELL], layer: Layer::EdgeX },
        _ => Slot { at: [x + CELL, y, z], layer: Layer::EdgeZ },
    }
}

/// A box in a cell: `right`, `up` and `ahead` as seen when looking in the direction of the turn.
pub(crate) fn turned(at: [i32; 3], turn: u8, right: [f32; 2], up: [f32; 2], ahead: [f32; 2]) -> Aabb {
    let [dx, dz] = DIRS[turn as usize % 4].map(|v| v as f32);
    let place = |r: f32, y: f32, a: f32| {
        let (r, a) = (r - 1.0, a - 1.0);
        [at[0] as f32 + 1.0 + dx * a - dz * r, at[1] as f32 + y, at[2] as f32 + 1.0 + dz * a + dx * r]
    };
    Aabb::new(place(right[0], up[0], ahead[0]), place(right[1], up[1], ahead[1]))
}

/// What a part blocks.
pub fn boxes(slot: Slot, part: Part) -> Vec<Aabb> {
    let [x, y, z] = slot.at.map(|v| v as f32);
    // Along an edge from a to b metres, between two heights.
    let along = |a: f32, b: f32, low: f32, high: f32, thick: f32| {
        if slot.layer == Layer::EdgeX {
            Aabb::new([x + a, y + low, z - thick], [x + b, y + high, z + thick])
        } else {
            Aabb::new([x - thick, y + low, z + a], [x + thick, y + high, z + b])
        }
    };
    match part.kind {
        Kind::Floor => vec![Aabb::new([x, y - DECK, z], [x + 2.0, y + DECK, z + 2.0])],
        Kind::Wall | Kind::Window => vec![along(0.0, 2.0, 0.0, 3.0, 0.1)],
        Kind::Railing => vec![along(0.0, 2.0, 0.0, 1.1, 0.06)],
        Kind::Crenel if slot.layer.is_edge() => vec![along(0.0, 2.0, 0.0, 1.1, 0.1)],
        Kind::Door => {
            let [a, b, high] = DOOR;
            let mut all =
                vec![along(0.0, a, 0.0, 3.0, 0.1), along(b, 2.0, 0.0, 3.0, 0.1), along(a, b, high, 3.0, 0.1)];
            if !part.open {
                all.push(along(a, b, 0.0, high, 0.04));
            }
            all
        }
        Kind::Stairs => {
            let (rise, run) = (STOREY as f32 / STEPS as f32, (2.0 * CELL as f32 - FOOT) / STEPS as f32);
            let step = |i: i32| {
                let (top, a) = ((i + 1) as f32 * rise, FOOT + i as f32 * run);
                turned(slot.at, part.turn, [0.0, 2.0], [top - 0.3, top], [a, a + run])
            };
            (0..STEPS).map(step).collect()
        }
        Kind::Roof => (0..8)
            .map(|i| i as f32 * 0.25)
            .map(|a| turned(slot.at, part.turn, [0.0, 2.0], [a, a + 0.25], [a, a + 0.25]))
            .collect(),
        Kind::Ridge => (0..8)
            .map(|i| i as f32 * 0.25)
            .map(|a| {
                let low = a.min(1.75 - a);
                turned(slot.at, part.turn, [0.0, 2.0], [low, low + 0.25], [a, a + 0.25])
            })
            .collect(),
        _ => crate::round::boxes(slot, part),
    }
}

impl Gable {
    /// Right or left of the direction in which the roof rises.
    pub fn is_right(&self) -> bool {
        (self.side + 4 - self.part.turn) % 4 == 3
    }

    fn boxes(&self) -> Vec<Aabb> {
        let side = if self.is_right() { [1.9, 2.0] } else { [0.0, 0.1] };
        let low = -self.below as f32;
        let ridge = self.part.kind == Kind::Ridge;
        (0..4)
            .map(|i| i as f32 * 0.5)
            .map(|a| {
                let high = if ridge { a.min(1.5 - a) } else { a } + 0.25;
                turned(self.slot.at, self.part.turn, side, [low, high], [a, a + 0.5])
            })
            .collect()
    }
}

impl Parts {
    pub fn get(&self, at: [i32; 3], layer: Layer) -> Option<&Part> {
        self.0.get(&Slot { at, layer })
    }

    /// Parts beside a point at any height; the map is sorted by x.
    pub(crate) fn beside(&self, [x, _, z]: [f32; 3], reach: f32) -> impl Iterator<Item = (Slot, Part)> + '_ {
        let slot = |x: f32| Slot { at: [x.floor() as i32, i32::MIN, i32::MIN], layer: Layer::Flat };
        // Stairs reach two cells far.
        let wide = move |s: &Slot| (s.at[2] as f32 - z).abs() < reach + 5.0;
        let line = self.0.range(slot(x - reach - 4.0)..slot(x + reach + 5.0));
        line.map(|(&s, &p)| (s, p)).filter(move |(s, _)| wide(s))
    }

    /// Parts around a point.
    fn near(&self, p: [f32; 3], reach: f32) -> impl Iterator<Item = (Slot, Part)> + '_ {
        // Pointed roofs are the highest parts.
        self.beside(p, reach).filter(move |(s, _)| (s.at[1] as f32 - p[1]).abs() < reach + 5.5)
    }

    /// Every solid box that touches the space around a point.
    pub fn boxes_near(&self, p: [f32; 3], reach: f32) -> Vec<Aabb> {
        let (min, max) = (p.map(|v| v - reach), p.map(|v| v + reach));
        let mut all: Vec<Aabb> = self.near(p, reach).flat_map(|(s, p)| self.shape(s, p)).collect();
        all.extend(self.gables_near(p, reach).iter().flat_map(|g| g.boxes()));
        all.retain(|b| b.overlaps(min, max));
        all
    }

    pub fn hit(&self, eye: [f32; 3], dir: [f32; 3], reach: f32) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for (slot, part) in self.near(eye, reach) {
            for (far, axis) in self.shape(slot, part).iter().filter_map(|b| b.hit(eye, dir)) {
                if far < best.map_or(reach, |b| b.far) {
                    best = Some(Hit { far, slot, part, side: (axis, if dir[axis] > 0.0 { -1 } else { 1 }) });
                }
            }
        }
        best
    }

    /// Ends of roofs that stand on a wall.
    fn gables_near(&self, p: [f32; 3], reach: f32) -> Vec<Gable> {
        self.near(p, reach)
            .filter(|(_, p)| matches!(p.kind, Kind::Roof | Kind::Ridge))
            .flat_map(|(s, p)| self.ends(s, p))
            .collect()
    }

    pub fn ends(&self, slot: Slot, part: Part) -> Vec<Gable> {
        let open = |side: &u8| self.get(moved(slot.at, *side, 1), Layer::Top) != Some(&part);
        let stands = |side: u8| {
            let [x, y, z] = slot.at;
            let wall = |below: &i32| {
                self.0.get(&edge([x, y - STOREY - below, z], side)).is_some_and(|p| p.kind.is_wall())
            };
            (0..=4 * RISE).find(wall).map(|below| Gable { slot, part, side, below })
        };
        [(part.turn + 1) % 4, (part.turn + 3) % 4].into_iter().filter(open).filter_map(stands).collect()
    }

    /// How surely a cell is indoors: 2 with a floor or stairs, 1 with only something above.
    pub(crate) fn indoors(&self, at: [i32; 3]) -> u8 {
        let up = [at[0], at[1] + STOREY, at[2]];
        if self.get(at, Layer::Flat).is_some() || self.has_stairs(at) || self.is_stairwell(at) {
            2
        } else {
            [Layer::Flat, Layer::Top].iter().any(|&l| self.get(up, l).is_some()) as u8
        }
    }

    /// Side to which a wall looks out: away from the room. Undecided walls look to high x or z.
    pub fn looks_low(&self, slot: Slot) -> bool {
        let side = if slot.layer == Layer::EdgeX { 0 } else { 1 };
        self.indoors(slot.at) > self.indoors(moved(slot.at, side, 1))
    }

    /// The grid at a place: offset of the cells and level of the ground floor, from the closest part.
    fn grid(&self, p: [f32; 3]) -> Option<[i32; 3]> {
        let far = |s: &Slot| (s.at[0] as f32 + 1.0 - p[0]).hypot(s.at[2] as f32 + 1.0 - p[2]);
        let near = self.near(p, SAME_BUILDING).filter(|(s, _)| s.layer != Layer::Top);
        near.map(|(s, _)| (far(&s), s.at))
            .filter(|(d, _)| *d < SAME_BUILDING)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    }

    /// The cell around a point on the ground or on a floor.
    fn cell(&self, p: [f32; 3]) -> [i32; 3] {
        let snap = |v: f32, base: i32| ((v - base as f32) / CELL as f32).floor() as i32 * CELL + base;
        match self.grid(p) {
            Some([x, y, z]) => {
                let level = ((p[1] - y as f32) / STOREY as f32).round() as i32 * STOREY + y;
                [snap(p[0], x), level, snap(p[2], z)]
            }
            // The first part: its middle comes as close as possible.
            None => [p[0].round() as i32 - 1, (p[1] - 0.05).ceil() as i32, p[2].round() as i32 - 1],
        }
    }

    /// Where a part goes when the player looks there.
    pub fn spot(&self, kind: Kind, look: &Look) -> Option<Spot> {
        let hit = self.hit(look.eye, look.dir, REACH);
        let ground = look.ground.filter(|&g| g < REACH && hit.is_none_or(|h| g < h.far));
        let hit = hit.filter(|_| ground.is_none());
        let first = ground.or(hit.map(|h| h.far)).unwrap_or(REACH);
        let point = look.point(first);
        // The cell on the ground or floor that is looked at.
        let cell = || match hit {
            Some(h) if h.slot.layer == Layer::Flat && h.side.0 == 1 => Some(h.slot.at),
            Some(_) => None,
            None => ground.map(|_| self.cell(point)),
        };
        let spot = |at, layer, part| Some(Spot { slot: Slot { at, layer }, part, point });
        let mut found = match kind {
            Kind::Floor => spot(self.floor_cell(look, first, point, cell())?, Layer::Flat, part(kind)),
            Kind::RoundFloor => {
                self.round_spot(kind, look, hit, self.floor_cell(look, first, point, cell()), point)
            }
            Kind::Crenel if hit.is_some_and(|h| h.slot.layer.is_edge()) => {
                self.edge_spot(kind, look, hit, None, point)
            }
            // On a straight floor they stand at its edge.
            Kind::Crenel
                if cell().and_then(|at| self.get(at, Layer::Flat)).is_some_and(|p| p.kind == Kind::Floor) =>
            {
                self.edge_spot(kind, look, None, cell(), point)
            }
            Kind::Wall | Kind::Window | Kind::Door | Kind::Railing => {
                self.edge_spot(kind, look, hit, cell(), point)
            }
            Kind::Stairs => {
                let at = cell()?;
                let turn = (toward(look.dir) + look.turn) % 4;
                let free = |at| !self.has_stairs(at);
                (free(at) && free(moved(at, turn, 1))).then_some(())?;
                spot(at, Layer::Room, Part { turn, ..part(kind) })
            }
            Kind::Roof | Kind::Ridge => self.roof_spot(look, hit, first).map(|(at, part)| Spot {
                slot: Slot { at, layer: Layer::Top },
                part,
                point,
            }),
            _ => self.round_spot(kind, look, hit, cell(), point),
        }?;
        found.part.paint = look.paint;
        Some(found)
    }

    /// The place for a floor: next to another one or on walls, also where nothing is below.
    fn floor_cell(
        &self,
        look: &Look,
        first: f32,
        point: [f32; 3],
        cell: Option<[i32; 3]>,
    ) -> Option<[i32; 3]> {
        let free = |(t, at): &(f32, [i32; 3])| {
            let below = [at[0], at[1] - STOREY, at[2]];
            let held = |side| {
                self.get(moved(*at, side, 1), Layer::Flat).is_some()
                    || self.0.get(&edge(below, side)).is_some_and(|p| p.kind.is_wall())
            };
            let on_tower = self.get(below, Layer::Arc).is_some_and(|p| p.kind.is_round_wall());
            *t <= first + 0.2 && self.get(*at, Layer::Flat).is_none() && (on_tower || (0..4).any(held))
        };
        let base = self.grid(point);
        let levels = base.into_iter().flat_map(|[_, y, _]| (-3..6).map(move |k| y + k * STOREY));
        let planes = levels.filter_map(|y| {
            let t = look.crossing(y as f32)?;
            Some((t, self.cell(look.point(t)))).filter(|(_, at)| at[1] == y)
        });
        let held = planes.filter(free).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at)| at);
        let at = held.or_else(|| cell.filter(|&at| self.get(at, Layer::Flat).is_none()))?;
        (!self.is_stairwell(at)).then_some(at)
    }

    /// The place for a part on an edge.
    fn edge_spot(
        &self,
        kind: Kind,
        look: &Look,
        hit: Option<Hit>,
        cell: Option<[i32; 3]>,
        point: [f32; 3],
    ) -> Option<Spot> {
        let new = Part { paint: look.paint, ..part(kind) };
        if let Some(h) = hit.filter(|h| h.slot.layer.is_edge()) {
            // Another kind or colour takes its place, the same one goes on top.
            let crown = kind == Kind::Crenel && h.part.kind.is_wall();
            if !crown && (h.part.kind, h.part.paint) != (kind, look.paint) {
                return Some(Spot { slot: h.slot, part: new, point });
            }
            let [x, y, z] = h.slot.at;
            let above = Slot { at: [x, y + STOREY, z], layer: h.slot.layer };
            let free = h.part.kind.is_wall() && !self.0.contains_key(&above);
            return free.then_some(Spot { slot: above, part: new, point });
        }
        let at = cell?;
        let (dx, dz) = (point[0] - at[0] as f32, point[2] - at[2] as f32);
        let sides = [dz, dx, 2.0 - dz, 2.0 - dx];
        let side = (0..4).min_by(|&a, &b| sides[a].total_cmp(&sides[b]))? as u8;
        let slot = edge(at, side);
        (self.0.get(&slot) != Some(&new)).then_some(Spot { slot, part: new, point })
    }

    /// Where building or taking away begins with this choice.
    pub fn start(&self, choice: Choice, look: &Look) -> Option<Spot> {
        let hit = self.hit(look.eye, look.dir, REACH).filter(|h| look.ground.is_none_or(|g| h.far < g));
        let hit = hit.map(|h| Spot { slot: h.slot, part: h.part, point: look.point(h.far) });
        // Also on a floor, to go on with a house when the boards ran out.
        let on = |kind| hit.filter(|h| h.part.kind == kind).or_else(|| self.spot(kind, look));
        let mut spot = match choice {
            Choice::Remove => return hit,
            Choice::Part(kind) => self.spot(kind, look),
            Choice::WholeRoof => hit.filter(|h| h.part.kind.is_wall()),
            Choice::House | Choice::Porch | Choice::Terrace | Choice::Storeys | Choice::Castle => {
                on(Kind::Floor)
            }
            Choice::Tower | Choice::Lookout => on(Kind::RoundFloor),
        }?;
        spot.part.paint = look.paint;
        Some(spot)
    }

    fn roof_spot(&self, look: &Look, hit: Option<Hit>, first: f32) -> Option<([i32; 3], Part)> {
        let top = |at| self.get(at, Layer::Top);
        let wall_below = |[x, y, z]: [i32; 3], side| {
            self.0.get(&edge([x, y - STOREY, z], side)).is_some_and(|p| p.kind.is_wall())
        };
        if let Some(h) = hit.filter(|h| h.part.kind.is_wall()) {
            // Starts on this wall and rises over the room.
            let [x, y, z] = h.slot.at;
            let low = if h.slot.layer == Layer::EdgeX { 0 } else { 1 };
            let room = |at: [i32; 3]| {
                (0..2).any(|k| self.get([at[0], at[1] + k * STOREY, at[2]], Layer::Flat).is_some())
            };
            let (a, b) = ([x, y, z], moved([x, y, z], low, 1));
            let axis = if low == 0 { 2 } else { 0 };
            let away = look.dir[axis] > 0.0;
            let high_side = if room(a) != room(b) { room(a) } else { away };
            let (at, turn) = if high_side { (a, low + 2) } else { (b, low) };
            let at = [at[0], y + STOREY, at[2]];
            // A room of one cell gets a small roof with two sides.
            let kind = if wall_below(at, turn) { Kind::Ridge } else { Kind::Roof };
            return top(at).is_none().then_some((at, Part { turn, ..part(kind) }));
        }
        if let Some(h) = hit.filter(|h| h.part.kind == Kind::Roof) {
            // Goes on upwards.
            let [x, y, z] = moved(h.slot.at, h.part.turn, 1);
            let at = [x, y + RISE, z];
            let across = top(moved(h.slot.at, h.part.turn, 2));
            let meets = across.is_some_and(|p| p.kind == Kind::Roof && p.turn == (h.part.turn + 2) % 4);
            let kind = if meets { Kind::Ridge } else { Kind::Roof };
            let free = top(at).is_none() && top([x, y, z]).is_none();
            return free.then_some((at, Part { kind, ..h.part }));
        }
        // Beside a roof that is there already.
        let beside = |(s, p): (Slot, Part)| {
            let t = look.crossing(s.at[1] as f32 + 0.5).filter(|t| *t < first)?;
            let q = look.point(t);
            [1, 3].into_iter().map(|side| moved(s.at, (p.turn + side) % 4, 1)).find_map(|at| {
                let inside = |a: usize| (0.0..2.0).contains(&(q[a] - at[a] as f32));
                (inside(0) && inside(2) && top(at).is_none()).then_some((t, at, p))
            })
        };
        let tops = self.near(look.eye, REACH).filter(|(s, _)| s.layer == Layer::Top);
        tops.filter_map(beside).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at, p)| (at, p))
    }

    /// Stairs stand in this cell, in one of its two halves.
    pub(crate) fn has_stairs(&self, at: [i32; 3]) -> bool {
        let straight = |turn| {
            let foot = self.get(moved(at, turn, -1), Layer::Room);
            foot.is_some_and(|p| p.kind == Kind::Stairs && p.turn == turn)
        };
        self.get(at, Layer::Room).is_some() || (0..4).any(straight) || self.winds_through(at)
    }

    /// Winding stairs take this cell, not counting the one where they begin.
    fn winds_through(&self, [x, y, z]: [i32; 3]) -> bool {
        let around =
            [-CELL, 0, CELL].into_iter().flat_map(|dx| [-CELL, 0, CELL].map(|dz| [x + dx, y, z + dz]));
        around.filter_map(|at| Some((at, self.get(at, Layer::Room).filter(|p| p.kind == Kind::Spiral)?))).any(
            |(at, p)| {
                let mut open = crate::round::stairwell(Slot { at, layer: Layer::Room }, p.turn);
                open.any(|cell| cell == [x, y + STOREY, z])
            },
        )
    }

    /// Stairs come up through this place of a floor.
    pub(crate) fn is_stairwell(&self, [x, y, z]: [i32; 3]) -> bool {
        let below = [x, y - STOREY, z];
        // The quarter where winding stairs begin stays closed.
        self.has_stairs(below) && self.get(below, Layer::Room).is_none_or(|p| p.kind != Kind::Spiral)
    }

    /// Everything that is built by pointing at `from` and pulling to where the player looks now.
    pub fn plan(&self, choice: Choice, from: &Spot, look: &Look) -> Vec<(Slot, Part)> {
        let [x0, y, z0] = from.slot.at;
        // Follow the plane on which it began.
        let to = look.crossing(y as f32).map_or(from.point, |t| look.point(t.min(REACH * 2.0)));
        let snap = |v: f32, base: i32| ((v - base as f32) / CELL as f32).floor() as i32 * CELL + base;
        let (x1, z1) = (snap(to[0], x0), snap(to[2], z0));
        let line = |a: i32, b: i32| (a.min(b)..=a.max(b)).step_by(CELL as usize);
        let mut list = match choice {
            Choice::Part(Kind::Floor) => line(z0, z1)
                .flat_map(|z| {
                    line(x0, x1).map(move |x| (Slot { at: [x, y, z], layer: Layer::Flat }, from.part))
                })
                .filter(|(s, _)| !self.is_stairwell(s.at))
                .collect(),
            Choice::Part(kind) if from.slot.layer.is_edge() && kind != Kind::Door => {
                let (dx, dz) = ((to[0] - from.point[0]).abs(), (to[2] - from.point[2]).abs());
                // Pulling around the corner of the first cell turns the wall.
                let round =
                    |v: f32, base: i32| ((v - base as f32) / CELL as f32).round() as i32 * CELL + base;
                let along_x = if dx.max(dz) < 1.5 { from.slot.layer == Layer::EdgeX } else { dx > dz };
                if along_x {
                    let z = if from.slot.layer == Layer::EdgeX { z0 } else { round(from.point[2], z0) };
                    let x0 = if from.slot.layer == Layer::EdgeX { x0 } else { snap(from.point[0], x0) };
                    line(x0, x1).map(|x| (Slot { at: [x, y, z], layer: Layer::EdgeX }, from.part)).collect()
                } else {
                    let x = if from.slot.layer == Layer::EdgeZ { x0 } else { round(from.point[0], x0) };
                    let z0 = if from.slot.layer == Layer::EdgeZ { z0 } else { snap(from.point[2], z0) };
                    line(z0, z1).map(|z| (Slot { at: [x, y, z], layer: Layer::EdgeZ }, from.part)).collect()
                }
            }
            Choice::Part(Kind::Roof) if look.dir[1] < 0.0 || look.crossing(y as f32).is_some() => {
                // Along the eaves.
                let along_x = from.part.turn % 2 == 0;
                let cells: Vec<[i32; 3]> = if along_x {
                    line(x0, x1).map(|x| [x, y, z0]).collect()
                } else {
                    line(z0, z1).map(|z| [x0, y, z]).collect()
                };
                cells.into_iter().map(|at| (Slot { at, layer: Layer::Top }, from.part)).collect()
            }
            Choice::Part(kind) if matches!(kind, Kind::Cone | Kind::Crenel) || kind.is_round() => {
                self.round_plan(from, look)
            }
            Choice::Part(_) => vec![(from.slot, from.part)],
            Choice::WholeRoof => self.roof_over(from.slot),
            Choice::House => turned_house([x0, y, z0], [x1, z1], look.eye, look.turn),
            Choice::Porch | Choice::Terrace | Choice::Storeys | Choice::Castle => {
                crate::plans::ready(choice, [x0, y, z0], [x1, z1], look.eye, look.turn)
            }
            Choice::Tower => tower_plan(crate::round::tower, from, look),
            Choice::Lookout => tower_plan(crate::plans::lookout, from, look),
            Choice::Remove => Vec::new(),
        };
        list.iter_mut().for_each(|(_, p)| p.paint = from.part.paint);
        list.retain(|(slot, part)| self.0.get(slot) != Some(part));
        list
    }

    /// A roof over the walls that are connected with this one, on their highest storey.
    fn roof_over(&self, from: Slot) -> Vec<(Slot, Part)> {
        let wall = |s: &Slot| self.0.get(s).is_some_and(|p| p.kind.is_wall());
        let up = |s: Slot| Slot { at: [s.at[0], s.at[1] + STOREY, s.at[2]], ..s };
        let mut start = from;
        while wall(&up(start)) {
            start = up(start);
        }
        let y = start.at[1];
        let ends = |s: &Slot| {
            let [x, _, z] = s.at;
            if s.layer == Layer::EdgeX { [[x, z], [x + CELL, z]] } else { [[x, z], [x, z + CELL]] }
        };
        let mut todo = vec![start];
        let mut found = Vec::new();
        while let Some(s) = todo.pop() {
            if found.contains(&s) || !wall(&s) {
                continue;
            }
            found.push(s);
            for [x, z] in ends(&s) {
                let slot = |x, z, layer| Slot { at: [x, y, z], layer };
                todo.extend([
                    slot(x, z, Layer::EdgeX),
                    slot(x - CELL, z, Layer::EdgeX),
                    slot(x, z, Layer::EdgeZ),
                    slot(x, z - CELL, Layer::EdgeZ),
                ]);
            }
        }
        let points: Vec<[i32; 2]> = found.iter().flat_map(ends).collect();
        let span = |a: usize| {
            let all = || points.iter().map(|p| p[a]);
            (all().min().unwrap_or(0), all().max().unwrap_or(0))
        };
        roof([span(0), span(1)], y + STOREY)
    }

    /// Boards needed for a list, less those that come back from parts that are replaced.
    pub fn cost(&self, list: &[(Slot, Part)]) -> i32 {
        let old = |s: &Slot| self.0.get(s).map_or(0, |p| p.kind.cost() as i32);
        list.iter().map(|(s, p)| p.kind.cost() as i32 - old(s)).sum::<i32>()
            - self.opened(list).iter().map(old).sum::<i32>()
    }

    /// Floors that make room for stairs.
    fn opened(&self, list: &[(Slot, Part)]) -> Vec<Slot> {
        let above = |(s, p): &(Slot, Part)| match p.kind {
            Kind::Stairs => {
                [s.at, moved(s.at, p.turn, 1)].map(|[x, y, z]| [x, y + STOREY, z]).into_iter().collect()
            }
            Kind::Spiral => crate::round::stairwell(*s, p.turn).collect(),
            _ => Vec::new(),
        };
        list.iter()
            .flat_map(above)
            .map(|at| Slot { at, layer: Layer::Flat })
            .filter(|s| self.0.contains_key(s))
            .collect()
    }

    pub fn build(&mut self, list: &[(Slot, Part)]) {
        for slot in self.opened(list) {
            self.0.remove(&slot);
        }
        self.0.extend(list.iter().copied());
    }

    /// Whether a floor or roof is above the head of somebody here.
    pub fn covers(&self, [x, y, z]: [f32; 3]) -> bool {
        let above = |b: Aabb| b.overlaps([x, y + 1.5, z], [x, y + 30.0, z]);
        self.beside([x, y, z], 1.0).any(|(s, p)| self.shape(s, p).into_iter().any(above))
    }

    pub fn write(&self, world: i32, out: &mut String) {
        for (s, p) in &self.0 {
            let ([x, y, z], layer) = (s.at, s.layer as usize);
            *out += &format!(
                "part {world} {x} {y} {z} {layer} {} {} {}\n",
                p.kind.id(),
                p.turn,
                p.open as u8 + 2 * p.paint
            );
        }
    }

    /// Reads the rest of such a line.
    pub fn read(line: &str) -> Option<(i32, Slot, Part)> {
        let words: [&str; 8] = line.split(' ').collect::<Vec<_>>().try_into().ok()?;
        let n = |i: usize| words[i].parse::<i32>().ok();
        let slot = Slot { at: [n(1)?, n(2)?, n(3)?], layer: *LAYERS.get(n(4)? as usize)? };
        let part = Part {
            kind: Kind::from_id(words[5])?,
            turn: n(6)? as u8 % 4,
            open: n(7)? % 2 == 1,
            paint: (n(7)? / 2) as u8,
        };
        Some((n(0)?, slot, part))
    }
}

/// The turn closest to a direction.
pub(crate) fn toward([x, _, z]: [f32; 3]) -> u8 {
    if z.abs() >= x.abs() {
        if z < 0.0 { 0 } else { 2 }
    } else if x < 0.0 {
        1
    } else {
        3
    }
}

/// A gable roof over a rectangle, its ridge along the longer side.
pub(crate) fn roof([(x0, x1), (z0, z1)]: [(i32, i32); 2], y: i32) -> Vec<(Slot, Part)> {
    let (nx, nz) = ((x1 - x0) / CELL, (z1 - z0) / CELL);
    let along_x = nx >= nz;
    let (length, n) = if along_x { (nx, nz) } else { (nz, nx) };
    let mut list = Vec::new();
    for i in 0..n {
        let tier = i.min(n - 1 - i);
        let middle = n % 2 == 1 && i == n / 2;
        // Up from both sides.
        let turn = match (along_x, i < n - 1 - i) {
            _ if middle => !along_x as u8,
            (true, true) => 2,
            (true, false) => 0,
            (false, true) => 3,
            (false, false) => 1,
        };
        let kind = if middle { Kind::Ridge } else { Kind::Roof };
        for k in 0..length {
            let (cx, cz) = if along_x { (k, i) } else { (i, k) };
            let at = [x0 + cx * CELL, y + tier * RISE, z0 + cz * CELL];
            list.push((Slot { at, layer: Layer::Top }, Part { turn, ..part(kind) }));
        }
    }
    list
}

/// A simple house over the cells between two corners, the door towards the viewer.
pub(crate) fn house(from: [i32; 3], to: [i32; 2], eye: [f32; 3]) -> Vec<(Slot, Part)> {
    turned_house(from, to, eye, 0)
}

fn turned_house([x0, y, z0]: [i32; 3], [x1, z1]: [i32; 2], eye: [f32; 3], turn: u8) -> Vec<(Slot, Part)> {
    // At least two cells each way, away from the first corner.
    let span = |a: i32, b: i32| {
        let b = if a == b { a + CELL } else { b };
        (a.min(b), a.max(b) + CELL)
    };
    let (x, z) = (span(x0, x1), span(z0, z1));
    let middle = [(x.0 + x.1) as f32 / 2.0, (z.0 + z.1) as f32 / 2.0];
    // Compared with the size, so long houses have it on the long side.
    let (dx, dz) = ((eye[0] - middle[0]) / (x.1 - x.0) as f32, (eye[2] - middle[1]) / (z.1 - z.0) as f32);
    let front = (toward([dx, 0.0, dz]) + turn) % 4;
    let mut list = Vec::new();
    for cz in (z.0..z.1).step_by(2) {
        for cx in (x.0..x.1).step_by(2) {
            list.push((Slot { at: [cx, y, cz], layer: Layer::Flat }, part(Kind::Floor)));
        }
    }
    for side in 0..4u8 {
        let along_x = side % 2 == 0;
        let (from, to) = if along_x { x } else { z };
        let n = (to - from) / CELL;
        for i in 0..n {
            let kind = match side == front {
                true if i == n / 2 => Kind::Door,
                true => Kind::Window,
                false if i % 2 == 1 => Kind::Window,
                false => Kind::Wall,
            };
            let at = match side {
                0 => [from + i * CELL, y, z.0],
                1 => [x.0, y, from + i * CELL],
                2 => [from + i * CELL, y, z.1],
                _ => [x.1, y, from + i * CELL],
            };
            let layer = if along_x { Layer::EdgeX } else { Layer::EdgeZ };
            list.push((Slot { at, layer }, part(kind)));
        }
    }
    list.extend(roof([x, z], y + STOREY));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{Body, MoveInput};

    /// Looks from a point to another; the ground lies at y = 0.
    fn look(eye: [f32; 3], at: [f32; 3]) -> Look {
        let d: [f32; 3] = std::array::from_fn(|i| at[i] - eye[i]);
        let len = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        let dir = d.map(|v| v / len);
        Look { eye, dir, ground: (dir[1] < 0.0).then(|| -eye[1] / dir[1]), paint: 0, turn: 0 }
    }

    const EYE: [f32; 3] = [1.0, 1.6, 6.0];

    fn pull(parts: &Parts, choice: Choice, kind: Kind, a: Look, b: Look) -> Vec<(Slot, Part)> {
        parts.plan(choice, &parts.spot(kind, &a).expect("a place to start"), &b)
    }

    fn put(parts: &mut Parts, kind: Kind, a: Look, b: Look) -> usize {
        let list = pull(parts, Choice::Part(kind), kind, a, b);
        parts.build(&list);
        list.len()
    }

    /// House of 3 x 2 cells at 0..6, 0..4.
    fn cabin() -> Parts {
        let mut parts = Parts::default();
        parts.build(&house([0, 0, 0], [4, 2], [3.0, 1.6, 9.0]));
        parts
    }

    fn walk(parts: &Parts, body: &mut Body, wish: [f32; 2], seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            let boxes = parts.boxes_near(body.pos, 3.0);
            let input = MoveInput { wish, ..Default::default() };
            body.step_among(input, 1.0 / 60.0, &|_, y, _| y < 0, &boxes);
        }
    }

    #[test]
    fn the_first_part_decides_the_grid() {
        let mut parts = Parts::default();
        assert_eq!(put(&mut parts, Kind::Floor, look(EYE, [1.2, 0.0, 2.1]), look(EYE, [1.2, 0.0, 2.1])), 1);
        assert_eq!(parts.0.keys().next().unwrap().at, [0, 0, 1]);
        // Pulling makes a rectangle, without doing the first one again.
        let n = put(&mut parts, Kind::Floor, look(EYE, [2.5, 0.0, 1.5]), look(EYE, [5.5, 0.0, 4.5]));
        assert_eq!((n, parts.0.len()), (4, 5));
        assert!(parts.0.keys().all(|s| s.at[0] % 2 == 0 && s.at[2].rem_euclid(2) == 1));
        assert!(parts.spot(Kind::Floor, &look(EYE, [1.0, 0.1, 2.0])).is_none_or(|s| s.slot.at != [0, 0, 1]));
    }

    #[test]
    fn walls_follow_the_edges_and_can_be_changed() {
        let mut parts = Parts::default();
        put(&mut parts, Kind::Floor, look(EYE, [1.0, 0.0, 1.0]), look(EYE, [5.0, 0.0, 3.0]));
        assert_eq!(parts.0.len(), 6);
        // Along the far side.
        let n = put(&mut parts, Kind::Wall, look(EYE, [1.0, 0.1, 0.2]), look(EYE, [5.0, 0.0, 0.2]));
        assert_eq!(n, 3);
        assert!((0..3).all(|i| parts.get([2 * i, 0, 0], Layer::EdgeX).is_some()));
        // A window takes the place of a wall and costs nothing more, a wall goes on top.
        let at = look(EYE, [3.0, 1.5, 0.0]);
        let list = pull(&parts, Choice::Part(Kind::Window), Kind::Window, at, at);
        assert_eq!((list.len(), list[0].0.at, parts.cost(&list)), (1, [2, 0, 0], 0));
        let above = parts.spot(Kind::Wall, &at).unwrap();
        assert_eq!(above.slot.at, [2, 3, 0]);
        // From the floor of the first storey the ceiling can be laid.
        let inside = look([3.0, 1.7, 3.0], [3.0, 3.0, 1.0]);
        assert_eq!(parts.spot(Kind::Floor, &inside).unwrap().slot.at, [2, 3, 0]);
        assert!(parts.looks_low(Slot { at: [2, 0, 0], layer: Layer::EdgeX }));
    }

    #[test]
    fn a_house_is_pulled_up_at_once() {
        let parts = cabin();
        let count = |k: Kind| parts.0.values().filter(|p| p.kind == k).count();
        assert_eq!([Kind::Floor, Kind::Door, Kind::Roof, Kind::Ridge].map(count), [6, 1, 6, 0]);
        assert_eq!(count(Kind::Wall) + count(Kind::Window), 9);
        assert_eq!(parts.get([2, 0, 4], Layer::EdgeX).unwrap().kind, Kind::Door);
        assert_eq!(parts.gables_near([3.0; 3], 9.0).len(), 4);
        // The same roof comes from the walls alone; with three cells it needs a ridge.
        let mut bare = parts.clone();
        bare.0.retain(|s, _| s.layer != Layer::Top);
        let mut again = bare.roof_over(Slot { at: [0, 0, 0], layer: Layer::EdgeX });
        again.sort_by_key(|(s, _)| *s);
        assert!(
            again.iter().eq(parts
                .0
                .iter()
                .filter(|(s, _)| s.layer == Layer::Top)
                .map(|(s, p)| (*s, *p))
                .collect::<Vec<_>>()
                .iter())
        );
        let wide = roof([(0, 8), (0, 6)], 3);
        assert_eq!(wide.iter().filter(|(_, p)| p.kind == Kind::Ridge).count(), 4);
        assert_eq!(wide.iter().map(|(s, _)| s.at[1]).max(), Some(5));
    }

    #[test]
    fn walls_stop_and_open_doors_let_through() {
        let mut parts = cabin();
        let door = Slot { at: [2, 0, 4], layer: Layer::EdgeX };
        let start = Body::new([3.0, 0.0, 6.0]);
        let mut b = start;
        walk(&parts, &mut b, [0.0, -4.0], 1.0);
        assert!(b.pos[2] > 4.3, "closed: {:?}", b.pos);
        parts.0.get_mut(&door).unwrap().open = true;
        walk(&parts, &mut b, [0.0, -4.0], 2.0);
        assert!((0.35..0.5).contains(&b.pos[2]), "stopped by the far wall: {:?}", b.pos);
        assert!((b.pos[1] - DECK).abs() < 0.01 && b.on_ground, "on the floor: {:?}", b.pos);
    }

    #[test]
    fn stairs_lead_up_through_several_storeys() {
        let mut parts = cabin();
        parts.0.retain(|s, _| s.layer != Layer::Top);
        for level in [3, 6] {
            for x in [0, 2, 4] {
                for z in [0, 2] {
                    parts.build(&[(Slot { at: [x, level, z], layer: Layer::Flat }, part(Kind::Floor))]);
                }
            }
        }
        // Up to the east, then from the other side up to the west.
        let up = Part { turn: 3, ..part(Kind::Stairs) };
        let list = [(Slot { at: [0, 0, 0], layer: Layer::Room }, up)];
        assert_eq!(parts.cost(&list), 0, "two floors come back");
        parts.build(&list);
        parts.build(&[(Slot { at: [4, 3, 2], layer: Layer::Room }, Part { turn: 1, ..up })]);
        assert!(parts.get([2, 3, 0], Layer::Flat).is_none() && parts.is_stairwell([2, 3, 0]));
        let mut b = Body::new([0.41, DECK + 0.01, 1.0]);
        walk(&parts, &mut b, [4.0, 0.0], 1.2);
        assert!((b.pos[1] - 3.0 - DECK).abs() < 0.02 && b.pos[0] > 4.0, "first storey: {:?}", b.pos);
        b.pos = [5.59, 3.01 + DECK, 3.0];
        walk(&parts, &mut b, [-4.0, 0.0], 1.2);
        assert!((b.pos[1] - 6.0 - DECK).abs() < 0.02, "second storey: {:?}", b.pos);
    }

    #[test]
    fn roofs_grow_from_a_wall_to_the_ridge() {
        let mut parts = cabin();
        parts.0.retain(|s, _| s.layer != Layer::Top);
        let from = look([3.0, 1.6, 9.0], [1.0, 2.8, 4.0]);
        assert_eq!(put(&mut parts, Kind::Roof, from, from), 1);
        assert_eq!(parts.get([0, 3, 2], Layer::Top).unwrap().turn, 0);
        // Beside it, looking into the air.
        let beside = look([3.0, 1.6, 9.0], [3.0, 3.5, 3.5]);
        assert_eq!(parts.spot(Kind::Roof, &beside).unwrap().slot.at, [2, 3, 2]);
    }

    #[test]
    fn lines_of_a_save() {
        let parts = cabin();
        let mut text = String::new();
        parts.write(-1, &mut text);
        let read = text.lines().map(|l| Parts::read(l.strip_prefix("part ").unwrap()).unwrap());
        let again = Parts(
            read.map(|(w, s, p)| {
                assert_eq!(w, -1);
                (s, p)
            })
            .collect(),
        );
        assert_eq!(parts, again);
        assert!(Parts::read("0 1 2 3 9 wall 0 0").is_none() && Parts::read("0 1 2").is_none());
    }
}
