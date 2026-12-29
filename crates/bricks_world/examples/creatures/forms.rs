//! The creatures, each in a dark version (`_a`) and a stronger one full of light (`_c`).
//! They stand on y = 0 and look towards -z.

use crate::mesh::{Bone, Part};
use crate::sdf::*;

const O: V = v(0.0, 0.0, 0.0);

pub fn all() -> Vec<Part> {
    let mut all = vec![golem_a(), golem_c(), shade_a(), shade_c()];
    for strong in [false, true] {
        all.extend([toad(strong), crawler(strong), crab(strong)]);
    }
    all
}
pub fn mx(p: V) -> V {
    v(p.x.abs(), p.y, p.z)
}
fn skull(p: V) -> f32 {
    // human, centre of cranium at 0, about 0.24 high, looks to -z
    let q = mx(p);
    let mut d = egg(p, v(0., 0., 0.01), v(0.095, 0.1, 0.12));
    d = smin(d, egg(q, v(0.052, -0.055, -0.075), v(0.032, 0.022, 0.035)), 0.02);
    d = smin(d, egg(p, v(0., -0.085, -0.075), v(0.045, 0.04, 0.045)), 0.03);
    d = smin(d, egg(q, v(0.04, 0.0, -0.098), v(0.042, 0.014, 0.02)), 0.015);
    d = smin(d, limb(q, v(0.066, -0.08, -0.01), v(0.03, -0.155, -0.085), 0.015, 0.017), 0.015);
    d = smin(d, limb(q, v(0., -0.158, -0.095), v(0.03, -0.155, -0.085), 0.018, 0.017), 0.01);
    d = smax(d, -egg(q, v(0.04, -0.028, -0.118), v(0.027, 0.025, 0.05)), 0.01);
    d = smax(d, -limb(q, v(0., -0.05, -0.13), v(0.01, -0.075, -0.13), 0.006, 0.011), 0.006);
    let t = (q.x * 190.).sin().abs();
    d += 0.004 * (1. - ss(0., 0.35, t)) * (1. - ss(0.015, 0.03, (p.y + 0.115).abs())) * ss(-0.05, -0.08, p.z);
    smax(d, -(egg(p, v(0., -0.122, -0.11), v(0.05, 0.006, 0.05))), 0.004)
}
fn mushroom(p: V, at: V, h: f32, r: f32, cap: V, glow: V) -> S {
    let q = p - at;
    let stem = s(limb(q, O, v(0.01, h, 0.), r * 0.3, r * 0.22), rgb(0xcfc3a4), 0.7, 0.2);
    let mut d = egg(q, v(0.01, h, 0.), v(r, r * 0.75, r));
    d = smax(d, -(q.y - h + r * 0.05 + 0.), r * 0.2);
    d = smax(d, -egg(q, v(0.01, h - r * 0.25, 0.), v(r * 0.85, r * 0.5, r * 0.85)), r * 0.1);
    let spot = ss(0.35, 0.5, noise(q * (3.2 / r)));
    let mut c = s(d, cap.lerp(rgb(0xf4ead0), spot), 0.45, 0.1);
    c.glow = glow;
    stem.u(c, r * 0.05)
}
fn golem_a() -> Part {
    let f = |p: V| {
        let side = if p.x < 0. { 40 } else { 0 };
        let q = mx(p);
        let k = 0.016;
        let (dark, mid, pale) = (rgb(0x4a4850), rgb(0x625e62), rgb(0x7a7570));
        let r = |p, c, z, n: u32, col: V| s(rock(p, c, z, n, 15, k), col, 0.92, 1.0);
        let mut m = r(p, v(0., 1.34, -0.02), v(0.50, 0.36, 0.37), 3, mid);
        let add = [
            (p, v(0.05, 1.63, 0.17), v(0.42, 0.27, 0.31), 8, dark),
            (p, v(-0.02, 0.99, 0.0), v(0.35, 0.2, 0.28), 12, dark),
            (p, v(0., 0.77, 0.05), v(0.31, 0.19, 0.25), 17, mid),
            (p, v(0., 1.62, -0.50), v(0.19, 0.21, 0.21), 21, rgb(0xa39a8c)),
            (p, v(0., 1.765, -0.60), v(0.205, 0.066, 0.13), 24, rgb(0x8f877c)),
            (p, v(0., 1.47, -0.59), v(0.17, 0.09, 0.15), 29, rgb(0x958c80)),
            (q, v(0.60, 1.52, 0.0), v(0.27, 0.26, 0.28), 31 + side, mid),
            (q, v(0.64, 1.76, 0.08), v(0.17, 0.16, 0.18), 35 + side, dark),
            (q, v(0.72, 1.18, -0.02), v(0.16, 0.21, 0.17), 38 + side, dark),
            (q, v(0.80, 0.80, -0.14), v(0.22, 0.29, 0.23), 41 + side, mid),
            (q, v(0.80, 0.44, -0.23), v(0.19, 0.16, 0.2), 44 + side, pale),
            (q, v(0.69, 0.29, -0.33), v(0.065, 0.12, 0.08), 47 + side, mid),
            (q, v(0.81, 0.26, -0.37), v(0.07, 0.13, 0.08), 50 + side, mid),
            (q, v(0.93, 0.29, -0.32), v(0.065, 0.12, 0.08), 53 + side, mid),
            (q, v(0.63, 0.42, -0.3), v(0.06, 0.08, 0.09), 56 + side, dark),
            (q, v(0.25, 0.56, 0.0), v(0.18, 0.21, 0.2), 59 + side, mid),
            (q, v(0.30, 0.29, -0.03), v(0.165, 0.17, 0.18), 62 + side, dark),
            (q, v(0.31, 0.09, -0.09), v(0.19, 0.11, 0.26), 65 + side, mid),
        ];
        for (p, c, z, n, col) in add {
            m = m.u(r(p, c, z, n, col), 0.006)
        }
        if m.d.abs() < 0.06 {
            let e = cracks(p * 4.3 + v(noise(p * 5.), noise(p * 5. + v(9., 0., 0.)), 0.) * 0.35);
            m.d += 0.02 * (1. - ss(0.0, 0.09, e)) + fbm(p * 9., 3) * 0.018;
        }
        // Earth and roots hold the stones together.
        let root = rgb(0x241a14);
        let w = v(noise(p * 7.), noise(p * 7. + v(4., 4., 4.)), noise(p * 7. + v(8., 1., 3.))) * 0.03;
        let (pw, qw) = (p + w, q + w);
        let mut e = limb(pw, v(0., 0.7, 0.05), v(0., 1.5, 0.05), 0.2, 0.3);
        for (a, b, x, y) in [
            (v(0.3, 1.45, 0.), v(0.66, 1.45, 0.), 0.17, 0.14),
            (v(0.64, 1.42, 0.), v(0.76, 1.0, -0.06), 0.11, 0.1),
            (v(0.78, 1.0, -0.08), v(0.8, 0.5, -0.2), 0.1, 0.1),
            (v(0.16, 0.75, 0.04), v(0.27, 0.4, 0.), 0.13, 0.1),
            (v(0.28, 0.4, 0.), v(0.3, 0.1, -0.03), 0.1, 0.1),
        ] {
            e = smin(e, limb(qw, a, b, x, y), 0.05)
        }
        e = smin(e, limb(pw, v(0., 1.48, -0.1), v(0., 1.56, -0.48), 0.16, 0.12), 0.04);
        e += 0.012 * (p.y * 70. + noise(p * 12.) * 4.).sin();
        for (i, x) in [(0, 0.2), (1, -0.12), (2, 0.34), (3, -0.31)] {
            let o = i as f32;
            let a = v(x, 1.2, -0.33);
            e = smin(
                e,
                path(
                    pw,
                    &[
                        (a, 0.018),
                        (a + v(0.03, -0.13, -0.04 + o * 0.01), 0.013),
                        (a + v(-0.02, -0.27 - o * 0.03, -0.01), 0.005),
                    ],
                    0.01,
                ),
                0.02,
            )
        }
        m = m.u(s(e, root, 0.95, 0.9), 0.02);
        let sock = ball(q, v(0.085, 1.668, -0.70), 0.052);
        m.d = smax(m.d, -sock, 0.015);
        m.u(lit(ball(q, v(0.082, 1.668, -0.672), 0.028), rgb(0x331100), v(5., 1.8, 0.25)), 0.)
    };
    let paint = |p: V, n: V, mut q: S, ao: f32| {
        if q.glow.x > 1. {
            return q;
        }
        let t = fbm(p * 5., 4);
        q.c = q.c * (1. + t * 0.7);
        let e = ss(0.93, 1., ao);
        q.c = q.c.lerp(rgb(0x99948c), e * 0.35 * ss(0., 0.3, noise(p * 21.) + 0.2));
        // Moss where rain falls, lichen spots.
        let moss = ss(0.42, 0.72, n.y + fbm(p * 6., 3) * 0.8) * ss(0.45, 0.75, p.y);
        q.c = q.c.lerp(rgb(0x46562a) * (0.7 + 0.5 * noise(p * 30.).abs()), moss * 0.95);
        q.bump += moss * 1.2;
        let li = ss(0.52, 0.6, noise(p * 8. + v(50., 0., 0.)));
        q.c = q.c.lerp(rgb(0x9a9a78), li * 0.45 * (1. - moss));
        let wet = 1. - ss(0., 0.5, p.y);
        q.c = q.c * (1. - 0.45 * wet);
        q.rough -= 0.25 * wet;
        q
    };
    Part {
        name: "golem_a",
        bones: golem_bones(false),
        lo: v(-1.15, -0.03, -0.88),
        hi: v(1.15, 2.02, 0.6),
        cell: 0.016,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}
fn golem_c() -> Part {
    let f = |p: V| {
        let side = if p.x < 0. { 40 } else { 0 };
        let q = mx(p);
        let col = rgb(0x1d1b26);
        let r = |p, c, z, n: u32| s(rock(p, c, z, n, 11, 0.004), col, 0.32, 0.35);
        let mut m = r(p, v(0., 1.62, 0.02), v(0.46, 0.22, 0.3), 4);
        // The chest is split around the core.
        m = m.u(r(q, v(0.29, 1.32, -0.03), v(0.21, 0.26, 0.27), 7 + side), 0.);
        for (c, z, n) in [
            (v(0., 1.02, 0.02), v(0.24, 0.15, 0.2), 11),
            (v(0., 0.79, 0.03), v(0.27, 0.13, 0.2), 15),
            (v(0., 1.86, -0.17), v(0.13, 0.17, 0.16), 19),
            (v(0., 1.98, -0.21), v(0.16, 0.055, 0.14), 23),
        ] {
            m = m.u(r(p, c, z, n), 0.)
        }
        for (c, z, n) in [
            (v(0.67, 1.60, 0.), v(0.26, 0.22, 0.24), 31),
            (v(0.76, 1.24, -0.02), v(0.12, 0.17, 0.13), 34),
            (v(0.84, 0.84, -0.1), v(0.17, 0.25, 0.19), 37),
            (v(0.72, 0.45, -0.22), v(0.055, 0.17, 0.07), 43),
            (v(0.85, 0.42, -0.26), v(0.06, 0.19, 0.07), 46),
            (v(0.97, 0.46, -0.2), v(0.055, 0.17, 0.07), 49),
            (v(0.25, 0.55, 0.), v(0.15, 0.17, 0.16), 52),
            (v(0.29, 0.22, -0.02), v(0.14, 0.21, 0.16), 55),
        ] {
            m = m.u(r(q, c, z, n + side), 0.)
        }
        // Crystals grow out of back and shoulders.
        let mut cr = |a: V, b: V, w: f32, n: u32| {
            let ax = b - a;
            let l = ax.len();
            let u = ax.norm();
            let h = (p - a).dot(u);
            let e = p - a - u * h;
            let t = (h / l).clamp(0., 1.);
            let w = w * (1. - 0.35 * t) * (1. - ss(0.72, 1.02, t));
            let s1 = if u.x.abs() < 0.9 { v(1., 0., 0.) } else { v(0., 0., 1.) };
            let s1 = (s1 - u * s1.dot(u)).norm();
            let s2 = v(u.y * s1.z - u.z * s1.y, u.z * s1.x - u.x * s1.z, u.x * s1.y - u.y * s1.x);
            let mut d = -9f32;
            for i in 0..6 {
                let g = i as f32 * std::f32::consts::FRAC_PI_3 + n as f32;
                d = d.max((e.dot(s1) * g.cos() + e.dot(s2) * g.sin()) - w)
            }
            let d = d.max(-h).max(h - l);
            let g = v(0.02, 0.22, 0.32) * (0.15 + 1.2 * t);
            let mut c = lit(d * 0.8, rgb(0x2a8d9c), g);
            c.rough = 0.12;
            m = m.u(c, 0.)
        };
        cr(v(0.12, 1.6, 0.2), v(0.24, 2.22, 0.42), 0.085, 1);
        cr(v(-0.14, 1.62, 0.2), v(-0.2, 2.05, 0.5), 0.07, 2);
        cr(v(0., 1.5, 0.25), v(0.03, 1.86, 0.62), 0.06, 3);
        cr(v(0.66, 1.7, 0.04), v(0.9, 2.1, 0.12), 0.065, 4);
        cr(v(0.6, 1.7, 0.1), v(0.64, 1.98, 0.25), 0.045, 5);
        cr(v(-0.68, 1.7, 0.04), v(-0.93, 2.02, 0.1), 0.06, 6);
        cr(v(-0.76, 1.66, 0.), v(-1.02, 1.8, -0.02), 0.04, 7);
        if m.d.abs() < 0.05 && m.glow.y < 0.1 {
            let e = cracks(p * 3.1 + v(noise(p * 4.), noise(p * 4. + v(9., 0., 0.)), 0.) * 0.3);
            let c = 1. - ss(0., 0.055, e);
            let far = ss(0.95, 0.25, (p - v(0., 1.3, 0.)).len());
            m.d += 0.018 * c;
            m.glow = v(0.05, 0.62, 0.85) * (c * c * (0.25 + 1.6 * far))
        }
        let core =
            lit(ball(p, v(0., 1.33, -0.1), 0.15) + 0.02 * noise(p * 14.), rgb(0x1f9fb0), v(0.35, 2.0, 2.6));
        m = m.u(core, 0.);
        for (a, b) in [
            (v(0.4, 1.55, 0.), v(0.6, 1.55, 0.)),
            (v(0.74, 1.45, 0.), v(0.76, 1.3, 0.)),
            (v(0.78, 1.1, -0.03), v(0.81, 1., -0.06)),
            (v(0.86, 0.62, -0.16), v(0.86, 0.5, -0.2)),
            (v(0.2, 0.74, 0.), v(0.25, 0.6, 0.)),
            (v(0.27, 0.4, 0.), v(0.28, 0.3, 0.)),
        ] {
            m = m.u(lit(limb(q, a, b, 0.045, 0.045), rgb(0x1f9fb0), v(0.12, 1.0, 1.35)), 0.)
        }
        m = m.u(
            lit(limb(p, v(0., 0.8, 0.02), v(0., 1.3, 0.), 0.05, 0.06), rgb(0x1f9fb0), v(0.12, 1.0, 1.35)),
            0.,
        );
        m = m.u(
            lit(limb(p, v(0., 1.6, -0.08), v(0., 1.8, -0.14), 0.06, 0.05), rgb(0x1f9fb0), v(0.12, 1.0, 1.35)),
            0.,
        );
        let slit = egg(q.rz(0.), v(0.065, 1.90, -0.325), v(0.045, 0.016, 0.03));
        m.u(lit(slit, rgb(0xaaffff), v(1.0, 4., 5.)), 0.)
    };
    Part {
        name: "golem_c",
        bones: golem_bones(true),
        lo: v(-1.12, -0.04, -0.55),
        hi: v(1.12, 2.28, 0.75),
        cell: 0.016,
        f: Box::new(f),
        paint: Box::new(|p, _, mut q, _| {
            if q.glow.y < 0.1 {
                q.c = q.c * (1. + 0.5 * fbm(p * 7., 3))
            }
            q
        }),
    }
}
/// Hand reaching from the wrist along -z, for x > 0.
fn claws(q: V, w: V, len: f32, thick: f32) -> f32 {
    let mut d = egg(q, w + v(-0.005, -0.005, -0.05), v(0.042, 0.022, 0.06));
    for i in 0..4 {
        let o = i as f32 - 1.5;
        let b = w + v(o * 0.024, 0., -0.09 + o.abs() * 0.008);
        let l = len * (1. - 0.09 * o.abs());
        let k = b + v(o * 0.022, 0.022, -0.42 * l);
        let t = k + v(o * 0.012, -0.022, -0.3 * l);
        let e = t + v(o * 0.002, -0.075, -0.17 * l);
        d = smin(
            d,
            path(q, &[(b, thick * 1.05), (k, thick * 1.15), (t, thick * 0.95), (e, 0.0025)], 0.004),
            0.012,
        )
    }
    let b = w + v(-0.03, -0.01, -0.03);
    smin(
        d,
        path(
            q,
            &[(b, thick * 1.1), (b + v(-0.045, -0.005, -0.05), thick), (b + v(-0.05, -0.045, -0.11), 0.0025)],
            0.004,
        ),
        0.012,
    )
}
/// Cloth around the body: rows are (height, half width, half depth, z offset), top first.
pub fn robe(p: V, rows: &[[f32; 4]], folds: f32, amp: f32, hem: impl Fn(f32) -> f32, thick: f32) -> f32 {
    let y = p.y.clamp(rows[rows.len() - 1][0], rows[0][0]);
    let i = rows.windows(2).position(|w| y >= w[1][0]).unwrap_or(rows.len() - 2);
    let (a, b) = (rows[i], rows[i + 1]);
    let t = ss(0., 1., (a[0] - y) / (a[0] - b[0])) * 0.5 + 0.5 * (a[0] - y) / (a[0] - b[0]);
    let (w, dp, zo) = (mix(a[1], b[1], t), mix(a[2], b[2], t), mix(a[3], b[3], t));
    let q = v(p.x, 0., p.z - zo);
    let ang = q.x.atan2(-q.z);
    let down = (rows[0][0] - y) / (rows[0][0] - rows[rows.len() - 1][0]);
    let sw = noise(v(ang.cos() * 1.5, y * 1.7, ang.sin() * 1.5)) * 2.6;
    let f = ((ang * folds + sw).sin() * 0.6 + 0.4 * (ang * folds * 2. + sw * 1.7 + 1.).sin())
        * amp
        * ss(0.03, 0.75, down);
    let r = 1. + f;
    let e = ((q.x / (w * r)).powi(2) + (q.z / (dp * r)).powi(2)).sqrt();
    let d = (e - 1.) * w.min(dp) * 0.85;
    let shell = if thick > 0. { d.abs() - thick } else { d };
    let cut = hem(ang) - p.y;
    smax(smax(shell, cut * 0.7, 0.01), p.y - rows[0][0], 0.03)
}
pub fn ragged(ang: f32, seed: f32, base: f32, deep: f32) -> f32 {
    let c = v(ang.cos() * 3.2, seed, ang.sin() * 3.2);
    let a = noise(c).max(-0.3) + 0.3;
    let b = noise(c * 3.1);
    base + deep * (a * a * 0.75) + 0.07 * b.abs() + 0.03 * noise(c * 8.)
}
fn shade_a() -> Part {
    let f = |p: V| {
        let q = mx(p);
        let cl = |d, c| s(d, c, 0.95, 0.7).of(CLOTH);
        let (c1, c2) = (rgb(0x332f42), rgb(0x474056));
        let rows = [
            [1.52, 0.10, 0.10, 0.02],
            [1.42, 0.27, 0.15, 0.03],
            [1.15, 0.22, 0.16, 0.02],
            [0.85, 0.24, 0.2, 0.03],
            [0.4, 0.36, 0.32, 0.08],
            [0.0, 0.46, 0.46, 0.16],
        ];
        let mut m = cl(robe(p, &rows, 9., 0.17, |a| ragged(a, 1., 0.06, 0.75), 0.009), c1);
        let inner =
            [[1.5, 0.09, 0.09, 0.02], [1.1, 0.17, 0.12, 0.02], [0.5, 0.22, 0.2, 0.05], [0.1, 0.3, 0.3, 0.12]];
        m = m.u(cl(robe(p, &inner, 6., 0.2, |a| ragged(a, 7., 0.2, 0.6), 0.009), rgb(0x121018)), 0.01);
        // Torn cape over the shoulders.
        let cape = [
            [1.6, 0.12, 0.12, 0.02],
            [1.47, 0.31, 0.19, 0.03],
            [1.25, 0.335, 0.23, 0.04],
            [0.9, 0.38, 0.28, 0.08],
        ];
        m = m.u(
            cl(
                robe(p, &cape, 7., 0.14, |a| ragged(a, 3., 0.98, 0.6) + 0.16 * ss(0.7, 0., a.abs()), 0.009),
                c2,
            ),
            0.012,
        );
        // Hood with a drooping tip.
        let h = p - v(0., 1.70, -0.03);
        let mut hood = egg(h, O, v(0.165, 0.205, 0.195));
        hood = smin(hood, limb(h, v(0., 0.1, 0.06), v(0., 0.13, 0.26), 0.12, 0.03), 0.08);
        hood = smin(hood, limb(h, v(0., -0.12, 0.04), v(0., -0.24, 0.05), 0.13, 0.17), 0.08);
        hood += 0.012 * ((h.y * 26. + h.z * 34. + noise(h * 8.) * 2.).sin()) * ss(-0.12, 0.08, h.z);
        hood = hood.abs() - 0.010;
        hood = smax(hood, -egg(h, v(0., -0.03, -0.2), v(0.112, 0.17, 0.17)), 0.02);
        m = m.u(cl(hood, c2), 0.02);
        let mut sk = skull((p - v(0., 1.70, -0.055)).rx(-0.12));
        sk += 0.0025 * noise(p * 40.);
        m = m.u(s(sk, rgb(0x8d8470), 0.7, 0.3), 0.);
        // Wide sleeves, open at the end.
        let (sh, el, wr) = (v(0.25, 1.42, 0.02), v(0.42, 1.13, -0.06), v(0.30, 1.12, -0.40));
        let mut sl = smin(limb(q, sh, el, 0.085, 0.085), limb(q, el, wr, 0.085, 0.085), 0.05);
        let along = ((q - el).dot(wr - el) / (wr - el).dot(wr - el)).clamp(0., 1.);
        let hang = 0.24 * along * along;
        let dr = v(q.x, q.y + (wr.y - q.y).clamp(0., hang), q.z);
        sl = smin(sl, limb(dr, el, wr, 0.07, 0.07), 0.03);
        sl += 0.012 * (q.z * 42. + q.y * 20. + noise(p * 7.) * 3.).sin();
        let tear = 0.06 * noise(p * 13.) + 0.03 * noise(p * 31.);
        sl = smax(sl, -(limb(dr, el.lerp(wr, 0.45), wr + v(0., 0., -0.2), 0.05, 0.06)), 0.012);
        sl = smax(sl, wr.z - 0.02 + tear - q.z, 0.008);
        m = m.u(cl(sl, c1), 0.03);
        let arm = limb(q, el, wr + v(0., 0.02, -0.05), 0.022, 0.019);
        let hand = smin(arm, claws(q, wr + v(0., 0.02, -0.05), 0.30, 0.0115), 0.012);
        m = m.u(s(hand, rgb(0x9a917d), 0.65, 0.3), 0.);
        m.u(lit(ball(q, v(0.039, 1.679, -0.142), 0.02), rgb(0x300000), v(6., 0.4, 0.3)), 0.)
    };
    let paint = |p: V, _: V, mut q: S, _: f32| {
        if q.glow.x > 1. {
            return q;
        }
        let cloth = q.rough > 0.85;
        q.c = q.c * (1. + 0.6 * fbm(p * 8., 3));
        if cloth {
            q.c = q.c.lerp(rgb(0x3d3128), 0.65 * ss(0.6, 0.1, p.y + 0.15 * noise(p * 6.)));
            q.c = q.c * (0.92 + 0.16 * (p.y * 420.).sin() * 0.5)
        } else {
            q.c = q.c.lerp(rgb(0x3a2f22), ss(0.05, 0.5, noise(p * 22.)) * 0.55)
        }
        q
    };
    Part {
        name: "shade_a",
        bones: shade_bones(false),
        lo: v(-0.68, 0.02, -0.92),
        hi: v(0.68, 2.0, 0.72),
        cell: 0.011,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}
fn shade_c() -> Part {
    let f = |p: V| {
        let q = mx(p);
        let fur = rgb(0x14161d);
        let rows = [
            [1.66, 0.09, 0.09, 0.02],
            [1.5, 0.29, 0.21, 0.07],
            [1.2, 0.27, 0.22, 0.06],
            [0.85, 0.2, 0.19, 0.04],
            [0.4, 0.25, 0.25, 0.1],
            [0., 0.36, 0.38, 0.22],
        ];
        let mut d = robe(p, &rows, 8., 0.16, |a| ragged(a, 5., 0.05, 0.95), 0.);
        // Shaggy mane over shoulders and chest.
        let mane = [
            [1.72, 0.10, 0.11, 0.0],
            [1.52, 0.35, 0.26, 0.05],
            [1.25, 0.36, 0.28, 0.05],
            [0.95, 0.3, 0.24, 0.04],
        ];
        d = smin(
            d,
            robe(p, &mane, 13., 0.1, |a| ragged(a, 9., 1.02, 0.35) + 0.1 * (a * 11.).sin().abs(), 0.),
            0.03,
        );
        if d.abs() < 0.07 {
            let a = p.x.atan2(-p.z);
            d += 0.022 * noise(v(a * 9., p.y * 4. + 0.6 * noise(p * 6.), 2.)) * ss(0., 0.12, 1.72 - p.y)
                + 0.010 * noise(v(a * 26., p.y * 7., 5.))
        }
        let mut m = s(d, fur, 0.9, 1.1);
        // Arms, too long.
        let (sh, el, wr) = (v(0.30, 1.42, 0.02), v(0.47, 1.02, 0.04), v(0.42, 0.78, -0.27));
        let mut a = path(
            q,
            &[(sh, 0.075), (sh.lerp(el, 0.45), 0.055), (el, 0.035), (el.lerp(wr, 0.4), 0.04), (wr, 0.022)],
            0.04,
        );
        a += 0.004 * noise(p * v(30., 10., 30.));
        a = smin(a, claws(q.rx(0.) + v(0., 0., 0.), wr, 0.34, 0.0125), 0.02);
        m = m.u(s(a, rgb(0x1b1d26), 0.7, 0.6), 0.03);
        // Stag skull.
        let k = (q - v(0., 1.77, -0.13)).rx(0.55) * (1. / 1.3);
        let mut sk = egg(k, v(0., 0.01, 0.02), v(0.092, 0.085, 0.12));
        sk = smin(sk, limb(k, v(0., -0.008, -0.06), v(0., -0.03, -0.33), 0.072, 0.036), 0.04);
        sk = smin(sk, limb(k, v(0.028, -0.042, -0.1), v(0.022, -0.05, -0.36), 0.03, 0.02), 0.02);
        sk = smin(sk, egg(k, v(0.075, 0.0, -0.06), v(0.03, 0.032, 0.05)), 0.02);
        sk = smin(sk, limb(k, v(0.06, -0.075, 0.), v(0.014, -0.1, -0.29), 0.018, 0.013), 0.012);
        sk = smax(sk, -egg(k, v(0.082, 0.002, -0.085), v(0.034, 0.03, 0.038)), 0.008);
        sk = smax(sk, -limb(k, v(0.012, 0.012, -0.33), v(0.012, 0.02, -0.40), 0.01, 0.02), 0.008);
        sk = smax(sk, -limb(k, v(0.062, -0.035, -0.13), v(0.045, -0.045, -0.24), 0.008, 0.006), 0.006);
        sk += 0.0025 * (k.z * 230.).sin() * ss(0.012, 0., (k.y + 0.066).abs()) * ss(-0.1, -0.14, k.z)
            + 0.003 * noise(p * 35.);
        sk *= 1.3;
        let bone = rgb(0xc9bfa5);
        m = m.u(s(sk, bone, 0.6, 0.35), 0.006);
        // Antlers.
        let wob = v(noise(p * 9.), noise(p * 9. + v(5., 0., 0.)), noise(p * 9. + v(0., 5., 0.))) * 0.012;
        let g = q + wob;
        let b = [
            (v(0.05, 1.82, -0.03), 0.027),
            (v(0.15, 1.93, 0.05), 0.024),
            (v(0.30, 2.03, 0.09), 0.021),
            (v(0.42, 2.18, 0.05), 0.017),
            (v(0.45, 2.36, -0.03), 0.012),
            (v(0.41, 2.5, -0.1), 0.004),
        ];
        let mut an = path(g, &b, 0.02);
        for (f, m1, t) in [
            (b[1].0, v(0.15, 1.99, -0.09), v(0.12, 2.12, -0.17)),
            (b[2].0, v(0.27, 2.17, 0.0), v(0.22, 2.31, -0.05)),
            (b[3].0, v(0.36, 2.29, 0.06), v(0.29, 2.42, 0.05)),
            (b[3].0, v(0.53, 2.23, 0.04), v(0.6, 2.35, 0.0)),
            (b[4].0, v(0.51, 2.43, -0.05), v(0.53, 2.52, -0.08)),
        ] {
            an = smin(an, path(g, &[(f, 0.016), (m1, 0.012), (t, 0.003)], 0.015), 0.016)
        }
        an += 0.002 * noise(p * v(60., 18., 60.));
        m = m.u(s(an, rgb(0x8f826a), 0.7, 0.7), 0.012);
        m.u(lit(ball(k, v(0.066, 0.002, -0.083), 0.017) * 1.3, rgb(0x0a3030), v(0.4, 4.5, 3.8)), 0.)
    };
    let paint = |p: V, _: V, mut q: S, _: f32| {
        if q.glow.y > 1. {
            return q;
        }
        let bone = q.c.x > 0.12;
        if bone {
            q.c = q.c * (1. + 0.5 * fbm(p * 14., 3));
            q.c = q.c.lerp(rgb(0x4a3c28), 0.6 * ss(0.1, 0.6, noise(p * 18.)));
            return q;
        }
        // Light runs through the shaggy coat and gathers below, where the body dissolves.
        let e = cracks(p * v(5., 2.2, 5.) + v(noise(p * 4.), 0., noise(p * 4. + v(7., 0., 0.))) * 0.5);
        let vein = (1. - ss(0., 0.06, e)) * ss(1.5, 0.6, p.y);
        let low = ss(0.6, 0.05, p.y);
        q.glow = v(0.05, 1.1, 0.95) * (vein * (0.5 + 1.6 * low)) + v(0.02, 0.32, 0.30) * low;
        q.alpha = mix(0.12, 1., ss(0.05, 0.55, p.y + 0.12 * noise(p * 7.)));
        q
    };
    Part {
        name: "shade_c",
        bones: shade_bones(true),
        lo: v(-0.75, 0.02, -0.95),
        hi: v(0.75, 2.6, 0.78),
        cell: 0.0125,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}
/// Nearest cell centre: distance and a random number of that cell.
fn cells(p: V) -> (f32, f32) {
    let f = v(p.x.floor(), p.y.floor(), p.z.floor());
    let mut b = (9f32, 0.);
    for i in -1..2 {
        for j in -1..2 {
            for k in -1..2 {
                let (x, y, z) = (f.x as i32 + i, f.y as i32 + j, f.z as i32 + k);
                let c = v(
                    x as f32 + hash(x, y, z, 11),
                    y as f32 + hash(x, y, z, 12),
                    z as f32 + hash(x, y, z, 13),
                );
                let d = (c - p).len();
                if d < b.0 {
                    b = (d, hash(x, y, z, 14))
                }
            }
        }
    }
    b
}
fn wob(p: V, f: f32, a: f32) -> V {
    p + v(noise(p * f), noise(p * f + v(5., 1., 0.)), noise(p * f + v(0., 5., 2.))) * a
}
fn toad(g: bool) -> Part {
    let skin = if g { rgb(0x1a2233) } else { rgb(0x5a5636) };
    let pale = if g { rgb(0x2c3f5c) } else { rgb(0x9a8d66) };
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p.rx(0.), v(0., 0.37, 0.10), v(0.38, 0.29, 0.44));
        d = smin(d, egg(p, v(0., 0.44, -0.28), v(0.34, 0.19, 0.27)), 0.10);
        d = smin(d, egg(p, v(0., 0.27, -0.30), v(0.29, 0.17, 0.23)), 0.05);
        d = smin(d, limb(q, v(0.10, 0.62, 0.05), v(0.13, 0.50, 0.42), 0.07, 0.06), 0.08);
        // Hind legs folded beside the body.
        d = smin(d, limb(q, v(0.30, 0.28, 0.34), v(0.50, 0.34, 0.02), 0.15, 0.10), 0.06);
        d = smin(d, limb(q, v(0.51, 0.32, 0.03), v(0.47, 0.09, 0.34), 0.085, 0.05), 0.03);
        d = smin(d, limb(q, v(0.47, 0.07, 0.34), v(0.56, 0.045, 0.06), 0.05, 0.045), 0.03);
        for (x, z) in [(0.44, -0.13), (0.57, -0.17), (0.70, -0.10)] {
            d = smin(
                d,
                path(
                    q,
                    &[
                        (v(0.56, 0.045, 0.06), 0.035),
                        (v(x, 0.045, z), 0.022),
                        (v(x * 1.02, 0.022, z - 0.05), 0.03),
                    ],
                    0.02,
                ),
                0.03,
            )
        }
        // Front legs, elbows out.
        d = smin(
            d,
            path(
                q,
                &[(v(0.27, 0.32, -0.2), 0.10), (v(0.43, 0.23, -0.24), 0.072), (v(0.40, 0.06, -0.42), 0.05)],
                0.03,
            ),
            0.06,
        );
        for (x, z) in [(0.30, -0.55), (0.40, -0.60), (0.51, -0.54)] {
            d = smin(
                d,
                path(
                    q,
                    &[(v(0.40, 0.05, -0.42), 0.035), (v(x, 0.035, z), 0.021), (v(x, 0.022, z - 0.03), 0.028)],
                    0.02,
                ),
                0.025,
            )
        }
        // Wide mouth.
        let my = 0.375 + 0.45 * q.x * q.x;
        let cut = ((p.y - my).abs() - 0.012).max(p.z + 0.16);
        d = smax(d, -cut.max(q.x - 0.33), 0.02);
        d = smin(d, limb(q, v(0., my + 0.025, -0.53), v(0.02, my + 0.025, -0.53), 0.012, 0.012), 0.03);
        // Eyes under heavy lids.
        let ec = v(0.205, 0.615, -0.30);
        d = smin(d, ball(q, ec, 0.10), 0.05);
        if d.abs() < 0.08 {
            let (c, r) = cells(wob(p, 5., 0.05) * 7.5);
            let up = ss(0.18, 0.42, p.y);
            d -= 0.036 * up * (0.4 + r) * (1. - ss(0.12, 0.42, c));
            let (c2, _) = cells(p * 19.);
            d -= 0.007 * (1. - ss(0.1, 0.5, c2));
            d += 0.012 * fbm(p * 6., 3)
        }
        let mut m = s(d, skin, 0.42, 0.5);
        m.d = smax(m.d, -ball(q, ec + v(0.03, 0.0, -0.075), 0.075), 0.012);
        let mut e = lit(
            ball(q, ec + v(0.018, -0.004, -0.032), 0.074),
            if g { rgb(0x0c5c66) } else { rgb(0xb8720e) },
            if g { v(0.04, 0.6, 0.7) } else { v(0.55, 0.22, 0.02) },
        );
        e.rough = 0.06;
        m = m.u(e, 0.);
        let mut pu = lit(egg(q, ec + v(0.032, -0.004, -0.100), v(0.036, 0.013, 0.012)), rgb(0x050303), O);
        pu.rough = 0.05;
        m = m.u(pu, 0.);
        for i in 0..6 {
            let x = 0.03 + i as f32 * 0.05;
            let y = 0.375 + 0.45 * x * x;
            let z = -0.545 + 0.95 * x * x;
            let h = 0.045 + 0.03 * hash(i, 0, 0, 5);
            m = m.u(
                s(
                    limb(q, v(x, y - 0.02, z + 0.015), v(x, y - 0.02 + h, z - 0.012), 0.013, 0.002),
                    rgb(0xc8bb95),
                    0.5,
                    0.2,
                ),
                0.004,
            )
        }
        if !g {
            for (a, h, r) in [
                (v(0.17, 0.66, 0.22), 0.07, 0.05),
                (v(0.10, 0.66, 0.31), 0.05, 0.035),
                (v(-0.2, 0.62, 0.2), 0.05, 0.04),
            ] {
                m = m.u(mushroom(p, a, h, r, rgb(0x8a6a48), O), 0.01)
            }
        } else {
            for (a, h, r) in [
                (v(0.17, 0.66, 0.22), 0.09, 0.06),
                (v(0.08, 0.66, 0.33), 0.06, 0.04),
                (v(-0.2, 0.62, 0.2), 0.07, 0.05),
            ] {
                m = m.u(mushroom(p, a, h, r, rgb(0x2a90a8), v(0.05, 0.5, 0.6)), 0.01)
            }
        }
        m
    };
    let paint = move |p: V, n: V, mut q: S, ao: f32| {
        if q.glow.x > 0.09 || q.rough < 0.2 || q.c.x > 0.35 || (q.glow.y > 0.2) {
            return q;
        }
        let belly = ss(0.1, -0.7, n.y) + ss(0.36, 0.28, p.y) * ss(-0.1, -0.35, p.z);
        q.c = q.c.lerp(pale, belly.min(1.) * 0.8);
        q.c = q.c * (1. + 0.8 * fbm(p * 7., 3));
        let (c, r) = cells(wob(p, 5., 0.05) * 7.5);
        let up = ss(0.18, 0.42, p.y);
        let wart = up * (1. - ss(0.10, 0.34, c)) * ss(0.2, 0.5, r);
        if g {
            q.glow = v(0.05, 0.85, 1.05) * (wart * 1.1)
                + v(0.16, 0.03, 0.30)
                    * (ss(0.36, 0.24, p.y) * ss(-0.2, -0.42, p.z) * ss(0.27, 0.17, p.x.abs()));
            let e = cracks(p * 6.);
            q.glow = q.glow + v(0.02, 0.25, 0.35) * ((1. - ss(0., 0.07, e)) * 0.5)
        } else {
            q.c = q.c.lerp(rgb(0x86502a), wart * 0.7);
            let moss = ss(0.55, 0.8, n.y + fbm(p * 8., 3) * 0.8) * up * (1. - wart);
            q.c = q.c.lerp(rgb(0x3f5222), moss * 0.85);
            q.rough += 0.4 * moss;
            q.bump += moss
        }
        q.c = q.c * (0.6 + 0.4 * ao);
        q
    };
    Part {
        name: if g { "toad_c" } else { "toad_a" },
        bones: toad_bones(),
        lo: v(-0.85, -0.02, -0.75),
        hi: v(0.85, 0.92, 0.65),
        cell: 0.0125,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}
fn crawler(g: bool) -> Part {
    let bark = if g { rgb(0x15161c) } else { rgb(0x76593f) };
    let f = move |p: V| {
        let w = wob(p, 6., 0.035);
        let q = mx(w);
        let c = v(0., 0.52, 0.02);
        let mut d = egg(w, c, v(0.23, 0.19, 0.24));
        // Roots wound around the core.
        for i in 0..7 {
            let a = i as f32 * 0.9;
            let u = (w - c).ry(a).rx(0.5 + 0.35 * i as f32);
            let r = 0.215 + 0.02 * (i % 3) as f32;
            let ring = ((v(u.x, 0., u.z).len() - r).powi(2) + u.y * u.y).sqrt() - 0.042
                + 0.012 * (a * 3. + u.x * 9.).sin();
            d = smin(d, ring, 0.02)
        }
        // Legs: up to a knee, then down; ends split.
        for (i, (hx, hz, kx, kz, fx, fz)) in [
            (0.15, -0.12, 0.42, -0.36, 0.52, -0.66),
            (0.2, 0.03, 0.56, 0.0, 0.80, -0.06),
            (0.15, 0.16, 0.44, 0.36, 0.60, 0.62),
        ]
        .into_iter()
        .enumerate()
        {
            let s1 = if p.x < 0. { i as f32 * 0.03 + 0.03 } else { 0. };
            let (k, e) = (v(kx, 0.70 + s1, kz), v(fx, 0.02, fz + s1));
            let m1 = k.lerp(e, 0.55) + v(0.04, 0.03, 0.);
            d = smin(
                d,
                path(
                    q,
                    &[
                        (v(hx, 0.5, hz), 0.062),
                        (k.lerp(v(hx, 0.5, hz), 0.4) + v(0., 0.05, 0.), 0.046),
                        (k, 0.044),
                        (m1, 0.032),
                        (e, 0.010),
                    ],
                    0.03,
                ),
                0.04,
            );
            d = smin(
                d,
                path(
                    q,
                    &[
                        (m1, 0.024),
                        (m1.lerp(e, 0.6) + v(0.07, 0.02, 0.05), 0.015),
                        (e + v(0.12, 0.0, 0.06), 0.005),
                    ],
                    0.01,
                ),
                0.015,
            );
            d = smin(
                d,
                path(
                    q,
                    &[(k, 0.026), (k + v(0.05, 0.10, 0.02), 0.013), (k + v(0.04, 0.17, 0.05), 0.003)],
                    0.01,
                ),
                0.02,
            )
        }
        // Broken branches on top.
        for (a, b, e) in [
            (v(0.10, 0.68, 0.05), v(0.16, 0.84, 0.10), v(0.27, 0.93, 0.08)),
            (v(-0.08, 0.70, 0.0), v(-0.12, 0.90, 0.04), v(-0.08, 1.03, 0.10)),
            (v(-0.12, 0.88, 0.04), v(-0.20, 0.95, 0.0), v(-0.26, 1.02, 0.02)),
            (v(0.0, 0.70, 0.12), v(0.02, 0.82, 0.22), v(0.05, 0.9, 0.33)),
        ] {
            d = smin(d, path(w, &[(a, 0.034), (b, 0.020), (e, 0.005)], 0.01), 0.025)
        }
        // A hollow in front, with splinters around it.
        let h = v(0., 0.52, -0.27);
        d = smax(d, -egg(p, h, v(0.135, 0.12, 0.15)), 0.02);
        for i in 0..13 {
            let a = i as f32 * 0.4833;
            let (s1, c1) = a.sin_cos();
            let b = h + v(s1 * 0.15, c1 * 0.135, 0.035);
            let l = 0.30 + 0.25 * hash(i, 0, 0, 3);
            d = smin(
                d,
                limb(p, b, h + v(s1 * 0.15 * (1. - l), c1 * 0.135 * (1. - l), -0.05), 0.019, 0.002),
                0.01,
            )
        }
        if d.abs() < 0.05 {
            let a = noise(p * v(9., 9., 9.)) * 4.;
            d += 0.006 * ((p.x + p.z) * 85. + p.y * 40. + a).sin() + 0.008 * noise(p * 22.)
        }
        let mut m = s(d, bark, 0.9, 0.9);
        let mut e = lit(
            ball(p, v(0., 0.52, -0.235), 0.082),
            if g { rgb(0x0d5a55) } else { rgb(0xc8a13a) },
            if g { v(0.05, 0.9, 0.78) } else { v(1.0, 0.5, 0.06) },
        );
        e.rough = 0.05;
        m = m.u(e, 0.);
        let mut pu = lit(egg(p, v(0., 0.52, -0.313), v(0.013, 0.045, 0.012)), rgb(0x040202), O);
        pu.rough = 0.05;
        m = m.u(pu, 0.);
        let (cap, gl) = if g { (rgb(0x2aa58e), v(0.05, 0.65, 0.52)) } else { (rgb(0xb9a27a), O) };
        for (a, h, r) in [
            (v(0.19, 0.66, -0.05), 0.06, 0.05),
            (v(0.23, 0.61, 0.04), 0.05, 0.038),
            (v(-0.17, 0.67, 0.10), 0.07, 0.055),
            (v(-0.21, 0.63, 0.0), 0.045, 0.035),
        ] {
            m = m.u(mushroom(p, a, h, r, cap, gl), 0.01)
        }
        m
    };
    let paint = move |p: V, n: V, mut q: S, ao: f32| {
        if q.rough < 0.6 || q.glow.y > 0.3 {
            return q;
        }
        q.c = q.c * (1. + 0.9 * fbm(p * 9., 3));
        let e = cracks(p * v(7., 3.5, 7.) + v(noise(p * 6.), noise(p * 6. + v(3., 0., 0.)), 0.) * 0.5);
        if g {
            q.rough = 0.55;
            q.glow = v(0.03, 0.85, 0.68) * ((1. - ss(0., 0.075, e)) * ss(-0.35, 0.2, noise(p * 3.5) + 0.15))
        } else {
            let moss = ss(0.4, 0.75, n.y + fbm(p * 8., 3) * 0.8) * ss(0.3, 0.5, p.y);
            q.c = q.c.lerp(rgb(0x4d6326), moss * 0.9);
            q.bump += moss * 0.8;
            q.c = q.c * (0.55 + 0.45 * ss(0., 0.12, e))
        }
        q.c = q.c * (0.7 + 0.3 * ao);
        q
    };
    Part {
        name: if g { "crawler_c" } else { "crawler_a" },
        bones: crawler_bones(),
        lo: v(-1.05, -0.03, -0.85),
        hi: v(1.05, 1.12, 0.85),
        cell: 0.0125,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}
fn crab(g: bool) -> Part {
    let shell = if g { rgb(0x171722) } else { rgb(0x4a2a22) };
    let bone = if g { rgb(0x3b3f50) } else { rgb(0xb9ab88) };
    let f = move |p: V| {
        let q = mx(p);
        // Horned beast skull worn like a snail's house.
        let k = (q - v(0., 0.50, 0.02)).rx(0.16);
        let mut d = egg(k, v(0., 0.03, 0.08), v(0.25, 0.20, 0.27));
        d = smin(d, limb(k, v(0., -0.01, -0.10), v(0., -0.08, -0.50), 0.17, 0.085), 0.08);
        d = smin(d, limb(k, v(0.07, -0.10, -0.15), v(0.055, -0.13, -0.52), 0.07, 0.045), 0.04);
        d = smin(d, egg(k, v(0.20, -0.02, -0.12), v(0.08, 0.075, 0.13)), 0.04);
        d = smin(d, limb(k, v(0.06, 0.12, -0.15), v(0.21, 0.09, -0.10), 0.045, 0.04), 0.05);
        d = smax(d, -egg(k, v(0.175, 0.02, -0.215), v(0.075, 0.065, 0.085)), 0.02);
        d = smax(d, -limb(k, v(0.03, 0.0, -0.50), v(0.03, -0.02, -0.62), 0.022, 0.036), 0.015);
        d = smax(d, -(k.y + 0.15), 0.02);
        d += 0.008 * ss(0.02, 0., (k.x).abs()) * ss(0., 0.1, k.y);
        for i in 0..5 {
            let z = -0.24 - i as f32 * 0.062;
            d = smin(
                d,
                limb(k, v(0.085, -0.13, z), v(0.082, -0.205 + 0.012 * i as f32, z - 0.012), 0.022, 0.009),
                0.008,
            )
        }
        let horn = [
            (v(0.17, 0.14, 0.06), 0.075),
            (v(0.34, 0.20, 0.12), 0.062),
            (v(0.47, 0.15, 0.02), 0.048),
            (v(0.50, 0.08, -0.16), 0.030),
            (v(0.45, 0.07, -0.31), 0.006),
        ];
        let mut hn = path(k, &horn, 0.05);
        hn += 0.006 * ((k.x * 1.1 - k.z).mul_add(75., 0.) + noise(k * 9.) * 2.).sin();
        if d.abs() < 0.05 {
            d += 0.012 * fbm(p * 7., 3);
            let e = cracks(p * 4.5 + v(noise(p * 6.), noise(p * 6. + v(4., 0., 0.)), 0.) * 0.5);
            d += 0.010 * (1. - ss(0., 0.05, e))
        }
        let mut m =
            s(d, bone, 0.7, 0.45).u(s(hn, if g { rgb(0x20222e) } else { rgb(0x574a3a) }, 0.6, 0.6), 0.02);
        // Crab beneath.
        let mut b = egg(p, v(0., 0.32, 0.08), v(0.27, 0.12, 0.28));
        for (i, (kx, kz, fx, fz)) in
            [(0.60, -0.10, 0.78, -0.22), (0.64, 0.16, 0.86, 0.20), (0.54, 0.40, 0.70, 0.60)]
                .into_iter()
                .enumerate()
        {
            let i = i as f32;
            let o = if p.x < 0. { 0.04 * i - 0.03 } else { 0. };
            let a = v(0.2, 0.32, 0.0 + 0.11 * i);
            let kn = v(kx, 0.44 + o, kz);
            let j = v(mix(kx, fx, 0.65) + 0.03, 0.22, mix(kz, fz, 0.6));
            let e = v(fx, 0.0, fz + o);
            b = smin(b, limb(q, a, kn, 0.045, 0.052), 0.02);
            b = smin(b, limb(q, kn, j, 0.048, 0.034), 0.006);
            b = smin(b, limb(q, j, e, 0.036, 0.004), 0.006);
            b = smin(b, limb(q, kn, kn + v(0.03, 0.08, 0.), 0.02, 0.002), 0.01)
        }
        // Claws; the right one is bigger.
        let z = if p.x < 0. { 1.25 } else { 1. };
        let e = v(0.46, 0.26, -0.36);
        b = smin(b, limb(q, v(0.2, 0.3, -0.1), e, 0.05, 0.05), 0.02);
        let h = (q - v(0.43, 0.24, -0.44)).ry(0.25) * (1. / z);
        let mut cl = egg(h, v(0., 0., 0.), v(0.085, 0.075, 0.14));
        cl = smin(
            cl,
            path(
                h,
                &[(v(0.05, 0.0, -0.08), 0.045), (v(0.075, 0.0, -0.2), 0.034), (v(0.02, 0.0, -0.31), 0.004)],
                0.02,
            ),
            0.02,
        );
        cl = smin(
            cl,
            path(
                h,
                &[
                    (v(-0.04, 0.0, -0.08), 0.036),
                    (v(-0.07, 0.0, -0.18), 0.024),
                    (v(-0.015, 0.0, -0.28), 0.003),
                ],
                0.02,
            ),
            0.015,
        );
        b = smin(b, cl * z, 0.012);
        if b.abs() < 0.04 {
            let (c, _) = cells(p * 17.);
            b -= 0.007 * (1. - ss(0.1, 0.5, c))
        }
        m = m.u(s(b, shell, 0.32, 0.35), 0.004);
        let eye = lit(
            ball(k, v(0.158, 0.015, -0.215), 0.026),
            rgb(0x301000),
            if g { v(0.8, 3.6, 4.4) } else { v(4.2, 1.3, 0.15) },
        );
        m.u(eye, 0.)
    };
    let paint = move |p: V, n: V, mut q: S, ao: f32| {
        if q.glow.y > 1. {
            return q;
        }
        let chitin = q.rough < 0.45;
        q.c = q.c * (1. + 0.7 * fbm(p * 9., 3));
        let e = cracks(p * 4.5 + v(noise(p * 6.), noise(p * 6. + v(4., 0., 0.)), 0.) * 0.5);
        let c = 1. - ss(0., 0.05, e);
        if chitin {
            let low = ss(0.25, 0., p.y);
            if g {
                q.glow = v(0.04, 0.55, 0.8) * (low * 0.7) + v(0.03, 0.4, 0.6) * (c * 0.8)
            } else {
                q.c = q.c.lerp(rgb(0x8c4a30), 0.5 * ss(0.1, 0.6, noise(p * 10.)));
                q.c = q.c.lerp(rgb(0x1c1210), low * 0.7)
            }
        } else if g {
            q.glow = v(0.05, 0.75, 1.0) * (c * 1.1)
        } else {
            q.c = q.c * (1. - 0.55 * c);
            q.c = q.c.lerp(rgb(0x5a4628), 0.55 * ss(0., 0.5, noise(p * 8.)));
            let moss = ss(0.65, 0.9, n.y + fbm(p * 8., 3) * 0.8) * ss(0.45, 0.6, p.y);
            q.c = q.c.lerp(rgb(0x46562a), moss * 0.3);
            q.bump += moss
        }
        q.c = q.c * (0.4 + 0.6 * ao);
        q
    };
    Part {
        name: if g { "crab_c" } else { "crab_a" },
        bones: crab_bones(),
        lo: v(-1.0, -0.02, -1.05),
        hi: v(1.0, 0.95, 0.72),
        cell: 0.0125,
        f: Box::new(f),
        paint: Box::new(paint),
    }
}

fn bone(parent: i8, pivot: V, segments: &[(V, V, f32)]) -> Bone {
    Bone { parent, pivot, segments: segments.to_vec() }
}
/// The same bone on both sides; `parent` is the one of the first (x > 0) if it is a pair too.
fn pair(all: &mut Vec<Bone>, parent: i8, paired: bool, pivot: V, segments: &[(V, V, f32)]) {
    let m = |p: V| v(-p.x, p.y, p.z);
    all.push(bone(parent, pivot, segments));
    let other: Vec<_> = segments.iter().map(|&(a, b, r)| (m(a), m(b), r)).collect();
    all.push(bone(parent + paired as i8, m(pivot), &other));
}
/// Body, head, arms, forearms, legs, feet.
fn golem_bones(strong: bool) -> Vec<Bone> {
    let head = if strong {
        (v(0., 1.72, -0.12), v(0., 1.95, -0.2), 0.16)
    } else {
        (v(0., 1.56, -0.42), v(0., 1.65, -0.6), 0.2)
    };
    let mut b = vec![
        bone(
            -1,
            v(0., 0.8, 0.02),
            &[
                (v(0., 0.8, 0.), v(0., 1.4, 0.), 0.36),
                (v(-0.3, 1.5, 0.1), v(0.3, 1.5, 0.1), 0.2),
                (v(0., 1.6, 0.25), v(0.2, 2.1, 0.4), 0.05),
            ],
        ),
        bone(0, head.0, &[head]),
    ];
    pair(
        &mut b,
        0,
        false,
        v(0.56, 1.5, 0.),
        &[(v(0.64, 1.6, 0.), v(0.74, 1.15, -0.02), 0.2), (v(0.68, 1.8, 0.05), v(0.88, 2.05, 0.1), 0.06)],
    );
    pair(&mut b, 2, true, v(0.76, 1.03, -0.05), &[(v(0.8, 0.85, -0.12), v(0.8, 0.3, -0.3), 0.2)]);
    pair(&mut b, 0, false, v(0.22, 0.72, 0.02), &[(v(0.25, 0.62, 0.), v(0.27, 0.5, 0.), 0.17)]);
    pair(&mut b, 6, true, v(0.28, 0.42, 0.), &[(v(0.3, 0.3, -0.02), v(0.31, 0.08, -0.1), 0.17)]);
    b
}
/// Body, head, arms, forearms, skirt, hem.
fn shade_bones(strong: bool) -> Vec<Bone> {
    let (elbow, hand) = if strong {
        (v(0.47, 1.02, 0.04), v(0.42, 0.76, -0.6))
    } else {
        (v(0.42, 1.13, -0.06), v(0.3, 1.12, -0.7))
    };
    let mut b = vec![
        bone(-1, v(0., 0.95, 0.02), &[(v(0., 0.98, 0.02), v(0., 1.42, 0.02), 0.22)]),
        bone(
            0,
            v(0., 1.52, 0.),
            &[(v(0., 1.62, -0.02), v(0., if strong { 2.4 } else { 1.78 }, -0.04), 0.17)],
        ),
    ];
    pair(&mut b, 0, false, v(0.27, 1.42, 0.02), &[(v(0.3, 1.36, 0.02), elbow, 0.07)]);
    pair(&mut b, 2, true, elbow, &[(elbow, hand, 0.07)]);
    b.push(bone(0, v(0., 0.9, 0.03), &[(v(0., 0.75, 0.04), v(0., 0.5, 0.06), 0.28)]));
    b.push(bone(6, v(0., 0.48, 0.07), &[(v(0., 0.3, 0.1), v(0., 0.02, 0.16), 0.36)]));
    b
}
/// Body, upper head, jaw, front legs, thighs, hind feet.
fn toad_bones() -> Vec<Bone> {
    let mut b = vec![
        bone(-1, v(0., 0.3, 0.15), &[(v(0., 0.38, 0.35), v(0., 0.42, 0.05), 0.3)]),
        bone(0, v(0., 0.42, -0.06), &[(v(-0.14, 0.55, -0.32), v(0.14, 0.55, -0.32), 0.13)]),
        bone(0, v(0., 0.38, -0.08), &[(v(-0.1, 0.25, -0.33), v(0.1, 0.25, -0.33), 0.13)]),
    ];
    pair(&mut b, 0, false, v(0.28, 0.33, -0.2), &[(v(0.42, 0.23, -0.24), v(0.4, 0.04, -0.45), 0.07)]);
    pair(&mut b, 0, false, v(0.27, 0.3, 0.36), &[(v(0.38, 0.3, 0.25), v(0.5, 0.34, 0.05), 0.1)]);
    pair(&mut b, 5, true, v(0.51, 0.31, 0.05), &[(v(0.49, 0.12, 0.3), v(0.57, 0.04, -0.1), 0.05)]);
    b
}
/// Body, six upper legs, six lower legs.
fn crawler_bones() -> Vec<Bone> {
    let legs = [
        (v(0.15, 0.5, -0.12), v(0.42, 0.71, -0.36), v(0.52, 0.02, -0.66)),
        (v(0.2, 0.5, 0.03), v(0.56, 0.73, 0.), v(0.8, 0.02, -0.06)),
        (v(0.15, 0.5, 0.16), v(0.44, 0.75, 0.36), v(0.6, 0.02, 0.62)),
    ];
    let mut b = vec![bone(-1, v(0., 0.52, 0.02), &[(v(0., 0.5, -0.05), v(0., 0.6, 0.08), 0.23)])];
    for (hip, knee, _) in legs {
        pair(&mut b, 0, false, hip, &[(hip.lerp(knee, 0.45), knee + v(0.03, 0.1, 0.02), 0.045)])
    }
    for (i, (_, knee, foot)) in legs.into_iter().enumerate() {
        pair(&mut b, 1 + 2 * i as i8, true, knee, &[(knee.lerp(foot, 0.1), foot, 0.04)])
    }
    b
}
/// Body with skull, claws, six upper legs, six lower legs.
fn crab_bones() -> Vec<Bone> {
    let mut b = vec![bone(
        -1,
        v(0., 0.35, 0.05),
        &[
            (v(0., 0.48, 0.12), v(0., 0.42, -0.4), 0.24),
            (v(0.2, 0.66, 0.06), v(0.47, 0.66, 0.02), 0.07),
            (v(-0.2, 0.66, 0.06), v(-0.47, 0.66, 0.02), 0.07),
            (v(0.47, 0.66, 0.02), v(0.45, 0.56, -0.3), 0.06),
            (v(-0.47, 0.66, 0.02), v(-0.45, 0.56, -0.3), 0.06),
        ],
    )];
    pair(
        &mut b,
        0,
        false,
        v(0.22, 0.3, -0.12),
        &[
            (v(0.28, 0.29, -0.18), v(0.45, 0.25, -0.38), 0.05),
            (v(0.44, 0.25, -0.4), v(0.4, 0.24, -0.72), 0.08),
        ],
    );
    let legs = [
        (v(0.6, 0.44, -0.1), v(0.78, 0., -0.22)),
        (v(0.64, 0.44, 0.16), v(0.86, 0., 0.2)),
        (v(0.54, 0.44, 0.4), v(0.7, 0., 0.6)),
    ];
    for (i, (knee, _)) in legs.into_iter().enumerate() {
        let hip = v(0.22, 0.32, 0.11 * i as f32);
        pair(&mut b, 0, false, hip, &[(hip.lerp(knee, 0.25), knee, 0.05)])
    }
    for (i, (knee, foot)) in legs.into_iter().enumerate() {
        pair(&mut b, 3 + 2 * i as i8, true, knee, &[(knee.lerp(foot, 0.12), foot, 0.035)])
    }
    b
}
