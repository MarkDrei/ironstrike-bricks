//! What Fenn painted (`bricks_world::ruins::Picture`): flat strokes of glowing colour, drawn like a child would.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bricks_world::noise::hash2;
use bricks_world::ruins::{HANDS, Picture};
use std::f32::consts::{PI, TAU};

const ORANGE: [f32; 3] = [1.0, 0.42, 0.1];
const GREEN: [f32; 3] = [0.2, 0.9, 0.35];
const BLUE: [f32; 3] = [0.2, 0.55, 1.0];
const VIOLET: [f32; 3] = [0.65, 0.3, 1.0];
const YELLOW: [f32; 3] = [1.0, 0.8, 0.2];
const PINK: [f32; 3] = [1.0, 0.35, 0.6];
const TEAL: [f32; 3] = [0.15, 0.95, 0.85];
const WHITE: [f32; 3] = [0.9, 0.95, 1.0];
/// Nimm, Lumm, Fenn and Ilk.
const FOUR: [[f32; 3]; 4] = [VIOLET, ORANGE, GREEN, BLUE];

/// Strokes on a wall that looks to +z, its middle in the origin; later ones lie on top.
#[derive(Default)]
struct Paint {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    strokes: u32,
    faded: bool,
}

impl Paint {
    fn point(&mut self, p: Vec2, [r, g, b]: [f32; 3]) -> u32 {
        self.positions.push([p.x, p.y, 0.02 + self.strokes as f32 * 0.0004]);
        let grey = (r + g + b) / 3.0;
        let c = [r, g, b]
            .map(|c| if self.faded { 0.05 + 0.1 * (0.75 * grey + 0.25 * c) } else { c.powf(2.2) * 3.2 });
        self.colors.push([c[0], c[1], c[2], 1.0]);
        self.positions.len() as u32 - 1
    }

    fn disc(&mut self, at: Vec2, r: Vec2, color: [f32; 3]) {
        self.strokes += 1;
        let salt = self.strokes as i32;
        let middle = self.point(at, color);
        for i in 0..14 {
            let a = i as f32 / 14.0 * TAU;
            let uneven = 0.93 + 0.14 * hash2(3, i, salt);
            self.point(at + Vec2::from_angle(a) * r * uneven, color);
            self.indices.extend([middle, middle + 1 + i as u32, middle + 1 + (i as u32 + 1) % 14]);
        }
    }

    /// A brush stroke through these points, a little uneven, with round ends.
    fn line(&mut self, points: &[Vec2], wide: f32, color: [f32; 3]) {
        for end in [points[0], points[points.len() - 1]] {
            self.disc(end, Vec2::splat(wide / 2.0), color);
        }
        let salt = self.strokes as i32;
        for (i, &p) in points.iter().enumerate() {
            let ahead = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
            let side = ahead.normalize_or(Vec2::X).perp() * wide * (0.42 + 0.16 * hash2(4, i as i32, salt));
            let a = self.point(p - side, color);
            self.point(p + side, color);
            if i > 0 {
                self.indices.extend([a - 2, a, a - 1, a - 1, a, a + 1]);
            }
        }
    }

    fn curve(&mut self, n: usize, wide: f32, color: [f32; 3], at: impl Fn(f32) -> Vec2) {
        let points: Vec<_> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
        self.line(&points, wide, color);
    }

    fn hand(&mut self, at: Vec2, size: f32, lean: f32, color: [f32; 3]) {
        self.disc(at, Vec2::splat(0.075) * size, color);
        for (a, long) in [(-0.6, 0.15), (-0.22, 0.18), (0.14, 0.185), (0.5, 0.16), (1.35, 0.14)] {
            let way = Vec2::from_angle(PI / 2.0 - a - lean) * size;
            self.line(&[at + way * 0.04, at + way * long], 0.05 * size, color);
        }
    }

    /// Somebody small, from the feet up.
    fn child(&mut self, foot: Vec2, tall: f32, color: [f32; 3], arms: f32, runs: f32) {
        let at = |x: f32, y: f32| foot + Vec2::new(x, y) * tall;
        self.line(&[at(-0.12 - runs, 0.0), at(0.0, 0.35)], 0.09 * tall, WHITE);
        self.line(&[at(0.12 + runs, 0.0), at(0.0, 0.35)], 0.09 * tall, WHITE);
        self.line(&[at(0.0, 0.32), at(0.02, 0.5), at(0.03, 0.62)], 0.26 * tall, color);
        for side in [-1.0, 1.0] {
            self.line(&[at(side * 0.08, 0.58), at(side * 0.3, 0.55 + arms)], 0.08 * tall, color);
        }
        self.disc(at(0.03, 0.82), Vec2::splat(0.17 * tall), WHITE);
        for side in [-1.0, 1.0] {
            self.disc(at(0.03 + side * 0.06, 0.84), Vec2::splat(0.03 * tall), [0.02, 0.02, 0.06]);
        }
        self.curve(5, 0.07 * tall, color, |t| at(0.03, 0.84) + Vec2::from_angle(PI * t) * 0.17 * tall);
    }

    fn star(&mut self, at: Vec2, r: f32, color: [f32; 3]) {
        for i in 0..4 {
            let way = Vec2::from_angle(i as f32 * PI / 4.0 + 0.2) * r;
            self.line(&[at - way, at + way], r * 0.28, color);
        }
    }

    /// Splashes around a point.
    fn splash(&mut self, middle: Vec2, far: f32, n: i32) {
        for i in 0..n {
            let salt = i + (middle.x * 10.0) as i32;
            let at = Vec2::from_angle(hash2(6, i, salt) * TAU) * far * (0.6 + 0.4 * hash2(7, i, salt));
            let color = [PINK, TEAL, YELLOW, GREEN][i as usize % 4];
            self.disc(middle + at, Vec2::splat(0.02 + 0.045 * hash2(8, i, salt)), color);
        }
    }

    /// The landmarks as Fenn sees them (`Ruin::landmark`), the last one is the cave.
    fn landmark(&mut self, kind: usize) {
        let v = Vec2::new;
        self.line(&[v(-1.9, -0.75), v(0.0, -0.68), v(1.9, -0.78)], 0.12, GREEN);
        match kind {
            0 => self.curve(16, 0.42, TEAL, |t| {
                let a = Vec2::from_angle(PI * (1.0 - t));
                v(a.x * 0.95, -0.65 + a.y * 1.6)
            }),
            1 => {
                for (x, high, wide) in [(-0.6, 1.95, 0.5), (0.65, 1.25, 0.42)] {
                    for i in -3..=3 {
                        let side = i as f32 / 3.0 * wide / 2.0;
                        let top = v(x + 0.25, -0.65 + high * (1.0 - side.abs() * 0.7));
                        self.line(&[v(x + side, -0.65), top], 0.12, YELLOW);
                    }
                }
            }
            2 => {
                for (x, y, r, c) in [
                    (0.0, -0.35, v(0.7, 0.36), PINK),
                    (0.1, 0.25, v(0.38, 0.28), YELLOW),
                    (-0.1, 0.88, v(0.75, 0.38), TEAL),
                ] {
                    self.disc(v(x, y), r, c);
                }
            }
            3 => {
                for (x, high) in [(-0.85, 1.2), (-0.1, 1.8), (0.65, 1.05)] {
                    self.curve(8, 0.24, PINK, |t| v(x + 0.55 * t * t, -0.65 + high * t));
                }
            }
            4 => {
                self.disc(v(0.0, 0.3), v(0.85, 1.05), TEAL);
                for side in [-1.0, 1.0] {
                    self.disc(v(side * 0.34, 0.6), Vec2::splat(0.17), [0.02, 0.03, 0.08]);
                }
                self.line(&[v(-0.4, -0.12), v(0.4, -0.12)], 0.2, [0.02, 0.03, 0.08]);
            }
            _ => {
                self.curve(18, 0.4, WHITE, |t| {
                    let a = Vec2::from_angle(PI * (1.0 - t));
                    v(a.x * 1.5, -0.65 + a.y * 1.75)
                });
                self.disc(v(0.0, -0.15), v(0.6, 0.62), [0.04, 0.06, 0.2]);
                for (i, c) in FOUR.into_iter().enumerate() {
                    self.hand(v(-0.36 + 0.24 * i as f32, 0.62 + 0.06 * (i % 2) as f32), 0.75, 0.0, c);
                }
            }
        }
    }

    fn build(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; self.positions.len()]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

pub fn picture(picture: Picture, faded: bool) -> Mesh {
    let mut p = Paint { faded, ..default() };
    let v = Vec2::new;
    match picture {
        Picture::Way(kind, lean) => {
            p.splash(v(0.0, 0.3), 1.9, 12);
            p.landmark(kind);
            // The way there: footsteps that lead to an arrow head.
            let way = |t: f32| v(0.0, -1.5) + Vec2::from_angle(PI / 2.0 - lean) * t;
            for i in 0..4 {
                p.disc(way(0.13 * i as f32), Vec2::splat(0.05), ORANGE);
            }
            let tip = way(0.72);
            for side in [-1.0, 1.0] {
                let back = Vec2::from_angle(PI / 2.0 - lean + side * 2.5) * 0.3;
                p.line(&[tip, tip + back], 0.1, ORANGE);
            }
        }
        Picture::Door(hands) => {
            let c = [PINK, TEAL, YELLOW, GREEN, ORANGE, BLUE][hands % 6];
            p.line(&[v(-1.15, -1.4), v(-1.15, 1.1)], 0.22, c);
            p.line(&[v(1.15, -1.4), v(1.15, 1.1)], 0.22, c);
            p.curve(14, 0.22, c, |t| {
                let a = Vec2::from_angle(PI * (1.0 - t));
                v(a.x * 1.15, 1.1 + a.y * 0.65)
            });
            for x in [-0.55, 0.0, 0.55] {
                p.line(&[v(x, -1.35), v(x + 0.03, 1.2)], 0.05, c.map(|c| c * 0.45));
            }
            p.disc(v(0.8, -0.2), Vec2::splat(0.1), YELLOW);
            for i in 0..hands {
                let at = v(-0.5 + 0.5 * (i % 3) as f32 + 0.25 * (i / 3) as f32, 0.75 - 0.6 * (i / 3) as f32);
                let color = if hands == HANDS { FOUR[i] } else { FOUR[i * 3 % 4] };
                p.hand(at, 1.35, 0.3 * (hash2(9, i as i32, hands as i32) - 0.5), color);
            }
        }
        Picture::Memory(0) => {
            for i in 0..7 {
                let at = v(-1.3 + 0.44 * i as f32, 0.95 + 0.3 * hash2(5, i, 1));
                p.star(at, 0.1, if i % 2 == 0 { YELLOW } else { WHITE });
            }
            for (i, c) in FOUR.into_iter().enumerate() {
                p.child(v(-0.75 + 0.48 * i as f32, -0.62), 0.85 - 0.08 * (i % 2) as f32, c, 0.05, 0.0);
            }
            p.curve(10, 0.32, ORANGE, |t| v(-1.25 + 2.5 * t, -0.42 - 0.35 * (t * PI).sin()));
            for i in 0..3 {
                p.curve(16, 0.07, BLUE, |t| {
                    v(-1.5 + 3.0 * t, -0.95 - 0.17 * i as f32 + 0.05 * (t * 20.0 + i as f32).sin())
                });
            }
        }
        Picture::Memory(1) => {
            p.line(&[v(-1.4, -1.05), v(1.4, -1.05)], 0.1, GREEN);
            p.child(v(-0.85, -1.0), 1.5, BLUE, 0.1, 0.0);
            p.child(v(0.0, -1.0), 1.2, VIOLET, 0.32, 0.0);
            p.child(v(0.85, -1.0), 1.4, ORANGE, 0.0, 0.06);
            // A song.
            for i in 0..3 {
                let at = v(-0.75 + 0.42 * i as f32, 0.85 + 0.15 * (i % 2) as f32);
                p.disc(at, v(0.09, 0.07), YELLOW);
                p.line(&[at + v(0.08, 0.0), at + v(0.08, 0.32), at + v(0.2, 0.24)], 0.04, YELLOW);
            }
        }
        Picture::Memory(_) => {
            p.line(&[v(-1.4, -1.05), v(1.4, -1.05)], 0.1, GREEN);
            for y in 0..6 {
                p.line(
                    &[v(-0.85, -0.9 + 0.22 * y as f32), v(0.85, -0.9 + 0.22 * y as f32)],
                    0.24,
                    [0.55, 0.25, 0.12],
                );
            }
            for side in [-1.0, 1.0] {
                p.line(&[v(side * 1.15, 0.3), v(0.0, 1.2)], 0.2, BLUE);
            }
            for (i, at) in
                [v(-0.45, -0.1), v(0.45, -0.1), v(-0.45, -0.7), v(0.45, -0.7)].into_iter().enumerate()
            {
                p.disc(at, Vec2::splat(0.2), YELLOW);
                p.disc(at, Vec2::splat(0.07), FOUR[i]);
            }
        }
        Picture::Flight => {
            // Mouths full of teeth take the stars.
            for (x, y, r) in [(-1.35, 1.0, 0.62), (0.1, 1.2, 0.5), (1.45, 0.9, 0.68)] {
                p.disc(v(x, y), v(r, r * 0.75), [0.16, 0.06, 0.4]);
                for i in 0..6 {
                    let at = v(x - r * 0.6 + r * 0.24 * i as f32, y - 0.05);
                    p.line(&[at, at - v(0.0, 0.17)], 0.07, WHITE);
                }
                for side in [-1.0, 1.0] {
                    p.disc(v(x + side * r * 0.35, y + r * 0.35), Vec2::splat(0.07), PINK);
                }
            }
            for i in 0..6 {
                p.star(v(-1.8 + 0.7 * i as f32, 0.2 + 0.2 * hash2(5, i, 2)), 0.09, YELLOW);
            }
            for (i, c) in FOUR.into_iter().enumerate() {
                p.child(v(-1.2 + 0.75 * i as f32, -1.3), 0.95 - 0.1 * (i % 2) as f32, c, 0.15, 0.12);
            }
        }
        Picture::Four => {
            for (i, c) in FOUR.into_iter().enumerate() {
                let at = v([-0.95, 0.75, -0.7, 1.0][i], [0.9, 1.15, -0.75, -0.5][i]);
                p.hand(at, [4.6, 4.2, 4.4, 3.8][i], [0.25, -0.2, 0.1, -0.3][i], c);
            }
            p.splash(Vec2::ZERO, 2.2, 14);
        }
        Picture::Star => {
            for i in 0..8 {
                let way = Vec2::from_angle(i as f32 * TAU / 8.0 + 0.2);
                p.line(&[way * 0.95, way * if i % 2 == 0 { 1.75 } else { 1.4 }], 0.13, YELLOW);
            }
            p.disc(Vec2::ZERO, Vec2::splat(0.95), [0.1, 0.12, 0.45]);
            p.line(&[v(-0.4, -0.65), v(0.2, 0.35)], 0.15, ORANGE);
            p.line(&[v(-0.2, 0.6), v(0.62, 0.1)], 0.38, WHITE);
            p.splash(Vec2::ZERO, 2.0, 10);
        }
        Picture::Glow(half) => {
            for i in 0..half * 5 {
                let at = v((hash2(1, i, half) * 2.0 - 1.0) * half as f32, 0.1 + 2.6 * hash2(2, i, half));
                let color = [PINK, TEAL, YELLOW, GREEN, ORANGE, BLUE][i as usize % 6];
                match i % 4 {
                    0 => p.hand(at, 1.0, hash2(3, i, half) - 0.5, color),
                    1 => p.star(at, 0.12, color),
                    _ => p.disc(at, Vec2::splat(0.03 + 0.06 * hash2(4, i, half)), color),
                }
            }
        }
    }
    p.build()
}
