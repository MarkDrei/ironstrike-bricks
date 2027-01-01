//! Two figures that were drafts of the ferryman (he is in `people.rs`): `hooded` and `river_spirit` are
//! kept for later enemies and are not in the game yet (user decision). They stand on y = 0, look
//! towards -z and hold a pole.

use std::f32::consts::TAU;

use crate::forms::{mx, ragged, robe};
use crate::mesh::{Bone, Part};
use crate::sdf::*;

const O: V = v(0.0, 0.0, 0.0);
/// Where the pole stands, and how high the hands hold it: right, left.
pub const POLE: V = v(0.3, 0.0, -0.38);
const HANDS: [f32; 2] = [1.36, 1.04];

/// Figures of one or more parts, each with its number of triangles: they are seen from close by, and
/// only one at a time.
pub fn all() -> Vec<Vec<(Part, usize)>> {
    vec![vec![(hooded(), 18_000)], vec![(spirit(), 18_000)]]
}

pub fn pole(p: V) -> S {
    let bend = v(0.012 * (p.y * 2.1).sin(), 0., 0.01 * (p.y * 1.7).cos());
    let mut d = limb(p + bend, POLE + v(0., 0.04, 0.), POLE + v(0., 2.55, 0.), 0.025, 0.019);
    d += 0.002 * noise(p * v(60., 6., 60.));
    // Wound with cord where he holds it.
    let cord = ss(0.05, 0.03, (p.y - 1.2).abs() - 0.02);
    d -= cord * (0.005 + 0.003 * (p.y * 420.).sin());
    s(d, rgb(0x6b4d31).lerp(rgb(0x9c8a68), cord), 0.8, 0.8).of(WOOD)
}

/// A hand closed around the pole; `wrist` is where the arm ends.
pub fn grip(p: V, wrist: V, y: f32, thick: f32) -> f32 {
    let at = POLE + v(0., y, 0.);
    let q = p - at;
    let to = ((wrist - at) * v(1., 0., 1.)).norm();
    let side = v(-to.z, 0., to.x);
    // The back of the hand, from the wrist to the knuckles.
    let mut d = limb(p, wrist, at + to * 0.075, thick * 1.7, thick * 1.9);
    let knuckle = |i: f32| at + to * 0.05 - side * 0.022 + v(0., (i - 1.5) * thick * 2., 0.);
    for i in 0..4 {
        d = smin(d, limb(p, at + to * 0.085, knuckle(i as f32), thick * 1.3, thick * 1.05), 0.012);
    }
    // Fingers bend around the pole and end before they meet the thumb.
    for i in 0..4 {
        let h = q.y - (i as f32 - 1.5) * thick * 2.02;
        let long = [4.1, 4.4, 4.3, 3.8][i];
        let turn = (-q.dot(side)).atan2(q.dot(to)).rem_euclid(TAU);
        let a = if turn > 0.5 * (long + TAU) { 0.3 } else { turn.clamp(0.3, long) };
        let r = 0.022 + thick * 0.75;
        let on = to * (r * a.cos()) - side * (r * a.sin());
        // Thicker at the joints, thinner at the tip.
        let joints = 0.07 * (a * 4.2 - 1.2).cos() - 0.16 * a / long;
        let finger =
            v(q.x - on.x, h, q.z - on.z).len() - thick * (1.08 + joints - 0.05 * (i as f32 - 1.).abs());
        d = smin(d, finger, 0.003);
    }
    let thumb = [
        (at + to * 0.075 + side * 0.012 + v(0., thick, 0.), thick * 1.5),
        (at + to * 0.03 + side * 0.04 + v(0., thick * 3.6, 0.), thick * 1.1),
        (at - to * 0.018 + side * 0.034 + v(0., thick * 5., 0.), thick * 0.85),
    ];
    smin(d, path(p, &thumb, 0.012), 0.01)
}

const RIGHT: [V; 3] = [v(0.23, 1.42, 0.02), v(0.45, 1.13, -0.03), v(0.36, 1.33, -0.29)];
const LEFT: [V; 3] = [v(-0.23, 1.42, 0.02), v(-0.27, 1.08, -0.2), v(0.2, 1.03, -0.35)];

/// Both sleeves, `wide` hanging down at the wrists.
fn sleeves(p: V, r: f32, wide: f32) -> f32 {
    let one = |[sh, el, wr]: [V; 3]| {
        let end = el.lerp(wr, 0.86);
        let along = ((p - el).dot(end - el) / (end - el).dot(end - el)).clamp(0., 1.);
        let hang = wide * along * along;
        let line = el.lerp(end, along);
        let q = v(p.x, p.y + (line.y - p.y).clamp(0., hang), p.z);
        let mut d = smin(limb(p, sh, el, r * 1.15, r), limb(q, el, end, r, r * (0.8 + wide)), 0.05);
        d += 0.007 * (p.y * 50. + p.x * 38. + noise(p * 7.) * 4.).sin();
        // Open at the end.
        let inside = limb(q, el.lerp(end, 0.6), wr.lerp(el, -0.4), r * 0.62, r * (0.6 + wide));
        smax(smax(d, -inside, 0.01), (p - end).dot((wr - el).norm()) - 0.01, 0.01)
    };
    one(RIGHT).min(one(LEFT))
}

fn arms(p: V, thick: f32) -> f32 {
    let one =
        |a: [V; 3], y| smin(limb(p, a[1], a[2], thick * 2.2, thick * 1.6), grip(p, a[2], y, thick), 0.015);
    one(RIGHT, HANDS[0]).min(one(LEFT, HANDS[1]))
}

/// The face of an old man; the middle of the head is at 0.
fn face(p: V) -> f32 {
    let q = mx(p);
    let mut d = egg(p, v(0., 0.01, 0.01), v(0.092, 0.12, 0.112));
    d = smin(d, egg(p, v(0., -0.075, -0.03), v(0.066, 0.065, 0.075)), 0.03);
    // Brows, cheeks, a big bent nose, ears.
    d = smin(d, limb(q, v(0.012, 0.028, -0.1), v(0.062, 0.026, -0.078), 0.016, 0.014), 0.014);
    d = smin(d, egg(q, v(0.05, -0.032, -0.073), v(0.028, 0.02, 0.026)), 0.02);
    d = smax(d, -egg(q, v(0.036, 0.003, -0.112), v(0.022, 0.014, 0.022)), 0.012);
    d = smin(
        d,
        path(
            p,
            &[(v(0., 0.02, -0.1), 0.012), (v(0., -0.012, -0.132), 0.017), (v(0., -0.042, -0.142), 0.02)],
            0.01,
        ),
        0.012,
    );
    d = smin(d, ball(q, v(0.017, -0.043, -0.123), 0.012), 0.008);
    d = smin(d, egg(q, v(0.094, -0.01, 0.01), v(0.012, 0.034, 0.02)), 0.008);
    // Wrinkles.
    d + 0.0013 * (p.y * 330. + noise(p * 25.) * 2.).sin() * ss(0.03, 0.06, p.y)
}

fn strands(p: V, k: f32) -> f32 {
    let w = p + v(noise(p * 6.), 0., noise(p * 6. + v(4., 0., 0.))) * 0.05;
    noise(w * v(k, k * 0.09, k)) * 0.6 + noise(w * v(k * 2.1, k * 0.15, k * 2.1)) * 0.4
}

fn beard(p: V, long: f32) -> f32 {
    let q = mx(p);
    let (a, b, c) = (v(0., 1.575, -0.1), v(0.01, 1.42, -0.18), v(-0.02, 1.42 - long, -0.2));
    let mut d =
        path(p * v(0.85, 1., 1.), &[(a, 0.075), (b, 0.08), (b.lerp(c, 0.6), 0.055), (c, 0.008)], 0.05);
    d = smin(d, limb(q, v(0.07, 1.64, -0.045), v(0.05, 1.54, -0.09), 0.022, 0.04), 0.03);
    d = smin(
        d,
        path(
            q,
            &[(v(0.006, 1.6, -0.15), 0.017), (v(0.05, 1.57, -0.15), 0.017), (v(0.085, 1.5, -0.14), 0.004)],
            0.01,
        ),
        0.006,
    );
    if d.abs() < 0.05 { d + 0.02 * strands(p, 34.) } else { d }
}

/// Skirt and legs, chest, head, arms with the pole.
fn bones() -> Vec<Bone> {
    let arms = vec![
        (POLE, POLE + v(0., 2.5, 0.), 0.05),
        (RIGHT[0], RIGHT[1], 0.09),
        (RIGHT[1], RIGHT[2], 0.09),
        (LEFT[0], LEFT[1], 0.09),
        (LEFT[1], LEFT[2], 0.09),
    ];
    vec![
        Bone { parent: -1, pivot: O, segments: vec![(v(0., 0.1, 0.), v(0., 0.7, 0.), 0.3)] },
        Bone { parent: 0, pivot: v(0., 0.95, 0.), segments: vec![(v(0., 1.05, 0.), v(0., 1.4, 0.), 0.2)] },
        Bone {
            parent: 1,
            pivot: v(0., 1.54, 0.),
            segments: vec![(v(0., 1.66, -0.02), v(0., 1.85, -0.02), 0.13)],
        },
        Bone { parent: 1, pivot: v(0., 1.4, 0.), segments: arms },
    ]
}

fn part(
    name: &'static str,
    f: impl Fn(V) -> S + Sync + 'static,
    paint: impl Fn(V, V, S, f32) -> S + Sync + 'static,
) -> Part {
    Part {
        name,
        bones: bones(),
        lo: v(-0.66, -0.02, -0.72),
        hi: v(0.66, 2.62, 0.62),
        cell: 0.0105,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}

/// Hooded and silent; only two lights in the hood. Wears the coins he was paid with.
fn hooded() -> Part {
    let f = |p: V| {
        let (c1, c2) = (rgb(0x2f4a4c), rgb(0x3d5f5e));
        let rows = [
            [1.55, 0.1, 0.1, 0.0],
            [1.44, 0.26, 0.16, 0.01],
            [1.1, 0.24, 0.18, 0.01],
            [0.8, 0.25, 0.2, 0.01],
            [0.35, 0.34, 0.31, 0.04],
            [0.0, 0.42, 0.42, 0.07],
        ];
        let hem = |a: f32| ragged(a, 2., 0.03, 0.12);
        let mut m = s(robe(p, &rows, 9., 0.15, hem, 0.011), c1, 0.9, 0.7).of(CLOTH);
        let cape = [
            [1.62, 0.12, 0.12, 0.0],
            [1.48, 0.3, 0.2, 0.01],
            [1.22, 0.36, 0.26, 0.02],
            [0.95, 0.4, 0.31, 0.04],
        ];
        let edge = |a: f32| ragged(a, 6., 0.98, 0.1) + 0.5 * ss(1.0, 0.1, a.abs());
        m = m.u(s(robe(p, &cape, 7., 0.12, edge, 0.011), c2, 0.9, 0.7).of(CLOTH), 0.01);
        m = m.u(s(sleeves(p, 0.08, 0.12), c1, 0.9, 0.7).of(CLOTH), 0.02);
        // A deep hood with a long tip.
        let h = p - v(0., 1.74, -0.03);
        let mut hood = egg(h, O, v(0.155, 0.215, 0.19));
        hood = smin(
            hood,
            path(
                h,
                &[(v(0., 0.13, 0.03), 0.09), (v(0., 0.2, 0.16), 0.05), (v(0.01, 0.13, 0.3), 0.012)],
                0.05,
            ),
            0.07,
        );
        hood = smin(hood, limb(h, v(0., -0.12, 0.03), v(0., -0.25, 0.04), 0.12, 0.17), 0.08);
        hood = smin(hood, limb(h, v(0., 0.17, -0.08), v(0., 0.1, -0.22), 0.05, 0.035), 0.07);
        hood += 0.009 * (h.y * 24. + h.z * 36. + noise(h * 8.) * 2.).sin() * ss(-0.14, 0.06, h.z);
        hood = hood.abs() - 0.011;
        hood = smax(hood, -egg(h, v(0., -0.035, -0.2), v(0.1, 0.165, 0.18)), 0.02);
        m = m.u(s(hood, c2, 0.9, 0.7).of(CLOTH), 0.015);
        // Nothing but darkness inside.
        m = m.u(s(egg(h, v(0., -0.03, 0.02), v(0.125, 0.17, 0.13)), rgb(0x020304), 1., 0.), 0.);
        m = m.u(
            lit(
                egg(mx(h), v(0.042, -0.005, -0.107), v(0.017, 0.012, 0.014)),
                rgb(0x7fe8d8),
                v(0.35, 1.3, 1.1),
            ),
            0.,
        );
        m = m.u(s(arms(p, 0.0125), rgb(0xa9a088), 0.65, 0.3).of(SKIN), 0.);
        // Rope and chains of coins.
        let a = v(p.x / 0.25, 0., (p.z - 0.01) / 0.2).len();
        let twist = 0.004 * (p.x.atan2(p.z) * 40. + p.y * 260.).sin();
        let rope = ((a - 1.02) * 0.2).hypot(p.y - 0.93 + 0.03 * p.x) - 0.019 + twist;
        m = m.u(s(rope, rgb(0x9a8152), 0.9, 0.4).of(HAIR), 0.);
        let gold = |d| s(d, rgb(0xd09a3c), 0.3, 0.15);
        for i in 0..5 {
            let t = (i as f32 - 2.) / 4.;
            let at = v(0.2 * t, 1.17 + 0.22 * t * t, -0.235 + 0.06 * t * t);
            m = m.u(gold(coin(p, at, t * 0.8)), 0.);
        }
        for (x, n) in [(-0.13, 5), (-0.07, 3), (0.1, 4)] {
            for i in 0..n {
                let at =
                    v(x + 0.006 * (i as f32 * 2.).sin(), 0.86 - i as f32 * 0.066, -0.235 - i as f32 * 0.012);
                m = m.u(gold(coin(p, at, x)), 0.);
            }
        }
        m.u(pole(p), 0.)
    };
    let paint = |p: V, _: V, mut q: S, open: f32| {
        if q.glow.y < 0.5 {
            q.c = q.c * (1. + 0.6 * fbm(p * 9., 3));
            if q.rough > 0.85 {
                q.c = q.c.lerp(rgb(0x1c2a22), 0.75 * ss(0.5, 0.05, p.y + 0.12 * noise(p * 7.)));
                q.c = q.c * (0.95 + 0.1 * (p.y * 420.).sin());
            } else if q.rough < 0.35 {
                // Green in the corners of old coins.
                q.c = q.c.lerp(rgb(0x3f7a62), 0.7 * ss(0.75, 0.45, open));
            }
        }
        q
    };
    part("hooded", f, paint)
}

/// Round, thin, with a rim; `turn` around the upright axis.
fn coin(p: V, at: V, turn: f32) -> f32 {
    let q = (p - at).ry(turn);
    let r = q.x.hypot(q.y);
    let flat = q.z.abs() - 0.006 - 0.003 * ss(0.022, 0.026, r);
    smax(flat, r - 0.031, 0.003)
}

/// Made of the river itself, dark water full of light that flows down into the boat.
fn spirit() -> Part {
    let f = |p: V| {
        let rows = [
            [1.53, 0.08, 0.08, 0.0],
            [1.43, 0.24, 0.13, 0.01],
            [1.15, 0.2, 0.14, 0.0],
            [0.9, 0.17, 0.14, 0.0],
            [0.4, 0.26, 0.25, 0.05],
            [0.0, 0.4, 0.42, 0.1],
        ];
        let mut d = robe(p, &rows, 8., 0.17, |a| ragged(a, 4., 0.03, 0.35), 0.);
        if d.abs() < 0.06 {
            d += 0.016 * strands(p, 24.) * ss(1.5, 0.9, p.y);
        }
        let mut m = s(d, rgb(0x0c2226), 0.25, 0.3);
        m = m.u(s(sleeves(p, 0.06, 0.1), rgb(0x0c2226), 0.25, 0.3), 0.03);
        m = m.u(s(arms(p, 0.0135), rgb(0x17424a), 0.25, 0.2), 0.01);
        let h = p - v(0., 1.67, -0.03);
        m = m.u(s(face(h), rgb(0x17424a), 0.3, 0.2), 0.02);
        // Hair and beard drift like in a slow current.
        let w = p + v(0.03 * (p.y * 9.).sin(), 0., 0.02 * (p.y * 7.).cos());
        let mut hair = egg(w, v(0., 1.71, 0.02), v(0.105, 0.105, 0.115));
        for (x, z, y) in [
            (0.1, 0.06, 1.2),
            (-0.1, 0.06, 1.12),
            (0.05, 0.16, 1.0),
            (-0.05, 0.17, 0.95),
            (0.16, 0.1, 1.34),
            (-0.17, 0.09, 1.3),
        ] {
            let end = v(x * 2.1, y, 0.12 + z * 1.5);
            hair = smin(
                hair,
                path(
                    w,
                    &[(v(x * 0.7, 1.7, z), 0.05), (v(x * 1.3, 1.5, z + 0.05), 0.045), (end, 0.004)],
                    0.04,
                ),
                0.03,
            );
        }
        hair = smax(hair, -egg(h, v(0., -0.03, -0.11), v(0.075, 0.09, 0.09)), 0.02);
        if hair.abs() < 0.05 {
            hair += 0.013 * strands(p, 48.);
        }
        m = m.u(s(hair.min(beard(w, 0.6)), rgb(0x2c8f8c), 0.31, 0.4), 0.006);
        m = m.u(lit(ball(mx(h), v(0.036, 0.004, -0.092), 0.014), rgb(0xd8fff8), v(1.1, 1.8, 1.7)), 0.);
        m.u(pole(p), 0.)
    };
    let paint = |p: V, _: V, mut q: S, open: f32| {
        if q.glow.y > 1. || q.rough > 0.7 {
            return q;
        }
        let light = v(0.12, 1.0, 0.86);
        if q.rough > 0.305 {
            q.glow = light * (0.03 + 0.3 * ss(0.0, 0.5, strands(p, 48.)) * open * open);
        } else {
            let vein = ss(0.12, 0.5, strands(p, 24.)) + 0.4 * ss(0.12, 0.45, strands(p + v(3., 0., 1.), 46.));
            q.glow = light * (vein * mix(0.42, 0.16, ss(0.3, 1.5, p.y)) + 0.1 * ss(0.5, 0.0, p.y) + 0.012);
        }
        q.alpha = mix(0.15, 1., ss(0.0, 0.6, p.y + 0.12 * noise(p * 7.)));
        q
    };
    part("river_spirit", f, paint)
}
