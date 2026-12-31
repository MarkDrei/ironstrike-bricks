//! Round parts for towers. Four quarters around a common centre, a corner of the grid, make a tower
//! of 4 m across. The turn of a quarter tells which corner of its cell is the centre.

use crate::parts::{Aabb, CELL, DECK, Hit, Kind, Layer, Look, Part, Parts, STOREY, Slot, Spot, part, turned};

pub const RADIUS: f32 = 2.0;
/// Height of the pointed roof.
pub const CONE: f32 = 5.0;
/// Slices of a quarter wall; the door takes those in the middle.
const SLICES: i32 = 16;
const DOOR: std::ops::Range<i32> = 4..12;
pub const DOOR_HEIGHT: f32 = 2.2;
/// A slim tower on a corner: slices all around, some of them open to the room.
pub const TURRET: usize = 24;

/// Winding stairs: this many steps over three quarters, four each. The first quarter stays free.
pub const STEPS: i32 = 12;

/// Pulling a tower up: one more storey for so many degrees that the player looks up.
const DEGREES: f32 = 5.0;

/// The corner around which a quarter bends.
pub fn centre([x, y, z]: [i32; 3], turn: u8) -> [i32; 3] {
    match turn % 4 {
        0 => [x, y, z + CELL],
        1 => [x + CELL, y, z + CELL],
        2 => [x + CELL, y, z],
        _ => [x, y, z],
    }
}

/// The cell of a quarter around a centre. Higher turns follow to the left, seen from above.
pub fn quarter([x, y, z]: [i32; 3], turn: u8) -> [i32; 3] {
    match turn % 4 {
        0 => [x, y, z - CELL],
        1 => [x - CELL, y, z - CELL],
        2 => [x - CELL, y, z],
        _ => [x, y, z],
    }
}

/// Box around a piece of a ring: from and to degrees in the quarter, radius, height.
fn piece(at: [i32; 3], turn: u8, deg: [f32; 2], r: [f32; 2], up: [f32; 2]) -> Aabb {
    let [a, b] = deg.map(|d| d.to_radians());
    // Within a quarter the cosine falls and the sine rises.
    let (right, ahead) = ([r[0] * b.cos(), r[1] * a.cos()], [r[0] * a.sin(), r[1] * b.sin()]);
    turned(at, turn, right, up, ahead)
}

fn ring(at: [i32; 3], turn: u8, slices: impl Iterator<Item = i32>, up: [f32; 2]) -> Vec<Aabb> {
    let step = 90.0 / SLICES as f32;
    slices
        .map(|i| [i as f32 * step, (i + 1) as f32 * step])
        .map(|deg| piece(at, turn, deg, [RADIUS - 0.08, RADIUS + 0.08], up))
        .collect()
}

/// Boxes that fill a quarter of a disc.
fn disc(at: [i32; 3], turn: u8, r: f32, up: [f32; 2]) -> [Aabb; 3] {
    [(0.95, 0.32), (0.71, 0.71), (0.32, 0.95)].map(|(a, b)| turned(at, turn, [0.0, r * a], up, [0.0, r * b]))
}

/// What a round part blocks.
pub fn boxes(slot: Slot, part: Part) -> Vec<Aabb> {
    let (at, turn, high) = (slot.at, part.turn, STOREY as f32);
    match part.kind {
        Kind::RoundFloor => (0..8)
            .map(|i| i as f32 * 0.25)
            .map(|a| {
                let r = ((RADIUS + 0.08).powi(2) - (a + 0.12).powi(2)).sqrt();
                turned(at, turn, [0.0, r], [-DECK, DECK], [a, a + 0.25])
            })
            .collect(),
        Kind::RoundWall | Kind::RoundWindow => ring(at, turn, 0..SLICES, [0.0, high]),
        Kind::RoundDoor => {
            let mut all = ring(at, turn, (0..SLICES).filter(|i| !DOOR.contains(i)), [0.0, high]);
            let low = if part.open { DOOR_HEIGHT } else { 0.0 };
            all.extend(ring(at, turn, DOOR, [low, high]));
            all
        }
        Kind::Crenel => ring(at, turn, 0..SLICES, [0.0, 1.1]),
        Kind::Spiral => {
            let c = centre(at, turn);
            let [x, y, z] = c.map(|v| v as f32);
            let mut all = vec![Aabb::new([x - 0.12, y, z - 0.12], [x + 0.12, y + high, z + 0.12])];
            for k in 0..STEPS {
                let top = (k + 1) as f32 * high / STEPS as f32;
                let (u, from) = (turn + 1 + (k / 4) as u8, (k % 4) as f32 * 22.5);
                for half in [0.0, 11.25] {
                    for r in [[0.35, 0.9], [0.9, 1.4], [1.4, 1.88]] {
                        let deg = [from + half, from + half + 11.25];
                        all.push(piece(quarter(c, u), u % 4, deg, r, [top - 0.25, top]));
                    }
                }
            }
            all
        }
        Kind::Cone => (0..8)
            .map(|i| i as f32 / 8.0)
            .flat_map(|t| disc(at, turn, 2.3 * (1.0 - t), [t * CONE, (t + 0.125) * CONE]))
            .collect(),
        _ => Vec::new(),
    }
}

/// A slim tower: solid when closed, otherwise its wall and a floor outside the room.
fn turret_boxes(at: [i32; 3], open: [bool; TURRET]) -> Vec<Aabb> {
    let high = STOREY as f32;
    let each = TURRET / 4;
    if !open.contains(&true) {
        return (0..4u8).flat_map(|u| disc(quarter(at, u), u, 1.0, [0.0, high])).collect();
    }
    let mut all = Vec::new();
    for u in 0..4u8 {
        let cell = quarter(at, u);
        for i in (0..each).filter(|i| !open[u as usize * each + i]) {
            let step = 90.0 / each as f32;
            all.push(piece(cell, u, [i as f32 * step, (i + 1) as f32 * step], [0.94, 1.04], [0.0, high]));
        }
        if !open[u as usize * each + each / 2] {
            all.extend(disc(cell, u, 1.0, [-DECK, DECK]));
        }
    }
    all
}

/// Four quarters of the same kind.
fn circle(c: [i32; 3], layer: Layer, model: Part) -> impl Iterator<Item = (Slot, Part)> {
    (0..4).map(move |turn| (Slot { at: quarter(c, turn), layer }, Part { turn, ..model }))
}

/// Floors that make room for winding stairs.
pub fn stairwell(slot: Slot, turn: u8) -> impl Iterator<Item = [i32; 3]> {
    let [x, y, z] = centre(slot.at, turn);
    (1..4).map(move |k| quarter([x, y + STOREY, z], turn + k))
}

/// A whole tower: stairs up to the last storey, the door at one quarter, a pointed roof.
pub fn tower([x, y, z]: [i32; 3], storeys: i32, front: u8) -> Vec<(Slot, Part)> {
    let mut list = Vec::new();
    for s in 0..storeys {
        let c = [x, y + s * STOREY, z];
        // The stairs leave one quarter of the upper floors.
        let floors = circle(c, Layer::Flat, part(Kind::RoundFloor));
        list.extend(floors.filter(|(_, p)| s == 0 || p.turn == front));
        list.extend(circle(c, Layer::Arc, part(Kind::RoundWall)).map(|(slot, p)| {
            // No window behind stairs: they are still below it in the first quarter that they take.
            let winding = s + 1 < storeys;
            let kind = match p.turn {
                t if s == 0 && t == front => Kind::RoundDoor,
                t if winding && t == front => Kind::RoundWindow,
                t if winding && t == (front + 1) % 4 && s % 2 == 0 => Kind::RoundWindow,
                t if !winding && (t as i32 + s + front as i32) % 2 == 0 => Kind::RoundWindow,
                _ => Kind::RoundWall,
            };
            (slot, Part { kind, ..p })
        }));
        if s + 1 < storeys {
            let slot = Slot { at: quarter(c, front), layer: Layer::Room };
            list.push((slot, Part { turn: front, ..part(Kind::Spiral) }));
        }
    }
    list.extend(circle([x, y + storeys * STOREY, z], Layer::Top, part(Kind::Cone)));
    list
}

impl Parts {
    /// How surely a point (x, z) of a cell is indoors, see `Parts::indoors`.
    pub(crate) fn within(&self, at: [i32; 3], [x, z]: [f32; 2]) -> u8 {
        let up = [at[0], at[1] + STOREY, at[2]];
        let bent = [(at, Layer::Arc), (at, Layer::Flat), (up, Layer::Flat)]
            .into_iter()
            .filter_map(|(at, layer)| self.get(at, layer))
            .find(|p| p.kind.is_round());
        let outside = bent.is_some_and(|p| {
            let [cx, _, cz] = centre(at, p.turn);
            (x - cx as f32).hypot(z - cz as f32) > RADIUS
        });
        if outside { 0 } else { self.indoors(at) }
    }

    /// Which slices of a slim tower, from +x to the left, are open because they are in the room.
    pub fn turret_open(&self, at: [i32; 3]) -> [bool; TURRET] {
        let indoors: [u8; TURRET] = std::array::from_fn(|i| {
            let a = ((i as f32 + 0.5) * 360.0 / TURRET as f32).to_radians();
            self.within(quarter(at, (i * 4 / TURRET) as u8), [at[0] as f32 + a.cos(), at[2] as f32 - a.sin()])
        });
        let most = indoors.into_iter().max().unwrap_or(0);
        // One that stands free, inside or outside, is closed all around.
        let free = indoors.iter().all(|&v| v == most);
        indoors.map(|v| !free && v == most)
    }

    /// How much is cut off at both ends of a wall because a slim tower opens there: metres for
    /// straight walls, degrees for round ones. Openings stay whole.
    pub fn cuts(&self, slot: Slot, part: Part) -> [f32; 2] {
        let [x, y, z] = slot.at;
        let (ends, much) = match slot.layer {
            Layer::EdgeX => ([[x, y, z], [x + CELL, y, z]], [0.95, 0.45]),
            Layer::EdgeZ => ([[x, y, z], [x, y, z + CELL]], [0.95, 0.45]),
            Layer::Arc => {
                let [x, y, z] = centre(slot.at, part.turn);
                let end = |t: u8| match t % 4 {
                    0 => [x + CELL, y, z],
                    1 => [x, y, z - CELL],
                    2 => [x - CELL, y, z],
                    _ => [x, y, z + CELL],
                };
                ([end(part.turn), end(part.turn + 1)], [30.0, 22.5])
            }
            _ => return [0.0; 2],
        };
        let keeps = match part.kind {
            Kind::Window | Kind::Door | Kind::RoundDoor => 1,
            _ => 0,
        };
        ends.map(|at| {
            let open = self.get(at, Layer::Corner).is_some() && self.turret_open(at).contains(&true);
            if open { much[keeps] } else { 0.0 }
        })
    }

    /// What a part blocks between its neighbours.
    pub fn shape(&self, slot: Slot, part: Part) -> Vec<Aabb> {
        if part.kind == Kind::Turret {
            return turret_boxes(slot.at, self.turret_open(slot.at));
        }
        let mut all = crate::parts::boxes(slot, part);
        let cut = self.cuts(slot, part);
        if cut == [0.0; 2] {
            return all;
        }
        if slot.layer == Layer::Arc {
            let c = centre(slot.at, part.turn);
            all.retain(|b| {
                let [x, z] = [0, 2].map(|a| (b.min[a] + b.max[a]) / 2.0 - c[a] as f32);
                let deg = ((-z).atan2(x).to_degrees() - part.turn as f32 * 90.0).rem_euclid(360.0);
                deg > cut[0] && deg < 90.0 - cut[1]
            });
        } else {
            let a = if slot.layer == Layer::EdgeX { 0 } else { 2 };
            for b in &mut all {
                b.min[a] = b.min[a].max(slot.at[a] as f32 + cut[0]);
                b.max[a] = b.max[a].min((slot.at[a] + CELL) as f32 - cut[1]);
            }
            all.retain(|b| b.max[a] > b.min[a] + 0.01);
        }
        all
    }

    /// Around which corner a new quarter in this cell bends: that of round parts nearby, otherwise
    /// it bulges towards the viewer.
    fn bend(&self, at: [i32; 3], eye: [f32; 3]) -> u8 {
        let company = |turn: u8| {
            let [x, y, z] = centre(at, turn);
            let same = |y: i32| {
                (0..4u8)
                    .flat_map(|u| [Layer::Flat, Layer::Arc].map(|layer| (u, layer)))
                    .filter(|&(u, layer)| {
                        self.get(quarter([x, y, z], u), layer)
                            .is_some_and(|p| p.kind.is_round() && p.turn == u)
                    })
                    .count()
            };
            same(y) + same(y - STOREY)
        };
        let far = |turn: u8| {
            let [x, _, z] = centre(at, turn);
            (x as f32 - eye[0]).hypot(z as f32 - eye[2])
        };
        (0..4).max_by(|&a, &b| company(a).cmp(&company(b)).then(far(a).total_cmp(&far(b)))).unwrap_or(0)
    }

    /// Where a round part goes; `cell` is the one on the ground or floor that is looked at.
    pub(crate) fn round_spot(
        &self,
        kind: Kind,
        look: &Look,
        hit: Option<Hit>,
        cell: Option<[i32; 3]>,
        point: [f32; 3],
    ) -> Option<Spot> {
        let new = |at, layer, turn| {
            let part = Part { turn, paint: look.paint, ..part(kind) };
            let slot = Slot { at, layer };
            (self.0.get(&slot) != Some(&part)).then_some(Spot { slot, part, point })
        };
        let up = |[x, y, z]: [i32; 3]| [x, y + STOREY, z];
        let wall = hit.filter(|h| h.slot.layer == Layer::Arc);
        match kind {
            Kind::RoundFloor => {
                let at = cell?;
                new(at, Layer::Flat, self.bend(at, look.eye))
            }
            Kind::Turret => {
                let h = hit.map(|h| (h.slot.at, h.part.kind == Kind::Turret));
                if let Some((at, true)) = h {
                    return self
                        .get(up(at), Layer::Corner)
                        .is_none()
                        .then(|| new(up(at), Layer::Corner, 0))?;
                }
                // The nearest corner of the grid.
                let base = cell.or(h.map(|h| h.0))?;
                let snap =
                    |a: usize| ((point[a] - base[a] as f32) / CELL as f32).round() as i32 * CELL + base[a];
                new([snap(0), base[1], snap(2)], Layer::Corner, 0)
            }
            Kind::Spiral => {
                let at = cell?;
                let turn = self.bend(at, look.eye);
                let free = (0..4).all(|u| !self.has_stairs(quarter(centre(at, turn), u)));
                free.then(|| new(at, Layer::Room, turn))?
            }
            Kind::Cone => {
                let h = wall.filter(|h| h.part.kind.is_round_wall())?;
                new(up(h.slot.at), Layer::Top, h.part.turn)
            }
            _ => {
                if let Some(h) = wall {
                    let on_top = h.part.kind.is_round_wall()
                        && (kind == Kind::Crenel || (h.part.kind, h.part.paint) == (kind, look.paint));
                    if on_top {
                        let free = self.get(up(h.slot.at), Layer::Arc).is_none();
                        return free.then(|| new(up(h.slot.at), Layer::Arc, h.part.turn))?;
                    }
                    return new(h.slot.at, Layer::Arc, h.part.turn);
                }
                let at = cell?;
                new(at, Layer::Arc, self.bend(at, look.eye))
            }
        }
    }

    /// What is built by pulling from a round part: the whole circle, or a tower as high as the
    /// player looks up.
    pub(crate) fn round_plan(&self, from: &Spot, look: &Look) -> Vec<(Slot, Part)> {
        let (slot, model) = (from.slot, from.part);
        let c = centre(slot.at, model.turn);
        let to = look.crossing(from.point[1]).map_or(from.point, |t| look.point(t));
        let pulled = (to[0] - from.point[0]).hypot(to[2] - from.point[2]) > 1.2;
        match model.kind {
            Kind::Cone => circle(c, Layer::Top, model).collect(),
            Kind::RoundFloor | Kind::RoundWall | Kind::RoundWindow | Kind::Crenel if pulled => {
                // Doors and windows that are there already stay.
                let free = |s: &Slot| *s == slot || !self.0.contains_key(s);
                let open = |s: &Slot| slot.layer == Layer::Flat && self.is_stairwell(s.at);
                circle(c, slot.layer, model).filter(|(s, _)| free(s) && !open(s)).collect()
            }
            _ => vec![(slot, model)],
        }
    }
}

/// A tower at a spot: the higher the player looks while pulling, the higher it gets.
pub(crate) fn tower_plan(
    tower: fn([i32; 3], i32, u8) -> Vec<(Slot, Part)>,
    from: &Spot,
    look: &Look,
) -> Vec<(Slot, Part)> {
    let c = centre(from.slot.at, from.part.turn);
    let away = (from.point[0] - look.eye[0]).hypot(from.point[2] - look.eye[2]);
    // Not the height that is really looked at: close by the screen would be too small for that.
    let before = (from.point[1] - look.eye[1]).atan2(away);
    let up = (look.dir[1].atan2(look.dir[0].hypot(look.dir[2])) - before).to_degrees();
    let storeys = 2 + (up / DEGREES).round().clamp(0.0, 6.0) as i32;
    let near = |t: &u8| {
        let [qx, _, qz] = quarter(c, *t).map(|v| v as f32 + 1.0);
        (qx - look.eye[0]).hypot(qz - look.eye[2])
    };
    let front = (0..4u8).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
    tower(c, storeys, (front + look.turn) % 4)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::physics::{Body, MoveInput};

    fn built(list: Vec<(Slot, Part)>) -> Parts {
        let mut parts = Parts::default();
        parts.build(&list);
        parts
    }

    pub(crate) fn step(parts: &Parts, b: &mut Body, wish: [f32; 2]) {
        let input = MoveInput { wish, ..Default::default() };
        b.step_among(input, 1.0 / 60.0, &|_, y, _| y < 0, &parts.boxes_near(b.pos, 3.0));
    }

    #[test]
    fn quarters_share_a_centre() {
        for turn in 0..4 {
            assert_eq!(centre(quarter([6, 0, -4], turn), turn), [6, 0, -4]);
        }
        // All around the tower is a wall, 2 m from the centre.
        let parts = built(tower([0, 0, 0], 2, 3));
        for i in 0..64 {
            let a = i as f32 * 0.0982 + 0.03;
            let hit = parts.hit([0.0, 2.8, 0.0], [a.cos(), 0.0, a.sin()], 5.0);
            // From the pole of the stairs outwards.
            let far =
                parts.hit([a.cos() * 3.0, 2.8, a.sin() * 3.0], [-a.cos(), 0.0, -a.sin()], 5.0).unwrap().far;
            assert!((0.8..1.1).contains(&far) && hit.is_some(), "{a}: {far}");
        }
    }

    /// Up winding stairs around a centre (x, z), to the left, until this height.
    pub(crate) fn climb(parts: &Parts, b: &mut Body, c: [f32; 2], to: f32) {
        for _ in 0..60 * 30 {
            let (x, z) = (b.pos[0] - c[0], b.pos[2] - c[1]);
            let (a, r) = ((-z).atan2(x), x.hypot(z));
            // Along the circle, and back to its line.
            let (along, out) = ([-a.sin(), -a.cos()], [a.cos(), -a.sin()]);
            let fix = (1.2 - r) * 4.0;
            if b.pos[1] < to {
                step(parts, b, [0, 1].map(|i| along[i] * 2.5 + out[i] * fix));
            }
        }
        assert!(b.pos[1] >= to, "only up to {:?} at {c:?}", b.pos);
    }

    #[test]
    fn slim_towers_open_into_the_room() {
        let walk = |parts: &Parts, from: [f32; 3], wish: [f32; 2]| {
            let mut b = Body::new(from);
            (0..90).for_each(|_| step(parts, &mut b, wish));
            b.pos
        };
        // At the corner of a house, and halfway along a wall.
        let house = crate::parts::house([0, 0, 0], [4, 4], [3.0, 1.0, 20.0]);
        let walls = house.into_iter().map(|(s, p)| {
            let solid = matches!(p.kind, Kind::Window | Kind::Door);
            (s, if solid { part(Kind::Wall) } else { p })
        });
        let mut parts = built(walls.collect());
        assert!(walk(&parts, [2.0, 0.11, 3.0], [-3.0, 0.0])[0] > 0.3);
        for at in [[0, 0, 2], [0, 0, 0]] {
            parts.build(&[(Slot { at, layer: Layer::Corner }, part(Kind::Turret))]);
        }
        let p = walk(&parts, [2.0, 0.11, 2.0], [-3.0, 0.0]);
        assert!(p[0] < -0.4 && p[0] > -0.7 && p[1] > 0.05, "into the bay, on its floor: {p:?}");
        let p = walk(&parts, [1.5, 0.11, 1.5], [-2.0, -2.0]);
        assert!(p[0] < -0.2 && p[2] < -0.2 && p[0] > -0.8, "into the corner: {p:?}");
        assert!(walk(&parts, [-4.0, 0.0, 2.0], [3.0, 0.0])[0] < -1.2, "closed outside");
        // In a round tower the stairs stay free, all around.
        for front in 0..4u8 {
            let mut parts = built(tower([0, 0, 0], 4, front));
            for (x, z) in [(2, 0), (0, 2), (-2, 0), (0, -2)] {
                let at = |s| Slot { at: [x, s * STOREY, z], layer: Layer::Corner };
                parts.build(&[0, 1, 2].map(|s| (at(s), part(Kind::Turret))));
            }
            let a = (front as f32 * 90.0 + 45.0).to_radians();
            climb(&parts, &mut Body::new([1.2 * a.cos(), DECK + 0.01, -1.2 * a.sin()]), [0.0; 2], 9.0);
        }
        // Standing alone it is closed.
        let alone = built(vec![(Slot { at: [0, 0, 0], layer: Layer::Corner }, part(Kind::Turret))]);
        assert!(!alone.turret_open([0, 0, 0]).contains(&true));
    }

    #[test]
    fn winding_stairs_lead_to_the_top() {
        for front in 0..4u8 {
            let parts = built(tower([0, 0, 0], 4, front));
            let mut b = Body::new([0.0, DECK + 0.01, 0.0]);
            // In the middle of the free quarter, then around to the left.
            let start = (front as f32 * 90.0 + 45.0).to_radians();
            (b.pos[0], b.pos[2]) = (1.2 * start.cos(), -1.2 * start.sin());
            climb(&parts, &mut b, [0.0; 2], 9.0);
        }
    }

    #[test]
    fn the_door_of_a_tower_opens() {
        for front in 0..4u8 {
            let mut parts = built(tower([0, 0, 0], 1, front));
            let a = (front as f32 * 90.0 + 45.0).to_radians();
            let out = [a.cos(), -a.sin()];
            let start = Body::new([out[0] * 4.0, 0.0, out[1] * 4.0]);
            let mut b = start;
            (0..120).for_each(|_| step(&parts, &mut b, out.map(|v| v * -3.0)));
            assert!(b.pos[0].hypot(b.pos[2]) > 2.0, "closed");
            parts.0.values_mut().filter(|p| p.kind == Kind::RoundDoor).for_each(|p| p.open = true);
            let mut b = start;
            (0..75).for_each(|_| step(&parts, &mut b, out.map(|v| v * -3.0)));
            assert!(b.pos[0].hypot(b.pos[2]) < 1.0, "front {front}: {:?}", b.pos);
        }
    }

    #[test]
    fn towers_grow_quarter_by_quarter() {
        let look = |eye: [f32; 3], at: [f32; 3]| {
            let d: [f32; 3] = std::array::from_fn(|i| at[i] - eye[i]);
            let len = d.iter().map(|v| v * v).sum::<f32>().sqrt();
            let dir = d.map(|v| v / len);
            Look { eye, dir, ground: (dir[1] < 0.0).then(|| -eye[1] / dir[1]), paint: 1, turn: 0 }
        };
        let eye = [1.0, 1.6, 8.0];
        let mut parts = Parts::default();
        let start = look(eye, [1.0, 0.0, 3.0]);
        let from = parts.spot(Kind::RoundWall, &start).unwrap();
        // It bulges to the viewer.
        assert!(centre(from.slot.at, from.part.turn)[2] < from.slot.at[2] + 1);
        let one = parts.plan(crate::parts::Choice::Part(Kind::RoundWall), &from, &start);
        assert_eq!((one.len(), one[0].1.paint), (1, 1));
        let all = parts.plan(crate::parts::Choice::Part(Kind::RoundWall), &from, &look(eye, [3.0, 0.0, 3.0]));
        assert_eq!(all.len(), 4, "pulling closes the circle");
        parts.build(&all);
        // A window takes the place of a wall, battlements and the roof go on top.
        let wall = look(eye, [1.0, 1.5, 3.0]);
        let window = parts.spot(Kind::RoundWindow, &wall).unwrap();
        assert_eq!(parts.0[&window.slot].kind, Kind::RoundWall);
        assert_eq!(parts.spot(Kind::Crenel, &wall).unwrap().slot.at[1], 3);
        let cone = parts.start(crate::parts::Choice::Part(Kind::Cone), &wall).unwrap();
        assert_eq!(parts.plan(crate::parts::Choice::Part(Kind::Cone), &cone, &wall).len(), 4);
        // Looking up makes the tower higher.
        let empty = Parts::default();
        let from = empty.start(crate::parts::Choice::Tower, &start).unwrap();
        let high = |y: f32| {
            let list = empty.plan(crate::parts::Choice::Tower, &from, &look(eye, [1.0, y, 3.0]));
            list.iter().map(|(s, _)| s.at[1]).max().unwrap()
        };
        assert_eq!([0.0, 0.6, 1.6, 90.0].map(high), [6, 9, 18, 24]);
    }
}
