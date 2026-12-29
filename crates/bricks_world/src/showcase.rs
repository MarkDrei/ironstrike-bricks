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
    stone_house(&mut wood, &mut blocks);
    half_timbered(&mut wood, &mut blocks);
    cave(&mut wood, &mut blocks);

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
    // Up along the back wall, where no window is.
    s.put([26, G, -8], Layer::EdgeX, Kind::Wall, 0);
    s.put([26, G, -8], Layer::Room, Kind::Stairs, 3);
    for x in [26, 28] {
        s.put([x, up, -6], Layer::EdgeX, Kind::Railing, 0);
    }
    s.put([26, up, -8], Layer::EdgeZ, Kind::Railing, 0);
    s.all(crate::parts::roof([(24, 32), (-8, -2)], G + 2 * STOREY));
    blocks.extend([([31, up, -8], Block::BedHead), ([31, up, -7], Block::BedFoot)]);
    torches(blocks, &[[25, G + 2, -2], [28, G + 2, -2], [24, G + 2, -5], [31, up + 1, -5]]);
}

/// Walls of blocks from .. to, one metre thick.
fn stones(blocks: &mut Blocks, [x0, x1]: [i32; 2], [z0, z1]: [i32; 2], free: impl Fn([i32; 3]) -> bool) {
    for (x, z) in (x0..x1).flat_map(|x| (z0..z1).map(move |z| (x, z))) {
        let sides = [x == x0 || x == x1 - 1, z == z0 || z == z1 - 1];
        for at in (G..G + 3).map(|y| [x, y, z]).filter(|at| sides.contains(&true) && !free(*at)) {
            blocks.push((at, if sides == [true; 2] { Block::Wood } else { Block::Stone }));
        }
    }
}

/// All of blocks but its door.
fn stone_house(s: &mut Site, blocks: &mut Blocks) {
    stones(blocks, [0, 7], [-18, -11], |[x, _, z]| z == -12 && (2..4).contains(&x));
    for i in 0..49 {
        blocks.push(([i % 7, G + 3, i / 7 - 18], Block::Planks));
    }
    s.put([2, G, -11], Layer::EdgeX, Kind::Door, 0);
    blocks.extend([([5, G, -17], Block::BedHead), ([5, G, -16], Block::BedFoot)]);
    torches(blocks, &[[1, G + 1, -17], [1, G + 1, -11], [4, G + 1, -11]]);
}

/// Stones below, boards above.
fn half_timbered(s: &mut Site, blocks: &mut Blocks) {
    let (x, z, up) = ([10, 18], [-18, -10], G + STOREY);
    stones(blocks, x, z, |[x, _, z]| z == -11 && (14..16).contains(&x));
    s.put([14, G, -10], Layer::EdgeX, Kind::Door, 0);
    s.put([12, G, -16], Layer::Room, Kind::Stairs, 3);
    s.floor(x, z, up);
    // The way up.
    for x in [12, 14] {
        s.parts.0.remove(&Slot { at: [x, up, -16], layer: Layer::Flat });
        s.put([x, up, -14], Layer::EdgeX, Kind::Railing, 0);
    }
    s.put([12, up, -16], Layer::EdgeZ, Kind::Railing, 0);
    s.around(x, z, up, |i| if i % 3 == 0 { Kind::Wall } else { Kind::Window });
    s.all(crate::parts::roof([(10, 18), (-18, -10)], up + STOREY));
    blocks.extend([([10, up, -12], Block::BedHead), ([10, up, -11], Block::BedFoot)]);
    torches(blocks, &[[13, G + 1, -10], [16, G + 1, -10], [11, G + 1, -12], [17, up + 1, -14]]);
}

/// A home in a hill.
fn cave(s: &mut Site, blocks: &mut Blocks) {
    let far = |c: [f32; 3], r: [f32; 3], at: [i32; 3]| {
        (0..3).map(|i| ((at[i] as f32 + 0.5 - c[i]) / r[i]).powi(2)).sum::<f32>()
    };
    let hill = |at| far([10.0, G as f32, -33.0], [11.0, 7.0, 8.5], at) < 1.0;
    let hollow = |at: [i32; 3]| {
        far([10.0, G as f32, -33.0], [5.0, 4.5, 4.0], at) < 1.0
            || (9..11).contains(&at[0]) && at[1] < G + 3 && at[2] > -33
    };
    for at in (0..24 * 20 * 8).map(|i| [i % 24 - 2, G + i / 480, i / 24 % 20 - 43]) {
        if hill(at) && !hollow(at) {
            let grass = !hill([at[0], at[1] + 1, at[2]]);
            blocks.push((at, if grass { Block::Grass } else { Block::Stone }));
        }
    }
    s.put([9, G, -26], Layer::EdgeX, Kind::Door, 0);
    blocks.extend([([8, G, -36], Block::BedHead), ([8, G, -35], Block::BedFoot)]);
    torches(blocks, &[[12, G, -35], [7, G, -32]]);
}

/// White walls, blue pointed roofs: a keep with towers of many heights behind a court.
fn castle(s: &mut Site, blocks: &mut Blocks) {
    let top = G + 3 * STOREY;
    for level in 0..4 {
        let y = G + level * STOREY;
        s.floor([72, 84], [-26, -16], y);
        // The corners belong to the towers. In front are doors and slim towers instead of windows.
        let pick = |i: usize| if i % 2 == 0 { Kind::Window } else { Kind::Wall };
        let kind = |k| if level == 3 { Kind::Crenel } else { k };
        for (i, x) in (74..82).step_by(2).enumerate() {
            let front = if level == 0 && (76..80).contains(&x) { Kind::Door } else { Kind::Wall };
            s.put([x, y, -26], Layer::EdgeX, kind(pick(i)), 0);
            s.put([x, y, -16], Layer::EdgeX, kind(front), 0);
        }
        for (i, z) in (-24..-18).step_by(2).enumerate() {
            [72, 84].into_iter().for_each(|x| s.put([x, y, z], Layer::EdgeZ, kind(pick(i)), 0));
        }
    }
    // Stairs to and fro in the middle of the room, one above the other, with railings around the holes.
    for (level, x, z, turn) in [(0, 74, -22, 0), (1, 76, -24, 2), (2, 74, -22, 0)] {
        let y = G + level * STOREY;
        s.put([x, y, z], Layer::Room, Kind::Stairs, turn);
        let up = y + STOREY;
        s.put([x, up, if turn == 0 { -20 } else { -24 }], Layer::EdgeX, Kind::Railing, 0);
        for z in [-24, -22] {
            s.put([if turn == 0 { 74 } else { 78 }, up, z], Layer::EdgeZ, Kind::Railing, 0);
            if up == top {
                s.put([76, up, z], Layer::EdgeZ, Kind::Railing, 0);
            }
        }
    }
    // Towers at the corners are open to the keep and to its roof; above that stairs lead on.
    let corners = [([72, -16], 4, 0), ([84, -16], 4, 1), ([72, -26], 6, 3), ([84, -26], 5, 2)];
    for ([cx, cz], storeys, inner) in corners {
        let open =
            |s: &Slot| s.at[1] <= top && [s.at[0], s.at[2]] == [0, 2].map(|a| quarter([cx, G, cz], inner)[a]);
        let mut list = tower([cx, G, cz], storeys, inner);
        list.retain(|(slot, p)| if p.kind == Kind::Spiral { slot.at[1] >= top } else { !open(slot) });
        for (slot, p) in list.iter_mut().filter(|(slot, _)| slot.at[1] < top && slot.layer == Layer::Arc) {
            let level = (slot.at[1] - G) / STOREY;
            p.kind = if (p.turn as i32 + level) % 2 == 0 { Kind::RoundWindow } else { Kind::RoundWall };
        }
        s.all(list);
        for turn in (0..4).filter(|t| *t != inner) {
            for y in [G + STOREY, G + 2 * STOREY, top] {
                s.put(quarter([cx, y, cz], turn), Layer::Flat, Kind::RoundFloor, turn);
            }
        }
    }
    // The highest tower stands on the roof, with slim ones on its walls.
    let mut list = tower([78, top, -22], 5, 3);
    list.retain(|(slot, _)| slot.layer != Layer::Flat || slot.at[1] > top);
    s.all(list);
    for (x, z, from, n) in [(76, -22, 3, 2), (80, -22, 2, 2), (78, -20, 4, 1)] {
        (from..from + n).for_each(|k| s.put([x, top + k * STOREY, z], Layer::Corner, Kind::Turret, 0));
    }
    for x in [76, 80] {
        (1..4).for_each(|k| s.put([x, G + k * STOREY, -16], Layer::Corner, Kind::Turret, 0));
    }
    // Court with a wall from the keep to two towers, their doors inside, and a gate between slim ones.
    let (left, right, front) = (68, 88, 0);
    let mut wall = |at: [i32; 3], layer| {
        s.put(at, layer, Kind::Wall, 0);
        s.put([at[0], at[1] + STOREY, at[2]], layer, Kind::Crenel, 0);
    };
    for z in (-16..front - 2).step_by(2) {
        [left, right].into_iter().for_each(|x| wall([x, G, z], Layer::EdgeZ));
    }
    for x in [left, right - 2] {
        wall([x, G, -16], Layer::EdgeX);
    }
    for x in (left + 2..right - 2).step_by(2).filter(|x| !(76..80).contains(x)) {
        wall([x, G, front], Layer::EdgeX);
    }
    for x in [76, 78] {
        s.put([x, G + STOREY, front], Layer::EdgeX, Kind::Crenel, 0);
    }
    s.all(tower([left, G, front], 3, 0));
    s.all(tower([right, G, front], 3, 1));
    for x in [76, 80] {
        (0..3).for_each(|k| s.put([x, G + k * STOREY, front], Layer::Corner, Kind::Turret, 0));
    }
    blocks.extend([([82, G + STOREY, -23], Block::BedFoot), ([83, G + STOREY, -23], Block::BedHead)]);
    torches(
        blocks,
        &[
            [75, G + 2, 1],
            [80, G + 2, 1],
            [75, G + 2, -16],
            [80, G + 2, -16],
            [77, G + 2, -26],
            [83, G + 2, -21],
            [72, G + 5, -21],
            [83, G + 5, -21],
            [72, G + 8, -21],
            [83, G + 8, -21],
            [68, G + 2, -6],
            [87, G + 2, -6],
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Body;
    use crate::round::tests::{climb, step};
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

    /// Straight to these places (x, z), one after the other.
    fn walk(parts: &Parts, b: &mut Body, way: &[[f32; 2]]) {
        for to in way {
            let left = |b: &Body| [to[0] - b.pos[0], to[1] - b.pos[2]];
            for _ in 0..60 * 8 {
                let [x, z] = left(b);
                let far = x.hypot(z);
                if far > 0.1 {
                    step(parts, b, [x, z].map(|v| v / far * 3.0));
                }
            }
            let [x, z] = left(b);
            assert!(x.hypot(z) < 0.2, "stuck at {:?} on the way to {to:?}", b.pos);
        }
    }

    #[test]
    fn a_visitor_gets_onto_the_highest_towers() {
        let (mut parts, _) = build();
        // The test ground is at 0.
        parts.0 = parts
            .0
            .into_iter()
            .map(|(s, p)| (Slot { at: [s.at[0], s.at[1] - G, s.at[2]], ..s }, p))
            .collect();
        let mut b = Body::new([78.0, 0.0, 4.0]);
        let way = [[78.0, -13.0], [77.0, -14.5], [77.0, -17.5], [75.0, -19.0], [75.0, -25.0]];
        walk(&parts, &mut b, &way);
        assert!((3.0..3.3).contains(&b.pos[1]), "{:?}", b.pos);
        // The slim towers in front are part of the room, and so are those at the corners.
        walk(
            &parts,
            &mut b,
            &[[73.0, -25.0], [71.0, -27.0], [73.0, -25.0], [73.0, -19.0], [76.0, -17.0], [76.0, -15.6]],
        );
        walk(&parts, &mut b, &[[76.0, -17.0], [73.0, -19.0], [73.0, -25.0], [77.0, -25.0], [77.0, -19.0]]);
        walk(&parts, &mut b, &[[75.0, -19.0], [75.0, -25.0], [73.0, -25.0]]);
        assert!((9.0..9.3).contains(&b.pos[1]), "on the roof: {:?}", b.pos);
        climb(&parts, &mut b.clone(), [72.0, -26.0], 15.0);
        walk(&parts, &mut b, &[[73.0, -19.0], [80.3, -19.0], [80.3, -19.7], [79.0, -21.0]]);
        climb(&parts, &mut b, [78.0, -22.0], 21.0);
    }

    #[test]
    fn windows_are_free_and_shutters_outside() {
        let (parts, _) = build();
        let steps: Vec<_> =
            parts.0.iter().filter(|(_, p)| matches!(p.kind, Kind::Stairs | Kind::Spiral)).collect();
        let steps: Vec<_> = steps.into_iter().flat_map(|(s, p)| parts.shape(*s, *p)).collect();
        let mut seen = 0;
        for (s, p) in &parts.0 {
            let [x, y, z] = s.at.map(|v| v as f32);
            // The middle of the window and the way into the room.
            let (at, into) = match (p.kind, s.layer) {
                (Kind::RoundWindow, _) => {
                    let [cx, _, cz] = crate::round::centre(s.at, p.turn).map(|v| v as f32);
                    let a = (p.turn as f32 * 90.0 + 45.0).to_radians();
                    ([cx + 2.0 * a.cos(), cz - 2.0 * a.sin()], [-a.cos(), a.sin()])
                }
                (Kind::Window, layer) => {
                    let side = if parts.looks_low(*s) { 1.0 } else { -1.0 };
                    let (at, into) = if layer == Layer::EdgeX {
                        ([x + 1.0, z], [0.0, side])
                    } else {
                        ([x, z + 1.0], [side, 0.0])
                    };
                    let cell = |k: f32| [0, 1].map(|i| ((at[i] + into[i] * k) as i32).div_euclid(2) * 2);
                    let [[ix, iz], [ox, oz]] = [cell(1.0), cell(-1.0)];
                    let room = |x, z| parts.indoors([x, s.at[1], z]);
                    let porch = s.layer == Layer::EdgeX && [-2, 0].contains(&s.at[2]);
                    assert!(room(ix, iz) == 2, "no room behind {s:?}");
                    assert!(room(ox, oz) < 2 || porch, "shutters inside at {s:?}");
                    (at, into)
                }
                _ => continue,
            };
            seen += 1;
            for far in [0.2, 0.4, 0.6] {
                let q = [at[0] + into[0] * far, y, at[1] + into[1] * far];
                let (min, max) = ([q[0] - 0.2, y + 0.95, q[2] - 0.2], [q[0] + 0.2, y + 2.0, q[2] + 0.2]);
                assert!(!steps.iter().any(|b| b.overlaps(min, max)), "stairs behind {s:?}");
            }
        }
        assert!(seen > 40, "{seen}");
    }

    /// Nothing is hidden twice in the same place: floors never lie in a stairwell.
    #[test]
    fn stairs_are_open() {
        let (parts, _) = build();
        assert!(parts.0.iter().all(|(s, _)| s.layer != Layer::Flat || !parts.is_stairwell(s.at)));
    }
}
