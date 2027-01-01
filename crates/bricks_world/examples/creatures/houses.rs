//! What is no creature but made the same way: Korbin's house and Bolko's oven. They do not move.

use std::f32::consts::PI;

use bricks_world::knut::{AGROUND, HEAP, KEEL_UP, LEANS, PLANK, PLANK_HALF, SUNK, half_width, section};

use crate::mesh::{Bone, Part};
use crate::sdf::*;

/// The file has room for 4 m to each side: the house is stored at half its size.
pub const HALF: f32 = 0.5;

pub fn all() -> Vec<Vec<(Part, usize)>> {
    let part = |name, lo, hi, cell, f: fn(V) -> S| {
        // The format wants two.
        let bone = |y: f32| Bone {
            parent: -1,
            pivot: v(0., y, 0.),
            segments: vec![(v(0., y, 0.), v(0., y + 1., 0.), 1.)],
        };
        let bones = vec![bone(0.), bone(50.)];
        vec![(Part { name, bones, lo, hi, cell, f: Box::new(f), paint: Box::new(|_, _, q, _| q) }, 18_000)]
    };
    vec![
        part("korbin_hut", v(-1.55, -0.05, -1.15), v(1.55, 3.9, 1.65), 0.022, |p| {
            let q = hut(p * (1. / HALF), false);
            S { d: q.d * HALF, ..q }
        }),
        part("korbin_hut_dark", v(-1.55, -0.05, -1.15), v(1.55, 3.9, 1.65), 0.022, |p| {
            let q = hut(p * (1. / HALF), true);
            S { d: q.d * HALF, ..q }
        }),
        part("knut_ship", v(-3.2, -0.05, -1.75), v(3.2, 2.6, 1.6), 0.026, |p| {
            let q = keel_up(p * (1. / HALF));
            S { d: q.d * HALF, ..q }
        }),
        part("knut_ship_dark", v(-3.2, -0.3, -2.6), v(3.2, 3.9, 1.7), 0.026, |p| {
            let q = aground(p * (1. / HALF));
            S { d: q.d * HALF, ..q }
        }),
        part("korbin_door", v(-0.05, -0.02, -0.12), v(1.3, 2., 0.12), 0.012, door),
        part("oven", v(-0.56, -0.02, -0.56), v(0.56, 1.3, 0.56), 0.014, oven),
        part("grill", v(-0.72, -0.02, -0.5), v(0.72, 1.1, 0.5), 0.012, grill),
    ]
}

fn planks(p: V, c: u32) -> V {
    let gap = ss(0.02, 0.008, ((p.x * 5.).fract().abs() - 0.5).abs() * 0.2);
    rgb(c) * (0.8 + 0.25 * hash((p.x * 5.).floor() as i32, 0, 0, 1)) * (1. - 0.6 * gap)
}

/// Green, with a round window. The hinge is at the origin.
fn door(p: V) -> S {
    let p = p - v(0.6, 0., 0.);
    let arch = p.x.hypot((p.y - 1.15).max(0.) * 1.05) - 0.6;
    let door = smax(smax(arch, p.z.abs() - 0.04, 0.01), 0.05 - p.y, 0.01);
    let hole = p.x.hypot(p.y - 1.25) - 0.17;
    let glow = rgb(0xffd68a);
    s(smax(door, -hole, 0.01), planks(p, 0x3f8a6a), 0.7, 0.4)
        .of(WOOD)
        .u(lit(smax(hole, p.z.abs() - 0.015, 0.01), glow, glow * 0.8), 0.)
        .u(s((p.x.hypot(p.y - 1.25) - 0.18).hypot(p.z + 0.05) - 0.03, rgb(0x8a5a34), 0.6, 0.3).of(WOOD), 0.)
        .u(s(ball(p, v(0.4, 0.85, -0.08), 0.05), rgb(0xf2c75a), 0.25, 0.), 0.)
}

/// An earth house under the roots of an old tree, the door to -z; below home the tree is dead (approved by the user).
fn hut(p: V, dark: bool) -> S {
    let pick = |a: u32, b: u32| rgb(if dark { b } else { a });
    let n = noise(p * 1.3) * 0.16 + noise(p * 5.) * 0.035;
    let mound = egg(p, v(0., 0.1, 1.0), v(2.5, 2.0, 2.2)) + n;
    let arch = |w: f32| p.x.hypot((p.y - 1.15).max(0.) * 1.05) - w;
    let hall = smax(arch(0.62), (p.z + 0.9).abs() - 0.75, 0.05);
    let mound = smax(mound, -hall, 0.06);
    let grass = ss(-0.35, 0.25, noise(p * 2.) + (p.y - 0.5) * 0.35);
    let c =
        pick(0x6b4a30, 0x4a3e35).lerp(pick(0x6fa03a, 0x5b5548), grass) * (0.85 + 0.5 * noise(p * 26.).abs());
    let blades = if dark { 0. } else { 0.012 * noise(v(p.x * 60., p.y * 9., p.z * 60.)) };
    let mut m = s(mound + blades, c, 0.95, 0.6);
    // stones around the door
    for i in 0..15 {
        let t = i as f32 / 14.;
        let mut a = PI * (1. - t);
        let (x, y) = if t < 0.25 {
            (-0.75, 0.15 + t * 4.)
        } else if t > 0.75 {
            (0.75, 0.15 + (1. - t) * 4.)
        } else {
            a = PI * (1. - (t - 0.25) * 2.);
            (0.75 * a.cos(), 1.15 + 0.72 * a.sin())
        };
        let r = egg((p - v(x, y, -1.13)).rz(a), v(0., 0., 0.), v(0.17, 0.13, 0.17))
            + 0.03 * noise(p * 8. + v(i as f32, 0., 0.));
        m = m.u(s(r, pick(0xa8a294, 0x6a665e) * (0.8 + 0.3 * hash(i, 1, 2, 3)), 0.85, 0.5), 0.02);
    }
    if dark {
        let door = smax(smax(arch(0.6), (p.z + 0.85).abs() - 0.04, 0.01), 0.05 - p.y, 0.01);
        // barred with boards
        let broken = smax(door, -(p - v(0.28, 0.5, -0.85)).len() + 0.3 + 0.05 * noise(p * 12.), 0.02);
        m = m.u(s(broken, planks(p, 0x5a4632), 0.85, 0.6).of(WOOD), 0.);
        for (y, t) in [(0.72f32, 0.12f32), (1.2, -0.2)] {
            let q = (p - v(0., y, -1.0)).rz(t);
            m = m.u(
                s(
                    smax(smax(q.x.abs() - 0.78, q.y.abs() - 0.085, 0.01), q.z.abs() - 0.03, 0.01),
                    rgb(0x7a684e),
                    0.85,
                    0.7,
                )
                .of(WOOD),
                0.,
            );
        }
    }
    // old tree on top, its roots hold the house
    let bark = |d: f32| {
        s(
            d + 0.03 * noise(v(p.x * 7., p.y * 1.6, p.z * 7.)) + 0.012 * noise(p * 22.),
            pick(0x7a5a3e, 0x3b332e) * (0.8 + 0.5 * noise(v(p.x * 9., p.y * 2., p.z * 9.)).abs()),
            0.9,
            0.9,
        )
        .of(WOOD)
    };
    let mut t = path(
        p,
        &[(v(0., 1.6, 1.), 0.75), (v(0.1, 2.6, 1.05), 0.5), (v(0., 3.7, 1.), 0.42), (v(0.15, 4.9, 1.1), 0.3)],
        0.3,
    );
    for (a, l) in
        [(-2.5f32, 2.5f32), (-2.05, 2.1), (-1.1, 2.05), (-0.62, 2.5), (0.3, 2.4), (2., 2.4), (3.3, 2.5)]
    {
        let d = v(a.cos(), 0., a.sin());
        let o = v(0., 0., 1.);
        t = smin(
            t,
            path(
                p,
                &[
                    (o + d * 0.3 + v(0., 2.1, 0.), 0.3),
                    (o + d * (l * 0.5) + v(0., 1.95, 0.), 0.2),
                    (o + d * (l * 0.85) + v(0.1, 1.15, 0.), 0.15),
                    (o + d * l * 1.08 + v(0., 0.05, 0.), 0.09),
                ],
                0.15,
            ),
            0.2,
        );
    }
    let limbs = [
        (v(0.1, 4.2, 1.), v(-1.5, 5.3, 0.6)),
        (v(0.1, 4.5, 1.), v(1.6, 5.6, 0.8)),
        (v(0.15, 4.8, 1.1), v(0.3, 6.3, 1.5)),
    ];
    for (a, b) in limbs {
        t = smin(t, path(p, &[(a, 0.22), (a.lerp(b, 0.5) + v(0., -0.12, 0.), 0.15), (b, 0.06)], 0.1), 0.15);
        if dark {
            for k in 0..3 {
                let o = a.lerp(b, 0.5 + 0.2 * k as f32);
                let w = if k % 2 == 0 { 1. } else { -1. };
                t = smin(t, limb(p, o, o + v(0.35 * w, 0.45, -0.3 * w), 0.05, 0.012), 0.05);
            }
        }
    }
    m = m.u(bark(t), 0.06);
    if !dark {
        for (c0, r) in [
            (v(-1.5, 5.5, 0.6), 1.05),
            (v(1.6, 5.8, 0.8), 1.1),
            (v(0.2, 6.5, 1.4), 1.3),
            (v(0., 5.6, 0.2), 0.95),
        ] {
            let d = egg(p, c0, v(r, r * 0.78, r)) + 0.16 * noise(p * 3.2) + 0.07 * noise(p * 9.);
            m = m.u(
                s(
                    d,
                    rgb(0x5f9a35).lerp(rgb(0x9ac84a), ss(-0.2, 0.5, noise(p * 5.)))
                        * (0.8 + 0.3 * ss(-0.6, 0.6, (p.y - c0.y) / r)),
                    0.9,
                    1.,
                ),
                0.05,
            );
        }
        // pots, a bench and a sign
        for (x, z, c) in [(-1.25, -1.5, 0xc8643a), (-1.6, -1.25, 0xd8824a), (1.15, -1.45, 0xb8583a)] {
            let q = p - v(x, 0., z);
            let r = q.x.hypot(q.z);
            m = m.u(s(smax(r - 0.13 - 0.15 * q.y, (q.y - 0.2).abs() - 0.17, 0.02), rgb(c), 0.8, 0.3), 0.);
            for i in 0..6 {
                let a = i as f32 * 1.05;
                let tip = v(a.sin() * 0.22, 0.72 + 0.08 * (i % 2) as f32, a.cos() * 0.22);
                m = m.u(s(limb(q, v(0., 0.35, 0.), tip, 0.03, 0.012), rgb(0x6aa83a), 0.7, 0.), 0.);
                if i % 2 == 0 {
                    m = m.u(s(ball(q, tip, 0.07), rgb([0xf7b6cf, 0xffe08a, 0xffffff][i / 2]), 0.7, 0.), 0.);
                }
            }
        }
    } else {
        // a stump, a spit over cold ashes, bones
        let q = p - v(1.35, 0., -1.6);
        for k in 0..7 {
            let a = k as f32 * 0.9;
            m = m.u(
                s(
                    ball(q, v(a.cos() * 0.3, 0.06, a.sin() * 0.3), 0.1) + 0.02 * noise(p * 9.),
                    rgb(0x57534e),
                    0.9,
                    0.4,
                ),
                0.,
            );
        }
        for x in [-0.42f32, 0.42] {
            m = m.u(bark(limb(q, v(x, 0., 0.), v(x, 0.75, 0.), 0.035, 0.03)), 0.);
        }
        m = m.u(bark(limb(q, v(-0.55, 0.72, 0.), v(0.55, 0.72, 0.), 0.022, 0.022)), 0.);
        for (i, (x, z)) in [(-1.2f32, -1.6f32), (-0.95, -1.85), (-1.5, -1.35)].into_iter().enumerate() {
            let a = v(x, 0.09, z);
            let d = v((i as f32 * 1.3).cos() * 0.2, 0., (i as f32 * 1.3).sin() * 0.2);
            m = m.u(
                s(
                    limb(p, a - d, a + d, 0.03, 0.03).min(ball(p, a + d, 0.055)).min(ball(p, a - d, 0.055)),
                    rgb(0xd0c4a8),
                    0.6,
                    0.2,
                ),
                0.,
            );
        }
    }
    m
}

fn bx(p: V, c: V, h: V, r: f32) -> f32 {
    let q = v((p.x - c.x).abs() - h.x + r, (p.y - c.y).abs() - h.y + r, (p.z - c.z).abs() - h.z + r);
    v(q.x.max(0.), q.y.max(0.), q.z.max(0.)).len() + q.x.max(q.y).max(q.z).min(0.) - r
}
/// Lying along z (axis 2) or x (axis 0) or standing (1).
fn cyl(p: V, c: V, r: f32, h: f32, axis: u8, k: f32) -> f32 {
    let q = p - c;
    let (a, b, l) = match axis {
        0 => (q.y, q.z, q.x),
        1 => (q.x, q.z, q.y),
        _ => (q.x, q.y, q.z),
    };
    smax(a.hypot(b) - r, l.abs() - h, k)
}
fn bricks(p: V, c: V, h: V, cols: [u32; 3], rows: f32, per: f32) -> S {
    let row = (p.y * rows).floor();
    let side = if (p.x - c.x).abs() - h.x > (p.z - c.z).abs() - h.z { p.z } else { p.x };
    let u = side * per + 0.5 * (row as i32).rem_euclid(2) as f32;
    let fx = (u - u.floor() - 0.5).abs();
    let fy = ((p.y * rows).fract() - 0.5).abs();
    let joint = ss(0.42, 0.49, fx).max(ss(0.38, 0.48, fy));
    let id = hash(u.floor() as i32, row as i32, (side == p.x) as i32, 5);
    s(
        bx(p, c, h, 0.03) + 0.014 * joint + 0.006 * noise(p * 14.),
        rgb(cols[(id * 2.99) as usize]) * (0.85 + 0.25 * id) * (1. - 0.35 * joint),
        0.85,
        0.4,
    )
}
fn flames(mut m: S, p: V, c: V, r: f32, n: i32, h: f32) -> S {
    for i in 0..n {
        let a = i as f32 * 2.4;
        let o = c + v(a.cos() * r, 0., a.sin() * r * 0.6);
        let t = h * (0.6 + 0.5 * hash(i, 3, 1, 7));
        let y = ((p.y - o.y) / t).clamp(0., 1.);
        let w = 0.05 * (1. - y) * (1. + 1.5 * y);
        let sway = 0.03 * (y * 6. + i as f32).sin();
        let d = ((p - v(o.x + sway, o.y + y * t, o.z)).len() - w) * 0.6;
        let g = rgb(0xff7a1e).lerp(rgb(0xffd257), 1. - y);
        m = m.u(lit(d, g, g * 1.3), 0.02);
    }
    m
}
fn embers(m: S, p: V, c: V, h: V) -> S {
    let hot = ss(0.0, 0.5, noise(p * 13.) + 0.25);
    m.u(lit(bx(p, c, h, 0.03) + 0.03 * noise(p * 17.), rgb(0x2b2522), rgb(0xff5a18) * (0.9 * hot)), 0.)
}
fn log(m: S, p: V, a: V, b: V, r: f32) -> S {
    m.u(
        s(
            limb(p, a, b, r, r) + 0.006 * noise(p * 30.),
            rgb(0x8a6238) * (0.8 + 0.4 * noise(p * 20.).abs()),
            0.9,
            0.6,
        )
        .of(WOOD),
        0.,
    )
}
fn loaf(m: S, p: V, c: V) -> S {
    let d = egg(p, c, v(0.13, 0.07, 0.085));
    let cut = ((p.x - c.x + 0.4 * (p.z - c.z)) * 14.).sin();
    let top = ss(0., 0.05, p.y - c.y);
    m.u(
        s(
            d + 0.006 * ss(0.6, 0.95, cut) * top,
            rgb(0xc47a32).lerp(rgb(0xf0cf8c), ss(0.6, 0.95, cut) * top),
            0.7,
            0.3,
        ),
        0.,
    )
}

fn iron(p: V, d: f32) -> S {
    let rust = ss(0.15, 0.5, noise(p * 7.) + 0.4 * noise(p * 21.));
    s(d, rgb(0x4a4d52).lerp(rgb(0x7a4a2c), rust), 0.5 + 0.35 * rust, 0.4)
}

fn gear(p: V, c: V, r: f32, h: f32, turn: f32) -> f32 {
    let q = p - c;
    let (a, far) = (q.y.atan2(q.x) + turn, q.x.hypot(q.y));
    let d = far - r - 0.028 * ((a * 10.).cos() * 3.).clamp(-1., 1.);
    let gaps = (far - r * 0.62).max(r * 0.28 - far).max((0.35 - (a * 2.5).cos().abs()) * 0.1);
    smax(smax(d, -gaps, 0.006), q.z.abs() - h, 0.008)
}

/// The spit of Bolko's mirror image: clockwork with a key turns a haunch over a ring of stones.
fn grill(p: V) -> S {
    let mut m = embers(s(9., rgb(0), 1., 0.), p, v(0., 0.04, 0.), v(0.27, 0.035, 0.25));
    for i in 0..11 {
        let a = i as f32 * 2. * PI / 11.;
        let stone = rock(p, v(a.cos() * 0.36, 0.07, a.sin() * 0.34), v(0.11, 0.09, 0.1), i as u32, 8, 0.02);
        m = m.u(s(stone, rgb(0x66625c) * (0.8 + 0.4 * hash(i, 2, 2, 2)), 0.9, 0.5), 0.);
    }
    m = log(m, p, v(-0.2, 0.08, -0.1), v(0.2, 0.1, 0.1), 0.05);
    m = log(m, p, v(-0.18, 0.09, 0.12), v(0.2, 0.13, -0.1), 0.05);
    m = flames(m, p, v(0., 0.1, 0.), 0.13, 7, 0.3);
    for x in [-0.52f32, 0.52] {
        m = m.u(iron(p, limb(p, v(x, 0., 0.), v(x, 0.84, 0.), 0.032, 0.026)), 0.);
        for z in [-1f32, 1.] {
            m = m.u(iron(p, limb(p, v(x, 0.82, 0.), v(x, 0.95, 0.07 * z), 0.02, 0.016)), 0.);
            m = m.u(iron(p, limb(p, v(x, 0.3, 0.), v(x, 0., 0.16 * z), 0.02, 0.02)), 0.);
        }
    }
    m = m.u(iron(p, limb(p, v(-0.64, 0.87, 0.), v(0.6, 0.87, 0.), 0.017, 0.017)), 0.);
    m = m.u(iron(p, bx(p, v(0.53, 0.56, -0.09), v(0.085, 0.17, 0.05), 0.02)), 0.);
    let brass = rgb(0xa8823c);
    m = m.u(s(gear(p, v(0.52, 0.84, -0.1), 0.12, 0.02, 0.2), brass, 0.4, 0.3), 0.);
    m = m.u(s(gear(p, v(0.54, 0.62, -0.16), 0.075, 0.018, 0.), rgb(0x8a5a36), 0.45, 0.3), 0.);
    m = m.u(s(limb(p, v(0.53, 0.47, -0.1), v(0.53, 0.47, -0.26), 0.015, 0.015), brass, 0.4, 0.2), 0.);
    for x in [-1f32, 1.] {
        let q = p - v(0.53 + 0.055 * x, 0.47, -0.27);
        m = m.u(s((q.x.hypot(q.y) - 0.042).hypot(q.z) - 0.014, brass, 0.4, 0.2), 0.);
    }
    let haunch = smin(
        egg(p, v(-0.06, 0.87, 0.), v(0.23, 0.145, 0.145)),
        limb(p, v(-0.2, 0.87, 0.), v(-0.36, 0.87, 0.), 0.07, 0.04),
        0.06,
    );
    let roast = rgb(0xa04e24).lerp(rgb(0x5c2b16), ss(0., 0.5, noise(p * 7.)));
    m = m.u(s(haunch + 0.01 * noise(p * 12.), roast, 0.4, 0.4), 0.);
    for x in [-0.16f32, 0., 0.12] {
        let string = egg(p, v(-0.06, 0.87, 0.), v(0.235, 0.15, 0.15)).abs() - 0.008;
        m = m.u(s(string.max((p.x - x).abs() - 0.009), rgb(0xd8c49a), 0.9, 0.2), 0.);
    }
    m
}

/// Bolko's oven: a clay dome on a foot of bricks, wood below (chosen by the user from two).
fn oven(p: V) -> S {
    let foot = bricks(p, v(0., 0.24, 0.), v(0.48, 0.24, 0.46), [0xb9a893, 0xa08f7c, 0xcab9a2], 8., 4.);
    let nook = smax(
        cyl(p, v(0., 0.2, -0.4), 0.2, 0.35, 2, 0.01).min(bx(p, v(0., 0.08, -0.4), v(0.2, 0.1, 0.35), 0.)),
        -p.z - 0.9,
        0.01,
    );
    let mut m = S { d: smax(foot.d, -nook, 0.02), ..foot };
    for (x, y) in [(-0.1, 0.06), (0.08, 0.06), (-0.01, 0.155)] {
        m = log(m, p, v(x, y, -0.46), v(x, y, -0.05), 0.05);
    }
    m = m.u(
        s(
            bx(p, v(0., 0.5, 0.), v(0.53, 0.035, 0.51), 0.015) + 0.006 * noise(p * 9.),
            rgb(0x8c8378),
            0.8,
            0.5,
        ),
        0.,
    );
    let dome = egg(p, v(0., 0.53, 0.04), v(0.45, 0.5, 0.43)) + 0.02 * noise(p * 4.) + 0.006 * noise(p * 15.);
    let dome = smax(dome, 0.52 - p.y, 0.01);
    let arch = |r: f32| {
        let y = (p.y - 0.66).max(0.);
        p.x.hypot(y) - r
    };
    let hole = smax(arch(0.17), p.z - 0.12, 0.01);
    m = m.u(s(smax(dome, -hole, 0.03), rgb(0xd98f5c) * (0.9 + 0.25 * noise(p * 7.)), 0.9, 0.5), 0.03);
    // stones round the mouth
    for i in 0..9 {
        let a = PI * (1. - i as f32 / 8.);
        let c = v(0.225 * a.cos(), 0.66 + 0.225 * a.sin() * 1.0, -0.37);
        let q = (p - c).rz(a);
        m = m.u(
            s(
                bx(q, v(0., 0., 0.), v(0.05, 0.04, 0.07), 0.02) + 0.004 * noise(p * 20.),
                rgb(0xb4a795) * (0.85 + 0.3 * hash(i, 1, 1, 1)),
                0.85,
                0.5,
            ),
            0.01,
        );
    }
    for x in [-0.225f32, 0.225] {
        m = m.u(s(bx(p, v(x, 0.585, -0.37), v(0.05, 0.055, 0.07), 0.02), rgb(0xa89a88), 0.85, 0.5), 0.01);
    }
    m = m.u(
        s(
            smax(
                cyl(p, v(0.12, 1.06, 0.16), 0.085, 0.17, 1, 0.02),
                -cyl(p, v(0.12, 1.16, 0.16), 0.05, 0.15, 1, 0.),
                0.01,
            ) + 0.005 * noise(p * 12.),
            rgb(0xc27a4c),
            0.9,
            0.5,
        ),
        0.04,
    );
    m = embers(m, p, v(0., 0.54, -0.02), v(0.2, 0.03, 0.14));
    m = flames(m, p, v(0.05, 0.55, 0.03), 0.1, 5, 0.18);
    m = loaf(m, p, v(-0.02, 0.6, -0.24));
    m
}

/// Hull of a ship along x, bow to +x, keel down at y = 0: the solid, and the height of its rim.
fn hull(p: V, size: [f32; 3]) -> (f32, f32) {
    let line = section(p.x, size);
    let d = ((p.z.abs() - half_width(p.y, line)) * 0.62).max((line[0] - p.y) * 0.7);
    (d.max(p.x.abs() - size[0]), line[1])
}

fn strakes(p: V, c: V) -> (V, f32) {
    let y = p.y * 3.6;
    let gap = ss(0.1, 0.03, (y.fract() - 0.5).abs() - 0.0).max(ss(
        0.03,
        0.01,
        ((p.x + y.floor() * 0.7) * 0.5).fract().abs(),
    ));
    let tone = 0.82 + 0.25 * hash(y.floor() as i32, ((p.x + y.floor() * 0.7) * 0.5).floor() as i32, 0, 5);
    (c * tone * (1. - 0.45 * gap), 0.018 * gap)
}

fn barrel(p: V, r: f32, c: u32) -> S {
    let a = p.x.atan2(p.z);
    let belly = r * (1. - 0.25 * (p.y / (r * 1.3)).powi(2));
    let d = smax(p.x.hypot(p.z) - belly, p.y.abs() - r * 1.3, 0.03);
    let stave = ss(0.12, 0.04, ((a * 2.2).fract().abs() - 0.5).abs());
    let wood = s(d, rgb(c) * (1. - 0.4 * stave) * (0.85 + 0.2 * noise(p * 9.)), 0.85, 0.5).of(WOOD);
    let hoop = smax(d - 0.02, ((p.y.abs() - r * 0.72).abs()) - 0.04, 0.01);
    wood.u(s(hoop, rgb(0x55524f), 0.5, 0.2), 0.)
}

fn box_of(p: V, half: V, round: f32) -> f32 {
    let q = v(p.x.abs() - half.x, p.y.abs() - half.y, p.z.abs() - half.z);
    smax(smax(q.x, q.y, round), q.z, round)
}

/// Knut Ballast lives in his ship; it lies with its keel up, the door to -z.
fn keel_up(p: V) -> S {
    const SIZE: [f32; 3] = KEEL_UP;
    let wood = |d: f32, c: V| s(d, c, 0.8, 0.5).of(WOOD);
    let brass = |d: f32| s(d, rgb(0xe2b04a), 0.3, 0.05);
    // Upside down on a low wall of stones.
    let turned = v(p.x, 0.25 + SIZE[1] - p.y, p.z);
    let (shell, _) = hull(turned, SIZE);
    let y = p.y;
    let paint = match () {
        _ if y > 2.02 => rgb(0xb5503a),
        _ if y > 1.82 => rgb(0xfff0d4),
        _ => rgb(0x2f7f93),
    };
    let (c, dent) = strakes(p, paint);
    let worn = ss(0.25, 0.55, noise(p * 2.5) + 0.4 * noise(p * 9.));
    let body = smax(shell, 0.2 - y, 0.03);
    let mut m = wood(body + dent, c.lerp(rgb(0xa98560), 0.55 * worn));
    // Keel, stem and rudder.
    let along = (p.x / SIZE[0]).clamp(-1., 1.);
    let top = 0.25 + SIZE[1] - SIZE[1] * 0.5 * ss(0.1, 1., along).powi(3);
    let keel =
        smax(smax((y - top).abs() * 0.75 - 0.13, p.z.abs() - 0.1, 0.03), p.x.abs() - SIZE[0] - 0.1, 0.03);
    m = m.u(wood(keel, rgb(0x6b4630)), 0.);
    let rudder = smax(smax((p.x + 5.55).abs() - 0.35, (y - 2.0).abs() - 1.1, 0.05), p.z.abs() - 0.07, 0.03);
    m = m.u(wood(rudder, planks(v(p.y, p.x, 0.), 0x8a5f3e)), 0.);
    // Stones below.
    for i in 0..26 {
        let t = i as f32 / 26. * 2. * PI;
        let bow = ss(0.1, 1., t.cos());
        let at = v(4.95 * t.cos(), 0.12, 2.5 * t.sin() * (1. - 0.5 * bow * bow));
        let r = egg(p, at, v(0.5, 0.25, 0.32)) + 0.05 * noise(p * 5. + v(i as f32, 0., 0.));
        m = m.u(s(r, rgb(0xa8a294) * (0.78 + 0.35 * hash(i, 1, 2, 3)), 0.9, 0.5), 0.03);
    }
    // A porch with the door.
    let arch = |w: f32| p.x.hypot((y - 1.35).max(0.)) - w;
    let porch = smax(arch(0.92), (p.z + 2.3).abs() - 0.62, 0.04);
    m = m.u(wood(porch, planks(v(p.z * 1.2, p.y, 0.), 0x9a6a42)), 0.);
    let roof = smax(smax((arch(0.98)).abs() - 0.07, (p.z + 2.35).abs() - 0.75, 0.03), 1.1 - y, 0.04);
    m = m.u(wood(roof, rgb(0xb5503a) * (0.85 + 0.2 * noise(p * 8.))), 0.);
    m.d = smax(m.d, -smax(arch(0.66), (p.z + 2.95).abs() - 0.16, 0.02), 0.02);
    let door = smax(arch(0.68), (p.z + 2.84).abs() - 0.05, 0.01);
    m = m.u(wood(door, planks(p, 0xe0a63c)), 0.);
    let glow = rgb(0xffd68a);
    let hole = p.x.hypot(y - 1.4);
    m = m.u(lit(smax(hole - 0.2, (p.z + 2.9).abs() - 0.03, 0.01), glow, glow * 0.8), 0.);
    m = m.u(brass((hole - 0.21).hypot(p.z + 2.91) - 0.04), 0.);
    m = m.u(brass(ball(p, v(0.42, 1.0, -2.93), 0.06)), 0.);
    let step = box_of(p - v(0., 0.08, -3.15), v(0.8, 0.09, 0.25), 0.03);
    m = m.u(s(step, rgb(0xa8a294) * (0.85 + 0.2 * noise(p * 6.)), 0.9, 0.5), 0.);
    // Portholes.
    for (x, h, z) in [(-3.4, 1.25, -2.16), (-2.0, 1.25, -2.36), (2.0, 1.25, -2.13)] {
        let e = p - v(x, h, z);
        let r = e.x.hypot(e.y);
        m = m.u(lit(smax(r - 0.27, e.z.abs() - 0.14, 0.02), glow, glow * 0.7), 0.);
        m = m.u(brass((r - 0.29).hypot(e.z + 0.1) - 0.06), 0.);
        m = m.u(
            brass(smax((e.x.abs().min(e.y.abs())) - 0.018, r - 0.28, 0.01).max((e.z + 0.14).abs() - 0.02)),
            0.,
        );
    }
    // A bent stove pipe.
    let pipe = path(
        p,
        &[
            (v(-2.3, 3., 0.5), 0.17),
            (v(-2.3, 4.1, 0.5), 0.17),
            (v(-2.55, 4.45, 0.45), 0.17),
            (v(-2.5, 4.8, 0.45), 0.17),
        ],
        0.03,
    );
    m = m.u(
        s(
            smax(pipe, -limb(p, v(-2.5, 4.75, 0.45), v(-2.5, 5.2, 0.45), 0.12, 0.12), 0.02),
            rgb(0x6a6a70) * (0.85 + 0.3 * noise(p * 7.)),
            0.5,
            0.3,
        ),
        0.,
    );
    let lid = p - v(-2.5, 5.05, 0.45);
    m = m.u(
        s(smax(lid.x.hypot(lid.z) - 0.32 + lid.y * 0.9, lid.y.abs() - 0.09, 0.02), rgb(0x55555c), 0.5, 0.2),
        0.,
    );
    // Lantern beside the door, a barrel, and an anchor against the wall.
    let e = p - v(1.2, 1.75, -3.0);
    m = m.u(
        s(
            path(
                p,
                &[(v(1.0, 2.05, -2.6), 0.035), (v(1.2, 2.15, -3.0), 0.03), (v(1.2, 1.98, -3.0), 0.02)],
                0.01,
            ),
            rgb(0x3b3a3e),
            0.5,
            0.1,
        ),
        0.,
    );
    m = m.u(lit(egg(e, v(0., 0., 0.), v(0.12, 0.15, 0.12)), rgb(0xffb84a), rgb(0xffa030) * 2.2), 0.);
    for h in [-0.16, 0.16] {
        m = m.u(s(smax(e.x.hypot(e.z) - 0.13, (e.y - h).abs() - 0.035, 0.01), rgb(0x3b3a3e), 0.5, 0.1), 0.);
    }
    m = m.u(barrel(p - v(1.75, 0.56, -2.75), 0.42, 0x9a6a42), 0.);
    let e = (p - v(-1.75, 1.0, -2.62)).rx(-0.16).rz(0.2);
    let iron = (limb(e, v(0., -0.9, 0.), v(0., 0.75, 0.), 0.075, 0.06))
        .min(limb(e, v(-0.42, 0.55, 0.), v(0.42, 0.55, 0.), 0.055, 0.055))
        .min(((e.x.hypot(e.y - 0.92) - 0.15).hypot(e.z)) - 0.04)
        .min(smax((e.x.hypot(e.y + 0.1) - 0.8).hypot(e.z) - 0.08, e.y + 0.42, 0.03));
    m.u(s(iron, rgb(0x4a4f58) * (0.85 + 0.3 * noise(p * 11.)), 0.5, 0.3), 0.)
}

/// The ship of his mirror image: so full of loot that it ran aground, and the heap still grows.
fn aground(p: V) -> S {
    const SIZE: [f32; 3] = AGROUND;
    let t = (p + v(0., SUNK, 0.)).rx(LEANS[0]).rz(LEANS[1]);
    let wood = |d: f32, c: V| s(d, c, 0.9, 0.7).of(WOOD);
    let old = ss(0.1, 0.5, noise(p * 2.) + 0.4 * noise(p * 8.));
    let (shell, rim) = hull(t, SIZE);
    let (c, dent) = strakes(t, rgb(0x5a4a3e).lerp(rgb(0x47503e), old));
    let mut m = wood(smax(shell + dent, t.y - rim, 0.03), c);
    // Rim, keel and stem.
    let (outer, _) = hull(v(t.x, rim.min(t.y), t.z), SIZE);
    let rail = smax((outer + 0.02).abs() - 0.1, (t.y - rim).abs() - 0.09, 0.03);
    m = m.u(wood(rail, rgb(0x3b302a)), 0.);
    let low = section(t.x, SIZE)[0];
    let keel = smax(box_of(v(t.x, t.y - low, t.z), v(SIZE[0], 0.12, 0.1), 0.02) * 0.7, t.y - rim, 0.02);
    let [foot, top, _] = section(SIZE[0], SIZE);
    let stem = box_of(t - v(SIZE[0], (foot + top) / 2., 0.), v(0.12, (top - foot) / 2. + 0.1, 0.1), 0.03);
    m = m.u(wood(keel.min(stem), rgb(0x3b302a)), 0.);
    // Deck a little below the rim.
    m.d = smax(m.d, -smax(smax(shell + 0.16, rim - 0.45 - t.y, 0.02), t.y - rim - 0.5, 0.02), 0.02);
    // A hole that nobody mended, closed with boards.
    let e = t - v(2.0, 1.25, -1.9);
    let hole = e.x.hypot(e.y * 1.2) - 0.5 + 0.12 * noise(p * 4.);
    m.c = m.c.lerp(rgb(0x0d0b0c), ss(0.03, -0.03, hole) * ss(0., -0.4, t.z));
    for (h, a) in [(0.18f32, 0.14f32), (-0.2, -0.1)] {
        let b = (t - v(2.0, 1.25 + h, -1.83 - 0.1 * h)).ry(-0.17).rz(a);
        m = m.u(wood(box_of(b, v(0.75, 0.1, 0.05), 0.02), rgb(0x8a7152)), 0.);
    }
    // The heap.
    let gold = |d: f32| {
        let n = noise(p * 11.);
        s(d, rgb(0xc99a35) * (0.75 + 0.55 * n.abs()), 0.35, 0.5)
    };
    let [a, b] = HEAP.map(|e| {
        let [c, r] = e.map(|[x, y, z]| v(x, y, z));
        egg(t, c, r)
    });
    let heap = smin(a, b, 0.4) + 0.07 * noise(p * 4.5) + 0.05 * (cracks(p * 5.) - 0.3);
    m = m.u(gold(heap), 0.02);
    let chest = |p: V, k: f32, c: u32| {
        let q = p * (1. / k);
        let lid = smax((q.z.hypot((q.y - 0.22) * 1.1) - 0.36).max(0.22 - q.y), q.x.abs() - 0.52, 0.03);
        let d = smin(box_of(q, v(0.5, 0.24, 0.34), 0.03), lid, 0.01);
        let band = smax(d - 0.025, ((q.x.abs() - 0.32).abs() - 0.05).min((q.y - 0.22).abs() - 0.035), 0.01);
        let lock = box_of(q - v(0., 0.16, -0.37), v(0.07, 0.09, 0.03), 0.01);
        let m = s(d, rgb(c) * (0.85 + 0.25 * noise(q * 6.)), 0.85, 0.5)
            .of(WOOD)
            .u(s(band, rgb(0x6a5a40), 0.5, 0.3), 0.)
            .u(s(lock, rgb(0xc99a35), 0.3, 0.1), 0.);
        S { d: m.d * k, ..m }
    };
    for (at, turn, k, c) in [
        (v(-1.9, 3.85, -0.95), 0.35, 1.0, 0x6b3a2c),
        (v(0.55, 3.75, -1.05), -0.3, 0.85, 0x3f4f46),
        (v(-3.6, 3.3, -0.6), 0.8, 0.8, 0x6a5232),
        (v(2.3, 3.75, -0.5), 0.5, 0.9, 0x5a3a2c),
        (v(-0.4, 4.65, -0.1), 0.1, 1.05, 0x6a5232),
    ] {
        m = m.u(chest((t - at).ry(turn).rz(turn * 0.2), k, c), 0.);
    }
    for (at, r) in [(v(-2.9, 4.0, 0.5), 0.4), (v(1.4, 4.0, 0.4), 0.38), (v(3.5, 3.3, -0.2), 0.34)] {
        m = m.u(barrel((t - at).rz(0.25), r, 0x5f4a38), 0.);
    }
    for (at, k) in [(v(-0.8, 3.75, -1.25), 0.42), (v(1.6, 3.3, -1.25), 0.36), (v(-2.8, 3.3, -1.3), 0.38)] {
        let e = (t - at) * (1. / k);
        let sack = smin(
            egg(e, v(0., 0., 0.), v(1., 0.85, 0.9)),
            limb(e, v(0., 0.7, 0.), v(0.1, 1.15, 0.), 0.2, 0.34),
            0.25,
        ) + 0.05 * noise(e * 3.);
        m = m.u(s(sack * k, rgb(0x8d7c5c) * (0.85 + 0.2 * noise(p * 9.)), 0.95, 0.5).of(CLOTH), 0.);
    }
    // The stump of a mast with what is left of a sail.
    let mast =
        limb(t, v(-0.3, 2., 0.55), v(-0.15, 7.3, 0.55), 0.2, 0.14) + 0.02 * noise(v(p.x * 9., p.y, p.z * 9.));
    m = m.u(wood(mast, rgb(0x4f4036)), 0.);
    let yard = limb(t, v(-2.3, 6.35, 0.45), v(2.0, 6.75, 0.45), 0.08, 0.08);
    m = m.u(wood(yard, rgb(0x4f4036)), 0.);
    let low = 5.0 + 0.5 * noise(v(t.x * 2.1, 0., 3.)) + 0.25 * (t.x * 6.).sin() + 0.25 * t.x.abs();
    let sheet = (t.z - 0.42 + 0.16 * (t.x * 2.2).sin() * (6.5 - t.y)).abs() - 0.035;
    let sail = smax(
        smax(sheet * 0.7, (t.x + 0.15).abs() - 1.85, 0.02),
        (low - t.y).max(t.y - 6.5 - 0.09 * t.x),
        0.02,
    );
    let stain = ss(0.1, 0.5, noise(p * 3.));
    m = m.u(s(sail, rgb(0x8f8a78).lerp(rgb(0x55574c), stain), 0.95, 0.4).of(CLOTH), 0.);
    // Two boards lead up to the rim.
    let [a, b] = PLANK.map(|[x, y, z]| v(x, y, z));
    let middle = (b - a).len() / 2.;
    let along = (p - a).dot((b - a).norm());
    let up = (b - a).norm();
    let off = p - a - up * along;
    let plank = smax(
        (off.y * up.z.abs() - off.z * up.y).abs() * 0.9 - 0.05,
        (off.x.abs() - PLANK_HALF).max((along - middle).abs() - middle - 0.15),
        0.02,
    );
    let rungs = smax(
        (((along * 2.6).fract() - 0.5).abs() - 0.14) * 0.38,
        (off.len() - 0.5).max((along - middle).abs() - middle - 0.05),
        0.02,
    )
    .max((off.y * up.z.abs() - off.z * up.y).abs() - 0.09);
    m.u(wood(plank.min(rungs), planks(v(p.x * 0.9, p.y, 0.), 0x7a654c)), 0.)
}
