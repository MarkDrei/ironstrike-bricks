//! The models of the board parts, made of single boards. What a part looks like depends on its
//! neighbours. Rules: `bricks_world::parts` and `round`.

use std::collections::BTreeSet;

use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::parts::{CELL, FOOT, Gable, Kind, Layer, Part, STEPS, STOREY, Slot};
use bricks_world::round::TURRET;
use bricks_world::{Parts, World, round};

use crate::shapes::{DARK_WOOD, LIGHT_WOOD, Shape};

pub struct Colors {
    wall: Color,
    pub frame: Color,
    /// Shutters, doors and flags.
    accent: Color,
    roof: Color,
    /// Plates with rivets instead of boards, and gears.
    iron: bool,
}

/// Wood with red shingles; white with blue roofs; dark iron, partly rusty. In the order of `Part::paint`.
const COLORS: [Colors; 3] = [
    Colors {
        wall: LIGHT_WOOD,
        frame: DARK_WOOD,
        accent: Color::srgb(0.2, 0.42, 0.4),
        roof: Color::srgb(0.42, 0.22, 0.15),
        iron: false,
    },
    Colors {
        // Brighter than white, because the wood grain darkens it.
        wall: Color::srgb(1.12, 1.09, 1.04),
        frame: Color::srgb(0.62, 0.58, 0.6),
        accent: Color::srgb(0.72, 0.3, 0.38),
        roof: Color::srgb(0.17, 0.3, 0.56),
        iron: false,
    },
    Colors {
        wall: Color::srgb(0.25, 0.25, 0.28),
        frame: Color::srgb(0.12, 0.12, 0.135),
        accent: Color::srgb(0.36, 0.2, 0.12),
        roof: Color::srgb(0.13, 0.17, 0.18),
        iron: true,
    },
];
const GOLD: Color = Color::srgb(0.95, 0.72, 0.25);
const BRASS: Color = Color::srgb(0.55, 0.4, 0.18);

impl Colors {
    fn of(paint: u8) -> &'static Self {
        &COLORS[(paint as usize).min(COLORS.len() - 1)]
    }

    /// Iron has no grain, and nothing of it is left in the colour of wood.
    fn shape(&self) -> Shape {
        let mut s = Shape::new();
        if self.iron {
            (s.grain, s.color) = (false, self.wall);
        }
        s
    }
}

/// Riveted plates over a piece of wall (x, y from .. to), looking to +z.
fn plates(s: &mut Shape, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], c: &Colors) {
    let [nx, ny] = [(x1 - x0) / 0.66, (y1 - y0) / 0.75].map(|n| n.round().max(1.0));
    let (w, h) = ((x1 - x0) / nx, (y1 - y0) / ny);
    for (i, j) in (0..nx as i32).flat_map(|i| (0..ny as i32).map(move |j| (i, j))) {
        let (x, y) = (x0 + (i as f32 + 0.5) * w, y0 + (j as f32 + 0.5) * h);
        let rusty = hash2(5, (x * 50.0) as i32, (y * 50.0) as i32) > 0.8;
        s.color = if rusty { c.accent } else { c.wall };
        let up = Vec3::Y * (h / 2.0 - 0.008);
        let at = Vec3::new(x, y, 0.02);
        board(s, at - up, at + up, w - 0.016, 0.036, Vec3::Z);
        if w > 0.25 && h > 0.25 {
            s.color = BRASS;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let off = Vec3::new(dx * (w / 2.0 - 0.06), dy * (h / 2.0 - 0.06), 0.028);
                s.rivet(at + off, Vec3::Z, 0.05);
            }
        }
    }
}

/// A gear with five spokes that looks to +z.
fn gear(s: &mut Shape, at: Vec3, r: f32) {
    const TEETH: usize = 10;
    let (grain, color) = (std::mem::replace(&mut s.grain, false), std::mem::replace(&mut s.color, BRASS));
    let thick = Vec3::Z * 0.2 * r;
    s.grid(4, 4 * TEETH + 1, |i, j| {
        let (sin, cos) = (std::f32::consts::TAU * j as f32 / (4 * TEETH) as f32).sin_cos();
        let out = Vec3::new(cos, sin, 0.0);
        let far = if i < 1 {
            0.7 * r
        } else if j % 4 < 2 {
            1.2 * r
        } else {
            r
        };
        let back = if i == 3 { -thick } else { Vec3::ZERO };
        (at + out * far + back, [Vec3::Z, Vec3::Z, out, out][i])
    });
    for i in 0..5 {
        let (sin, cos) = (std::f32::consts::TAU * i as f32 / 5.0).sin_cos();
        // Each a hair behind the last, so they do not flicker in the middle.
        let hub = at - thick * (0.4 + 0.04 * i as f32);
        slab(s, hub, hub + Vec3::new(cos, sin, 0.0) * 0.75 * r, 0.16 * r, 0.12 * r, Vec3::Z);
    }
    (s.grain, s.color) = (grain, color);
}

/// Pipe along a ridge, with a chimney near its end if there is one.
fn pipes(s: &mut Shape, [x0, x1]: [f32; 2], top: Vec3, end: bool, c: &Colors) {
    let mut p = Shape::at_level(1);
    p.grain = false;
    p.color = BRASS;
    let along = |x: f32| (Vec3::new(x, top.y + 0.16, top.z), 0.07);
    p.tube(&[along(x0), along(x1)]);
    if end {
        p.color = c.frame;
        let up = |y: f32, r: f32| (Vec3::new(x0 + 1.0, top.y + y, top.z + 0.36), r);
        p.tube(&[up(-0.55, 0.14), up(0.8, 0.14)]);
        p.tube(&[up(0.7, 0.19), up(0.84, 0.19)]);
    }
    s.add(&p.outward(), Transform::IDENTITY);
}

/// Posts at the ends of walls, and below floors that hang over lower ground: colours, then x, foot, z, top.
pub fn add_posts(posts: &mut BTreeSet<(u8, [i32; 4])>, world: &World, slot: Slot, part: Part) {
    let [x, y, z] = slot.at;
    if part.kind.is_wall() {
        let end = if slot.layer == Layer::EdgeX { [x + CELL, z] } else { [x, z + CELL] };
        // A slim tower takes the place of a post.
        for [x, z] in [[x, z], end] {
            if world.parts().get([x, y, z], Layer::Corner).is_none() {
                posts.insert((part.paint, [x, y, z, y + STOREY]));
            }
        }
    }
    if !matches!(part.kind, Kind::Floor | Kind::RoundFloor) {
        return;
    }
    // The corner of a round floor that is cut off.
    let [cx, _, cz] = round::centre(slot.at, part.turn);
    let cut = |px: i32, pz: i32| part.kind == Kind::RoundFloor && px != cx && pz != cz;
    let parts = world.parts();
    for [x, z] in [[x, z], [x + CELL, z], [x, z + CELL], [x + CELL, z + CELL]] {
        // Upper floors rest on what is below them.
        let below = |dx: i32, dz: i32, layer| parts.get([x - dx, y - STOREY, z - dz], layer).is_some();
        let held = [(0, 0), (CELL, 0), (0, CELL), (CELL, CELL)].iter().any(|&(dx, dz)| {
            below(dx, dz, Layer::Flat)
                || dz == 0 && below(dx, dz, Layer::EdgeX)
                || dx == 0 && below(dx, dz, Layer::EdgeZ)
                || below(dx, dz, Layer::Arc)
        });
        let ground = world.generator.height(x, z) + 1;
        if !held && !cut(x, z) && ground < y {
            posts.insert((part.paint, [x, ground, z, y]));
        }
    }
}

/// Posts of two storeys meet at the beam between them.
pub fn draw_posts(s: &mut Shape, posts: &BTreeSet<(u8, [i32; 4])>) {
    for &(paint, [x, y, z, top]) in posts {
        let below = posts.iter().any(|&(_, [bx, _, bz, end])| [bx, bz, end] == [x, z, y]);
        let foot = y as f32 + if below { 0.085 } else { -0.05 };
        s.color = Colors::of(paint).frame;
        let [x, z] = [x, z].map(|v| v as f32);
        beam(s, Vec3::new(x, foot, z), Vec3::new(x, top as f32 + 0.085, z), 0.22);
    }
}

/// Origin at the near left corner of a cell, -z leads to where the turn points.
fn facing(at: [i32; 3], turn: u8) -> Transform {
    Transform::from_translation(IVec3::from(at).as_vec3() + Vec3::new(1.0, 0.0, 1.0))
        * Transform::from_rotation(Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2))
        * Transform::from_xyz(-1.0, 0.0, 1.0)
}

/// One part as it looks between its neighbours, in world coordinates.
pub fn add_part(s: &mut Shape, world: &World, parts: &Parts, slot: Slot, part: Part) {
    let at = IVec3::from(slot.at).as_vec3();
    let c = Colors::of(part.paint);
    match part.kind {
        Kind::Floor => s.add(&floor(c), Transform::from_translation(at)),
        _ if matches!(slot.layer, Layer::EdgeX | Layer::EdgeZ) => {
            // The models begin at the other end in half of the directions.
            let mut cut = parts.cuts(slot, part);
            if (slot.layer == Layer::EdgeX) == parts.looks_low(slot) {
                cut.reverse();
            }
            let mut model = match part.kind {
                Kind::Wall => wall(None, cut, c),
                Kind::Window => window(cut, c),
                Kind::Door => door(part.open, cut, c),
                Kind::Crenel => crenel(cut, c),
                _ => railing(cut, c),
            };
            if part.kind.is_wall() {
                model.color = c.frame;
                // Every top lies at its own height, so nothing flickers where they meet.
                beam(&mut model, Vec3::new(0.0, H - 0.01, 0.0), Vec3::new(W, H - 0.01, 0.0), 0.2);
            }
            // The models look to +z.
            let turn = match (slot.layer, parts.looks_low(slot)) {
                (Layer::EdgeX, false) => 0.0,
                (Layer::EdgeX, true) => 180.0,
                (_, false) => 90.0,
                (_, true) => -90.0f32,
            };
            let start = match (slot.layer, parts.looks_low(slot)) {
                (Layer::EdgeX, true) => Vec3::X * W,
                (Layer::EdgeZ, false) => Vec3::Z * W,
                _ => Vec3::ZERO,
            };
            let turn = Quat::from_rotation_y(turn.to_radians());
            s.add(&model, Transform::from_translation(at + start).with_rotation(turn));
        }
        Kind::Stairs => s.add(&stairs(c), facing(slot.at, part.turn)),
        Kind::Roof | Kind::Ridge => {
            let top = |dir: u8, dy: i32| {
                let [dx, dz] = bricks_world::parts::DIRS[(part.turn + dir) as usize % 4];
                let [x, y, z] = slot.at;
                parts.get([x + dx * CELL, y + dy, z + dz * CELL], Layer::Top)
            };
            let ends = [1, 3].map(|side| top(side, 0) != Some(&part));
            // Going on from a roof part below.
            let below = |dir| top(dir, -bricks_world::parts::RISE).is_some();
            if part.kind == Kind::Roof {
                let closed = top(0, bricks_world::parts::RISE).is_none();
                s.add(&slope(W, !below(2), ends, closed, c), facing(slot.at, part.turn));
            } else {
                s.add(&slope(W / 2.0, !below(2), ends, true, c), facing(slot.at, part.turn));
                let back = [ends[1], ends[0]];
                s.add(&slope(W / 2.0, !below(0), back, false, c), facing(slot.at, part.turn + 2));
            }
            for g in parts.ends(slot, part) {
                s.add(&gable(&g, c), facing(slot.at, part.turn));
            }
        }
        Kind::Turret => {
            let up = |dy: i32| Slot { at: [slot.at[0], slot.at[1] + dy, slot.at[2]], ..slot };
            let [x, y, z] = slot.at;
            let ground = world.generator.height(x, z) + 1;
            let floors = [(0, 0), (W as i32, 0), (0, W as i32), (W as i32, W as i32)];
            let stands = parts.0.contains_key(&up(-STOREY))
                || floors.iter().all(|(dx, dz)| parts.get([x - dx, y, z - dz], Layer::Flat).is_some())
                || y <= ground;
            let top = !parts.0.contains_key(&up(STOREY));
            let closed = parts.turret_open(slot.at).map(|open| !open);
            let above = parts.turret_open(up(STOREY).at).map(|open| !open);
            s.add(&turret(closed, !stands, top.then_some(above), c), Transform::from_translation(at));
        }
        _ => {
            let cut = parts.cuts(slot, part);
            let model = match part.kind {
                Kind::RoundFloor => round_floor(R, c),
                Kind::RoundWall => round_wall(None, cut, c),
                Kind::RoundWindow => round_window(cut, c),
                Kind::RoundDoor => round_door(part.open, cut, c),
                Kind::Spiral => spiral(c),
                Kind::Cone => cone(2.4, round::CONE, 90.0, part.turn == 0, c),
                _ => round_crenel(cut, c),
            };
            s.add(&model, facing(slot.at, part.turn));
        }
    }
}

/// A board from one point to another; `face` is the direction its broad side looks to.
fn board(s: &mut Shape, from: Vec3, to: Vec3, width: f32, thick: f32, face: Vec3) {
    let color = s.color;
    // Every board is a bit lighter or darker than the next.
    let r =
        hash2(7, (from.x * 97.0 + from.z * 31.0) as i32, (from.y * 89.0 + to.x * 13.0 + to.z * 5.0) as i32);
    s.color = Color::from(color.to_linear() * (0.8 + 0.4 * r)).with_alpha(1.0);
    slab(s, from, to, width, thick, face);
    s.color = color;
}

/// The same in exactly the current colour. Behind all boards lies one, so there are no gaps.
fn slab(s: &mut Shape, from: Vec3, to: Vec3, width: f32, thick: f32, face: Vec3) {
    let along = (to - from).normalize();
    let face = (face - along * face.dot(along)).normalize();
    let place = s.place;
    let turn = Quat::from_mat3(&Mat3::from_cols(along.cross(face), along, face));
    s.place = place * Transform::from_translation((from + to) / 2.0).with_rotation(turn);
    s.plank(Vec3::new(width, from.distance(to), thick));
    s.place = place;
}

pub fn beam(s: &mut Shape, from: Vec3, to: Vec3, size: f32) {
    let up = if (to - from).normalize().y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    board(s, from, to, size, size, up);
}

const W: f32 = CELL as f32;
const H: f32 = STOREY as f32;

/// Overlapping boards along x, looking to +z, with an opening (x, y from .. to). `cut` is missing at
/// both ends.
fn wall(open: Option<[f32; 4]>, cut: [f32; 2], c: &Colors) -> Shape {
    let clip = |a: f32, b: f32| Some((a.max(cut[0]), b.min(W - cut[1]))).filter(|(a, b)| b - a > 0.01);
    let mut s = c.shape();
    s.color = c.wall;
    for i in (0..15).filter(|_| !c.iron) {
        let y = 0.1 + 0.2 * i as f32;
        let tilt = Vec3::new(0.0, 0.16, 1.0);
        let mut row = |a: f32, b: f32| {
            if let Some((a, b)) = clip(a, b) {
                board(&mut s, Vec3::new(a, y, 0.0), Vec3::new(b, y, 0.0), 0.225, 0.04, tilt);
            }
        };
        match open {
            Some([x0, x1, y0, y1]) if y > y0 && y < y1 => {
                row(0.0, x0);
                row(x1, W);
            }
            _ => row(0.0, W),
        }
    }
    // Smooth and closed on the inside.
    let mut close = |[x0, x1]: [f32; 2], [y0, y1]: [f32; 2]| {
        if let Some((x0, x1)) = clip(x0, x1) {
            let (x, y0) = ((x0 + x1) / 2.0, y0.max(0.0));
            if y1 > y0 {
                s.color = c.wall;
                slab(&mut s, Vec3::new(x, y0, -0.03), Vec3::new(x, y1, -0.03), x1 - x0, 0.06, Vec3::Z);
                if c.iron {
                    plates(&mut s, [x0, x1], [y0, y1], c);
                }
            }
        }
    };
    match open {
        Some([x0, x1, y0, y1]) => {
            close([0.0, x0], [0.0, H]);
            close([x1, W], [0.0, H]);
            close([x0, x1], [0.0, y0]);
            close([x0, x1], [y1, H]);
        }
        None => close([0.0, W], [0.0, H]),
    }
    s.color = c.frame;
    // Posts beside the way into a slim tower.
    for (_, x) in [(cut[0], cut[0]), (cut[1], W - cut[1])].into_iter().filter(|(cut, _)| *cut > 0.0) {
        beam(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, H - 0.05, 0.0), 0.16);
    }
    if let Some([x0, x1, y0, y1]) = open {
        for x in [x0, x1] {
            board(&mut s, Vec3::new(x, y0, 0.02), Vec3::new(x, y1 + 0.05, 0.02), 0.1, 0.12, Vec3::Z);
        }
        board(&mut s, Vec3::new(x0 - 0.12, y1, 0.02), Vec3::new(x1 + 0.12, y1, 0.02), 0.12, 0.14, Vec3::Z);
    }
    s
}

fn window(cut: [f32; 2], c: &Colors) -> Shape {
    let [x0, x1, y0, y1] = [0.55, 1.45, 1.0, 2.0];
    let mut s = wall(Some([x0, x1, y0, y1]), cut, c);
    s.color = c.frame;
    board(&mut s, Vec3::new(x0 - 0.15, y0, 0.05), Vec3::new(x1 + 0.15, y0, 0.05), 0.2, 0.06, Vec3::Y);
    beam(&mut s, Vec3::new(1.0, y0, 0.0), Vec3::new(1.0, y1, 0.0), 0.045);
    beam(&mut s, Vec3::new(x0, 1.5, 0.0), Vec3::new(x1, 1.5, 0.0), 0.045);
    // Painted shutters.
    s.color = c.accent;
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let x = 1.0 + side * (0.57 + 0.13 * i as f32);
            board(&mut s, Vec3::new(x, y0 + 0.02, 0.07), Vec3::new(x, y1 - 0.02, 0.07), 0.12, 0.03, Vec3::Z);
        }
        for y in [y0 + 0.2, y1 - 0.2] {
            let x = |d: f32| Vec3::new(1.0 + side * d, y, 0.1);
            board(&mut s, x(0.52), x(0.88), 0.08, 0.03, Vec3::Z);
        }
    }
    s
}

fn door(open: bool, cut: [f32; 2], c: &Colors) -> Shape {
    let [x0, x1, y1] = bricks_world::parts::DOOR;
    let mut s = wall(Some([x0, x1, -1.0, y1]), cut, c);
    let mut leaf = c.shape();
    leaf.color = c.accent;
    for i in 0..5 {
        let x = 0.09 + 0.18 * i as f32;
        board(&mut leaf, Vec3::new(x, 0.12, 0.0), Vec3::new(x, y1 - 0.05, 0.0), 0.18, 0.04, Vec3::Z);
    }
    leaf.color = c.frame;
    for y in [0.35, 1.8] {
        board(&mut leaf, Vec3::new(0.03, y, 0.035), Vec3::new(0.87, y, 0.035), 0.12, 0.03, Vec3::Z);
    }
    board(&mut leaf, Vec3::new(0.08, 0.4, 0.035), Vec3::new(0.82, 1.75, 0.035), 0.11, 0.03, Vec3::Z);
    if c.iron {
        gear(&mut leaf, Vec3::new(0.45, 1.05, 0.1), 0.26);
        gear(&mut s, Vec3::new((x0 + x1) / 2.0, y1 + 0.38, 0.13), 0.22);
    }
    // Opens to the inside.
    let turn = Quat::from_rotation_y(if open { 1.5 } else { 0.0 });
    s.add(&leaf, Transform::from_xyz(x0 + 0.05, 0.0, -0.02).with_rotation(turn));
    s
}

/// Its top lies a hand above the level, as the collision box.
fn floor(c: &Colors) -> Shape {
    let mut s = c.shape();
    let top = bricks_world::parts::DECK - 0.025;
    for i in 0..10 {
        let z = 0.1 + 0.2 * i as f32;
        board(&mut s, Vec3::new(0.0, top, z), Vec3::new(W, top, z), 0.2, 0.05, Vec3::Y);
    }
    let y = top - 0.03;
    slab(&mut s, Vec3::new(0.0, y, W / 2.0), Vec3::new(W, y, W / 2.0), W, 0.05, Vec3::Y);
    s.color = c.frame;
    for x in [0.1, W / 2.0, W - 0.1] {
        beam(&mut s, Vec3::new(x, top - 0.09, 0.0), Vec3::new(x, top - 0.09, W), 0.12);
    }
    s
}

fn railing([a, b]: [f32; 2], c: &Colors) -> Shape {
    let b = W - b;
    let mut s = c.shape();
    s.color = c.frame;
    for x in [a + 0.05, b - 0.05] {
        beam(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.1, 0.0), 0.11);
    }
    s.color = c.wall;
    board(&mut s, Vec3::new(a, 1.07, 0.0), Vec3::new(b, 1.07, 0.0), 0.16, 0.05, Vec3::Y);
    for x in (1..8).map(|i| W * i as f32 / 8.0).filter(|x| *x > a && *x < b) {
        board(&mut s, Vec3::new(x, 0.15, 0.0), Vec3::new(x, 1.05, 0.0), 0.09, 0.03, Vec3::Z);
    }
    board(&mut s, Vec3::new(a, 0.2, 0.0), Vec3::new(b, 0.2, 0.0), 0.08, 0.05, Vec3::Z);
    s
}

/// Steps going up to -z, over two cells.
fn stairs(c: &Colors) -> Shape {
    let (rise, run, steps) = (H, 2.0 * W - FOOT, STEPS);
    let mut s = c.shape();
    // The foot keeps some distance from the edge of the cell.
    s.place = Transform::from_xyz(0.0, 0.0, -FOOT);
    s.color = c.frame;
    for x in [0.06, W - 0.06] {
        board(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, rise, -run), 0.26, 0.07, Vec3::X);
        let up = Vec3::Y * 0.95;
        board(&mut s, up + Vec3::new(x, 0.1, 0.0), up + Vec3::new(x, rise, -run + 0.1), 0.1, 0.06, Vec3::Y);
        for t in [0.03, 0.35, 0.67, 0.98] {
            let foot = Vec3::new(x, rise * t, -run * t);
            beam(&mut s, foot, foot + up, 0.07);
        }
    }
    s.color = c.wall;
    for i in 0..steps {
        let t = (i + 1) as f32 / steps as f32;
        let p = Vec3::new(0.0, rise * t - 0.025, -run * (t - 0.5 / steps as f32));
        board(&mut s, p, p + Vec3::X * W, run / steps as f32 + 0.07, 0.05, Vec3::Y);
    }
    s
}

/// A slope from the origin up to -z. It reaches over the walls at the eaves and at open ends.
fn slope(run: f32, eaves: bool, ends: [bool; 2], closed: bool, c: &Colors) -> Shape {
    let mut s = c.shape();
    let out = Vec3::new(0.0, 1.0, 1.0);
    let low = if eaves { 0.4 } else { 0.0 };
    let (x0, x1) = (if ends[0] { -0.5 } else { 0.0 }, W + if ends[1] { 0.5 } else { 0.0 });
    s.color = c.frame;
    for x in [x0 + 0.08, W / 2.0, x1 - 0.08] {
        beam(&mut s, Vec3::new(x, -low - 0.02, low), Vec3::new(x, run - 0.07, 0.05 - run), 0.11);
    }
    if closed {
        beam(&mut s, Vec3::new(x0, run + 0.06, -run), Vec3::new(x1, run + 0.06, -run), 0.16);
        if c.iron {
            pipes(&mut s, [x0, x1], Vec3::new(0.0, run, -run), ends[0], c);
        }
    }
    // A closed layer below, or the sun shines through the gaps.
    let x = Vec3::X * (x0 + x1) / 2.0 + out * 0.03;
    slab(&mut s, x + Vec3::new(0.0, -low, low), x + Vec3::new(0.0, run, -run), x1 - x0, 0.04, out);
    // Short boards like shingles, each row over the one below.
    let rows = ((run + low) / 0.19).ceil() as i32;
    let step = (run + low) / rows as f32;
    let n = ((x1 - x0) / 0.25) as i32;
    for i in 0..rows {
        let t = i as f32 * step - low;
        for k in 0..n {
            let x = x0 + 0.25 * k as f32 + 0.125;
            let r = hash2(3, i * 31 + (run * 10.0) as i32, k);
            s.color = Color::from(c.roof.to_linear() * (0.75 + 0.5 * r)).with_alpha(1.0);
            let from = Vec3::new(x, t - 0.05 * r, -t + 0.05 * r) + out * 0.09;
            let to = Vec3::new(x, t + 0.25, -t - 0.25) + out * 0.055;
            board(&mut s, from, to, 0.25, 0.03, out);
        }
    }
    s
}

/// Boards between a wall and the end of a roof, in the frame of the slope.
fn gable(g: &Gable, c: &Colors) -> Shape {
    let mut s = c.shape();
    s.color = c.wall;
    let right = g.is_right();
    let (x, out) = if right { (W, 1.0) } else { (0.0, -1.0) };
    let ridge = g.part.kind == Kind::Ridge;
    let top = if ridge { W / 2.0 } else { W };
    // Closed on the inside, up to the slope.
    s.surface(3, 2, |i, j| {
        let y = [-g.below as f32, 0.0, top - 0.01][i];
        let a = y.max(0.0);
        Vec3::new(x - out * 0.05, y, -[a, if ridge { W - a } else { W }][j])
    });
    for i in 0..((g.below as f32 + top) / 0.2).round() as i32 {
        let y = 0.1 + 0.2 * i as f32 - g.below as f32;
        let a = (y - 0.05).max(0.0);
        let b = if ridge { W - a } else { W };
        board(&mut s, Vec3::new(x, y, -a), Vec3::new(x, y, -b), 0.225, 0.04, Vec3::new(out, 0.16, 0.0));
    }
    s
}

/// Battlements along x.
fn crenel(cut: [f32; 2], c: &Colors) -> Shape {
    let mut s = c.shape();
    s.color = c.wall;
    for i in 0..8 {
        let x = 0.125 + 0.25 * i as f32;
        let top = if i % 4 < 2 { 1.1 } else { 0.65 };
        if x > cut[0] && x < W - cut[1] {
            board(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, top, 0.0), 0.25, 0.16, Vec3::Z);
        }
    }
    s.color = c.frame;
    beam(&mut s, Vec3::new(cut[0], 0.06, 0.0), Vec3::new(W - cut[1], 0.06, 0.0), 0.24);
    s
}

const R: f32 = round::RADIUS;
/// Upright boards in a quarter of a round wall.
const STAVES: i32 = 12;

/// Around the origin: degrees from +x towards -z, radius, height.
fn polar(deg: f32, r: f32, y: f32) -> Vec3 {
    let a = deg.to_radians();
    Vec3::new(r * a.cos(), y, -r * a.sin())
}

/// A beam that is bent around the origin.
fn hoop(s: &mut Shape, [from, to]: [f32; 2], r: f32, y: f32, size: f32) {
    let n = ((to - from) / 15.0).round().max(1.0);
    for i in 0..n as i32 {
        let at = |i: i32| polar(from + (to - from) * i as f32 / n, r, y);
        slab(s, at(i), at(i + 1), size, size, Vec3::Y);
    }
}

fn stave(s: &mut Shape, deg: f32, r: f32, [y0, y1]: [f32; 2], width: f32) {
    if y1 - y0 > 0.02 {
        board(s, polar(deg, r, y0), polar(deg, r, y1), width, 0.06, polar(deg, 1.0, 0.0));
    }
}

/// A closed layer inside the upright boards, against light in the gaps.
fn lining(s: &mut Shape, [from, to]: [f32; 2], r: f32, [y0, y1]: [f32; 2]) {
    if y1 > y0 && to > from {
        let n = ((to - from) / 7.5).round().max(1.0) as usize;
        s.surface(2, n + 1, |i, j| {
            polar(from + (to - from) * j as f32 / n as f32, r, if i == 0 { y0 } else { y1 })
        });
    }
}

/// An opening with a pointed arch: its degrees, foot, and height without and with the arch.
type Arch = ([f32; 2], f32, [f32; 2]);

fn arch_top(([a, b], _, [low, high]): Arch, deg: f32) -> f32 {
    let off = ((deg - (a + b) / 2.0) / (b - a) * 2.0).abs().min(1.0);
    low + (high - low) * (1.0 - off)
}

fn round_wall(open: Option<Arch>, cut: [f32; 2], c: &Colors) -> Shape {
    let mut s = c.shape();
    s.color = c.wall;
    let step = 90.0 / STAVES as f32;
    let width = R * step.to_radians() + 0.02;
    for i in 0..STAVES {
        let deg = (i as f32 + 0.5) * step;
        if deg < cut[0] || deg > 90.0 - cut[1] {
            continue;
        }
        match open {
            Some(arch @ ([a, b], y0, _)) if deg > a && deg < b => {
                stave(&mut s, deg, R, [0.0, y0], width);
                stave(&mut s, deg, R, [arch_top(arch, deg), H], width);
            }
            _ => stave(&mut s, deg, R, [0.0, H], width),
        }
    }
    let inner = R - 0.06;
    let (from, to) = (cut[0], 90.0 - cut[1]);
    match open {
        Some(([a, b], y0, [_, high])) => {
            lining(&mut s, [from, a], inner, [0.0, H]);
            lining(&mut s, [b, to], inner, [0.0, H]);
            lining(&mut s, [a, b], inner, [0.0, y0]);
            lining(&mut s, [a, b], inner, [high, H]);
        }
        None => lining(&mut s, [from, to], inner, [0.0, H]),
    }
    s.color = c.frame;
    for (_, deg) in [(cut[0], from), (cut[1], to)].into_iter().filter(|(cut, _)| *cut > 0.0) {
        beam(&mut s, polar(deg, R - 0.02, 0.0), polar(deg, R - 0.02, H - 0.05), 0.16);
    }
    hoop(&mut s, [0.0, 90.0], R + 0.02, H - 0.005, 0.17);
    if let Some(arch @ ([a, b], y0, [low, _])) = open {
        for d in [a, b] {
            board(&mut s, polar(d, R + 0.02, y0), polar(d, R + 0.02, low), 0.1, 0.14, polar(d, 1.0, 0.0));
        }
        let middle = (a + b) / 2.0;
        for (d0, d1) in [(a, middle), (middle, b)] {
            let at = |d: f32| polar(d, R + 0.03, arch_top(arch, d));
            board(&mut s, at(d0), at(d1), 0.1, 0.14, polar(middle, 1.0, 0.0));
        }
    }
    if c.iron && open.is_none() {
        for y in [1.0, 2.0] {
            s.color = c.frame;
            lining(&mut s, [from, to], R + 0.045, [y - 0.04, y + 0.04]);
            s.color = BRASS;
            for deg in (0..STAVES).map(|i| (i as f32 + 0.5) * step).filter(|d| *d > from && *d < to) {
                s.rivet(polar(deg, R + 0.055, y), polar(deg, 1.0, 0.0), 0.05);
            }
        }
    }
    s
}

fn round_window(cut: [f32; 2], c: &Colors) -> Shape {
    let arch @ ([a, b], y0, [low, _]) = ([30.0, 60.0], 0.95, [1.85, 2.3]);
    let mut s = round_wall(Some(arch), cut, c);
    s.color = c.frame;
    let out = polar(45.0, 1.0, 0.0);
    board(&mut s, polar(a - 3.0, R + 0.03, y0), polar(b + 3.0, R + 0.03, y0), 0.22, 0.06, Vec3::Y);
    beam(&mut s, polar(45.0, R - 0.03, y0), polar(45.0, R - 0.03, 2.28), 0.045);
    for y in [1.4, low] {
        board(&mut s, polar(a, R - 0.03, y), polar(b, R - 0.03, y), 0.045, 0.045, out);
    }
    s
}

fn round_door(open: bool, cut: [f32; 2], c: &Colors) -> Shape {
    let arch @ ([a, b], ..) = ([22.5, 67.5], 0.0, [1.7, round::DOOR_HEIGHT + 0.05]);
    let mut s = round_wall(Some(arch), cut, c);
    s.color = c.accent;
    let step = 7.5;
    for i in 0..6 {
        let deg = a + (i as f32 + 0.5) * step;
        let top = arch_top(arch, deg) - 0.03;
        if open {
            // Two wings that stand inwards.
            let (hinge, k) = if i < 3 { (a, i) } else { (b, 5 - i) };
            let p = |y: f32| polar(hinge, R - 0.18 - 0.26 * k as f32, y);
            board(&mut s, p(0.12), p(top), 0.255, 0.05, polar(hinge + 90.0, 1.0, 0.0));
        } else {
            stave(&mut s, deg, R - 0.02, [0.12, top], 0.27);
        }
    }
    if !open {
        s.color = c.frame;
        for y in [0.45, 1.5] {
            hoop(&mut s, [a, b], R + 0.02, y, 0.06);
        }
    }
    s
}

fn round_crenel(cut: [f32; 2], c: &Colors) -> Shape {
    let mut s = c.shape();
    s.color = c.wall;
    let step = 90.0 / STAVES as f32;
    for i in 0..STAVES {
        let top = if i % 4 < 2 { 1.1 } else { 0.65 };
        let deg = (i as f32 + 0.5) * step;
        if deg > cut[0] && deg < 90.0 - cut[1] {
            board(&mut s, polar(deg, R, 0.0), polar(deg, R, top), 0.29, 0.16, polar(deg, 1.0, 0.0));
        }
    }
    s.color = c.frame;
    hoop(&mut s, [cut[0], 90.0 - cut[1]], R + 0.04, 0.06, 0.24);
    s
}

/// A quarter of a disc.
fn round_floor(r: f32, c: &Colors) -> Shape {
    let mut s = c.shape();
    let top = bricks_world::parts::DECK - 0.025;
    for i in 0..(r / 0.2) as i32 {
        let z = 0.1 + 0.2 * i as f32;
        // The boards end before the wall, the layer below reaches it.
        let end = (r * r - (z + 0.1) * (z + 0.1)).max(0.0).sqrt();
        if end > 0.05 {
            board(&mut s, Vec3::new(0.0, top, -z), Vec3::new(end, top, -z), 0.2, 0.05, Vec3::Y);
        }
    }
    for y in [top, top - 0.055] {
        s.surface(2, 13, |i, j| polar(j as f32 * 7.5, (r - 0.01) * i as f32, y));
    }
    s.color = c.frame;
    hoop(&mut s, [0.0, 90.0], r - 0.05, top - 0.085, 0.12);
    beam(&mut s, Vec3::new(0.0, top - 0.085, 0.0), Vec3::new(r, top - 0.085, 0.0), 0.12);
    s
}

/// Steps around a post, over the three quarters after the first.
fn spiral(c: &Colors) -> Shape {
    let mut s = c.shape();
    s.color = c.frame;
    beam(&mut s, Vec3::ZERO, Vec3::Y * H, 0.22);
    for i in 0..round::STEPS {
        let y = (i + 1) as f32 * H / round::STEPS as f32 - 0.03;
        let deg = 90.0 + 22.5 * i as f32;
        s.color = c.wall;
        for (k, d) in [6.0, 16.5].into_iter().enumerate() {
            // A hair lower, so the boards do not flicker where they cross.
            let y = y - 0.004 * k as f32;
            board(&mut s, polar(deg + d, 0.1, y), polar(deg + d, R - 0.1, y), 0.42, 0.06, Vec3::Y);
        }
        s.color = c.frame;
        let foot = polar(deg + 11.0, 0.5, y);
        beam(&mut s, polar(deg + 11.0, 0.1, y - 0.3), foot, 0.05);
    }
    s
}

/// A pointed roof with a slight swing, over so many degrees; the tip carries a flag.
fn cone(r: f32, high: f32, degrees: f32, tip: bool, c: &Colors) -> Shape {
    let mut s = c.shape();
    let line = |t: f32| (r * (1.0 - t).powf(1.2) + 0.03, high * t - 0.25);
    // Closed below the shingles.
    s.color = Color::from(c.roof.to_linear() * 0.45).with_alpha(1.0);
    let n = (degrees / 11.25).ceil() as usize;
    s.surface(9, n + 1, |i, j| {
        let (r, y) = line(i as f32 / 8.0);
        polar(j as f32 * degrees / n as f32, r - 0.03, y)
    });
    let rows = (high * 3.4) as i32;
    for i in 0..rows {
        let t = i as f32 / rows as f32;
        let ((r0, y0), (r1, y1)) = (line(t), line((t + 1.35 / rows as f32).min(1.0)));
        let n = (r0 * degrees.to_radians() / 0.27).ceil().max(1.0);
        let width = r0 * degrees.to_radians() / n + 0.02;
        for k in 0..n as i32 {
            let shade = hash2(3, i * 31 + (r * 10.0) as i32, k);
            s.color = Color::from(c.roof.to_linear() * (0.75 + 0.5 * shade)).with_alpha(1.0);
            let deg = (k as f32 + 0.5 + 0.25 * (i % 2) as f32) / n * degrees;
            let face = polar(deg, 1.0, 0.45);
            board(&mut s, polar(deg, r0 + 0.05, y0), polar(deg, r1 + 0.02, y1), width, 0.03, face);
        }
    }
    if tip {
        let y = high - 0.35;
        s.color = GOLD;
        s.grain = false;
        s.rounded_box(Vec3::Y * (y + 0.12), Vec3::splat(0.26), 0.12);
        beam(&mut s, Vec3::Y * y, Vec3::Y * (y + 1.1), 0.045);
        s.color = c.accent;
        if c.iron {
            gear(&mut s, Vec3::new(0.0, y + 0.85, 0.09), 0.36);
        }
        for k in (0..3).filter(|_| !c.iron) {
            // Swallow-tailed, blowing in the wind.
            let (x, bow) = (0.02 + 0.2 * k as f32, 0.05 * (k as f32 * 1.7).sin());
            let from = Vec3::new(x, y + 0.88, bow);
            let to = Vec3::new(x + 0.21, y + 0.88, 0.05 * ((k + 1) as f32 * 1.7).sin());
            board(&mut s, from, to, 0.34 - 0.07 * k as f32, 0.02, Vec3::Z);
        }
    }
    s
}

/// A slim round tower around the origin; it grows out of the wall or stands on something. Only the
/// closed slices are drawn; `roof` tells which slices of its pointed roof are not in a room above.
fn turret(closed: [bool; TURRET], hangs: bool, roof: Option<[bool; TURRET]>, c: &Colors) -> Shape {
    let mut s = c.shape();
    let step = 360.0 / TURRET as f32;
    let slices = || (0..TURRET).filter(|i| closed[*i]).map(|i| (i, i as f32 * step));
    for (_, from) in slices() {
        s.color = c.wall;
        stave(&mut s, from + step / 2.0, 1.0, [0.0, H], 0.29);
        lining(&mut s, [from, from + step], 0.94, [0.0, H]);
        s.color = c.frame;
        hoop(&mut s, [from, from + step], 1.02, H - 0.005, 0.14);
        if hangs {
            hoop(&mut s, [from, from + step], 1.02, 0.0, 0.16);
            s.color = c.wall;
            let deg = from + step / 2.0;
            let (a, b) = (polar(deg, 0.98, 0.0), polar(deg, 0.06, -1.5));
            board(&mut s, a, b, 0.29, 0.05, polar(deg, 1.0, -0.6));
        }
    }
    for k in 0..4 {
        let (i, deg) = (k * TURRET / 4 + TURRET / 8, 45.0 + 90.0 * k as f32);
        if !(closed[i - 1] && closed[i]) {
            continue;
        }
        // Slits that look the same from both sides.
        for (r, out) in [(1.02, 1.0), (0.93, -1.0)] {
            let at = |r: f32, y: f32| polar(deg, r, y);
            s.color = c.frame;
            board(&mut s, at(r, 0.9), at(r, 2.05), 0.4, 0.05, at(1.0, 0.0));
            s.color = Color::srgb(0.06, 0.08, 0.13);
            board(&mut s, at(r + out * 0.03, 1.0), at(r + out * 0.03, 1.95), 0.22, 0.04, at(1.0, 0.0));
        }
        if closed.contains(&false) {
            let turn = Quat::from_rotation_y((90.0 * k as f32).to_radians());
            s.add(&round_floor(0.97, c), Transform::from_rotation(turn));
        }
    }
    if let Some(roof) = roof {
        // The closed slices are neighbours; begin with the first after an open one.
        let first = (0..TURRET).find(|&i| roof[i] && !roof[(i + TURRET - 1) % TURRET]).unwrap_or(0);
        let degrees = roof.iter().filter(|c| **c).count() as f32 * step;
        let turn = Quat::from_rotation_y((first as f32 * step).to_radians());
        s.add(&cone(1.3, 3.2, degrees, true, c), Transform::from_xyz(0.0, H, 0.0).with_rotation(turn));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use bricks_world::Generator;
    use bricks_world::parts::{Choice, Look};

    /// Two surfaces this close to each other would flicker.
    const SAME: f32 = 0.0015;

    /// All that is met along a ray: how far away, the colour and the direction of the surface.
    fn hits(s: &Shape, from: Vec3, dir: Vec3) -> Vec<(f32, [f32; 4], Vec3)> {
        let mut all: Vec<_> = s
            .triangles()
            .filter_map(|([a, b, c], color)| {
                let (e1, e2) = (b - a, c - a);
                let p = dir.cross(e2);
                let det = e1.dot(p);
                // Almost along the surface it cannot be seen.
                if det.abs() < 0.05 * e1.cross(e2).length() {
                    return None;
                }
                let t = from - a;
                let (u, q) = (t.dot(p) / det, t.cross(e1));
                let v = dir.dot(q) / det;
                let far = e2.dot(q) / det;
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some((
                    far,
                    color,
                    e1.cross(e2).normalize(),
                ))
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }

    /// Nobody can look through walls, floors and roofs, and no two boards lie in the same place.
    #[test]
    fn buildings_have_no_gaps_and_do_not_flicker() {
        let eye = [3.0, 1.6, 12.0];
        let look = |to: [f32; 3]| {
            let d = Vec3::from(to) - Vec3::from(eye);
            let dir = d.normalize().to_array();
            Look { eye, dir, ground: (dir[1] < 0.0).then(|| d.length()), paint: 0, turn: 0 }
        };
        let build = |choice, a, b| {
            let mut parts = Parts::default();
            let from = parts.start(choice, &look(a)).unwrap();
            parts.build(&parts.plan(choice, &from, &look(b)));
            for p in parts.0.values_mut() {
                p.kind = match p.kind {
                    Kind::Window | Kind::Door => Kind::Wall,
                    Kind::RoundWindow | Kind::RoundDoor => Kind::RoundWall,
                    k => k,
                };
            }
            parts
        };
        let house = build(Choice::House, [1.0, 0.0, 8.0], [5.0, 0.0, 4.0]);
        let mut bay = house.clone();
        let low = |f: fn(&[i32; 3]) -> i32| house.0.keys().map(|s| f(&s.at)).min().unwrap();
        let corner = [low(|a| a[0]), low(|a| a[1]), low(|a| a[2])];
        let slim = Part { kind: Kind::Turret, turn: 0, open: false, paint: 0 };
        for dz in [0, 2] {
            let at = [corner[0], corner[1], corner[2] + dz];
            bay.build(&[(Slot { at, layer: Layer::Corner }, slim)]);
        }
        let tower = build(Choice::Tower, [3.0, 0.0, 7.0], [3.0, 0.0, 7.0]);
        let mut wrong = String::new();
        let all = [("house", house), ("bay", bay), ("tower", tower)];
        for (name, mut parts, paint) in
            all.iter().flat_map(|(n, p)| [0, 2].map(|paint| (n, p.clone(), paint)))
        {
            parts.0.values_mut().for_each(|p| p.paint = paint);
            let mut world = World::new(Generator::new(1, bricks_world::showcase::SHOWCASE));
            *world.parts_mut() = parts.clone();
            let mut s = Shape::new();
            let mut posts = BTreeSet::new();
            for (&slot, &part) in &parts.0 {
                add_part(&mut s, &world, &parts, slot, part);
                add_posts(&mut posts, &world, slot, part);
            }
            draw_posts(&mut s, &posts);
            // The form for shadows and the distance is much smaller and as closed.
            let coarse = s.coarse();
            let (few, all) = (coarse.triangles().count(), s.triangles().count());
            assert!(few * 2 < all, "{name} {paint}: {few} of {all}");
            // Rays from the middle of the rooms, there and back.
            let cells: Vec<_> = parts.0.keys().filter(|k| k.layer == Layer::Flat).map(|k| k.at).collect();
            let (mut gaps, mut flicker) = (Vec::new(), Vec::new());
            for i in 0..1500 {
                let r = |k: i32| hash2(k as u64, i, 5);
                let at = cells[i as usize % cells.len()];
                let from = Vec3::from(at.map(|v| v as f32)) + Vec3::new(1.0, 0.7 + 1.5 * r(1), 1.0);
                let (yaw, y) = (r(2) * 6.283, r(3) * 2.0 - 1.0);
                let dir = Vec3::new(yaw.cos() * (1.0 - y * y).sqrt(), y, yaw.sin() * (1.0 - y * y).sqrt());
                if hits(&s, from, dir).is_empty() || hits(&coarse, from, dir).is_empty() {
                    gaps.push((from, dir));
                }
                for (from, dir) in [(from, dir), (from + dir * 30.0, -dir)] {
                    let seen = hits(&s, from, dir);
                    if let [(a, one, n), (b, two, m), ..] = seen[..]
                        && n.dot(m).abs() > 0.999
                        && (from + dir * a).y > 0.05
                        && b - a < SAME
                        && (0..3).any(|k| (one[k] - two[k]).abs() > 0.01)
                    {
                        flicker.push(from + dir * a);
                    }
                }
            }
            if !gaps.is_empty() || !flicker.is_empty() {
                let some = |n: usize| n.min(6);
                wrong += &format!(
                    "{name} {paint}: {} gaps {:?}, {} flicker {:?}\n",
                    gaps.len(),
                    &gaps[..some(gaps.len())],
                    flicker.len(),
                    &flicker[..some(flicker.len())]
                );
            }
        }
        assert!(wrong.is_empty(), "{wrong}");
    }
}
