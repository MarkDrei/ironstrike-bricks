//! Friendly animals for all worlds. They stand on y = 0, look towards -z and all have the same twelve
//! bones (see `Limbs`), so that one set of movements fits them all.

use crate::forms::mx;
use crate::mesh::{Bone, Part};
use crate::sdf::*;

pub const DARK: u32 = 0x1c1412;

/// Joints of an animal, for x > 0 where there are two.
#[derive(Clone, Copy)]
pub struct Limbs {
    /// Hips, shoulders, and how thick the trunk is.
    pub trunk: [V; 2],
    pub thick: f32,
    pub neck: V,
    pub head: V,
    pub nose: V,
    pub skull: f32,
    /// Shoulder, knee, foot (or wing).
    pub front: [V; 3],
    pub hind: [V; 3],
    pub leg: f32,
    pub tail: [V; 2],
    pub bushy: f32,
}

impl Limbs {
    /// Trunk, neck, head, upper legs (front +x, -x, hind +x, -x), lower legs, tail.
    pub fn bones(&self) -> Vec<Bone> {
        let one =
            |parent, pivot, segments: &[(V, V, f32)]| Bone { parent, pivot, segments: segments.to_vec() };
        let shoulders = self.trunk[1];
        let mut b = vec![
            one(-1, self.trunk[0].lerp(shoulders, 0.5), &[(self.trunk[0], shoulders, self.thick)]),
            one(0, self.neck, &[(self.neck, self.neck.lerp(self.head, 0.7), self.skull * 0.7)]),
            one(1, self.neck.lerp(self.head, 0.85), &[(self.head, self.nose, self.skull)]),
        ];
        let sides = |a: V| [a, v(-a.x, a.y, a.z)];
        for [top, knee, _] in [self.front, self.hind] {
            for (t, k) in sides(top).into_iter().zip(sides(knee)) {
                b.push(one(0, t, &[(t, k, self.leg)]));
            }
        }
        for (i, [_, knee, foot]) in [self.front, self.hind].into_iter().enumerate() {
            for (j, (k, f)) in sides(knee).into_iter().zip(sides(foot)).enumerate() {
                b.push(one((3 + 2 * i + j) as i8, k, &[(k.lerp(f, 0.1), f, self.leg * 0.6)]));
            }
        }
        b.push(one(0, self.tail[0], &[(self.tail[0].lerp(self.tail[1], 0.2), self.tail[1], self.bushy)]));
        b
    }
}

pub fn fur(d: f32, c: V) -> S {
    s(d, c, 0.9, 1.0).of(FUR)
}

pub fn tufts(p: V, k: f32, deep: f32) -> f32 {
    deep * (noise(p * v(k, k * 0.7, k * 0.35)) + 0.5 * noise(p * v(k * 2.1, k * 1.4, k * 0.8)))
}

/// Leaf from `base` to `tip`, hollow and of another colour on the side `open` looks to.
pub fn ear(q: V, base: V, tip: V, wide: f32, open: V, [out, inner]: [V; 2]) -> S {
    let axis = tip - base;
    let (long, up) = (axis.len(), axis.norm());
    let n = (open - up * open.dot(up)).norm();
    let side = v(up.y * n.z - up.z * n.y, up.z * n.x - up.x * n.z, up.x * n.y - up.y * n.x);
    let w = q - base;
    let l = v(w.dot(side), w.dot(up) - long * 0.5, w.dot(n));
    // Widest below the middle, pointed above.
    let t = (l.y / long + 0.5).clamp(0., 1.);
    let slim = 1.12 - 0.62 * t * t;
    let e = v(l.x / slim, l.y, l.z);
    let thick = wide * 0.42;
    let shell = egg(e, v(0., 0., 0.), v(wide, long * 0.56, thick)) * 0.7;
    let hollow = egg(e, v(0., long * 0.03, thick * 0.85), v(wide * 0.76, long * 0.46, thick * 0.95)) * 0.7;
    let c = out.lerp(inner, ss(0.02, 0.006, hollow) * ss(-0.6, -0.1, l.z / thick));
    fur(smax(shell, -hollow, wide * 0.06), c)
}

/// How much a point lies below (or before) the middle line of a round body: -1..1.
pub fn under(side: f32, up: f32) -> f32 {
    -up / side.hypot(up).max(1e-4)
}

/// Light eyes of the wild animals below.
const PALE: u32 = 0xe8e6a0;

/// Shiny dark eyes with a spark of light, as an own part with a fine grid.
fn eyes(at: V, r: f32, iris: u32) -> Part {
    eyes_to(at, r, iris, v(0.8, 0.12, -0.58))
}

/// The same, looking into any direction.
pub fn eyes_to(at: V, r: f32, iris: u32, out: V) -> Part {
    let out = out.norm();
    let ball = move |p: V| ball(mx(p), at, r);
    let paint = move |p: V, _: V, mut m: S, _: f32| {
        let d = (mx(p) - at).norm();
        let rim = d.dot(out);
        m.c = (rgb(iris) * 0.7)
            .lerp(rgb(0x080506), ss(0.72, 0.84, rim))
            .lerp(rgb(0x080506), ss(0.55, 0.3, rim));
        let spark = ss(0.94, 0.975, d.dot(v(0.6, 0.5, -0.65).norm()));
        let small = ss(0.98, 0.993, d.dot(v(0.75, -0.25, -0.62).norm()));
        let white = spark.max(small * 0.7);
        m.c = m.c.lerp(rgb(0xffffff), white);
        if iris == PALE {
            // Light with a small pupil.
            let pupil = ss(0.95, 0.97, rim);
            m.c = rgb(iris).lerp(rgb(0x080506), pupil.max(ss(0.75, 0.55, rim))).lerp(rgb(0xffffff), white);
            m.glow = rgb(iris) * (0.35 * (1. - pupil) * ss(0.6, 0.8, rim));
        }
        m
    };
    let e = v(at.x + r * 1.3, r * 1.3, r * 1.3);
    let middle = v(0., at.y, at.z);
    Part {
        name: "eyes",
        bones: vec![],
        lo: middle - e,
        hi: middle + e,
        cell: r / 18.0,
        f: Box::new(move |p| s(ball(p), rgb(DARK), 0.16, 0.0)),
        paint: Box::new(paint),
    }
}

/// The same animal in another size.
pub fn sized(parts: Vec<(Part, usize)>, k: f32) -> Vec<(Part, usize)> {
    let one = |(m, n): (Part, usize)| {
        let (f, paint) = (m.f, m.paint);
        let shape = move |p: V| {
            let q = f(p * (1.0 / k));
            S { d: q.d * k, ..q }
        };
        let bones = m.bones.into_iter().map(|b| Bone {
            parent: b.parent,
            pivot: b.pivot * k,
            segments: b.segments.into_iter().map(|(a, e, r)| (a * k, e * k, r * k)).collect(),
        });
        let part = Part {
            name: m.name,
            bones: bones.collect(),
            lo: m.lo * k,
            hi: m.hi * k,
            cell: m.cell * k,
            f: Box::new(shape),
            paint: Box::new(move |p, n, q, open| paint(p * (1.0 / k), n, q, open)),
        };
        (part, n)
    };
    parts.into_iter().map(one).collect()
}

/// Place on the head (middle of the skull at 0, looks to -z) and back.
#[derive(Clone, Copy)]
pub struct Frame {
    pub at: V,
    pub tilt: f32,
    pub size: f32,
}

impl Frame {
    pub fn local(self, p: V) -> V {
        (p - self.at).rx(self.tilt) * (1.0 / self.size)
    }
    pub fn world(self, q: V) -> V {
        self.at + q.rx(-self.tilt) * self.size
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Antlers {
    None,
    Stag,
    /// Longer, swept back.
    Reindeer,
    /// Horns of an ibex, and a beard.
    Ibex,
}

#[derive(Clone, Copy)]
struct Deer {
    name: &'static str,
    antlers: Antlers,
    spots: bool,
    /// Back, sides, belly.
    coat: [u32; 3],
    /// 1 = young and round, 0 = lean and wild, for the worlds below.
    cute: f32,
}

fn antlers(q: V, kind: Antlers, k: f32) -> f32 {
    if kind == Antlers::Ibex {
        let horn = [
            (v(0.032, 0.06, 0.0), 0.034),
            (v(0.055, 0.2, 0.0), 0.033),
            (v(0.085, 0.33, 0.07), 0.029),
            (v(0.115, 0.4, 0.19), 0.023),
            (v(0.14, 0.39, 0.32), 0.016),
            (v(0.15, 0.31, 0.42), 0.006),
        ];
        // Rings all along, counted around the middle of the bend.
        let turn = (q.y - 0.12).atan2(0.26 - q.z);
        return path(q, &horn, 0.02) - 0.0045 * (turn * 26.).sin().max(-0.2);
    }
    let (a, back) = (v(0.035, 0.07, 0.03), if kind == Antlers::Reindeer { 0.16 } else { 0.05 });
    let beam = [
        (a, 0.021),
        (v(0.09, 0.17, 0.08 + back * 0.5), 0.017),
        (v(0.19, 0.32, 0.1 + back), 0.015),
        (v(0.22, 0.46, 0.07 + back), 0.012),
        (v(0.18, 0.58, 0.01 + back), 0.005),
    ]
    .map(|(at, r)| (a + (at - a) * k, r));
    let mut d = path(q, &beam, 0.012);
    let tine = |i: usize, t: f32, to: V, r: f32| {
        let from = beam[i].0.lerp(beam[i + 1].0, t);
        path(
            q,
            &[(from, r), (from + to * (0.6 * k) + v(0., -0.012, 0.), r * 0.85), (from + to * k, 0.004)],
            0.008,
        )
    };
    for t in [
        tine(0, 0.35, v(0.03, 0.08, -0.14), 0.014),
        tine(1, 0.45, v(0.05, 0.12, -0.1), 0.013),
        tine(2, 0.3, v(0.12, 0.1, 0.02), 0.012),
        tine(3, 0.1, v(-0.06, 0.12, -0.08), 0.01),
    ] {
        d = smin(d, t, 0.014);
    }
    d + 0.0015 * noise(q * v(90., 25., 90.))
}

fn deer(look: Deer) -> Vec<(Part, usize)> {
    let Deer { name, coat, spots, cute, .. } = look;
    let wild = 1. - cute;
    let [back, side, belly] = coat.map(rgb);
    // Short legs and a big head make it look young.
    let low = -0.2 * cute;
    let up = v(0., low, 0.);
    let leg = |p: V| v(p.x, p.y * (0.8 + low) / 0.8, p.z);
    let front = [
        v(0.1, 0.92, -0.33) + up,
        leg(v(0.1, 0.66, -0.31)),
        leg(v(0.095, 0.4, -0.36)),
        leg(v(0.095, 0.09, -0.345)),
        v(0.095, 0.03, -0.375),
    ];
    let hind = [
        v(0.09, 0.96, 0.36) + up,
        leg(v(0.12, 0.7, 0.29)),
        leg(v(0.1, 0.44, 0.47)),
        leg(v(0.1, 0.09, 0.42)),
        v(0.1, 0.03, 0.39),
    ];
    let neck = [v(0., 1.02, -0.38) + up, v(0., 1.22, -0.53) + up, v(0., 1.43 - 0.06 * cute, -0.62) + up];
    let frame =
        Frame { at: v(0., 1.52 - 0.02 * cute, -0.68) + up, tilt: 0.32, size: 1. + 0.42 * cute + 0.08 * wild };
    let nose = v(0., -0.036 + 0.004 * cute, -0.235 + 0.078 * cute);
    let eye = v(0.057 + 0.004 * cute, 0.014 - 0.006 * cute, -0.062 - 0.003 * cute);
    let eye_size = 0.021 + 0.007 * cute - 0.004 * wild;
    let tail = [v(0., 1.06, 0.56) + up, v(0., 0.95, 0.66) + up];
    let f = move |p: V| {
        let q = mx(p);
        let plump = 1. + 0.1 * cute - 0.22 * wild;
        let b = p - up;
        // Trunk: deep chest, slim waist, round haunches.
        let mut d = egg(b, v(0., 0.98, -0.27), v(0.165 * plump, 0.235, 0.26));
        d = smin(d, egg(b, v(0., 0.98, 0.03), v(0.165 * plump, 0.195, 0.36)), 0.1);
        d = smin(d, egg(b, v(0., 1.0, 0.33), v(0.165 * plump, 0.205, 0.235)), 0.1);
        d = smin(
            d,
            path(p, &[(neck[0], 0.155), (neck[1], 0.115 + 0.01), (neck[2], 0.085 + 0.02)], 0.06),
            0.1,
        );
        // Legs: muscles above, bones below.
        let r = 1. + 0.28 * cute - 0.1 * wild;
        d = smin(d, limb(q, front[0], front[1], 0.1, 0.06 * r), 0.06);
        d = smin(d, egg(q, hind[0].lerp(hind[1], 0.42), v(0.085, 0.19, 0.145)), 0.06);
        let shank = |d: f32, l: &[V; 5], a: f32| {
            let bones =
                [(l[1], a * r), (l[2], 0.034 * r), (l[2].lerp(l[3], 0.3), 0.025 * r), (l[3], 0.028 * r)];
            smin(d, path(q, &bones, 0.02), 0.035)
        };
        d = shank(shank(d, &front, 0.055), &hind, 0.075);
        d = smin(d, egg(b, v(0., 1.0, 0.6), v(0.045, 0.1, 0.055)), 0.03);
        let shaggy = ss(0.35, 0.2, (p - neck[1]).len()) * ss(-0.3, -0.55, p.z + (p.y - neck[1].y) * 0.4);
        // Ribs, a hollow flank and the bones of the back show through the coat.
        let ribs = ss(0.3, 0.6, ((p.z * 62. + p.y * 9.).sin() + 1.) * 0.5)
            * ss(0.22, 0.12, p.z)
            * ss(-0.34, -0.24, p.z);
        d += wild * (0.006 * ribs * ss(0.05, 0.1, q.x) * ss(1.12, 1.04, b.y) * ss(0.78, 0.86, b.y));
        if wild > 0. {
            d = smax(d, -egg(q, v(0.185, 0.9, 0.17), v(0.075, 0.11, 0.1)), 0.06);
        }
        d -= wild * 0.012 * ss(0.03, 0., q.x) * ss(0.3, 0.9, (p.z * 48.).sin()) * ss(1.06, 1.12, b.y);
        d += tufts(
            p,
            26.,
            wild * 0.004 + (0.0022 + (0.008 - 0.003 * wild) * shaggy) * ss(0.45, 0.8, p.y - low),
        );
        let mut m = fur(d, side);
        for l in [front, hind] {
            let hoof = path(
                q,
                &[(l[3] + v(0., -0.03, -0.012), 0.027 * r), (l[4] - v(0., 0.0, 0.), 0.034 * r)],
                0.01,
            );
            let hoof = smax(hoof, 0.004 - p.y, 0.006);
            let split = (q.x - l[4].x).abs() - 0.003;
            let hoof = smax(hoof, -split.max(p.z - l[4].z), 0.004);
            m = m.u(s(hoof, rgb(0x2a211d), 0.45, 0.2), 0.008);
        }
        // Head.
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.85 {
            let mut d = egg(h, v(0., 0.005 + 0.008, 0.), v(0.077 + 0.012 * cute, 0.078 + 0.014 * cute, 0.1));
            let m0 = v(0., -0.012, -0.07);
            d = smin(
                d,
                limb(h, m0, nose + v(0., 0.002, 0.03), 0.056 + 0.006 * cute, 0.033 + 0.007 * cute),
                0.035,
            );
            d = smin(
                d,
                limb(h, v(0., -0.045, -0.04), nose + v(0., -0.024, 0.045), 0.036, 0.021 + 0.004 * cute),
                0.02,
            );
            d = smin(d, egg(g, v(0.042, -0.02, -0.045), v(0.036, 0.036, 0.045)), 0.025);
            // Brow above the eye, hollow for the eye.
            d = smin(d, egg(g, eye + v(-0.014, eye_size * 0.95, 0.004), v(0.016, 0.01, 0.028)), 0.014);
            d = smax(d, -ball(g, eye + v(0.012, 0., -0.004), eye_size * 0.92), 0.008);
            // Mouth.
            d = smax(d, -egg(h, nose + v(0., -0.03, 0.02), v(0.03, 0.0022, 0.05)), 0.004);
            d += tufts(h, 60., 0.0012);
            let light = ss(-0.012, -0.05, h.y + h.z * 0.12).max(ss(0.05, 0.02, (h - nose).len()) * 0.6);
            let mut col = side.lerp(back, 0.55 * ss(0.03, 0.07, h.y)).lerp(belly, light * 0.9);
            let ring = ss(eye_size * 1.9, eye_size * 1.3, (g - eye - v(0., -eye_size * 0.35, 0.)).len());
            col = col.lerp(belly, ring * 0.35);
            col = col.lerp(rgb(DARK), ss(1.3, 1.12, (g - eye).len() / eye_size));
            let mut head = fur(d, col);
            let mut tip =
                egg(h, nose + v(0., 0.004, 0.002), v(0.027 + 0.005 * cute, 0.021 + 0.003 * cute, 0.022));
            tip = smax(tip, -ball(g, nose + v(0.015, 0.002, -0.022), 0.0065), 0.004);
            head = head.u(s(tip, rgb(0x231a1a), 0.3, 0.15).of(SKIN), 0.006);
            let e = ear(
                g,
                v(0.052, 0.055, 0.035),
                v(0.185, 0.125 + 0.015 * cute, 0.055),
                0.04 + 0.006 * cute,
                v(0.25, 0.1, -1.),
                [side.lerp(back, 0.4), rgb(if cute > 0.5 { 0xe9c9b0 } else { 0x7a665c })],
            );
            head = head.u(e, 0.012);
            if look.antlers != Antlers::None {
                let bone = if look.antlers == Antlers::Ibex {
                    rgb(0x5a4a3c).lerp(rgb(0x8a7660), ss(0.1, 0.4, h.y))
                } else {
                    rgb(0x8a6a48).lerp(rgb(0xe6d6b4), ss(0.2, 0.55, h.y))
                };
                head = head.u(s(antlers(g, look.antlers, 1. - 0.28 * cute), bone, 0.6, 0.8).of(WOOD), 0.008);
            }
            if look.antlers == Antlers::Ibex {
                let beard = limb(h, nose + v(0., -0.05, 0.05), nose + v(0., -0.135, 0.065), 0.02, 0.004);
                head = head.u(fur(beard + tufts(h, 70., 0.004), back * 0.7), 0.012);
            }
            head.d *= frame.size;
            m = m.u(head, 0.035);
        }
        m
    };
    let paint = move |p: V, n: V, mut m: S, open: f32| {
        let h = frame.local(p);
        let head = ss(0.15, 0.11, h.len()).max(ss(0.0, 0.03, h.y));
        if m.kind != FUR || head == 1. {
            return m;
        }
        let b = p - up;
        let q = mx(p);
        let wave = 0.06 * noise(p * 9.);
        let mut col = side.lerp(back, ss(0.98, 1.16, b.y + wave - 0.2 * (b.z + 0.4).min(0.)));
        // Belly, throat, inside of the legs, the mirror under the tail.
        let below = ss(0.35, 0.8, under(q.x, b.y - 0.96) + wave) * ss(0.68, 0.76, b.y) * ss(0.26, 0.12, b.z);
        let middle = -0.3 - 0.6 * (b.y - 1.02).max(0.);
        let throat =
            ss(0.7, 0.97, under(q.x, b.z - middle) + wave) * ss(0.78, 0.86, b.y) * ss(-0.25, -0.35, b.z);
        let mirror = ss(0.16, 0.09, (v(p.x * 1.1, b.y * 0.85, b.z) - v(0., 0.86, 0.56)).len() + wave * 0.3);
        col = col.lerp(belly, below.max(throat * 0.75).max(mirror));
        let down = ss(0.62, 0.3, b.y);
        col = col.lerp(back * 0.62, down * 0.75);
        let tail = ss(0.5, 0.57, b.z) * ss(0.08, 0.05, q.x) * ss(0.86, 0.93, b.y);
        col = col.lerp(back, tail * ss(-0.2, 0.3, n.y + n.z * 0.5));
        if spots {
            let g = v(q.x, b.y * 13., b.z * 11.);
            let row = g.y.floor();
            let near = v(0., g.y - row - 0.5, (g.z + row * 0.5).rem_euclid(1.) - 0.5);
            let on = ss(0.26, 0.17, near.len() * (1. + 0.3 * noise(p * 20.)));
            col =
                col.lerp(rgb(0xf6ead4), on * ss(0.93, 1., b.y) * ss(-0.42, -0.34, b.z) * ss(0.52, 0.44, b.z));
        }
        col = col * (0.94 + 0.2 * fbm(p * 14., 2));
        m.c = col.lerp(m.c, head) * mix(0.8, 1., open);
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.99, 0.33) + up, v(0., 0.98, -0.25) + up],
        thick: 0.17,
        neck: neck[0],
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.08 * frame.size,
        front: [front[0], front[2], front[4]],
        hind: [hind[0], hind[2], hind[4]],
        leg: 0.05,
        tail,
        bushy: 0.04,
    };
    let body = Part {
        name,
        bones: limbs.bones(),
        lo: v(-0.42, -0.02, -1.08),
        hi: v(0.42, if look.antlers == Antlers::None { 1.85 } else { 2.2 }, 0.74),
        cell: 0.0105,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    vec![
        (body, 17_000),
        (eyes(frame.world(eye), eye_size * frame.size, if cute > 0.5 { 0x3a2014 } else { PALE }), 3_500),
    ]
}

fn hare(name: &'static str, coat: [u32; 3], cute: f32) -> Vec<(Part, usize)> {
    let wild = 1. - cute;
    let [back, side, belly] = coat.map(rgb);
    let frame = Frame { at: v(0., 0.315 - 0.01 * cute, -0.165), tilt: 0.2, size: 1. + 0.3 * cute };
    let eye = v(0.043, 0.012, -0.034);
    let eye_size = 0.0145 + 0.0035 * cute - 0.001 * wild;
    let nose = v(0., -0.014, -0.092 + 0.008 * cute);
    let limbs = Limbs {
        trunk: [v(0., 0.18, 0.1), v(0., 0.18, -0.08)],
        thick: 0.09,
        neck: v(0., 0.22, -0.11),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.06 * frame.size,
        front: [v(0.045, 0.16, -0.12), v(0.045, 0.09, -0.135), v(0.045, 0.02, -0.165)],
        hind: [v(0.08, 0.16, 0.1), v(0.095, 0.06, 0.1), v(0.095, 0.02, -0.02)],
        leg: 0.03,
        tail: [v(0., 0.17, 0.22), v(0., 0.19, 0.27)],
        bushy: 0.03,
    };
    let f = move |p: V| {
        let q = mx(p);
        let fat = 1. + 0.12 * cute - 0.2 * wild;
        let mut d = egg(p, v(0., 0.185, 0.085), v(0.1 * fat, 0.135, 0.155));
        d = smin(d, egg(p, v(0., 0.18, -0.07), v(0.075 * fat, 0.105, 0.12)), 0.06);
        d = smin(d, limb(p, v(0., 0.22, -0.1), frame.at, 0.065, 0.05), 0.05);
        d = smin(d, egg(q, v(0.082, 0.125, 0.09), v(0.042 * fat, 0.085, 0.1)), 0.018);
        d = smin(d, limb(q, v(0.092, 0.026, 0.13), v(0.095, 0.023, -0.02), 0.024, 0.023), 0.02);
        let fore = [
            (v(0.045, 0.16, -0.12), 0.036),
            (v(0.043, 0.08, -0.14), 0.024),
            (v(0.043, 0.024, -0.15), 0.02),
            (v(0.043, 0.02, -0.172), 0.021),
        ];
        d = smin(d, path(q, &fore, 0.012), 0.02);
        d += tufts(p, 60., 0.003)
            + wild * 0.0035 * ss(0.4, 1., (p.z * 120.).sin()) * ss(0.04, 0.07, q.x) * ss(0.1, 0.0, p.z);
        let mut m = fur(d, side);
        m = m.u(fur(ball(p, v(0., 0.185, 0.25), 0.043) + tufts(p, 70., 0.007), belly), 0.01);
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.5 {
            let mut d = egg(h, v(0., 0.004, 0.), v(0.056, 0.057, 0.07));
            d = smin(d, egg(h, v(0., -0.016, -0.055), v(0.036, 0.033, 0.036)), 0.025);
            d = smin(d, egg(g, v(0.018, -0.026, -0.068), v(0.02, 0.017, 0.02)), 0.01);
            d = smin(d, egg(g, v(0.034, -0.02, -0.02), v(0.03, 0.032, 0.036)), 0.02);
            d = smax(d, -ball(g, eye + v(0.008, 0., -0.003), eye_size * 0.9), 0.006);
            d = smax(
                d,
                -limb(h, nose + v(0., -0.006, -0.01), nose + v(0., -0.024, 0.), 0.0016, 0.0016),
                0.003,
            );
            d += tufts(h, 90., 0.0012);
            let light = ss(-0.006, -0.03, h.y).max(ss(0.034, 0.02, (h - v(0., -0.02, -0.08)).len()));
            let mut col = side.lerp(back, 0.6 * ss(0.02, 0.05, h.y)).lerp(belly, light * 0.9);
            col = col.lerp(
                belly,
                0.6 * ss(eye_size * 1.9, eye_size * 1.3, (g - eye - v(0., -eye_size * 0.3, 0.)).len()),
            );
            col = col.lerp(rgb(DARK), ss(1.3, 1.12, (g - eye).len() / eye_size));
            let mut head = fur(d, col);
            head = head.u(s(egg(h, nose, v(0.0095, 0.007, 0.007)), rgb(0xd98d86), 0.4, 0.2).of(SKIN), 0.003);
            let tip = v(0.05 + 0.02 * cute + 0.02 * wild, 0.235 - 0.045 * cute, 0.05);
            let mut e = ear(
                g,
                v(0.024, 0.04, 0.018),
                tip,
                0.024 + 0.004 * cute,
                v(0.45, 0., -1.),
                [side, rgb(if cute > 0.5 { 0xeab8a6 } else { 0x7a5f58 })],
            );
            e.c = e.c.lerp(rgb(0x2e221c), ss(0.03, 0.012, (g - tip).len()));
            head = head.u(e, 0.01);
            head.d *= frame.size;
            m = m.u(head, 0.02);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, open: f32| {
        let white = p.z > 0.215 && (p - v(0., 0.185, 0.25)).len() < 0.056;
        let head = ss(0.1, 0.075, frame.local(p).len()).max(ss(0.33, 0.35, p.y));
        if m.kind != FUR || head == 1. || white {
            return m;
        }
        let wave = 0.3 * noise(p * 22.);
        let mut col = side.lerp(back, ss(0.15, 0.29, p.y + 0.06 * wave) * 0.85);
        let below = ss(0.45, 0.85, under(p.x, p.y - 0.17) + wave * 0.4) * ss(0.03, 0.05, p.y);
        let chest = ss(0.6, 0.9, under(p.x, p.z + 0.09) + wave * 0.4) * ss(-0.1, -0.13, p.z);
        col = col.lerp(belly, below.max(chest));
        // Ticked fur: light and dark hairs.
        col = col * (0.95 + 0.2 * noise(p * 95.));
        m.bump = 0.7;
        m.c = col.lerp(m.c, head) * mix(0.8, 1., open);
        m
    };
    let body = Part {
        name,
        bones: limbs.bones(),
        lo: v(-0.16, -0.01, -0.34),
        hi: v(0.16, 0.66, 0.32),
        cell: 0.0042,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    sized(
        vec![
            (body, 11_000),
            (eyes(frame.world(eye), eye_size * frame.size, if cute > 0.5 { 0x4a2a16 } else { PALE }), 3_500),
        ],
        1.25,
    )
}

#[derive(Clone, Copy)]
struct Fox {
    name: &'static str,
    /// Length and width of the ears.
    ears: f32,
    /// Back, belly, legs, tip of the tail, back of the ears.
    coat: [u32; 5],
}

fn fox(Fox { name, ears, coat }: Fox) -> Vec<(Part, usize)> {
    let [back, belly, socks, tip, dark_ear] = coat.map(rgb);
    let frame = Frame { at: v(0., 0.56, -0.36), tilt: 0.22, size: 1.4 };
    let eye = v(0.037, 0.008, -0.057);
    let eye_size = 0.0165;
    let nose = v(0., -0.026, -0.158);
    let front = [v(0.07, 0.36, -0.22), v(0.065, 0.2, -0.23), v(0.062, 0.05, -0.22), v(0.062, 0.024, -0.25)];
    let hind = [
        v(0.06, 0.37, 0.18),
        v(0.08, 0.24, 0.13),
        v(0.068, 0.15, 0.24),
        v(0.068, 0.04, 0.215),
        v(0.068, 0.024, 0.18),
    ];
    let brush = [
        (v(0., 0.42, 0.28), 0.035),
        (v(0.02, 0.38, 0.4), 0.062),
        (v(0.05, 0.32, 0.53), 0.088),
        (v(0.09, 0.32, 0.67), 0.078),
        (v(0.12, 0.38, 0.79), 0.012),
    ];
    let limbs = Limbs {
        trunk: [v(0., 0.4, 0.18), v(0., 0.4, -0.18)],
        thick: 0.1,
        neck: v(0., 0.43, -0.23),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.09,
        front: [front[0], front[1], front[3]],
        hind: [hind[0], hind[2], hind[4]],
        leg: 0.03,
        tail: [brush[0].0, brush[4].0],
        bushy: 0.09,
    };
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.4, -0.16), v(0.1, 0.13, 0.17));
        d = smin(d, egg(p, v(0., 0.4, 0.04), v(0.093, 0.105, 0.22)), 0.06);
        d = smin(d, egg(p, v(0., 0.4, 0.19), v(0.098, 0.12, 0.135)), 0.06);
        d = smin(d, limb(p, v(0., 0.42, -0.2), v(0., 0.52, -0.31), 0.105, 0.085), 0.05);
        d = smin(d, egg(p, v(0., 0.39, -0.29), v(0.07, 0.1, 0.065)), 0.04);
        d = smin(d, egg(q, v(0.065, 0.32, 0.165), v(0.048, 0.1, 0.085)), 0.03);
        let fore = [(front[0], 0.05), (front[1], 0.03), (front[2], 0.025), (front[3], 0.027)];
        d = smin(d, path(q, &fore, 0.015), 0.03);
        let back_leg = [(hind[1], 0.05), (hind[2], 0.026), (hind[3], 0.025), (hind[4], 0.027)];
        d = smin(d, path(q, &back_leg, 0.015), 0.025);
        d += tufts(p, 36., (0.003 + 0.005 * ss(-0.2, -0.32, p.z)) * ss(0.2, 0.34, p.y));
        let mut m = fur(d, back);
        m = m.u(fur(path(p, &brush, 0.05) + tufts(p, 30., 0.013), back), 0.03);
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.5 {
            let mut d = egg(h, v(0., 0.004, 0.), v(0.07, 0.062, 0.075));
            d = smin(d, limb(h, v(0., -0.012, -0.05), nose + v(0., 0., 0.014), 0.04, 0.017), 0.03);
            d = smin(d, limb(h, v(0., -0.032, -0.05), nose + v(0., -0.016, 0.026), 0.026, 0.011), 0.012);
            // Fluffy cheeks.
            d = smin(d, limb(g, v(0.045, -0.018, -0.02), v(0.088, -0.034, 0.02), 0.034, 0.008), 0.022);
            d = smax(d, -ball(g, eye + v(0.007, 0., -0.005), eye_size * 0.9), 0.006);
            d = smax(d, -egg(h, nose + v(0., -0.013, 0.03), v(0.02, 0.0016, 0.045)), 0.003);
            d += tufts(h, 70., 0.0015);
            // White from the cheeks to the muzzle.
            let line = h.y + 0.022 - 0.3 * (g.x - 0.03).max(0.)
                + 0.05 * (h.z + 0.06).min(0.)
                + 0.006 * noise(h * 40.);
            let mut col = back.lerp(belly, ss(0.008, -0.006, line));
            col = col.lerp(belly, 0.75 * ss(0.012, 0.007, (g - v(0.03, 0.043, -0.07)).len()));
            col = col.lerp(rgb(DARK), ss(1.3, 1.12, (g - eye).len() / eye_size));
            let mut head = fur(d, col);
            head = head.u(s(egg(h, nose, v(0.0145, 0.012, 0.013)), rgb(DARK), 0.25, 0.1).of(SKIN), 0.003);
            let ear_tip = v(0.06, 0.055, 0.02) + v(0.028, 0.095, 0.) * ears;
            let mut e = ear(
                g,
                v(0.044, 0.035, 0.015),
                ear_tip,
                0.032 * (0.6 + 0.4 * ears),
                v(0.35, 0., -1.),
                [back, belly],
            );
            let behind = ss(0., 0.012, h.z - 0.014) * ss(0.05, 0.09, h.y);
            e.c = e.c.lerp(dark_ear, behind.max(ss(0.03, 0.01, (g - ear_tip).len())));
            head = head.u(e, 0.012);
            head.d *= frame.size;
            m = m.u(head, 0.03);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, open: f32| {
        let h = frame.local(p);
        let head = ss(0.115, 0.09, h.len())
            .max(ss(0.02, 0.04, h.y))
            .max(ss(-0.01, -0.04, h.z) * ss(0.21, 0.19, h.len()));
        if m.kind != FUR || head == 1. {
            return m;
        }
        let wave = noise(p * 16.);
        let mut col = back;
        if p.z > 0.32 {
            let along = (p.z - 0.61 + 0.03 * wave) + 0.12 * (p.y - 0.32);
            col = col.lerp(back * 0.72, 0.6 * ss(0.4, 0.6, p.z)).lerp(tip, ss(0.03, 0.06, along));
        } else {
            let bib = ss(0.45, 0.75, under(p.x, p.z + 0.2) + 0.1 * wave)
                * ss(0.26, 0.32, p.y)
                * ss(-0.2, -0.25, p.z);
            col = col
                .lerp(belly, bib.max(ss(0.5, 0.85, under(p.x, p.y - 0.4) + 0.1 * wave) * ss(0.25, 0.3, p.y)));
            col = col.lerp(back * 0.8, 0.5 * ss(0.44, 0.52, p.y) * ss(-0.3, -0.1, p.z));
            col = col.lerp(socks, ss(0.25, 0.14, p.y + 0.03 * wave));
        }
        col = col * (0.95 + 0.25 * fbm(p * 22., 2));
        m.c = col.lerp(m.c, head) * mix(0.8, 1., open);
        m
    };
    let body = Part {
        name,
        bones: limbs.bones(),
        lo: v(-0.26, -0.01, -0.7),
        hi: v(0.26, 0.8 + 0.135 * ears, 0.86),
        cell: 0.0068,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    vec![(body, 14_000), (eyes(frame.world(eye), eye_size * frame.size, 0x9a5a1c), 3_500)]
}

/// Distance to the nearest of scattered points, in cells.
pub fn scatter(p: V) -> f32 {
    let f = v(p.x.floor(), p.y.floor(), p.z.floor());
    let mut near = 9f32;
    for i in 0..27 {
        let c = v((i % 3 - 1) as f32, (i / 3 % 3 - 1) as f32, (i / 9 - 1) as f32) + f;
        let h = |s| 0.15 + 0.7 * hash(c.x as i32, c.y as i32, c.z as i32, s);
        near = near.min((c + v(h(1), h(2), h(3)) - p).len());
    }
    near
}

fn hedgehog() -> Vec<(Part, usize)> {
    let (face, nose, eye) = (v(0., 0.1, -0.15), v(0., 0.092, -0.262), v(0.033, 0.124, -0.189));
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, face, v(0.066, 0.064, 0.07));
        d = smin(d, limb(p, face + v(0., -0.006, -0.03), nose + v(0., 0., 0.012), 0.046, 0.012), 0.03);
        d = smin(d, egg(p, v(0., 0.085, 0.02), v(0.095, 0.07, 0.15)), 0.03);
        for z in [-0.085, 0.09] {
            d = smin(
                d,
                path(
                    q,
                    &[
                        (v(0.055, 0.06, z), 0.026),
                        (v(0.058, 0.017, z), 0.018),
                        (v(0.058, 0.016, z - 0.024), 0.017),
                    ],
                    0.01,
                ),
                0.014,
            );
        }
        d = smax(d, -ball(q, eye + v(0.006, 0., -0.004), 0.0125), 0.005);
        d = smax(d, -egg(p, nose + v(0., -0.014, 0.035), v(0.022, 0.0016, 0.04)), 0.003);
        let cream = rgb(0xe7cda4);
        let mut col = cream.lerp(
            rgb(0x8a6446),
            ss(0.012, 0.0, (p.y - nose.y - 0.012 - (p.z - nose.z) * 0.1).abs() - 0.002)
                * ss(0.02, 0., q.x)
                * 0.5,
        );
        col = col.lerp(rgb(DARK), ss(0.018, 0.0155, (q - eye).len()));
        col = col.lerp(rgb(0xe89a86), 0.45 * ss(0.026, 0.008, (q - v(0.044, 0.095, -0.185)).len()));
        let mut m = fur(d + tufts(p, 90., 0.0015), col);
        m = m.u(s(ball(p, nose, 0.0145), rgb(DARK), 0.2, 0.1).of(SKIN), 0.003);
        m = m.u(
            ear(
                q,
                v(0.045, 0.145, -0.135),
                v(0.072, 0.178, -0.135),
                0.018,
                v(0.4, 0., -1.),
                [rgb(0xb98e66), rgb(0xe8b49c)],
            ),
            0.006,
        );
        // The coat of spines ends behind the face.
        let mut coat = egg(p, v(0., 0.115, 0.04), v(0.125, 0.115, 0.172));
        coat = smax(coat, -(p.z + 0.115 + 0.35 * (p.y - 0.1).min(0.04)), 0.02);
        coat = smax(coat, 0.052 - p.y - 0.12 * (p.z - 0.04).abs(), 0.015);
        let near = scatter(v(p.x, p.y, p.z) * 58. - (p - v(0., 0.05, -0.1)) * 12.);
        let spine = (1. - near * 1.4).max(0.);
        let col = rgb(0x4b3626).lerp(rgb(0xf0dcb4), ss(0.25, 0.7, spine));
        m.u(s(coat - 0.026 * spine, col, 0.7, 0.4), 0.004)
    };
    let limbs = Limbs {
        trunk: [v(0., 0.12, 0.11), v(0., 0.12, -0.05)],
        thick: 0.09,
        neck: v(0., 0.11, -0.1),
        head: v(0., 0.1, -0.17),
        nose,
        skull: 0.045,
        front: [v(0.055, 0.07, -0.085), v(0.058, 0.04, -0.085), v(0.058, 0.016, -0.1)],
        hind: [v(0.055, 0.07, 0.09), v(0.058, 0.04, 0.09), v(0.058, 0.016, 0.07)],
        leg: 0.02,
        tail: [v(0., 0.08, 0.17), v(0., 0.08, 0.2)],
        bushy: 0.01,
    };
    let body = Part {
        name: "hedgehog",
        bones: limbs.bones(),
        lo: v(-0.16, -0.01, -0.29),
        hi: v(0.16, 0.265, 0.25),
        cell: 0.0029,
        f: Box::new(f),
        paint: Box::new(|p, n, mut m, open| {
            if m.kind == FUR && p.z > -0.12 {
                m.c = m.c.lerp(rgb(0xb8926a), 0.7);
            }
            m.c = m.c * mix(0.75, 1., open) * (1. - 0.15 * ss(0., -0.8, n.y));
            m
        }),
    };
    sized(vec![(body, 20_000), (eyes(eye, 0.0135, 0x2a1810), 3_500)], 1.2)
}

fn squirrel() -> Vec<(Part, usize)> {
    let (red, cream) = (rgb(0xb4501f), rgb(0xf6e8d0));
    let frame = Frame { at: v(0., 0.335, -0.075), tilt: 0.12, size: 1.12 };
    let (eye, nose) = (v(0.037, 0.008, -0.031), v(0., -0.013, -0.078));
    let nut = v(0., 0.2, -0.155);
    let brush = [
        (v(0., 0.05, 0.11), 0.03),
        (v(0., 0.1, 0.2), 0.058),
        (v(0., 0.24, 0.225), 0.072),
        (v(0., 0.38, 0.19), 0.074),
        (v(0., 0.45, 0.245), 0.056),
        (v(0., 0.41, 0.31), 0.024),
    ];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.12, 0.03), v(0.082, 0.105, 0.092));
        d = smin(d, egg(p, v(0., 0.21, -0.02), v(0.06, 0.085, 0.062)), 0.05);
        d = smin(d, limb(p, v(0., 0.25, -0.03), frame.at, 0.05, 0.042), 0.03);
        d = smin(d, egg(q, v(0.068, 0.09, 0.005), v(0.036, 0.07, 0.07)), 0.014);
        d = smin(d, limb(q, v(0.066, 0.02, 0.05), v(0.07, 0.018, -0.085), 0.02, 0.018), 0.014);
        d = smin(
            d,
            path(
                q,
                &[
                    (v(0.052, 0.235, -0.04), 0.028),
                    (v(0.064, 0.18, -0.09), 0.02),
                    (v(0.024, 0.2, -0.14), 0.013),
                ],
                0.01,
            ),
            0.012,
        );
        let mut m = fur(d + tufts(p, 60., 0.0025), red);
        m = m.u(fur(path(p, &brush, 0.05) + tufts(p * v(1., 0.5, 1.), 42., 0.012), red), 0.012);
        let acorn = egg(p, nut, v(0.022, 0.028, 0.022));
        m = m.u(s(acorn, rgb(0xb9803c), 0.35, 0.2).of(WOOD), 0.002);
        let cap = smax(egg(p, nut + v(0., 0.012, 0.), v(0.027, 0.022, 0.027)), nut.y + 0.008 - p.y, 0.004);
        m = m.u(s(cap, rgb(0x5d4024), 0.8, 1.), 0.002);
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.3 {
            let mut d = egg(h, v(0., 0.004, 0.), v(0.05, 0.05, 0.058));
            d = smin(d, egg(h, v(0., -0.014, -0.045), v(0.028, 0.025, 0.033)), 0.02);
            d = smin(d, egg(g, v(0.028, -0.018, -0.018), v(0.027, 0.026, 0.03)), 0.015);
            d = smax(d, -ball(g, eye + v(0.007, 0., -0.003), 0.0155), 0.005);
            d += tufts(h, 90., 0.001);
            let mut col = red.lerp(cream, ss(-0.012, -0.024, h.y + 0.004 * noise(h * 50.)));
            col = col.lerp(cream, 0.7 * ss(0.03, 0.022, (g - eye - v(0., -0.004, 0.)).len()));
            col = col.lerp(rgb(DARK), ss(1.3, 1.12, (g - eye).len() / 0.0155));
            let mut head = fur(d, col);
            head = head.u(s(egg(h, nose, v(0.0085, 0.0065, 0.006)), rgb(0x3a2220), 0.3, 0.1).of(SKIN), 0.003);
            let e = ear(
                g,
                v(0.028, 0.036, 0.012),
                v(0.042, 0.092, 0.012),
                0.018,
                v(0.35, 0., -1.),
                [red, rgb(0xeab898)],
            );
            head = head.u(e, 0.006);
            // Brushes on the ears.
            let brush = path(
                g,
                &[
                    (v(0.04, 0.075, 0.013), 0.011),
                    (v(0.046, 0.1, 0.017), 0.0105),
                    (v(0.054, 0.14, 0.026), 0.0015),
                ],
                0.006,
            );
            head = head.u(fur(brush + tufts(h * v(1., 0.4, 1.), 160., 0.002), red * 0.5), 0.006);
            head.d *= frame.size;
            m = m.u(head, 0.012);
        }
        m
    };
    let paint = move |p: V, _: V, mut m: S, open: f32| {
        let h = frame.local(p);
        if m.kind != FUR || (p.z < 0.1 && (h.len() < 0.072 || h.y > 0.03)) {
            return m;
        }
        let wave = noise(p * 30.);
        let mut col = red;
        if p.z < 0.1 {
            col = col.lerp(
                cream,
                ss(0.55, 0.8, under(p.x, p.z - 0.02) + 0.1 * wave)
                    * ss(0.058, 0.045, p.x.abs())
                    * ss(0.04, 0.07, p.y),
            );
        } else {
            col = col.lerp(rgb(0xe08a48), 0.55 * ss(0.1, 0.6, noise(p * v(50., 14., 50.)) + 0.3));
        }
        m.c = col * (0.95 + 0.3 * wave) * mix(0.78, 1., open);
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.1, 0.04), v(0., 0.2, -0.01)],
        thick: 0.06,
        neck: v(0., 0.26, -0.03),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.05,
        front: [v(0.05, 0.23, -0.04), v(0.064, 0.18, -0.09), v(0.02, 0.2, -0.145)],
        hind: [v(0.06, 0.1, 0.03), v(0.066, 0.03, 0.04), v(0.07, 0.018, -0.08)],
        leg: 0.025,
        tail: [brush[0].0, brush[4].0],
        bushy: 0.09,
    };
    let body = Part {
        name: "squirrel",
        bones: limbs.bones(),
        lo: v(-0.14, -0.01, -0.2),
        hi: v(0.14, 0.53, 0.36),
        cell: 0.0036,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    sized(vec![(body, 13_000), (eyes(frame.world(eye), 0.0155 * frame.size, 0x2c160c), 3_500)], 1.15)
}

fn duck() -> Vec<(Part, usize)> {
    let head = v(0., 0.36, -0.17);
    let eye = v(0.038, 0.376, -0.196);
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.17, 0.02), v(0.105, 0.095, 0.185));
        d = smin(d, egg(p, v(0., 0.18, -0.09), v(0.085, 0.09, 0.09)), 0.05);
        d = smin(d, limb(p, v(0., 0.19, 0.14), v(0., 0.235, 0.265), 0.055, 0.012), 0.05);
        d = smin(
            d,
            path(p, &[(v(0., 0.2, -0.11), 0.06), (v(0., 0.29, -0.15), 0.041), (head, 0.045)], 0.03),
            0.04,
        );
        d = smin(d, egg(p, head + v(0., 0.004, -0.008), v(0.052, 0.054, 0.06)), 0.02);
        d = smax(d, -ball(q, eye + v(0.007, 0., -0.003), 0.0115), 0.004);
        let mut m = fur(d + tufts(p, 50., 0.0015), rgb(0xd8d4cb));
        // Folded wings.
        let fold = 0.001 * (p.z * 150. + p.y * 170.).sin();
        let wing = egg((q - v(0.092, 0.185, 0.055)).rz(-0.2), v(0., 0., 0.), v(0.024, 0.066, 0.155)) + fold;
        m = m.u(fur(wing, rgb(0x9c8f80)), 0.008);
        // Bill, a little open to a smile.
        let bill = egg(p, head + v(0., -0.012, -0.082), v(0.027, 0.0105, 0.04));
        let bill = smin(bill, egg(p, head + v(0., 0., -0.055), v(0.02, 0.018, 0.02)), 0.014);
        let bill = smax(bill, -egg(p, head + v(0., -0.016, -0.09), v(0.035, 0.0014, 0.045)), 0.003);
        m = m.u(s(bill, rgb(0xf0b02e), 0.35, 0.2).of(SKIN), 0.003);
        let mut foot = path(
            q,
            &[
                (v(0.045, 0.1, 0.03), 0.016),
                (v(0.047, 0.03, 0.025), 0.0095),
                (v(0.047, 0.012, 0.015), 0.0095),
            ],
            0.006,
        );
        for x in [-0.028, 0., 0.028] {
            foot = smin(
                foot,
                limb(q, v(0.047, 0.01, 0.015), v(0.047 + x, 0.006, -0.05 + x.abs() * 0.35), 0.0075, 0.0055),
                0.013,
            );
        }
        m.u(s(smax(foot, 0.001 - p.y, 0.002), rgb(0xf08a2c), 0.5, 0.5).of(SKIN), 0.004)
    };
    let paint = move |p: V, n: V, mut m: S, open: f32| {
        if m.kind != FUR {
            return m;
        }
        let q = mx(p);
        let wave = 0.012 * noise(p * 45.);
        let (green, white, brown) = (rgb(0x11694a), rgb(0xf6f2ea), rgb(0x6e3f28));
        if p.y > 0.262 - (p.z + 0.13) * 0.4 && p.z < -0.05 {
            let ring = ss(0.018, 0.013, p.y - 0.262 + (p.z + 0.13) * 0.4);
            m.c = green.lerp(rgb(0x1d4e8a), 0.5 * ss(0.2, 0.8, n.y)).lerp(white, ring);
            m.c = m.c.lerp(rgb(DARK), ss(0.0165, 0.0145, (q - eye).len()));
            m.rough = 0.45;
        } else if q.x > 0.088 && p.y > 0.12 && (p.z - 0.055).abs() < 0.15 {
            let band = ss(0.022, 0.018, (p.z - 0.1 + wave).abs()) * ss(0.18, 0.165, p.y);
            let edge = ss(0.029, 0.026, (p.z - 0.1 + wave).abs()) * ss(0.19, 0.175, p.y);
            m.c = rgb(0xa79683).lerp(rgb(0x75655a), 0.4 + 0.4 * (p.z * 150. + p.y * 170.).sin());
            m.c = m.c.lerp(white, edge).lerp(rgb(0x2a55b0), band);
        } else {
            m.c = rgb(0xded9d0).lerp(brown, ss(-0.055, -0.085, p.z + wave));
            m.c = m.c.lerp(rgb(0x26262a), ss(0.165, 0.185, p.z + wave) * ss(0.15, 0.19, p.y));
        }
        m.c = m.c * mix(0.8, 1., open) * (0.96 + 0.15 * noise(p * 60.));
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.17, 0.12), v(0., 0.17, -0.07)],
        thick: 0.09,
        neck: v(0., 0.22, -0.12),
        head,
        nose: head + v(0., -0.01, -0.12),
        skull: 0.045,
        front: [v(0.09, 0.2, -0.07), v(0.105, 0.19, 0.05), v(0.1, 0.19, 0.19)],
        hind: [v(0.045, 0.1, 0.03), v(0.047, 0.05, 0.026), v(0.047, 0.01, -0.03)],
        leg: 0.015,
        tail: [v(0., 0.2, 0.17), v(0., 0.235, 0.27)],
        bushy: 0.02,
    };
    let body = Part {
        name: "duck",
        bones: limbs.bones(),
        lo: v(-0.18, -0.01, -0.32),
        hi: v(0.18, 0.44, 0.31),
        cell: 0.0042,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    vec![(body, 10_000), (eyes(eye, 0.0125, 0x1a100c), 3_500)]
}

fn penguin() -> Vec<(Part, usize)> {
    let head = v(0., 0.52, -0.02);
    let eye = v(0.05, 0.53, -0.083);
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.235, 0.), v(0.165, 0.215, 0.15));
        d = smin(d, egg(p, v(0., 0.4, -0.005), v(0.115, 0.13, 0.108)), 0.08);
        d = smin(d, egg(p, head, v(0.104, 0.098, 0.1)), 0.05);
        d = smin(d, limb(p, v(0., 0.1, 0.11), v(0., 0.035, 0.18), 0.045, 0.012), 0.04);
        d = smax(d, -ball(q, eye + v(0.007, 0., -0.006), 0.0165), 0.005);
        let mut m = fur(d + tufts(p, 45., 0.002), rgb(0x23262f));
        // Wings stand off a little.
        let w = (q - v(0.128, 0.42, 0.)).rz(0.32);
        m = m.u(fur(egg(w, v(0.012, -0.12, 0.), v(0.019, 0.145, 0.05)), rgb(0x23262f)), 0.02);
        let bill = path(
            p,
            &[
                (head + v(0., -0.012, -0.08), 0.019),
                (head + v(0., -0.016, -0.115), 0.013),
                (head + v(0., -0.028, -0.142), 0.004),
            ],
            0.01,
        );
        let bill = smax(bill, -egg(p, head + v(0., -0.02, -0.12), v(0.03, 0.0014, 0.035)), 0.003);
        m = m.u(s(bill, rgb(0xf08c32), 0.35, 0.2).of(SKIN), 0.004);
        let mut foot = egg(q, v(0.066, 0.02, -0.06), v(0.036, 0.018, 0.05));
        for x in [-0.024, 0., 0.024] {
            foot = smin(
                foot,
                limb(
                    q,
                    v(0.066 + x * 0.6, 0.018, -0.07),
                    v(0.066 + x, 0.012, -0.125 + x.abs() * 0.5),
                    0.014,
                    0.009,
                ),
                0.008,
            );
        }
        m.u(s(smax(foot, 0.001 - p.y, 0.003), rgb(0xe88430), 0.55, 0.6).of(SKIN), 0.008)
    };
    let paint = move |p: V, n: V, mut m: S, open: f32| {
        if m.kind != FUR {
            return m;
        }
        let q = mx(p);
        let wave = 0.012 * noise(p * 30.);
        let (black, white) = (rgb(0x252936), rgb(0xfaf6ee));
        let wing = q.x > 0.125 + 0.32 * (0.4 - p.y).max(0.) && p.y < 0.47 && p.y > 0.12 && p.z.abs() < 0.055;
        let mut white_on = if p.y < 0.44 {
            // A round belly, narrower at the neck.
            ss(0.012, -0.012, q.x - 0.118 + 0.9 * (p.y - 0.36).max(0.) + 0.4 * wave) * ss(0.0, -0.03, p.z)
        } else {
            // Heart-shaped face.
            ss(0.004, -0.006, v(q.x - 0.038, p.y - 0.52, 0.).len() - 0.047 + 0.3 * wave)
                * ss(-0.02, -0.04, p.z)
        };
        if wing {
            white_on = ss(-0.2, -0.6, n.x * p.x.signum()) * 0.9;
        }
        m.c = black.lerp(white, white_on);
        let sun =
            ss(0.034, 0.028, v((q.x - 0.085) * 0.9, p.y - 0.43 - 0.5 * (q.x - 0.085), 0.).len() + 0.4 * wave)
                * ss(0., -0.03, p.z);
        m.c = m.c.lerp(rgb(0xf9c046), sun);
        m.c = m.c.lerp(rgb(0xf2a08c), 0.5 * ss(0.022, 0.01, (q - v(0.066, 0.497, -0.085)).len()));
        m.c = m.c.lerp(rgb(DARK), ss(0.0215, 0.0195, (q - eye).len()));
        m.bump = 0.35;
        m.c = m.c * mix(0.8, 1., open);
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.2, 0.), v(0., 0.4, 0.)],
        thick: 0.11,
        neck: v(0., 0.44, 0.),
        head,
        nose: head + v(0., -0.02, -0.14),
        skull: 0.08,
        front: [v(0.12, 0.43, 0.), v(0.165, 0.3, 0.), v(0.2, 0.17, 0.)],
        hind: [v(0.06, 0.08, 0.), v(0.066, 0.04, -0.01), v(0.066, 0.015, -0.1)],
        leg: 0.02,
        tail: [v(0., 0.09, 0.13), v(0., 0.035, 0.18)],
        bushy: 0.015,
    };
    let body = Part {
        name: "penguin",
        bones: limbs.bones(),
        lo: v(-0.27, -0.01, -0.19),
        hi: v(0.27, 0.65, 0.22),
        cell: 0.0056,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    vec![(body, 11_000), (eyes(eye, 0.0175, 0x2a1a12), 3_500)]
}

pub fn all() -> Vec<Vec<(Part, usize)>> {
    let red = [0x7a4524, 0xa9683a, 0xf0dcbc];
    let stag = Deer { name: "stag", antlers: Antlers::Stag, spots: false, coat: red, cute: 1. };
    let grey = [0x5f5148, 0x9a8a7c, 0xf4efe6];
    vec![
        deer(stag),
        deer(Deer { name: "doe", antlers: Antlers::None, coat: [0x8a5028, 0xb87642, 0xf4e2c4], ..stag }),
        sized(
            deer(Deer {
                name: "fawn",
                antlers: Antlers::None,
                spots: true,
                coat: [0x9a5a2c, 0xc07a42, 0xf8e8cc],
                cute: 1.,
            }),
            0.58,
        ),
        deer(Deer { name: "reindeer", antlers: Antlers::Reindeer, coat: grey, ..stag }),
        hare("hare", [0x7d5c3c, 0xb08a5e, 0xf8eedc], 1.),
        hare("snow_hare", [0xe4e6ea, 0xf2f3f5, 0xffffff], 1.),
        hare("gaunt_hare", [0x2e2b2e, 0x57504e, 0x9a938a], 0.),
        deer(Deer { name: "gaunt_stag", coat: [0x231f22, 0x4a4140, 0x8a8078], cute: 0., ..stag }),
        boar(),
        fox(Fox { name: "fox", ears: 1.0, coat: [0xc4581c, 0xfaf0e0, 0x2c1c18, 0xfcf6ec, 0x2a1a16] }),
        sized(
            fox(Fox { name: "fennec", ears: 1.9, coat: [0xdcb27a, 0xfdf4e2, 0xe6c596, 0x4a3426, 0xc89a62] }),
            0.72,
        ),
        hedgehog(),
        squirrel(),
        duck(),
        penguin(),
        sized(
            deer(Deer { name: "ibex", antlers: Antlers::Ibex, coat: [0x5c4a3a, 0x9c8468, 0xeee2cc], ..stag }),
            0.78,
        ),
    ]
}

/// Boar of the mire below: a wedge of a head with tusks, a high mane of bristles, moss and mud on its back.
fn boar() -> Vec<(Part, usize)> {
    let [back, side, belly] = [0x1d1a19, 0x3d3531, 0x5d5048].map(rgb);
    let frame = Frame { at: v(0., 0.68, -0.56), tilt: 0.42, size: 1. };
    let (eye, eye_size) = (v(0.108, 0.052, -0.125), 0.019);
    let nose = v(0., -0.075, -0.4);
    let front = [v(0.13, 0.6, -0.34), v(0.135, 0.33, -0.35), v(0.13, 0.03, -0.37)];
    let hind = [v(0.12, 0.6, 0.38), v(0.13, 0.31, 0.42), v(0.125, 0.03, 0.4)];
    let tail = [v(0., 0.72, 0.58), v(0.02, 0.45, 0.66)];
    let f = move |p: V| {
        let q = mx(p);
        let mut d = egg(p, v(0., 0.7, -0.24), v(0.2, 0.29, 0.31));
        d = smin(d, egg(p, v(0., 0.64, 0.12), v(0.175, 0.215, 0.36)), 0.12);
        d = smin(d, egg(p, v(0., 0.64, 0.38), v(0.165, 0.205, 0.22)), 0.1);
        d = smin(d, limb(p, v(0., 0.76, -0.35), frame.at, 0.2, 0.14), 0.1);
        for [a, b, c] in [front, hind] {
            let back = if a.z > 0. { 0.05 } else { 0. };
            let knee = b + v(0., 0., back);
            d = smin(d, egg(q, a.lerp(b, 0.25), v(0.085, 0.2, 0.13 + back * 0.6)), 0.06);
            let bones = [
                (a, 0.1),
                (b.lerp(a, 0.35), 0.075),
                (knee, 0.056),
                (knee.lerp(c, 0.5), 0.043),
                (c + v(0., 0.04, 0.015), 0.042),
            ];
            d = smin(d, path(q, &bones, 0.03), 0.05);
        }
        d += 0.005
            * ss(0., 1., (p.z * 55.).sin())
            * ss(0.1, 0.16, q.x)
            * ss(-0.05, 0.05, p.z)
            * ss(0.35, 0.25, p.z);
        d += tufts(p, 24., 0.011 * ss(0.3, 0.6, p.y));
        let mut m = fur(d, side);
        // The mane stands up from the head to the hips.
        let top =
            0.99 - 0.28 * (p.z + 0.24).abs().powf(1.3) + 0.03 * (p.z * 70.).sin() + 0.03 * noise(p * 20.);
        let mane =
            smax(smax(q.x - 0.035 + 0.12 * (p.y - 0.85).max(0.), p.y - top - 0.07, 0.02), 0.7 - p.y, 0.02);
        let mane = smax(mane, (p.z + 0.12).abs() - 0.48, 0.05);
        m = m.u(fur(mane * 0.7 + 0.006 * (p.z * 190. + p.y * 30.).sin(), back * 0.8), 0.03);
        m = m.u(fur(limb(p, tail[0], tail[1], 0.018, 0.012), back), 0.02);
        m = m.u(
            fur(egg(p, tail[1] - v(0., 0.03, 0.), v(0.022, 0.06, 0.022)) + tufts(p, 60., 0.01), back),
            0.01,
        );
        for l in [front, hind] {
            let hoof = smax(
                limb(q, l[2] + v(0., 0.02, 0.), l[2] - v(0., 0., 0.025), 0.038, 0.036),
                0.004 - p.y,
                0.006,
            );
            let hoof = smax(hoof, -((q.x - l[2].x).abs() - 0.004).max(p.z - l[2].z), 0.004);
            m = m.u(s(hoof, rgb(0x1c1614), 0.45, 0.2), 0.008);
        }
        let h = frame.local(p);
        let g = mx(h);
        if h.len() < 0.7 {
            let mut d = egg(h, v(0., 0.02, 0.0), v(0.135, 0.145, 0.17));
            d = smin(d, limb(h, v(0., 0., -0.08), nose, 0.11, 0.055), 0.06);
            d = smin(d, limb(h, v(0., -0.09, -0.05), nose + v(0., -0.045, 0.09), 0.075, 0.035), 0.03);
            d = smin(d, egg(g, v(0.095, -0.03, -0.04), v(0.06, 0.08, 0.09)), 0.04);
            d = smin(d, egg(g, eye + v(-0.01, 0.02, 0.01), v(0.03, 0.016, 0.045)), 0.02);
            d = smax(d, -ball(g, eye + v(0.008, 0., -0.003), eye_size), 0.006);
            d = smax(d, -egg(h, nose + v(0., -0.05, 0.08), v(0.07, 0.004, 0.1)), 0.006);
            d += tufts(h, 40., 0.005 * ss(-0.3, -0.1, h.z));
            let mut head =
                fur(d, side.lerp(back, ss(-0.02, 0.1, h.y)).lerp(belly, 0.5 * ss(-0.15, -0.3, h.z)));
            let disc = smax(h.x.hypot(h.y - nose.y) - 0.062, (h.z - nose.z + 0.035).abs() - 0.022, 0.014);
            let disc = smax(disc, -egg(g, nose + v(0.024, 0.004, -0.06), v(0.012, 0.017, 0.03)), 0.005);
            head = head.u(s(disc, rgb(0x6a4a46), 0.35, 0.3).of(SKIN), 0.012);
            let tusk = |x: f32, k: f32| {
                [
                    (v(x, -0.1, -0.29), 0.019 * k),
                    (v(x + 0.045 * k, -0.095, -0.33), 0.017 * k),
                    (v(x + 0.065 * k, -0.03 * k, -0.36), 0.012 * k),
                    (v(x + 0.045 * k, 0.04 * k, -0.35), 0.003),
                ]
            };
            let teeth = path(g, &tusk(0.05, 1.25), 0.01).min(path(
                g,
                &tusk(0.055, 0.7).map(|(a, r)| (a + v(0., 0.01, 0.06), r)),
                0.01,
            ));
            head = head.u(s(teeth, rgb(0xe0d2ac), 0.3, 0.1), 0.003);
            let e = ear(
                g,
                v(0.085, 0.12, 0.04),
                v(0.17, 0.27, 0.06),
                0.045,
                v(0.5, 0., -1.),
                [back, rgb(0x5a4440)],
            );
            head = head.u(e, 0.015);
            m = m.u(head, 0.05);
        }
        m
    };
    let paint = move |p: V, n: V, mut m: S, open: f32| {
        if m.kind != FUR {
            return m;
        }
        let wet = ss(0.38, 0.24, p.y + 0.08 * noise(p * 9.));
        let moss = ss(0.05, 0.4, noise(p * 6.) + 0.3 * noise(p * 17.))
            * ss(0.35, 0.8, n.y)
            * ss(0.75, 0.85, p.y)
            * ss(-0.5, -0.4, p.z);
        let c = m.c.lerp(back, 0.6 * ss(0.65, 0.85, p.y)) * (0.85 + 0.5 * noise(p * 50.).abs());
        m.c = c.lerp(rgb(0x3a2c20), wet * 0.8).lerp(rgb(0x3c4a26), moss * 0.8) * mix(0.75, 1., open);
        m.rough = mix(m.rough, 0.4, wet);
        m
    };
    let limbs = Limbs {
        trunk: [v(0., 0.66, 0.34), v(0., 0.7, -0.2)],
        thick: 0.2,
        neck: v(0., 0.74, -0.38),
        head: frame.at,
        nose: frame.world(nose),
        skull: 0.14,
        front,
        hind,
        leg: 0.06,
        tail,
        bushy: 0.04,
    };
    let body = Part {
        name: "mire_boar",
        bones: limbs.bones(),
        lo: v(-0.34, -0.02, -1.08),
        hi: v(0.34, 1.16, 0.76),
        cell: 0.0095,
        f: Box::new(f),
        paint: Box::new(paint),
    };
    vec![(body, 17_000), (eyes(frame.world(eye), eye_size, PALE), 3_500)]
}
