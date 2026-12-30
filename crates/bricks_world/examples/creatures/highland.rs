//! Animals of the lands above home. The same twelve bones as in `animals.rs`.

use crate::animals::*;
use crate::forms::mx;
use crate::mesh::Part;
use crate::sdf::*;

type Model = Vec<(Part, usize)>;

/// A box of the space around the animal, and the width of the grid in it.
struct Room {
    lo: V,
    hi: V,
    cell: f32,
}

fn body(
    name: &'static str,
    limbs: Limbs,
    room: Room,
    f: impl Fn(V) -> S + Sync + 'static,
    paint: impl Fn(V, V, S, f32) -> S + Sync + 'static,
) -> Part {
    let Room { lo, hi, cell } = room;
    // Hollows are darker everywhere.
    let shade = move |p: V, n: V, m: S, open: f32| {
        let mut m = paint(p, n, m, open);
        m.c = m.c * mix(0.78, 1., open);
        m
    };
    Part { name, bones: limbs.bones(), lo, hi, cell, f: Box::new(f), paint: Box::new(shade) }
}

/// A leg with a paw that points forward.
fn leg(q: V, [top, knee, foot]: [V; 3], [a, b, c]: [f32; 3], toe: f32) -> f32 {
    let paw = v(foot.x, foot.y, foot.z - toe);
    path(q, &[(top, a), (knee, b), (foot, c), (paw, c * 0.92)], 0.02)
}

fn red_panda() -> Model {
    let (red, dark, white) = (rgb(0xb84f22), rgb(0x2b1612), rgb(0xfbf1e2));
    let frame = Frame { at: v(0., 0.375, -0.27), tilt: 0.12, size: 1.42 };
    let (eye, nose) = (v(0.036, 0.004, -0.058), v(0., -0.02, -0.093));
    let front = [v(0.075, 0.22, -0.13), v(0.085, 0.12, -0.14), v(0.085, 0.036, -0.14)];
    let hind = [v(0.075, 0.22, 0.17), v(0.095, 0.12, 0.17), v(0.095, 0.036, 0.19)];
    let brush = [
        (v(0., 0.27, 0.25), 0.045),
        (v(0.02, 0.22, 0.38), 0.075),
        (v(0.06, 0.16, 0.55), 0.09),
        (v(0.12, 0.14, 0.72), 0.082),
        (v(0.18, 0.17, 0.85), 0.03),
    ];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.255, -0.1), v(0.115, 0.125, 0.15));
        d = smin(d, egg(p, v(0., 0.245, 0.06), v(0.122, 0.125, 0.19)), 0.06);
        d = smin(d, egg(p, v(0., 0.255, 0.18), v(0.12, 0.13, 0.12)), 0.06);
        d = smin(d, limb(p, v(0., 0.27, -0.15), frame.at, 0.1, 0.085), 0.05);
        d = smin(d, leg(q, front, [0.06, 0.046, 0.04], 0.035), 0.03);
        d = smin(d, leg(q, hind, [0.075, 0.05, 0.041], 0.035), 0.03);
        let mut m = fur(d + tufts(p, 34., 0.006), red);
        m = m.u(fur(path(p, &brush, 0.05) + tufts(p, 30., 0.012), red), 0.03);
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.4 {
            let mut d = egg(h, v(0., 0.004, 0.), v(0.083, 0.068, 0.07));
            // Broad cheeks and a short muzzle.
            d = smin(d, egg(g, v(0.052, -0.018, -0.008), v(0.046, 0.04, 0.045)), 0.025);
            d = smin(d, egg(h, v(0., -0.028, -0.064), v(0.034, 0.025, 0.032)), 0.018);
            d = smax(d, -ball(g, eye + v(0.004, 0., -0.006), 0.0125), 0.005);
            d = smax(d, -egg(h, nose + v(0., -0.017, 0.02), v(0.024, 0.0018, 0.04)), 0.003);
            d += tufts(h, 60., 0.002);
            let mut c = red;
            // White brows, cheeks and muzzle; dark tears run down from the eyes.
            let brow = ss(0.021, 0.013, (g - v(0.034, 0.037, -0.056)).len());
            let cheek =
                ss(0.036, 0.026, v(g.x - 0.083, (g.y + 0.012) * 0.8, 0.).len()) * ss(0.02, -0.01, h.z);
            let muzzle = ss(0.05, 0.036, v(g.x, (h.y + 0.031) * 1.3, 0.).len()) * ss(-0.035, -0.055, h.z);
            c = c.lerp(white, brow.max(cheek).max(muzzle));
            let tear = ss(0.0125, 0.007, (g.x - 0.042 - 0.35 * (-0.005 - g.y).max(0.)).abs())
                * ss(0.004, -0.008, g.y)
                * ss(-0.075, -0.055, g.y);
            c = c.lerp(rgb(0x7a2c12), tear);
            c = c.lerp(dark, ss(-0.055, -0.068, h.y));
            c = c.lerp(rgb(DARK), ss(1.35, 1.12, (g - eye).len() / 0.0125));
            let mut head = fur(d, c);
            head = head.u(s(egg(h, nose, v(0.0145, 0.0105, 0.009)), rgb(DARK), 0.25, 0.1).of(SKIN), 0.003);
            let e = ear(
                g,
                v(0.05, 0.04, 0.008),
                v(0.103, 0.108, 0.012),
                0.036,
                v(0.2, 0., -1.),
                [white, rgb(0x6b2a16)],
            );
            head = head.u(e, 0.01);
            head.d *= frame.size;
            m = m.u(head, 0.03);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, _: f32| {
        let h = frame.local(p);
        if m.kind != FUR || h.len() < 0.095 || h.y > 0.045 && h.z < 0.05 {
            return m;
        }
        let wave = noise(p * 18.);
        let mut c = red.lerp(rgb(0xd06a30), 0.5 * ss(0.3, 0.37, p.y + 0.02 * wave));
        if p.z > 0.3 {
            // Rings.
            let ring = ss(-0.25, 0.25, ((p.z - 0.3) * 48. + 0.5 * wave).sin());
            c = rgb(0x8c3413).lerp(rgb(0xe0a468), ring).lerp(dark, ss(0.79, 0.84, p.z));
        } else {
            let low =
                ss(0.2, 0.145, p.y + 0.02 * wave).max(ss(0.5, 0.8, under(p.x, p.y - 0.25) + 0.15 * wave));
            c = c.lerp(dark, low);
        }
        m.c = c * (0.94 + 0.25 * fbm(p * 24., 2));
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.25, 0.16), v(0., 0.26, -0.1)],
        thick: 0.1,
        neck: v(0., 0.29, -0.17),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.1,
        front,
        hind,
        leg: 0.042,
        tail: [brush[0].0, brush[4].0],
        bushy: 0.08,
    };
    let room = Room { lo: v(-0.24, -0.01, -0.46), hi: v(0.3, 0.6, 0.92), cell: 0.0058 };
    vec![
        (body("red_panda", limbs, room, f, paint), 14_000),
        (eyes_to(frame.world(eye), 0.0125 * frame.size, 0x2a140c, v(0.5, 0.12, -0.85)), 3_500),
    ]
}

/// Tight curls.
fn curls(p: V) -> f32 {
    let near = scatter(p * 17.);
    0.026 * (1. - near * 1.25).max(0.) - 0.004 * noise(p * 70.)
}

fn sheep() -> Model {
    let (wool, face) = (rgb(0xf6efe0), rgb(0xcda184));
    let frame = Frame { at: v(0., 0.72, -0.45), tilt: 0.25, size: 1.25 };
    let (eye, nose) = (v(0.058, 0.01, -0.045), v(0., -0.055, -0.15));
    let front = [v(0.11, 0.4, -0.2), v(0.11, 0.2, -0.2), v(0.11, 0.035, -0.2)];
    let hind = [v(0.12, 0.4, 0.22), v(0.12, 0.2, 0.25), v(0.12, 0.035, 0.22)];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.52, 0.02), v(0.235, 0.225, 0.36));
        d = smin(d, egg(p, v(0., 0.6, -0.23), v(0.17, 0.18, 0.17)), 0.08);
        d = smin(d, ball(p, v(0., 0.56, 0.38), 0.06), 0.04);
        let mut m = fur(d - curls(p), wool);
        let mut legs = leg(q, front, [0.055, 0.036, 0.034], 0.015);
        legs = smin(legs, leg(q, hind, [0.065, 0.036, 0.034], 0.015), 0.02);
        legs = smax(legs, 0.004 - p.y, 0.006);
        let hoof = ss(0.055, 0.045, p.y);
        m = m.u(fur(legs, face.lerp(rgb(0x3a2a22), hoof)), 0.012);
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.5 {
            let mut d = egg(h, v(0., 0., 0.), v(0.074, 0.078, 0.088));
            d = smin(d, limb(h, v(0., -0.022, -0.05), nose + v(0., 0.004, 0.035), 0.056, 0.04), 0.03);
            d = smax(d, -ball(g, eye + v(0.008, 0., -0.004), 0.0155), 0.006);
            d = smax(d, -egg(h, nose + v(0., -0.026, 0.03), v(0.032, 0.002, 0.045)), 0.004);
            let mut c = face.lerp(rgb(0xf0d3bc), ss(0.07, 0.03, (h - nose).len()));
            c = c.lerp(rgb(0xe58f80), 0.35 * ss(0.03, 0.012, (g - v(0.058, -0.03, -0.068)).len()));
            c = c.lerp(rgb(DARK), ss(1.3, 1.12, (g - eye).len() / 0.0155));
            let mut head = fur(d + tufts(h, 80., 0.001), c);
            let tip = egg(h, nose + v(0., 0.004, 0.), v(0.022, 0.014, 0.012));
            head = head.u(s(tip, rgb(0xb06a62), 0.4, 0.1).of(SKIN), 0.008);
            let e = ear(
                g,
                v(0.062, 0.022, 0.02),
                v(0.195, -0.022, 0.035),
                0.032,
                v(0., -0.35, -1.),
                [face, rgb(0xf0b8a4)],
            );
            head = head.u(e, 0.01);
            // A cap of wool.
            let cap = egg(h, v(0., 0.07, 0.022), v(0.066, 0.042, 0.066)) - 0.7 * curls(h * 1.25);
            head = head.u(fur(cap, wool), 0.008);
            head.d *= frame.size;
            m = m.u(head, 0.015);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, open: f32| {
        // Shade between the curls.
        if m.c.x > 0.75 {
            m.c = m.c * v(1., 0.985, 0.96) * mix(0.72, 1., open) * (0.97 + 0.1 * noise(p * 30.));
        }
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.52, 0.22), v(0., 0.55, -0.15)],
        thick: 0.2,
        neck: v(0., 0.63, -0.3),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.1,
        front,
        hind,
        leg: 0.04,
        tail: [v(0., 0.56, 0.37), v(0., 0.53, 0.45)],
        bushy: 0.05,
    };
    let room = Room { lo: v(-0.32, -0.01, -0.72), hi: v(0.32, 0.95, 0.5), cell: 0.0072 };
    vec![
        (body("sheep", limbs, room, f, paint), 17_000),
        (eyes_to(frame.world(eye), 0.0155 * frame.size, 0x5a3a18, v(0.8, 0.1, -0.6)), 3_500),
    ]
}

fn bear() -> Model {
    let (brown, light) = (rgb(0x865026), rgb(0xe0b47c));
    let frame = Frame { at: v(0., 0.98, -0.72), tilt: 0.1, size: 2.35 };
    let (eye, nose) = (v(0.037, 0.012, -0.068), v(0., -0.012, -0.142));
    let front = [v(0.19, 0.62, -0.36), v(0.205, 0.34, -0.37), v(0.205, 0.095, -0.37)];
    let hind = [v(0.18, 0.62, 0.4), v(0.21, 0.32, 0.38), v(0.21, 0.095, 0.42)];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.73, -0.28), v(0.29, 0.32, 0.34));
        d = smin(d, egg(p, v(0., 0.64, 0.08), v(0.345, 0.35, 0.44)), 0.12);
        d = smin(d, egg(p, v(0., 0.69, 0.4), v(0.33, 0.35, 0.29)), 0.12);
        d = smin(d, egg(p, v(0., 0.95, -0.3), v(0.16, 0.13, 0.2)), 0.12);
        d = smin(d, limb(p, v(0., 0.84, -0.4), frame.at + v(0., -0.02, 0.04), 0.24, 0.17), 0.1);
        d = smin(d, leg(q, front, [0.17, 0.135, 0.115], 0.07), 0.07);
        d = smin(d, leg(q, hind, [0.2, 0.145, 0.115], 0.08), 0.07);
        d = smin(d, ball(p, v(0., 0.8, 0.66), 0.06), 0.05);
        d = smax(d, 0.004 - p.y, 0.02);
        let mut m = fur(d + tufts(p, 15., 0.014) + tufts(p, 34., 0.005), brown);
        // Claws.
        for x in [-0.05, -0.017, 0.017, 0.05] {
            for foot in [front[2], hind[2]] {
                let from = foot + v(x, -0.045, -0.15 + 1.2 * x.abs() * x.abs() * 4.);
                let claw = limb(q, from, from + v(0., -0.03, -0.045), 0.012, 0.004);
                m = m.u(s(claw, rgb(0x2c211b), 0.4, 0.1).of(SKIN), 0.004);
            }
        }
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.36 {
            let mut d = egg(h, v(0., 0.006, 0.), v(0.083, 0.078, 0.08));
            d = smin(d, egg(g, v(0.05, -0.018, -0.005), v(0.044, 0.045, 0.05)), 0.03);
            d = smin(d, limb(h, v(0., -0.022, -0.05), nose + v(0., -0.013, 0.018), 0.045, 0.031), 0.022);
            d = smax(d, -ball(g, eye + v(0.004, 0., -0.005), 0.0105), 0.005);
            d = smax(d, -egg(h, nose + v(0., -0.026, 0.02), v(0.03, 0.0018, 0.035)), 0.003);
            d = smin(d, smax(egg(g, v(0.062, 0.07, 0.014), v(0.03, 0.031, 0.015)), -99., 0.01), 0.012);
            d += tufts(h, 42., 0.003);
            let mut c = brown;
            c = c.lerp(light, ss(0.062, 0.042, v(h.x, h.y + 0.03, (h.z + 0.105) * 0.7).len()));
            c = c.lerp(light, 0.7 * ss(0.021, 0.013, (g - v(0.063, 0.07, 0.0)).len()) * ss(0.012, 0.0, h.z));
            c = c.lerp(rgb(DARK), ss(1.35, 1.12, (g - eye).len() / 0.0105));
            let mut head = fur(d, c);
            head = head.u(s(egg(h, nose, v(0.019, 0.0135, 0.012)), rgb(DARK), 0.22, 0.1).of(SKIN), 0.004);
            head.d *= frame.size;
            m = m.u(head, 0.06);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, _: f32| {
        if m.kind != FUR || frame.local(p).len() < 0.12 || p.y > 1.1 && p.z < -0.5 {
            return m;
        }
        let wave = noise(p * 7.);
        let mut c = brown.lerp(rgb(0xa46a36), ss(0.75, 1.05, p.y + 0.08 * wave));
        c = c.lerp(rgb(0x5a3319), ss(0.42, 0.14, p.y + 0.05 * wave));
        m.c = c * (0.92 + 0.3 * fbm(p * 12., 3));
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.7, 0.35), v(0., 0.74, -0.25)],
        thick: 0.26,
        neck: v(0., 0.86, -0.42),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.18,
        front,
        hind,
        leg: 0.11,
        tail: [v(0., 0.8, 0.62), v(0., 0.79, 0.72)],
        bushy: 0.05,
    };
    let room = Room { lo: v(-0.42, -0.01, -1.16), hi: v(0.42, 1.32, 0.78), cell: 0.0115 };
    vec![
        (body("bear", limbs, room, f, paint), 17_000),
        (eyes_to(frame.world(eye), 0.0105 * frame.size, 0x3a1c0c, v(0.5, 0.1, -0.85)), 3_500),
    ]
}

fn owl() -> Model {
    let (brown, cream) = (rgb(0x8a603a), rgb(0xf4e3c4));
    let eye = v(0.054, 0.475, -0.092);
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.235, 0.), v(0.142, 0.2, 0.13));
        d = smin(d, egg(p, v(0., 0.47, -0.005), v(0.142, 0.115, 0.115)), 0.05);
        // Hollow discs around the eyes.
        d = smax(d, -ball(q, v(0.058, 0.475, -0.165), 0.066), 0.015);
        d = smin(d, limb(p, v(0., 0.12, 0.1), v(0., 0.045, 0.17), 0.05, 0.025), 0.04);
        d = smin(d, limb(q, v(0.075, 0.55, -0.03), v(0.125, 0.645, -0.015), 0.036, 0.006), 0.02);
        let mut m = fur(d + tufts(p, 40., 0.003), brown);
        let fold = 0.0025 * (p.y * 120. + p.z * 40.).sin();
        m = m.u(
            fur(egg((q - v(0.137, 0.27, 0.025)).rz(0.1), v(0., 0., 0.), v(0.028, 0.15, 0.1)) + fold, brown),
            0.012,
        );
        let bill = path(
            p,
            &[(v(0., 0.462, -0.1), 0.017), (v(0., 0.443, -0.128), 0.014), (v(0., 0.42, -0.13), 0.003)],
            0.008,
        );
        m = m.u(s(bill, rgb(0xe8a63a), 0.35, 0.1).of(SKIN), 0.004);
        let mut foot = ball(q, v(0.062, 0.03, -0.04), 0.024);
        for x in [-0.026, 0., 0.026] {
            foot = smin(
                foot,
                limb(q, v(0.062, 0.022, -0.045), v(0.062 + x, 0.011, -0.105), 0.014, 0.009),
                0.008,
            );
        }
        m.u(s(smax(foot, 0.001 - p.y, 0.003), rgb(0xe0a040), 0.6, 0.6).of(SKIN), 0.006)
    };
    let paint = move |p: V, n: V, mut m: S, _: f32| {
        if m.kind != FUR {
            return m;
        }
        let q = mx(p);
        let wave = noise(p * 22.);
        let mut c = brown.lerp(rgb(0x5a3a22), ss(-0.1, 0.5, noise(p * v(26., 34., 26.))));
        let wing = q.x > 0.128 && p.y < 0.41;
        if wing {
            c = c.lerp(
                cream,
                0.8 * ss(0.55, 0.85, (p.y * 95. + p.z * 30. + wave).sin()) * ss(0.02, 0.06, p.z),
            );
        } else if p.y < 0.395 && p.z < 0. {
            // Rows of small hearts on the breast.
            let row = (p.y * 26.).floor();
            let at = v((p.x * 21. + 0.5 * (row % 2.)).rem_euclid(1.) - 0.5, (p.y * 26.).fract() - 0.5, 0.);
            let spot = ss(0.32, 0.2, v(at.x, at.y + 0.5 * at.x.abs(), 0.).len());
            c = c.lerp(cream.lerp(brown, 0.85 * spot), ss(0.0, -0.04, p.z) * ss(0.4, 0.37, p.y));
        }
        // The face: two pale discs with a dark rim.
        let r = v(q.x - 0.056, p.y - 0.475, 0.).len();
        if p.z < -0.03 && p.y > 0.37 {
            c = c.lerp(rgb(0x4a2c18), ss(0.083, 0.074, r));
            c = c.lerp(cream, ss(0.074, 0.066, r));
            c = c.lerp(rgb(0xd89a5a), 0.7 * ss(0.05, 0.036, r));
        }
        c = c.lerp(rgb(DARK), ss(0.0355, 0.0325, (q - eye).len()));
        m.c = c * (0.95 + 0.15 * wave) * (1. - 0.12 * ss(0., -0.8, n.y));
        m.bump = 0.6;
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.18, 0.), v(0., 0.32, 0.)],
        thick: 0.11,
        neck: v(0., 0.38, 0.),
        head: v(0., 0.48, 0.),
        nose: v(0., 0.45, -0.13),
        skull: 0.1,
        front: [v(0.13, 0.4, 0.01), v(0.15, 0.28, 0.03), v(0.145, 0.15, 0.05)],
        hind: [v(0.06, 0.1, -0.02), v(0.062, 0.05, -0.03), v(0.062, 0.015, -0.08)],
        leg: 0.022,
        tail: [v(0., 0.12, 0.11), v(0., 0.045, 0.17)],
        bushy: 0.02,
    };
    let room = Room { lo: v(-0.22, -0.01, -0.19), hi: v(0.22, 0.68, 0.23), cell: 0.0052 };
    vec![
        (body("owl", limbs, room, f, paint), 14_000),
        (eyes_to(eye, 0.0325, 0xf6a81e, v(0.12, 0.02, -1.)), 4_000),
    ]
}

fn turtle() -> Model {
    let (skin, shell) = (rgb(0x86b05a), rgb(0x8a6236));
    let head = v(0., 0.225, -0.42);
    let eye = v(0.048, 0.25, -0.462);
    let plates = |p: V| cracks(v(p.x, p.y * 0.8, p.z) * 6.2 + v(0.5, 0.2, 0.45));
    let f = move |p: V| {
        let q = mx(p);
        let mut d = limb(p, v(0., 0.14, -0.2), head + v(0., -0.015, 0.03), 0.075, 0.055);
        d = smin(d, egg(p, head, v(0.072, 0.066, 0.088)), 0.03);
        d = smin(d, limb(q, v(0.17, 0.13, -0.2), v(0.25, 0.045, -0.27), 0.07, 0.05), 0.03);
        d = smin(d, limb(q, v(0.17, 0.12, 0.2), v(0.23, 0.045, 0.27), 0.065, 0.048), 0.03);
        d = smin(d, limb(p, v(0., 0.11, 0.3), v(0., 0.07, 0.42), 0.04, 0.008), 0.03);
        d = smax(d, -ball(q, eye + v(0.007, 0., -0.004), 0.0175), 0.005);
        d = smax(d, -egg(p, head + v(0., -0.022, -0.07), v(0.055, 0.0022, 0.05)), 0.003);
        d = smax(d, 0.002 - p.y, 0.012);
        let mut m = s(d - 0.002 * noise(p * 60.), skin, 0.7, 0.5).of(SKIN);
        m = m.u(s(egg(p, v(0., 0.11, 0.), v(0.25, 0.055, 0.31)), rgb(0xe8d49a), 0.6, 0.4).of(SKIN), 0.01);
        let dome = smax(egg(p, v(0., 0.13, 0.), v(0.27, 0.225, 0.33)), 0.125 - p.y, 0.02);
        let rim = egg(p, v(0., 0.135, 0.), v(0.3, 0.034, 0.365));
        let dome = dome + 0.012 * ss(0.16, 0.02, plates(p));
        m.u(s(smin(dome, rim, 0.02), shell, 0.45, 0.5).of(WOOD), 0.004)
    };
    let paint = move |p: V, n: V, mut m: S, _: f32| {
        let q = mx(p);
        let wave = noise(p * 25.);
        if m.kind == WOOD {
            let edge = plates(p);
            let mut c = rgb(0x4a6a34).lerp(rgb(0xb98a48), ss(0.12, 0.55, edge + 0.08 * wave));
            c = c.lerp(rgb(0xe6cf8a), ss(0.09, 0.03, edge));
            if p.y < 0.165 && n.y < 0.75 {
                c = rgb(0x6b7a3a).lerp(rgb(0xd8b868), ss(0.3, 0.6, (p.z * 30.).sin() * 0.5 + 0.5));
            }
            m.c = c;
            m.bump = 0.25;
        } else if m.c.x < 0.5 {
            // Light scales.
            let scale = ss(0.1, 0.02, cracks(p * 26.));
            let mut c = skin.lerp(rgb(0xcfe09a), 0.55 * scale + 0.4 * ss(-0.2, -0.8, n.y));
            c = c.lerp(rgb(0xf0a08a), 0.4 * ss(0.026, 0.01, (q - v(0.056, 0.212, -0.462)).len()));
            m.c = c.lerp(rgb(DARK), ss(0.0225, 0.02, (q - eye).len()));
        }
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.18, 0.15), v(0., 0.18, -0.15)],
        thick: 0.2,
        neck: v(0., 0.16, -0.29),
        head,
        nose: v(0., 0.215, -0.51),
        skull: 0.065,
        front: [v(0.18, 0.12, -0.21), v(0.22, 0.075, -0.24), v(0.25, 0.035, -0.28)],
        hind: [v(0.17, 0.11, 0.21), v(0.2, 0.075, 0.24), v(0.23, 0.035, 0.28)],
        leg: 0.05,
        tail: [v(0., 0.1, 0.32), v(0., 0.07, 0.42)],
        bushy: 0.02,
    };
    let room = Room { lo: v(-0.36, -0.01, -0.55), hi: v(0.36, 0.4, 0.46), cell: 0.0064 };
    vec![
        (body("turtle", limbs, room, f, paint), 16_000),
        (eyes_to(eye, 0.0185, 0x3a2410, v(0.8, 0.12, -0.58)), 3_500),
    ]
}

fn flamingo() -> Model {
    let (pink, deep) = (rgb(0xff9fae), rgb(0xf2566e));
    let head = v(0., 1.47, -0.27);
    let eye = v(0.036, 1.485, -0.292);
    let neck = [
        (v(0., 0.95, -0.1), 0.075),
        (v(0., 1.0, -0.25), 0.047),
        (v(0., 1.13, -0.3), 0.036),
        (v(0., 1.27, -0.2), 0.033),
        (v(0., 1.4, -0.16), 0.033),
        (v(0., 1.475, -0.22), 0.037),
    ];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.92, 0.06), v(0.135, 0.13, 0.22));
        d = smin(d, limb(p, v(0., 0.92, 0.2), v(0., 0.86, 0.37), 0.075, 0.02), 0.06);
        d = smin(d, path(p, &neck, 0.03), 0.05);
        d = smin(d, egg(p, head, v(0.046, 0.046, 0.06)), 0.02);
        d = smax(d, -ball(q, eye + v(0.006, 0., -0.002), 0.0115), 0.004);
        let mut m = fur(d + tufts(p, 40., 0.0025), pink);
        let fold = 0.003 * (p.z * 70. - p.y * 50.).sin();
        let wing = egg((q - v(0.125, 0.94, 0.1)).rx(-0.15), v(0., 0., 0.), v(0.028, 0.095, 0.21)) + fold;
        m = m.u(fur(wing, deep), 0.012);
        let bill = path(
            p,
            &[
                (head + v(0., -0.008, -0.045), 0.027),
                (head + v(0., -0.02, -0.105), 0.022),
                (head + v(0., -0.065, -0.145), 0.016),
                (head + v(0., -0.1, -0.145), 0.005),
            ],
            0.012,
        );
        m = m.u(s(bill, rgb(0xffd9c8), 0.35, 0.1).of(SKIN), 0.006);
        let mut leg = path(
            q,
            &[
                (v(0.05, 0.84, 0.05), 0.038),
                (v(0.052, 0.7, 0.05), 0.018),
                (v(0.052, 0.44, 0.07), 0.021),
                (v(0.052, 0.4, 0.07), 0.016),
                (v(0.052, 0.03, 0.03), 0.015),
            ],
            0.014,
        );
        for x in [-0.036, 0., 0.036] {
            let toe =
                limb(q, v(0.052, 0.016, 0.03), v(0.052 + x, 0.009, -0.06 + x.abs() * 0.4), 0.012, 0.008);
            leg = smin(leg, toe, 0.02);
        }
        m.u(s(smax(leg, 0.001 - p.y, 0.002), rgb(0xf27c84), 0.5, 0.4).of(SKIN), 0.012)
    };
    let paint = move |p: V, n: V, mut m: S, _: f32| {
        let q = mx(p);
        let wave = noise(p * 16.);
        if m.kind == SKIN {
            if p.y > 1.3 {
                m.c = m.c.lerp(rgb(0x1e181a), ss(1.42, 1.41, p.y + (p.z + 0.4) * 0.3));
            } else {
                m.c = m.c.lerp(deep, ss(0.05, 0.03, (p.y - 0.43).abs()));
            }
            return m;
        }
        let mut c = pink.lerp(rgb(0xffd2d6), 0.6 * ss(0.95, 0.83, p.y + 0.02 * wave));
        c = c.lerp(rgb(0xff8396), 0.6 * ss(1.0, 1.4, p.y));
        if q.x > 0.115 {
            let feather = ss(0.2, 0.8, (p.z * 70. - p.y * 50.).sin() * 0.5 + 0.5);
            c = deep.lerp(rgb(0xff94a2), feather);
            c = c.lerp(rgb(0x2a1a1e), ss(0.2, 0.25, p.z + 0.01 * wave) * ss(0.93, 0.89, p.y));
        }
        m.c = c.lerp(rgb(DARK), ss(0.0155, 0.0135, (q - eye).len())) * (1. - 0.1 * ss(0., -0.8, n.y));
        m.bump = 0.6;
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.92, 0.18), v(0., 0.93, -0.03)],
        thick: 0.12,
        neck: v(0., 0.97, -0.15),
        head: v(0., 1.42, -0.2),
        nose: head + v(0., -0.07, -0.15),
        skull: 0.045,
        front: [v(0.12, 0.99, -0.02), v(0.135, 0.95, 0.1), v(0.13, 0.91, 0.24)],
        hind: [v(0.05, 0.84, 0.05), v(0.052, 0.42, 0.07), v(0.052, 0.02, 0.02)],
        leg: 0.018,
        tail: [v(0., 0.92, 0.24), v(0., 0.86, 0.37)],
        bushy: 0.03,
    };
    let room = Room { lo: v(-0.19, -0.01, -0.46), hi: v(0.19, 1.54, 0.42), cell: 0.0066 };
    vec![
        (body("flamingo", limbs, room, f, paint), 14_000),
        (eyes_to(eye, 0.013, 0xe8c040, v(0.85, 0.05, -0.5)), 3_000),
    ]
}

fn peacock() -> Model {
    let (blue, green) = (rgb(0x1746c4), rgb(0x1d8a5c));
    let head = v(0., 0.83, -0.2);
    let eye = v(0.034, 0.84, -0.228);
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.44, 0.02), v(0.12, 0.13, 0.2));
        d = smin(
            d,
            path(
                p,
                &[
                    (v(0., 0.5, -0.09), 0.092),
                    (v(0., 0.63, -0.16), 0.058),
                    (v(0., 0.76, -0.175), 0.041),
                    (head, 0.042),
                ],
                0.04,
            ),
            0.05,
        );
        d = smin(d, egg(p, head + v(0., 0., -0.008), v(0.044, 0.043, 0.054)), 0.02);
        d = smax(d, -ball(q, eye + v(0.006, 0., -0.002), 0.012), 0.004);
        let mut m = fur(d + tufts(p, 40., 0.002), blue);
        let fold = 0.003 * (p.z * 80. + p.y * 60.).sin();
        m = m.u(fur(egg(q, v(0.112, 0.46, 0.05), v(0.026, 0.085, 0.17)) + fold, rgb(0xb98a56)), 0.01);
        // A crown of five small fans.
        for i in 0..5 {
            let a = (i as f32 - 2.) * 0.34;
            let tip = head + v(0., 0.115 * a.cos(), 0.115 * a.sin() + 0.02);
            let stalk = limb(p, head + v(0., 0.035, 0.008), tip, 0.0045, 0.0045).min(ball(p, tip, 0.0145));
            m = m.u(fur(stalk, blue), 0.003);
        }
        let bill = limb(p, head + v(0., -0.006, -0.05), head + v(0., -0.018, -0.098), 0.017, 0.004);
        m = m.u(s(bill, rgb(0xd8cdb4), 0.35, 0.1).of(SKIN), 0.004);
        let mut leg = path(
            q,
            &[(v(0.055, 0.36, 0.03), 0.045), (v(0.057, 0.22, 0.05), 0.016), (v(0.057, 0.03, 0.02), 0.012)],
            0.02,
        );
        for x in [-0.034, 0., 0.034] {
            leg = smin(leg, limb(q, v(0.057, 0.014, 0.02), v(0.057 + x, 0.008, -0.05), 0.01, 0.007), 0.01);
        }
        m.u(s(smax(leg, 0.001 - p.y, 0.002), rgb(0xa8926e), 0.6, 0.5).of(SKIN), 0.015)
    };
    let paint = move |p: V, n: V, mut m: S, _: f32| {
        if m.kind != FUR {
            return m;
        }
        let q = mx(p);
        let wave = noise(p * 30.);
        let mut c = blue.lerp(rgb(0x18a0d0), 0.55 * ss(0., 0.8, n.y + 0.3 * wave));
        c = c.lerp(green, ss(0.02, 0.1, p.z + 0.02 * wave));
        if q.x > 0.1 && (p.y - 0.46).abs() < 0.1 && p.z > -0.12 {
            c = rgb(0xc89a62).lerp(rgb(0x5a3c22), ss(0.3, 0.7, (p.z * 80. + p.y * 60.).sin() * 0.5 + 0.5));
        }
        // White above and below the eye.
        let lids =
            ss(0.024, 0.02, (q - eye).len()) * ss(0.007, 0.011, (p.y - eye.y - 0.1 * (p.z - eye.z)).abs());
        c = c.lerp(rgb(0xfafafa), lids);
        if p.y > head.y + 0.085 {
            c = rgb(0x20b0c0);
        }
        m.c = c.lerp(rgb(DARK), ss(0.0155, 0.0135, (q - eye).len()));
        m.rough = 0.5;
        m.bump = 0.5;
        m
    };
    // The open train: a thin bowl of feathers behind the body.
    let root = v(0., 0.42, 0.17);
    let flat = move |p: V| (p - root).rx(0.16);
    const RAYS: f32 = 17.;
    const WIDE: f32 = 1.72;
    let train = move |p: V| {
        let q = flat(p);
        let (r, a) = (q.x.hypot(q.y), q.x.atan2(q.y));
        let ray = (a / WIDE * RAYS / 2. * std::f32::consts::PI).cos().abs();
        let edge = r - 0.93 - 0.05 * ray.sqrt();
        let bowl = q.z + 0.16 * r * r - 0.006 * ray;
        let side = (a.abs() - WIDE) * r;
        fur(smax(smax(bowl.abs() - 0.0095, edge, 0.01), smax(side, 0.03 - r, 0.01), 0.01), green)
    };
    let feathers = move |p: V, n: V, mut m: S, _: f32| {
        let q = flat(p);
        let (r, a) = (q.x.hypot(q.y), q.x.atan2(q.y));
        let wave = noise(p * 26.);
        let mut c = rgb(0x0f6a48).lerp(rgb(0x4aa83c), ss(0.2, 0.9, r + 0.06 * wave));
        // Ribs of gold.
        let across = a / WIDE * RAYS / 2.;
        let rib = (across - across.round()).abs() / RAYS * 2. * WIDE * r;
        c = c.lerp(rgb(0xd8b84a), 0.8 * ss(0.007, 0.003, rib));
        for (row, far) in [0.42, 0.58, 0.74, 0.9].into_iter().enumerate() {
            // Every second row stands in the gaps.
            let shift = 0.5 * (row % 2) as f32;
            let k = (across - shift).round() + shift;
            let to = k / RAYS * 2. * WIDE;
            let size = 0.03 + 0.036 * far;
            let e = v((a - to) * r / 0.85, (r - far) * 0.9, 0.).len() / size;
            c = c.lerp(rgb(0xc8d84a), ss(1.0, 0.92, e));
            c = c.lerp(rgb(0xb8742a), ss(0.84, 0.76, e));
            c = c.lerp(rgb(0x18b8c8), ss(0.62, 0.54, e));
            c = c.lerp(rgb(0x141a70), ss(0.36, 0.28, e));
        }
        // Plain brown feathers behind.
        m.c = if n.z > 0.2 { rgb(0x7a5a3c) * (0.8 + 0.3 * wave) } else { c };
        m.rough = 0.5;
        m.bump = 0.3;
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.44, 0.12), v(0., 0.46, -0.06)],
        thick: 0.11,
        neck: v(0., 0.54, -0.12),
        head,
        nose: head + v(0., -0.015, -0.1),
        skull: 0.045,
        front: [v(0.105, 0.5, -0.05), v(0.12, 0.46, 0.06), v(0.115, 0.44, 0.2)],
        hind: [v(0.055, 0.36, 0.03), v(0.057, 0.2, 0.05), v(0.057, 0.015, 0.0)],
        leg: 0.018,
        tail: [v(0., 0.45, 0.2), v(0., 1.15, 0.24)],
        bushy: 0.2,
    };
    let room = Room { lo: v(-0.16, -0.01, -0.33), hi: v(0.16, 0.99, 0.27), cell: 0.0056 };
    let fan = Part {
        name: "train",
        bones: vec![],
        lo: v(-1.02, -0.12, -0.2),
        hi: v(1.02, 1.45, 0.42),
        cell: 0.0085,
        f: Box::new(train),
        paint: Box::new(feathers),
    };
    vec![
        (body("peacock", limbs, room, f, paint), 11_000),
        (fan, 26_000),
        (eyes_to(eye, 0.0135, 0x2a1810, v(0.85, 0.08, -0.5)), 3_000),
    ]
}

pub fn all() -> Vec<Model> {
    vec![red_panda(), sheep(), bear(), owl(), turtle(), flamingo(), peacock()]
}
