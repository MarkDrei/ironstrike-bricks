//! The models of the board parts, made of single boards. What a part looks like depends on its
//! neighbours. Rules: `bricks_world::parts` and `round`.

use std::collections::BTreeSet;

use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::parts::{CELL, FOOT, Gable, Kind, Layer, Part, STEPS, STOREY, Slot};
use bricks_world::{Parts, World, round};

use crate::shapes::{DARK_WOOD, LIGHT_WOOD, Shape};

pub struct Colors {
    wall: Color,
    pub frame: Color,
    /// Shutters, doors and flags.
    accent: Color,
    roof: Color,
}

/// Wood with red shingles; white with blue roofs.
pub const COLORS: [Colors; 2] = [
    Colors {
        wall: LIGHT_WOOD,
        frame: DARK_WOOD,
        accent: Color::srgb(0.2, 0.42, 0.4),
        roof: Color::srgb(0.42, 0.22, 0.15),
    },
    Colors {
        // Brighter than white, because the wood grain darkens it.
        wall: Color::srgb(1.12, 1.09, 1.04),
        frame: Color::srgb(0.62, 0.58, 0.6),
        accent: Color::srgb(0.72, 0.3, 0.38),
        roof: Color::srgb(0.17, 0.3, 0.56),
    },
];
const GOLD: Color = Color::srgb(0.95, 0.72, 0.25);

/// Posts at the ends of walls, and below floors that hang over lower ground: colours, then x, foot, z, top.
pub fn add_posts(posts: &mut BTreeSet<(u8, [i32; 4])>, world: &World, slot: Slot, part: Part) {
    let [x, y, z] = slot.at;
    if part.kind.is_wall() {
        let end = if slot.layer == Layer::EdgeX { [x + CELL, z] } else { [x, z + CELL] };
        for [x, z] in [[x, z], end] {
            posts.insert((part.paint, [x, y, z, y + STOREY]));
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

/// Origin at the near left corner of a cell, -z leads to where the turn points.
fn facing(at: [i32; 3], turn: u8) -> Transform {
    Transform::from_translation(IVec3::from(at).as_vec3() + Vec3::new(1.0, 0.0, 1.0))
        * Transform::from_rotation(Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2))
        * Transform::from_xyz(-1.0, 0.0, 1.0)
}

/// One part as it looks between its neighbours, in world coordinates.
pub fn add_part(s: &mut Shape, world: &World, parts: &Parts, slot: Slot, part: Part) {
    let at = IVec3::from(slot.at).as_vec3();
    let c = &COLORS[part.paint.min(1) as usize];
    match part.kind {
        Kind::Floor => s.add(&floor(c), Transform::from_translation(at)),
        _ if matches!(slot.layer, Layer::EdgeX | Layer::EdgeZ) => {
            let mut model = match part.kind {
                Kind::Wall => wall(None, c),
                Kind::Window => window(c),
                Kind::Door => door(part.open, c),
                Kind::Crenel => crenel(c),
                _ => railing(c),
            };
            if part.kind.is_wall() {
                model.color = c.frame;
                beam(&mut model, Vec3::new(-0.1, H, 0.0), Vec3::new(W + 0.1, H, 0.0), 0.2);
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
            s.add(&turret(!stands, top, c), Transform::from_translation(at));
        }
        _ => {
            let model = match part.kind {
                Kind::RoundFloor => round_floor(c),
                Kind::RoundWall => round_wall(None, c),
                Kind::RoundWindow => round_window(c),
                Kind::RoundDoor => round_door(part.open, c),
                Kind::Spiral => spiral(c),
                Kind::Cone => cone(2.4, round::CONE, 90.0, part.turn == 0, c),
                _ => round_crenel(c),
            };
            s.add(&model, facing(slot.at, part.turn));
        }
    }
}

/// A board from one point to another; `face` is the direction its broad side looks to.
fn board(s: &mut Shape, from: Vec3, to: Vec3, width: f32, thick: f32, face: Vec3) {
    let along = (to - from).normalize();
    let face = (face - along * face.dot(along)).normalize();
    let (color, place) = (s.color, s.place);
    // Every board is a bit lighter or darker than the next.
    let r =
        hash2(7, (from.x * 97.0 + from.z * 31.0) as i32, (from.y * 89.0 + to.x * 13.0 + to.z * 5.0) as i32);
    s.color = Color::from(color.to_linear() * (0.8 + 0.4 * r)).with_alpha(1.0);
    let turn = Quat::from_mat3(&Mat3::from_cols(along.cross(face), along, face));
    s.place = place * Transform::from_translation((from + to) / 2.0).with_rotation(turn);
    s.plank(Vec3::new(width, from.distance(to), thick));
    (s.color, s.place) = (color, place);
}

pub fn beam(s: &mut Shape, from: Vec3, to: Vec3, size: f32) {
    let up = if (to - from).normalize().y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    board(s, from, to, size, size, up);
}

const W: f32 = CELL as f32;
const H: f32 = STOREY as f32;

/// Overlapping boards along x, looking to +z, with an opening (x, y from .. to).
fn wall(open: Option<[f32; 4]>, c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    for i in 0..15 {
        let y = 0.1 + 0.2 * i as f32;
        let tilt = Vec3::new(0.0, 0.16, 1.0);
        let mut row =
            |a: f32, b: f32| board(&mut s, Vec3::new(a, y, 0.0), Vec3::new(b, y, 0.0), 0.225, 0.04, tilt);
        match open {
            Some([x0, x1, y0, y1]) if y > y0 && y < y1 => {
                row(0.0, x0);
                row(x1, W);
            }
            _ => row(0.0, W),
        }
    }
    // A closed layer on the inside, or light shines through the gaps.
    let mut close = |[x0, x1]: [f32; 2], [y0, y1]: [f32; 2]| {
        let (x, y0) = ((x0 + x1) / 2.0, y0.max(0.0));
        if y1 > y0 {
            let (from, to) = (Vec3::new(x, y0, -0.05), Vec3::new(x, y1, -0.05));
            board(&mut s, from, to, x1 - x0, 0.03, Vec3::Z);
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
    if let Some([x0, x1, y0, y1]) = open {
        for x in [x0, x1] {
            board(&mut s, Vec3::new(x, y0, 0.02), Vec3::new(x, y1 + 0.05, 0.02), 0.1, 0.12, Vec3::Z);
        }
        board(&mut s, Vec3::new(x0 - 0.12, y1, 0.02), Vec3::new(x1 + 0.12, y1, 0.02), 0.12, 0.14, Vec3::Z);
    }
    s
}

fn window(c: &Colors) -> Shape {
    let [x0, x1, y0, y1] = [0.55, 1.45, 1.0, 2.0];
    let mut s = wall(Some([x0, x1, y0, y1]), c);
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

fn door(open: bool, c: &Colors) -> Shape {
    let [x0, x1, y1] = bricks_world::parts::DOOR;
    let mut s = wall(Some([x0, x1, -1.0, y1]), c);
    let mut leaf = Shape::new();
    leaf.color = c.accent;
    for i in 0..5 {
        let x = 0.09 + 0.18 * i as f32;
        board(&mut leaf, Vec3::new(x, 0.12, 0.0), Vec3::new(x, y1 - 0.08, 0.0), 0.175, 0.04, Vec3::Z);
    }
    leaf.color = c.frame;
    for y in [0.35, 1.8] {
        board(&mut leaf, Vec3::new(0.03, y, 0.035), Vec3::new(0.87, y, 0.035), 0.12, 0.03, Vec3::Z);
    }
    board(&mut leaf, Vec3::new(0.08, 0.4, 0.035), Vec3::new(0.82, 1.75, 0.035), 0.11, 0.03, Vec3::Z);
    // Opens to the inside.
    let turn = Quat::from_rotation_y(if open { 1.5 } else { 0.0 });
    s.add(&leaf, Transform::from_xyz(x0 + 0.05, 0.0, -0.02).with_rotation(turn));
    s
}

/// Its top lies a hand above the level, as the collision box.
fn floor(c: &Colors) -> Shape {
    let mut s = Shape::new();
    let top = bricks_world::parts::DECK - 0.025;
    for i in 0..10 {
        let z = 0.1 + 0.2 * i as f32;
        board(&mut s, Vec3::new(0.0, top, z), Vec3::new(W, top, z), 0.19, 0.05, Vec3::Y);
    }
    s.color = c.frame;
    for x in [0.1, W / 2.0, W - 0.1] {
        beam(&mut s, Vec3::new(x, top - 0.085, 0.0), Vec3::new(x, top - 0.085, W), 0.12);
    }
    s
}

fn railing(c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.frame;
    for x in [0.05, W - 0.05] {
        beam(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.1, 0.0), 0.11);
    }
    s.color = c.wall;
    board(&mut s, Vec3::new(0.0, 1.07, 0.0), Vec3::new(W, 1.07, 0.0), 0.16, 0.05, Vec3::Y);
    for i in 1..8 {
        let x = W * i as f32 / 8.0;
        board(&mut s, Vec3::new(x, 0.15, 0.0), Vec3::new(x, 1.05, 0.0), 0.09, 0.03, Vec3::Z);
    }
    board(&mut s, Vec3::new(0.0, 0.2, 0.0), Vec3::new(W, 0.2, 0.0), 0.08, 0.05, Vec3::Z);
    s
}

/// Steps going up to -z, over two cells.
fn stairs(c: &Colors) -> Shape {
    let (rise, run, steps) = (H, 2.0 * W - FOOT, STEPS);
    let mut s = Shape::new();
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
    let mut s = Shape::new();
    let out = Vec3::new(0.0, 1.0, 1.0);
    let low = if eaves { 0.4 } else { 0.0 };
    let (x0, x1) = (if ends[0] { -0.5 } else { 0.0 }, W + if ends[1] { 0.5 } else { 0.0 });
    s.color = c.frame;
    for x in [x0 + 0.08, W / 2.0, x1 - 0.08] {
        beam(&mut s, Vec3::new(x, -low - 0.02, low), Vec3::new(x, run - 0.07, 0.05 - run), 0.11);
    }
    if closed {
        beam(&mut s, Vec3::new(x0, run + 0.06, -run), Vec3::new(x1, run + 0.06, -run), 0.16);
    }
    // A closed layer below, or the sun shines through the gaps.
    let x = Vec3::X * (x0 + x1) / 2.0 + out * 0.03;
    board(&mut s, x + Vec3::new(0.0, -low, low), x + Vec3::new(0.0, run, -run), x1 - x0, 0.02, out);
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
            board(&mut s, from, to, 0.24, 0.03, out);
        }
    }
    s
}

/// Boards between a wall and the end of a roof, in the frame of the slope.
fn gable(g: &Gable, c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    let right = g.is_right();
    let (x, out) = if right { (W, 1.0) } else { (0.0, -1.0) };
    let ridge = g.part.kind == Kind::Ridge;
    let top = if ridge { W / 2.0 } else { W };
    for i in 0..((g.below as f32 + top) / 0.2).round() as i32 {
        let y = 0.1 + 0.2 * i as f32 - g.below as f32;
        let a = (y - 0.05).max(0.0);
        let b = if ridge { W - a } else { W };
        board(&mut s, Vec3::new(x, y, -a), Vec3::new(x, y, -b), 0.225, 0.04, Vec3::new(out, 0.16, 0.0));
    }
    s
}

/// Battlements along x.
fn crenel(c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    for i in 0..8 {
        let x = 0.125 + 0.25 * i as f32;
        let top = if i % 4 < 2 { 1.1 } else { 0.65 };
        board(&mut s, Vec3::new(x, 0.0, 0.0), Vec3::new(x, top, 0.0), 0.255, 0.16, Vec3::Z);
    }
    s.color = c.frame;
    beam(&mut s, Vec3::new(0.0, 0.06, 0.0), Vec3::new(W, 0.06, 0.0), 0.24);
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
        beam(s, at(i), at(i + 1), size);
    }
}

fn stave(s: &mut Shape, deg: f32, r: f32, [y0, y1]: [f32; 2], width: f32) {
    if y1 - y0 > 0.02 {
        board(s, polar(deg, r, y0), polar(deg, r, y1), width, 0.06, polar(deg, 1.0, 0.0));
    }
}

/// A closed layer inside the upright boards, against light in the gaps.
fn lining(s: &mut Shape, [from, to]: [f32; 2], r: f32, [y0, y1]: [f32; 2]) {
    if y1 > y0 {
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

fn round_wall(open: Option<Arch>, c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    let step = 90.0 / STAVES as f32;
    let width = R * step.to_radians() + 0.02;
    for i in 0..STAVES {
        let deg = (i as f32 + 0.5) * step;
        match open {
            Some(arch @ ([a, b], y0, _)) if deg > a && deg < b => {
                stave(&mut s, deg, R, [0.0, y0], width);
                stave(&mut s, deg, R, [arch_top(arch, deg), H], width);
            }
            _ => stave(&mut s, deg, R, [0.0, H], width),
        }
    }
    let inner = R - 0.06;
    match open {
        Some(([a, b], y0, [_, high])) => {
            lining(&mut s, [0.0, a], inner, [0.0, H]);
            lining(&mut s, [b, 90.0], inner, [0.0, H]);
            lining(&mut s, [a, b], inner, [0.0, y0]);
            lining(&mut s, [a, b], inner, [high, H]);
        }
        None => lining(&mut s, [0.0, 90.0], inner, [0.0, H]),
    }
    s.color = c.frame;
    hoop(&mut s, [0.0, 90.0], R + 0.02, H, 0.17);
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
    s
}

fn round_window(c: &Colors) -> Shape {
    let arch @ ([a, b], y0, [low, _]) = ([30.0, 60.0], 0.95, [1.85, 2.3]);
    let mut s = round_wall(Some(arch), c);
    s.color = c.frame;
    let out = polar(45.0, 1.0, 0.0);
    board(&mut s, polar(a - 3.0, R + 0.03, y0), polar(b + 3.0, R + 0.03, y0), 0.22, 0.06, Vec3::Y);
    beam(&mut s, polar(45.0, R - 0.03, y0), polar(45.0, R - 0.03, 2.28), 0.045);
    for y in [1.4, low] {
        board(&mut s, polar(a, R - 0.03, y), polar(b, R - 0.03, y), 0.045, 0.045, out);
    }
    s
}

fn round_door(open: bool, c: &Colors) -> Shape {
    let arch @ ([a, b], ..) = ([22.5, 67.5], 0.0, [1.7, round::DOOR_HEIGHT + 0.05]);
    let mut s = round_wall(Some(arch), c);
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
            stave(&mut s, deg, R - 0.02, [0.12, top], 0.255);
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

fn round_crenel(c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    let step = 90.0 / STAVES as f32;
    for i in 0..STAVES {
        let top = if i % 4 < 2 { 1.1 } else { 0.65 };
        let deg = (i as f32 + 0.5) * step;
        board(&mut s, polar(deg, R, 0.0), polar(deg, R, top), 0.29, 0.16, polar(deg, 1.0, 0.0));
    }
    s.color = c.frame;
    hoop(&mut s, [0.0, 90.0], R + 0.04, 0.06, 0.24);
    s
}

fn round_floor(c: &Colors) -> Shape {
    let mut s = Shape::new();
    let top = bricks_world::parts::DECK - 0.025;
    for i in 0..10 {
        let z = 0.1 + 0.2 * i as f32;
        let end = (R * R - z * z).sqrt();
        board(&mut s, Vec3::new(0.0, top, -z), Vec3::new(end, top, -z), 0.19, 0.05, Vec3::Y);
    }
    s.color = c.frame;
    hoop(&mut s, [0.0, 90.0], R - 0.05, top - 0.085, 0.12);
    beam(&mut s, Vec3::new(0.0, top - 0.085, 0.0), Vec3::new(R, top - 0.085, 0.0), 0.12);
    s
}

/// Steps around a post, over the three quarters after the first.
fn spiral(c: &Colors) -> Shape {
    let mut s = Shape::new();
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
    let mut s = Shape::new();
    let line = |t: f32| (r * (1.0 - t).powf(1.2) + 0.03, high * t - 0.25);
    // Closed below the shingles.
    s.color = Color::from(c.roof.to_linear() * 0.45).with_alpha(1.0);
    s.surface(9, (degrees / 11.25) as usize + 1, |i, j| {
        let (r, y) = line(i as f32 / 8.0);
        polar(j as f32 * 11.25, r - 0.03, y)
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
        for k in 0..3 {
            // Swallow-tailed, blowing in the wind.
            let (x, bow) = (0.02 + 0.2 * k as f32, 0.05 * (k as f32 * 1.7).sin());
            let from = Vec3::new(x, y + 0.88, bow);
            let to = Vec3::new(x + 0.21, y + 0.88, 0.05 * ((k + 1) as f32 * 1.7).sin());
            board(&mut s, from, to, 0.34 - 0.07 * k as f32, 0.02, Vec3::Z);
        }
    }
    s
}

/// A slim round tower around the origin; it grows out of the wall or stands on something.
fn turret(hangs: bool, top: bool, c: &Colors) -> Shape {
    let mut s = Shape::new();
    s.color = c.wall;
    for i in 0..20 {
        stave(&mut s, 18.0 * i as f32, 1.0, [0.0, H], 0.335);
    }
    lining(&mut s, [0.0, 360.0], 0.94, [0.0, H]);
    for k in 0..4 {
        let deg = 45.0 + 90.0 * k as f32;
        s.color = c.frame;
        let at = |r: f32, y: f32| polar(deg, r, y);
        board(&mut s, at(1.02, 0.9), at(1.02, 2.05), 0.4, 0.05, at(1.0, 0.0));
        s.color = Color::srgb(0.06, 0.08, 0.13);
        board(&mut s, at(1.05, 1.0), at(1.05, 1.95), 0.22, 0.04, at(1.0, 0.0));
    }
    s.color = c.frame;
    hoop(&mut s, [0.0, 360.0], 1.02, H, 0.14);
    if hangs {
        hoop(&mut s, [0.0, 360.0], 1.02, 0.0, 0.16);
        s.color = c.wall;
        for i in 0..16 {
            let deg = 22.5 * i as f32;
            let (a, b) = (polar(deg, 0.98, 0.0), polar(deg, 0.06, -1.5));
            board(&mut s, a, b, 0.39, 0.05, polar(deg, 1.0, -0.6));
        }
    }
    if top {
        s.add(&cone(1.3, 3.2, 360.0, true, c), Transform::from_xyz(0.0, H, 0.0));
    }
    s
}
