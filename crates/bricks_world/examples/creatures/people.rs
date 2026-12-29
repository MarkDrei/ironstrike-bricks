//! The residents Marla, Bolko and Nimm (`bricks_world::residents`). They stand on y = 0 and look
//! towards -z, arms hanging down.

use std::f32::consts::PI;

use crate::ferrymen::{boots, strands};
use crate::forms::{mx, robe};
use crate::mesh::{Bone, Part};
use crate::sdf::*;

const HEAD: V = v(0., 1.665, -0.03);
/// Nimm is this much smaller.
const SMALL: f32 = 0.74;

pub fn all() -> Vec<Vec<(Part, usize)>> {
    let people: [(&'static str, fn(V) -> S, fn(V, V) -> S, f32); 3] = [
        ("marla", marla, marla_face, 1.),
        ("bolko", bolko, bolko_face, 1.),
        ("nimm", nimm, nimm_face, SMALL),
    ];
    let build = |(name, body, face, size): (&'static str, fn(V) -> S, fn(V, V) -> S, f32)| {
        let sized = move |f: &dyn Fn(V) -> S, p: V| {
            let m = f(p * (1. / size));
            S { d: m.d * size, ..m }
        };
        let part = |name, lo: V, hi: V, cell: f32, f: Box<dyn Fn(V) -> S + Sync>| Part {
            name,
            bones: bones(size),
            lo: lo * size,
            hi: hi * size,
            cell: cell * size,
            f,
            paint: Box::new(move |p, _, q, _| worn(p * (1. / size), q)),
        };
        let whole = Box::new(move |p: V| sized(&body, p));
        let fine = Box::new(move |p: V| sized(&|p| face(p, p - HEAD), p));
        vec![
            (part(name, v(-0.52, -0.02, -0.42), v(0.52, 2.02, 0.42), 0.0055, whole), 20_000),
            (part("face", v(-0.14, 1.54, -0.21), v(0.14, 1.78, -0.05), 0.002, fine), 7_000),
        ]
    };
    people.map(build).into()
}

/// Hips with the skirt of the coat, chest, head, arms, legs.
fn bones(size: f32) -> Vec<Bone> {
    let mut all = vec![
        (-1, v(0., 0.9, 0.), vec![(v(0., 0.72, 0.), v(0., 0.95, 0.), 0.2)]),
        (0, v(0., 1.0, 0.), vec![(v(0., 1.1, 0.), v(0., 1.42, 0.), 0.18)]),
        (1, v(0., 1.54, 0.), vec![(v(0., 1.64, -0.02), v(0., 1.85, 0.), 0.13)]),
    ];
    for side in [1., -1.] {
        let m = |p: V| v(p.x * side, p.y, p.z);
        all.push((1, m(ARM[0]), vec![(m(ARM[0]), m(ARM[1]), 0.07), (m(ARM[1]), m(ARM[2]), 0.07)]));
    }
    for side in [1., -1.] {
        all.push((
            0,
            v(0.1 * side, 0.85, 0.),
            vec![(v(0.11 * side, 0.6, 0.), v(0.12 * side, 0.08, 0.), 0.09)],
        ));
    }
    let bone = |(parent, pivot, segments): (i8, V, Vec<(V, V, f32)>)| Bone {
        parent,
        pivot: pivot * size,
        segments: segments.into_iter().map(|(a, b, r)| (a * size, b * size, r * size)).collect(),
    };
    all.into_iter().map(bone).collect()
}

/// Dust and red cheeks.
fn worn(p: V, mut q: S) -> S {
    if q.glow.y < 0.05 {
        q.c = q.c * (1. + if q.kind == SKIN { 0.1 } else { 0.22 } * fbm(p * 9., 3));
        q.c = q.c.lerp(rgb(0x6b5a40), 0.3 * ss(0.4, 0.05, p.y + 0.1 * noise(p * 7.)));
        if q.kind == HAIR {
            q.c = q.c * (0.9 + 0.45 * strands(p, 34.));
        }
    }
    q
}

/// Shoulder, elbow, wrist.
const ARM: [V; 3] = [v(0.215, 1.41, 0.01), v(0.315, 1.14, 0.045), v(0.315, 0.9, -0.05)];

fn sleeve(q: V, r: f32, end: f32) -> f32 {
    let [sh, el, wr] = ARM;
    let cut = el.lerp(wr, end);
    let d = smin(limb(q, sh, el, r * 1.15, r), limb(q, el, cut, r, r * 0.86), 0.04);
    let d = d + 0.006 * (q.y * 52. + q.x * 38. + noise(q * 7.) * 4.).sin();
    smax(d, (q - cut).dot((wr - el).norm()) - 0.02, 0.012)
}

/// Forearm and a loosely open hand.
fn hand(q: V, thick: f32) -> f32 {
    let [_, el, wr] = ARM;
    let mut d = limb(q, el, wr, thick * 3., thick * 2.);
    let palm = wr + v(-0.004, -0.06, -0.018);
    d = smin(d, egg(q, palm, v(thick * 1.5, 0.05, thick * 2.9)), 0.02);
    for i in 0..4 {
        let side = (i as f32 - 1.5) * thick * 1.45;
        let long = [0.055, 0.064, 0.06, 0.046][i];
        let a = palm + v(0., -0.035, side);
        let b = a + v(-0.006, -long * 0.55, -0.004);
        let c = b + v(-0.02, -long * 0.5, -0.006);
        d = smin(d, path(q, &[(a, thick * 0.78), (b, thick * 0.72), (c, thick * 0.6)], 0.004), 0.006);
    }
    let thumb = [
        (palm + v(-0.004, 0.025, -thick * 2.2), thick),
        (palm + v(-0.016, -0.01, -thick * 3.6), thick * 0.85),
        (palm + v(-0.024, -0.04, -thick * 3.7), thick * 0.65),
    ];
    smin(d, path(q, &thumb, 0.006), 0.01)
}

fn trousers(q: V, r: f32) -> f32 {
    let d = path(
        q,
        &[(v(0.09, 0.95, 0.), r * 1.25), (v(0.11, 0.52, -0.01), r), (v(0.12, 0.2, 0.01), r * 0.92)],
        0.03,
    );
    d + 0.006 * (q.y * 44. + noise(q * 8.) * 4.).sin()
}

/// A head without hair; `h` is seen from its middle, `full` makes it rounder.
fn face(h: V, full: f32, nose: f32) -> f32 {
    let q = mx(h);
    let mut d = egg(h, v(0., 0.012, 0.01), v(0.09, 0.118, 0.11));
    d = smin(d, egg(h, v(0., -0.07, -0.026), v(0.058 + 0.02 * full, 0.056 + 0.01 * full, 0.072)), 0.035);
    d = smin(d, egg(h, v(0., -0.112, -0.078), v(0.022, 0.016, 0.018)), 0.02);
    d = smin(d, egg(q, v(0.048, -0.03, -0.07), v(0.028 + 0.008 * full, 0.024, 0.027)), 0.025);
    d = smin(d, limb(q, v(0.012, 0.034, -0.096), v(0.06, 0.032, -0.075), 0.012, 0.01), 0.016);
    d = smax(d, -egg(q, v(0.037, 0.003, -0.113), v(0.023, 0.015, 0.021)), 0.012);
    let tip = v(0., -0.034, -0.116 - 0.014 * nose);
    let ridge = [(v(0., 0.018, -0.099), 0.009), (v(0., -0.012, -0.112), 0.011), (tip, 0.012 + 0.007 * nose)];
    d = smin(d, path(h, &ridge, 0.01), 0.012);
    d = smin(d, ball(q, v(0.012 + 0.004 * nose, -0.037, -0.106), 0.009 + 0.003 * nose), 0.008);
    d = smin(d, egg(q, v(0.092, -0.008, 0.012), v(0.011, 0.03, 0.019)), 0.008);
    smin(d, limb(h, v(0., -0.08, 0.02), v(0., -0.2, 0.03), 0.052, 0.062), 0.03)
}

/// Eyes with lids and brows.
fn eyes(p: V, h: V, iris: u32, skin: u32, brow: u32, thick: f32) -> S {
    let q = mx(h);
    let mut m = s(ball(q, v(0.038, 0.002, -0.0945), 0.021), rgb(0xf4f0e6), 0.25, 0.);
    m = m.u(s(ball(q, v(0.0372, 0.001, -0.1035), 0.0142), rgb(iris), 0.15, 0.), 0.);
    m = m.u(s(ball(q, v(0.0368, 0.001, -0.1115), 0.0082), rgb(0x05080b), 0.1, 0.), 0.);
    let eye = v(0.038, 0.002, -0.0935);
    let lids = smax(ball(q, eye, 0.0235), 0.007 - (h.y - eye.y).max(-0.003 - (h.y - eye.y)), 0.002);
    m = m.u(s(lids, rgb(skin), 0.55, 0.3).of(SKIN), 0.002);
    let line = [
        (v(0.016, 0.046, -0.107), thick * 0.8),
        (v(0.043, 0.055, -0.1), thick),
        (v(0.073, 0.04, -0.08), thick * 0.5),
    ];
    m.u(s(path(q, &line, 0.01) + 0.003 * strands(p, 60.), rgb(brow), 0.8, 0.4).of(HAIR), 0.)
}

const TAN: u32 = 0xc98f6c;

/// Collects what the sea throws out: pea coat, yellow sou'wester, one boot.
fn marla(p: V) -> S {
    let q = mx(p);
    let h = p - HEAD;
    let navy = rgb(0x33587c);
    let mut m = s(trousers(q, 0.075), rgb(0x6f6352), 0.85, 0.6).of(CLOTH);
    let rows = [
        [1.52, 0.08, 0.08, 0.],
        [1.43, 0.215, 0.13, 0.01],
        [1.2, 0.2, 0.15, 0.],
        [1.0, 0.185, 0.145, 0.],
        [0.75, 0.235, 0.19, 0.01],
        [0.55, 0.27, 0.225, 0.01],
    ];
    let hem = |a: f32| 0.6 + 0.012 * (a * 5.).sin() + 0.2 * ss(0.12, 0., a.abs());
    let coat = robe(p, &rows, 6., 0.07, hem, 0.011).min(sleeve(q, 0.062, 0.9));
    m = m.u(s(coat, navy, 0.85, 0.6).of(CLOTH), 0.);
    // Two rows of brass buttons, a belt.
    for i in 0..4 {
        let y = 1.32 - i as f32 * 0.1;
        let at = v(0.055, y, -0.148 + 0.02 * ss(1.15, 1.32, y));
        m = m.u(s(egg(q, at, v(0.014, 0.014, 0.012)), rgb(0xd8a848), 0.3, 0.1), 0.);
    }
    // The left foot in a rubber boot; the sea still has the other one.
    let mut foot = limb(q, v(0.12, 0.25, 0.), v(0.12, 0.07, 0.015), 0.042, 0.036);
    foot = smin(foot, egg(q, v(0.122, 0.035, -0.06), v(0.042, 0.032, 0.095)), 0.03);
    for i in 0..5 {
        let x = 0.092 + i as f32 * 0.0155;
        let long = -0.148 - [0.018, 0.012, 0.007, 0., -0.008][i];
        foot = smin(
            foot,
            egg(q, v(x, 0.018, long), v(0.0095 + 0.004 * (i == 0) as u8 as f32, 0.013, 0.018)),
            0.006,
        );
    }
    let foot = smax(foot, 0.004 - p.y, 0.006);
    m = if p.x > 0. {
        m.u(s(foot, rgb(TAN), 0.6, 0.3).of(SKIN), 0.)
    } else {
        m.u(s(boots(p) + 0.004, rgb(0xe0b02c), 0.35, 0.15), 0.)
    };
    m = m.u(s(hand(q, 0.0125), rgb(TAN), 0.6, 0.3).of(SKIN), 0.);
    // Bag of finds on a strap over the shoulder.
    let strap = smax(
        (p.x * 0.79 + (p.y - 1.17) * 0.61).abs() - 0.02,
        robe(p, &rows, 6., 0.07, |_| 0.8, 0.) - 0.024,
        0.006,
    );
    let strap = smax(strap, (p.y - 1.45).max(0.93 - p.y), 0.01);
    m = m.u(s(strap, rgb(0x6a4527), 0.7, 0.2), 0.);
    let bag = egg(p, v(-0.25, 0.86, -0.02), v(0.06, 0.1, 0.1));
    m = m.u(s(bag + 0.005 * noise(p * 26.), rgb(0x8a6a42), 0.9, 0.5).of(CLOTH), 0.01);
    let shell = egg(p, v(-0.262, 0.945, -0.06), v(0.03, 0.03, 0.026)) + 0.003 * (p.z * 260.).sin();
    m = m.u(s(shell, rgb(0xf0c8b0), 0.4, 0.2), 0.);
    // Scarf with a loose end.
    let k = p - v(0., 1.515, -0.005);
    let mut scarf = (k.x.hypot(k.z * 0.95) - 0.088).hypot(k.y * 0.8) - 0.036;
    scarf = smin(
        scarf,
        path(
            p,
            &[(v(0.04, 1.5, -0.11), 0.03), (v(0.07, 1.36, -0.165), 0.028), (v(0.075, 1.24, -0.175), 0.03)],
            0.02,
        ),
        0.02,
    );
    m = m.u(
        s(scarf + 0.005 * (p.y * 90. + k.x.atan2(k.z) * 3.).sin(), rgb(0xc8402f), 0.95, 0.9).of(CLOTH),
        0.002,
    );
    m = m.u(s(face(h, 0.1, 0.25), rgb(TAN), 0.55, 0.3).of(SKIN), 0.);
    // Hair under the hat and a braid over the shoulder.
    let grey = rgb(0x9a7a5a);
    let mut hair = smax(
        egg(h, v(0., 0.012, 0.025), v(0.106, 0.126, 0.118)),
        -egg(h, v(0., -0.035, -0.12), v(0.082, 0.115, 0.1)),
        0.015,
    );
    let braid = [
        (v(-0.06, 1.6, 0.08), 0.04),
        (v(-0.13, 1.5, 0.05), 0.036),
        (v(-0.155, 1.4, -0.09), 0.032),
        (v(-0.13, 1.2, -0.165), 0.022),
    ];
    hair = smin(hair, path(p, &braid, 0.03) - 0.009 * (p.y * 75.).sin().abs(), 0.02);
    m = m.u(s(hair + 0.009 * strands(p, 40.), grey, 0.8, 0.4).of(HAIR), 0.002);
    // Sou'wester: a dome, its brim is long at the back.
    let t = h.rx(-0.1) - v(0., 0.052, 0.005);
    let (r, back) = (t.x.hypot(t.z), ss(-0.1, 0.15, t.z));
    let brim =
        smax((t.y + r * (0.25 + 0.3 * back) - 0.03).abs() * 0.85 - 0.007, r - 0.158 - 0.07 * back, 0.008);
    let dome = smax(egg(t, v(0., 0.012, 0.008), v(0.118, 0.12, 0.13)), 0.0 - t.y, 0.01);
    let seams = 0.003 * ss(0.12, 0., (t.x.atan2(t.z) * 3.).sin().abs());
    m.u(s(smin(brim, dome - seams, 0.015), rgb(0xe9b52e), 0.35, 0.15), 0.)
}

fn marla_face(p: V, h: V) -> S {
    let m = eyes(p, h, 0x4f8f86, TAN, 0x6d543c, 0.0055);
    // A crooked smile.
    let lips = [
        (v(-0.03, -0.069, -0.092), 0.003),
        (v(0., -0.071, -0.1035), 0.0062),
        (v(0.034, -0.061, -0.09), 0.003),
    ];
    let gap = [
        (v(-0.03, -0.0685, -0.095), 0.0012),
        (v(0., -0.0705, -0.1095), 0.0016),
        (v(0.035, -0.06, -0.093), 0.0012),
    ];
    let m = m.u(s(path(h, &lips, 0.008), rgb(0xb0604f), 0.5, 0.2).of(SKIN), 0.);
    m.u(s(path(h, &gap, 0.004), rgb(0x4a2018), 0.6, 0.), 0.)
}

const ROSY: u32 = 0xe0a586;
const GINGER: u32 = 0xc9682c;

/// Round and absent-minded: leather apron, rolled up sleeves, goggles pushed up into wild hair.
fn bolko(p: V) -> S {
    let q = mx(p);
    let h = p - HEAD;
    let mut m = s(trousers(q, 0.088), rgb(0x54687c), 0.85, 0.6).of(CLOTH);
    m = m.u(s(boots(p), rgb(0x4b3220), 0.55, 0.2), 0.);
    // Shirt over a proud belly.
    let mut shirt = egg(p, v(0., 1.08, -0.035), v(0.25, 0.27, 0.235));
    shirt = smin(shirt, egg(p, v(0., 1.33, 0.), v(0.225, 0.16, 0.15)), 0.08);
    let trunk = shirt;
    shirt = smin(shirt, sleeve(q, 0.072, 0.12), 0.02) + 0.004 * (p.y * 40. + noise(p * 6.) * 5.).sin();
    m = m.u(s(shirt, rgb(0xe2d6b8), 0.9, 0.6).of(CLOTH), 0.);
    // The rolled up edge.
    let el = ARM[1].lerp(ARM[2], 0.14);
    let roll = limb(q, el, el + v(0., -0.012, -0.004), 0.072, 0.07);
    m = m.u(s(roll, rgb(0xd2c4a2), 0.9, 0.6).of(CLOTH), 0.004);
    m = m.u(s(hand(q, 0.0155), rgb(ROSY), 0.6, 0.3).of(SKIN), 0.);
    // Apron: in front only, wide below, with a pocket.
    let front = ss(1.4, 1.1, p.y);
    let below = egg(p, v(0., 0.9, -0.02), v(0.262, 0.62, 0.25));
    let mut apron = smin(trunk, below, 0.05).abs() - 0.012 - 0.004;
    apron = smax(apron, p.x.abs() - 0.1 - 0.11 * front, 0.012);
    apron = smax(apron, (p.y - 1.4).max(0.48 - p.y), 0.012);
    apron = smax(apron, p.z + 0.02, 0.01);
    let leather = rgb(0x8d5a32);
    m = m.u(s(apron, leather, 0.6, 0.35), 0.);
    let pocket =
        smax(smin(trunk, below, 0.05) - 0.03, (p.x.abs() - 0.09).max((p.y - 0.93).abs() - 0.07), 0.008);
    m = m.u(s(smax(pocket, p.z, 0.01), rgb(0x744726), 0.6, 0.3), 0.);
    let pencil = limb(p, v(0.05, 0.96, -0.29), v(0.06, 1.07, -0.3), 0.008, 0.008);
    m = m.u(s(pencil, rgb(0xe0b43a), 0.5, 0.1).of(WOOD), 0.);
    let rule = limb(p, v(-0.03, 0.94, -0.285), v(-0.045, 1.08, -0.3), 0.011, 0.011);
    m = m.u(s(rule, rgb(0x9aa3aa), 0.3, 0.1), 0.);
    for side in [-1., 1.] {
        let strap = path(
            p,
            &[
                (v(0.085 * side, 1.38, -0.145), 0.014),
                (v(0.1 * side, 1.47, -0.05), 0.014),
                (v(0.05 * side, 1.4, 0.13), 0.014),
            ],
            0.01,
        );
        m = m.u(s(strap, leather, 0.6, 0.3), 0.);
    }
    m = m.u(s(face(h, 1., 1.), rgb(ROSY), 0.55, 0.3).of(SKIN), 0.);
    // Hair that stands off to all sides, bald in front.
    let mut hair = smax(
        egg(h, v(0., 0.02, 0.035), v(0.112, 0.118, 0.112)),
        -egg(h, v(0., 0.0, -0.13), v(0.13, 0.17, 0.115)),
        0.02,
    );
    for i in 0..13 {
        let a = PI * (i as f32 / 12. * 1.24 - 0.12);
        let up = hash(i, 3, 1, 5);
        let from = v(a.cos() * 0.085, 0.03 + 0.05 * up, 0.03 + a.sin() * 0.07);
        let to = v(a.cos() * (0.16 + 0.03 * up), 0.055 + 0.12 * up, 0.045 + a.sin() * 0.14);
        hair = smin(hair, limb(h, from, to, 0.034, 0.006), 0.018);
    }
    m = m.u(s(hair + 0.012 * strands(p, 34.), rgb(GINGER), 0.8, 0.4).of(HAIR), 0.002);
    // Goggles on the forehead.
    let g = h - v(0., 0.088, 0.);
    let band = smax(
        (v(g.x / 0.105, 0., (g.z - 0.01) / 0.118).len() - 1.).abs() * 0.1 - 0.006,
        (g.y - 0.12 * g.z).abs() - 0.012,
        0.004,
    );
    m = m.u(s(band, rgb(0x3a2a1c), 0.7, 0.2), 0.);
    let eye = (mx(g) - v(0.043, 0.0, -0.093)).ry(0.35).rx(0.35);
    let (r, z) = (eye.x.hypot(eye.y), eye.z);
    m = m.u(s(smax((r - 0.031).abs() - 0.006, z.abs() - 0.02, 0.004), rgb(0xb98a3c), 0.3, 0.1), 0.);
    m.u(s(smax(r - 0.029, z.abs() - 0.009, 0.003), rgb(0x7fc4c8), 0.1, 0.), 0.)
}

fn bolko_face(p: V, h: V) -> S {
    let q = mx(h);
    let m = eyes(p, h, 0x7a5430, ROSY, GINGER, 0.009);
    // A moustache that curls up at its ends.
    let line = [
        (v(0.004, -0.06, -0.128), 0.015),
        (v(0.04, -0.072, -0.125), 0.017),
        (v(0.078, -0.064, -0.102), 0.011),
        (v(0.102, -0.038, -0.092), 0.006),
        (v(0.096, -0.02, -0.1), 0.003),
    ];
    let m = m.u(s(path(q, &line, 0.012) + 0.004 * strands(p, 60.), rgb(GINGER), 0.8, 0.4).of(HAIR), 0.);
    let mouth = [
        (v(-0.018, -0.088, -0.103), 0.004),
        (v(0., -0.09, -0.107), 0.006),
        (v(0.018, -0.088, -0.103), 0.004),
    ];
    m.u(s(path(h, &mouth, 0.004), rgb(0x9c4a40), 0.5, 0.2).of(SKIN), 0.)
}

const BLUISH: u32 = 0x8fa6c4;

/// Small and shy, from the worlds below: a cloak that is too long, a hood, a glowing mushroom at the belt.
fn nimm(p: V) -> S {
    let q = mx(p);
    let h = p - HEAD;
    let (cloak, lining) = (rgb(0x6a5aa0), rgb(0x43386e));
    let bare = |c: V| smax(egg(q, c, v(0.055, 0.05, 0.11)), 0.006 - p.y, 0.008);
    let mut m = s(bare(v(0.115, 0.045, -0.05)), rgb(0x5a4a3c), 0.8, 0.4).of(CLOTH);
    m = m.u(s(trousers(q, 0.07), lining, 0.9, 0.6).of(CLOTH), 0.);
    let rows = [
        [1.53, 0.1, 0.1, 0.],
        [1.42, 0.215, 0.15, 0.01],
        [1.1, 0.215, 0.18, 0.01],
        [0.6, 0.29, 0.26, 0.02],
        [0.1, 0.36, 0.33, 0.03],
    ];
    let hem = |a: f32| 0.13 + 0.025 * (a * 4.).sin() + 0.02 * noise(v(a * 3., 0., 1.));
    m = m.u(s(robe(p, &rows, 8., 0.11, hem, 0.012), cloak, 0.9, 0.7).of(CLOTH), 0.);
    m = m.u(s(sleeve(q, 0.07, 1.05), cloak, 0.9, 0.7).of(CLOTH), 0.02);
    m = m.u(s(hand(q, 0.0125), rgb(BLUISH), 0.55, 0.25).of(SKIN), 0.);
    // Rope belt with the mushroom.
    let a = v(p.x / 0.225, 0., (p.z - 0.01) / 0.195).len();
    let twist = 0.003 * (p.x.atan2(p.z) * 40. + p.y * 260.).sin();
    m = m.u(s(((a - 1.) * 0.2).hypot(p.y - 0.98) - 0.017 + twist, rgb(0xb59a68), 0.9, 0.4).of(HAIR), 0.);
    let c = p - v(0.13, 0.86, -0.235);
    m = m.u(s(limb(c, v(0., -0.02, 0.), v(0., 0.1, 0.02), 0.014, 0.012), rgb(0xe6dcc4), 0.6, 0.2), 0.);
    let cap = smax(egg(c, v(0., -0.02, 0.), v(0.052, 0.045, 0.052)), -0.025 - c.y, 0.006);
    m = m.u(lit(cap, rgb(0x9af0dc), v(0.1, 0.55, 0.45)), 0.);
    // A big head for the small body, in a hood with a long tip.
    let g = h * 0.86;
    m = m.u(s(face(g, 0.6, -0.4) / 0.86, rgb(BLUISH), 0.5, 0.25).of(SKIN), 0.);
    let mut hood = egg(h, v(0., 0.015, 0.02), v(0.15, 0.175, 0.16));
    let tip = [(v(0., 0.12, 0.06), 0.085), (v(0., 0.17, 0.17), 0.05), (v(0.02, 0.09, 0.27), 0.012)];
    hood = smin(hood, path(h, &tip, 0.04), 0.06);
    hood = smin(hood, limb(h, v(0., -0.12, 0.02), v(0., -0.22, 0.02), 0.115, 0.16), 0.06);
    hood += 0.006 * (h.y * 26. + h.z * 34. + noise(h * 8.) * 2.).sin() * ss(-0.1, 0.08, h.z);
    hood = smax(hood.abs() - 0.011, -egg(h, v(0., -0.02, -0.17), v(0.104, 0.135, 0.16)), 0.018);
    m = m.u(s(hood, cloak, 0.9, 0.7).of(CLOTH), 0.004);
    // A tuft of pale hair looks out.
    let tuft = path(
        h,
        &[(v(0.02, 0.13, -0.11), 0.03), (v(-0.03, 0.09, -0.137), 0.024), (v(-0.07, 0.05, -0.128), 0.006)],
        0.02,
    );
    m.u(s(tuft + 0.006 * strands(p, 50.), rgb(0xdfe8f2), 0.7, 0.4).of(HAIR), 0.)
}

/// Large eyes for the dark, they shine a little.
fn nimm_face(_: V, h: V) -> S {
    let g = h * 0.86;
    let q = mx(g);
    let mut m = s(ball(q, v(0.041, 0.002, -0.0865), 0.0285), rgb(0xe9f6f2), 0.15, 0.);
    m = m.u(lit(ball(q, v(0.0405, 0.0, -0.0965), 0.0212), rgb(0x57c9b4), v(0.02, 0.16, 0.13)), 0.);
    m = m.u(s(ball(q, v(0.0398, 0.0, -0.106), 0.0142), rgb(0x04070c), 0.08, 0.), 0.);
    m = m.u(lit(ball(q, v(0.0345, 0.008, -0.1185), 0.0036), rgb(0xffffff), v(0.5, 0.55, 0.55)), 0.);
    let eye = v(0.041, 0.002, -0.0855);
    let lids = smax(ball(q, eye, 0.031), 0.015 - (g.y - eye.y).max(-0.004 - (g.y - eye.y)), 0.003);
    m = m.u(s(lids, rgb(BLUISH), 0.5, 0.25).of(SKIN), 0.002);
    let mouth = [
        (v(-0.013, -0.068, -0.098), 0.0022),
        (v(0., -0.0705, -0.102), 0.0028),
        (v(0.013, -0.068, -0.098), 0.0022),
    ];
    m = m.u(s(path(g, &mouth, 0.004), rgb(0x4d5a7c), 0.6, 0.1), 0.);
    S { d: m.d / 0.86, ..m }
}
