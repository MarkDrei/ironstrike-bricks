//! The residents Marla, Bolko, Nimm and the siblings (`bricks_world::residents`) and the ferryman, like figures of an animated film
//! (style chosen by the user). They stand on y = 0 and look towards -z, arms hanging down.

use crate::ferrymen::{POLE, grip, pole};
use crate::mesh::{Bone, Part};
use crate::sdf::*;

/// Where the joints are. Hands and feet are mirrored.
struct Frame {
    hips: f32,
    chest: f32,
    head: V,
    /// Radius of the head.
    size: f32,
    /// Shoulder, elbow, wrist.
    arm: [V; 3],
    foot: f32,
    /// Thickness of the body.
    wide: f32,
}

pub fn all() -> Vec<Vec<(Part, usize)>> {
    let people: [(&'static str, &'static Frame, fn(V) -> S, Face); 12] = [
        ("lumm", &LUMM, |p| sibling(p, 0), LUMM_FACE),
        ("fenn", &LUMM, |p| sibling(p, 1), LUMM_FACE),
        ("ilk", &LUMM, |p| sibling(p, 2), LUMM_FACE),
        ("marla", &MARLA, marla, MARLA_FACE),
        ("marla_dark", &LAME, marla_dark, DARK_FACE),
        ("bolko", &BOLKO, bolko, BOLKO_FACE),
        ("bolko_dark", &BOLKO, bolko_dark, IRON_FACE),
        ("nimm", &NIMM, nimm, NIMM_FACE),
        ("korbin", &KORBIN, korbin, KORBIN_FACE),
        ("korbin_dark", &KORBIN, korbin_dark, HUNGRY_FACE),
        ("knut", &KNUT, knut, KNUT_FACE),
        ("knut_dark", &MISER, knut_dark, MISER_FACE),
    ];
    let build = |(name, at, body, face): (&'static str, &'static Frame, fn(V) -> S, Face)| {
        let light = if name.ends_with("_dark") { 0.02 } else { 0.026 };
        let part = |name, lo, hi, cell, f| Part {
            name,
            bones: bones(at),
            lo,
            hi,
            cell,
            f,
            paint: Box::new(move |_, _, q, _| friendly(q, light)),
        };
        let r = at.size * 1.12;
        let head = move |p: V| scaled(head((p - at.head) * (1. / at.size), &face), at.size);
        let mut parts = vec![
            (
                part(
                    name,
                    v(-0.45, -0.02, -0.42),
                    v(0.45, if name.starts_with("korbin") { 2.1 } else { 1.86 }, 0.48),
                    0.005,
                    Box::new(body),
                ),
                26_000,
            ),
            // The face is drawn into the colours, that needs a finer grid.
            (part("face", at.head - v(r, r, r), at.head + v(r, r, r), 0.0022, Box::new(head)), 11_000),
        ];
        if name == "marla_dark" {
            let mut own =
                part("crutches", v(-0.45, -0.01, -0.2), v(0.45, 1.12, 0.14), 0.004, Box::new(crutches));
            // They go with the arms, and nothing else does with them.
            for (i, bone) in own.bones.iter_mut().enumerate() {
                let x = [0.3, -0.3].get(i.wrapping_sub(3)).copied().unwrap_or(9.);
                bone.segments = vec![(v(x, 0., 0.), v(x, 1., 0.), 0.1)];
            }
            parts.push((own, 7_000));
        }
        parts
    };
    people.map(build).into()
}

/// A little light of their own keeps the colours clear and the faces readable in dark rooms.
fn friendly(q: S, light: f32) -> S {
    let bright = q.c.x.max(q.c.y).max(q.c.z).max(1e-4);
    if q.glow.len() > 0.03 { q } else { S { glow: q.c * (light / bright), ..q } }
}

/// Hips with the skirt of the coat, chest, head, arms, legs.
fn bones(at: &Frame) -> Vec<Bone> {
    let neck = v(0., at.head.y - at.size, 0.);
    let braid = |x: f32| (at.head + v(x, -0.1, 0.02), at.head + v(x * 0.96, -0.23, -0.03), 0.03);
    let mut skull = vec![(at.head - v(0., at.size * 0.25, 0.), at.head + v(0., 0.1, 0.02), at.size)];
    if at.size == MARLA.size {
        skull.extend([braid(0.18), braid(-0.18)]);
    }
    let hips = v(0., at.hips, 0.);
    let mut all = vec![
        (-1, hips, vec![(hips - v(0., 0.16, 0.), hips + v(0., 0.04, 0.), at.wide * 1.1)]),
        (0, hips + v(0., 0.08, 0.), vec![(v(0., at.chest, 0.), neck - v(0., 0.1, 0.), at.wide)]),
        (1, neck, skull),
    ];
    for side in [1., -1.] {
        let [a, b, c] = at.arm.map(|p| v(p.x * side, p.y, p.z));
        all.push((1, a, vec![(a, b, 0.05), (b, c + (c - b).norm() * 0.1, 0.055)]));
    }
    for x in [at.foot, -at.foot] {
        all.push((0, v(x, at.hips - 0.06, 0.), vec![(v(x, at.hips - 0.36, 0.), v(x, 0.05, -0.02), 0.08)]));
    }
    all.into_iter().map(|(parent, pivot, segments)| Bone { parent, pivot, segments }).collect()
}

fn mx(p: V) -> V {
    v(p.x.abs(), p.y, p.z)
}
fn scaled(m: S, k: f32) -> S {
    S { d: m.d * k, ..m }
}
/// Distance to an ellipse, about.
fn oval(x: f32, y: f32, a: f32, b: f32) -> f32 {
    ((x / a).hypot(y / b) - 1.) * a.min(b)
}
fn strands(p: V, k: f32) -> f32 {
    let w = p + v(noise(p * 6.), 0., noise(p * 6. + v(4., 0., 0.))) * 0.04;
    noise(w * v(k, k * 0.1, k)) * 0.65 + noise(w * v(k * 2.1, k * 0.15, k * 2.1)) * 0.35
}

struct Face {
    skin: u32,
    blush: u32,
    /// Half width and height.
    eye: (f32, f32),
    iris: u32,
    nose: f32,
    /// Size of the laughing mouth; 0 = closed, a small smile; below 0 = sad, with heavy lids.
    mouth: f32,
    /// Full cheeks and chin.
    round: f32,
    brow: u32,
    /// Thickness of the brows.
    thick: f32,
    /// Eyes that shine in the dark.
    shining: bool,
    /// Brows drawn together over narrow eyes.
    grim: bool,
}

/// A head of radius 1 around the origin.
fn head(h: V, f: &Face) -> S {
    let q = mx(h);
    let mut d = egg(h, v(0., 0.06, 0.04), v(0.88, 0.92, 0.9));
    d = smin(d, egg(h, v(0., -0.36, -0.1), v(0.62 + 0.2 * f.round, 0.5, 0.68)), 0.3);
    d = smin(d, ball(q, v(0.44, -0.3, -0.5), 0.27 + 0.03 * f.round), 0.22);
    d = smin(d, egg(q, v(0.9, -0.1, 0.06), v(0.1, 0.2, 0.15)), 0.06);
    d = smax(d, -egg(q, v(0.96, -0.09, 0.0), v(0.06, 0.12, 0.08)), 0.05);
    // Shallow sockets keep the eyes in the face.
    let (a, b) = f.eye;
    d = smax(d, -egg(q, v(EYE, 0., -1.02), v(a * 1.25, b * 1.2, 0.24)), 0.12);
    let bend = 0.55 * h.x * h.x;
    let lip = if f.mouth > 0. {
        smax(oval(h.x, h.y + 0.47, 0.27 * f.mouth, 0.2 * f.mouth), h.y + 0.475 - bend, 0.02)
    } else {
        9.
    };
    let front = ss(-0.3, -0.5, h.z);
    d += 0.06 * ss(0.0, -0.05, lip) * front;
    let blush = (q - v(0.5, -0.3, -0.72)).len();
    let mut c = rgb(f.skin).lerp(rgb(f.blush), 0.55 * ss(0.3, 0.06, blush));
    let nose = v(0., -0.19, -0.9);
    d = smin(d, egg(h, nose, v(f.nose, f.nose * 0.85, f.nose)), 0.07);
    c = c.lerp(rgb(f.blush), 0.4 * ss(0.12 + f.nose * 0.8, 0.06, (h - nose - v(0., 0., -0.1)).len()));
    if f.mouth > 0. {
        let tongue = ss(0.03, -0.02, oval(h.x, h.y + 0.47 + 0.21 * f.mouth, 0.16 * f.mouth, 0.1 * f.mouth));
        let teeth = ss(0.01, -0.01, smax(lip + 0.022, -(h.y + 0.535 - bend * 1.2), 0.01));
        let inner = rgb(0x7c1f22).lerp(rgb(0xf0736a), tongue).lerp(rgb(0xfffaf0), teeth);
        c = c.lerp(rgb(0xb4533f), front * ss(0.03, 0.012, lip.abs()));
        c = c.lerp(inner, front * ss(0.006, -0.006, lip));
    } else {
        // Corners a little up, and a dent at each end.
        let bend = if f.mouth < 0. { -1.0 } else { 1.1 };
        let line = (h.y + 0.5 - bend * h.x * h.x).abs().max((q.x - 0.15) * 0.8);
        c = c.lerp(rgb(f.blush) * 0.35, front * ss(0.03, 0.012, line));
        d += 0.02 * front * ss(0.03, 0., line);
    }
    s(d, c, 0.55, 0.1).of(SKIN).u(eyes(h, f), 0.)
}

/// The eyes sit this far from the middle.
const EYE: f32 = 0.35;

fn eyes(h: V, f: &Face) -> S {
    let q = mx(h);
    let (a, b) = f.eye;
    let d = egg(q, v(EYE, 0., -0.62), v(a, b, 0.2 + 0.05 * f.round));
    let (x, y) = (q.x - EYE + 0.02, h.y + 0.01);
    let mut c = rgb(0xfffdf8);
    let r = oval(x, y, a * 0.7, b * 0.74);
    let iris = rgb(f.iris).lerp(rgb(f.iris) * 0.2, ss(-0.3 * b, 0.6 * b, y));
    c = c.lerp(iris, ss(0.008, -0.008, r));
    c = c.lerp(rgb(f.iris) * 1.5, 0.7 * ss(0., -0.03, r) * ss(-0.1 * b, -0.6 * b, y));
    c = c.lerp(rgb(0x07090d), ss(0.008, -0.008, oval(x, y, a * 0.36, b * 0.42)));
    // Both eyes shine on the same side.
    let side = h.x - EYE * h.x.signum();
    let shine = oval(side - 0.25 * a, h.y - 0.32 * b, a * 0.22, b * 0.22);
    let small = oval(side + 0.25 * a, h.y + 0.36 * b, a * 0.11, b * 0.11);
    let g = ss(0.006, -0.006, shine.min(small));
    let mut m = S { glow: v(0.5, 0.5, 0.5) * g, ..s(d, c.lerp(rgb(0xffffff), g), 0.12, 0.) };
    if f.shining {
        let light = ss(0.02, -0.06, r);
        m = lit(d, rgb(0x0b1a1c).lerp(rgb(0x9ff5e6), light), v(0.2, 0.9, 0.78) * light);
    }
    let sad = f.mouth < 0. && !f.grim;
    let narrow = sad || f.grim;
    if narrow {
        // Sad lids hang on the outside, grim ones towards the nose.
        let lid = if sad { h.y - 0.3 * (b - q.x + EYE) } else { h.y - 0.22 * b - 0.5 * (q.x - EYE) };
        let over = ss(-0.012, 0.012, lid);
        m.c = m.c.lerp(rgb(f.skin) * 0.82, over).lerp(rgb(0x241a22), ss(0.03, 0.014, lid.abs()));
        m.glow = m.glow * (0.2 * (1. - over));
        m.rough = mix(m.rough, 0.6, over);
    }
    // Upper lid with a lash.
    let line: [(V, f32); 7] = std::array::from_fn(|i| {
        let t = i as f32 / 6. * 2.5 + 0.32;
        let out = t.cos().max(0.);
        let p = v(EYE + a * 1.02 * t.cos(), b * 1.02 * t.sin(), -0.72 - 0.05 * t.sin() + 0.12 * out);
        (p, 0.028 + 0.016 * out)
    });
    let lash = limb(q, line[0].0, line[0].0 + v(0.075, 0.05, 0.03), 0.026, 0.008);
    // The edge of a heavy lid is dark already.
    if !narrow {
        m = m.u(s(path(q, &line, 0.01).min(lash), rgb(0x3a2018), 0.7, 0.), 0.);
    }
    let up = b + 0.13;
    let [inner, outer] = match () {
        _ if f.grim => [-0.15, -0.04],
        _ if sad => [0.13, -0.1],
        _ => [0.05, -0.03],
    };
    let middle = if f.grim { 0.0 } else { 0.075 };
    let brow = [
        (
            v(EYE - a * if f.grim { 1.15 } else { 0.6 }, up + inner, if f.grim { -0.95 } else { -0.85 }),
            0.026 * f.thick,
        ),
        (v(EYE + 0.02, up + middle, -0.81 - if f.grim { 0.05 } else { 0. }), 0.036 * f.thick),
        (v(EYE + a * 1.05, up + outer, -0.68), 0.014 * f.thick),
    ];
    m.u(s(path(q, &brow, 0.05), rgb(f.brow), 0.8, 0.2).of(HAIR), 0.)
}

/// A rubber boot whose sole is at 0, `k` its size.
fn boot(p: V, k: f32, c: u32, trim: u32) -> S {
    let q = p * (1. / k);
    let mut d = limb(q, v(0., 0.95, 0.03), v(0., 0.3, 0.06), 0.36, 0.3);
    d = smin(d, egg(q, v(0., 0.26, -0.26), v(0.35, 0.27, 0.5)), 0.16);
    d = smax(d, (q.y - 1.05).max(0.02 - q.y), 0.04);
    let mut m = s(d, rgb(c), 0.25, 0.05);
    let rim = smax((q.x.hypot(q.z - 0.03) - 0.37).abs() - 0.045, (q.y - 1.02).abs() - 0.07, 0.04);
    m = m.u(s(rim, rgb(trim), 0.4, 0.05), 0.02);
    let flat = v(q.x, 0., q.z);
    let sole = egg(flat, v(0., 0., -0.2), v(0.4, 1., 0.62)).min(ball(flat, v(0., 0., 0.08), 0.36));
    m = m.u(s(smax(sole, (q.y - 0.07).abs() - 0.07, 0.03), rgb(trim), 0.5, 0.1), 0.);
    scaled(m, k)
}

/// A small round hand: palm at the origin, fingers down, thumb to -z.
fn hand(q: V, k: f32) -> f32 {
    let q = q * (1. / k);
    let mut d = egg(q, v(0., 0., 0.), v(0.42, 0.6, 0.6));
    for i in 0..4 {
        let z = (i as f32 - 1.5) * 0.31;
        let long = [0.7, 0.86, 0.82, 0.62][i];
        d = smin(d, limb(q, v(0., -0.3, z * 0.95), v(-0.12, -0.3 - long, z * 1.15), 0.2, 0.17), 0.09);
    }
    let thumb = [(v(0., 0.1, -0.4), 0.2), (v(-0.08, -0.25, -0.82), 0.19), (v(-0.16, -0.5, -0.86), 0.16)];
    smin(d, path(q, &thumb, 0.08), 0.12) * k
}

/// Sleeve with a cuff at `end` (0 = elbow, 1 = wrist), and the arm and hand below it.
fn arm(q: V, a: [V; 3], r: f32, end: f32, k: f32, cloth: S, cuff: u32, skin: u32) -> S {
    let dir = (a[2] - a[1]).norm();
    let e = a[1].lerp(a[2], end);
    let sleeve = smin(limb(q, a[0], a[1], r, r * 1.02), limb(q, a[1], e, r * 1.02, r * 1.15), 0.03);
    let x = q - e;
    let (along, off) = (x.dot(dir), (x - dir * x.dot(dir)).len());
    let ring = smax((off - r * 1.12).abs() - r * 0.2, along.abs() - r * 0.36, r * 0.15);
    let folds = 0.003 * (q.y * 60. + noise(q * 9.) * 3.).sin();
    let mut m = S { d: smax(sleeve + folds, along - r * 0.2, 0.01), ..cloth };
    m = m.u(S { c: rgb(cuff), d: ring, ..cloth }, 0.);
    let below = limb(q, a[1], a[2], r * 0.72, k * 0.52);
    let bare = smin(below, hand(q - a[2] - dir * k * 0.35, k), 0.02);
    m.u(s(bare, rgb(skin), 0.55, 0.1).of(SKIN), 0.)
}

/// Coat from collar to hem as a surface of revolution: (height, width, depth), open in front.
fn coat(p: V, rows: &[[f32; 3]], open: f32, thick: f32) -> f32 {
    let last = rows[rows.len() - 1][0];
    let y = p.y.clamp(last, rows[0][0]);
    let i = rows.windows(2).position(|w| y >= w[1][0]).unwrap_or(rows.len() - 2);
    let (a, b) = (rows[i], rows[i + 1]);
    let t = ss(0., 1., (a[0] - y) / (a[0] - b[0]));
    let (w, dp) = (mix(a[1], b[1], t), mix(a[2], b[2], t));
    let down = (rows[0][0] - y) / (rows[0][0] - last);
    let r = 1. + 0.045 * down * down * (p.x.atan2(-p.z) * 5. + 0.6).sin();
    let d = ((p.x / (w * r)).hypot(p.z / (dp * r)) - 1.) * w.min(dp) * 0.9;
    let d = smax(d.abs() - thick, (p.y - rows[0][0]).max(last - p.y), thick);
    if open > 0. { smax(d, -smax(p.x.abs() - open * down, p.z, 0.02), thick) } else { d }
}

fn button(p: V, at: V, r: f32, c: u32) -> S {
    let q = p - at;
    let e = q.x.hypot(q.y);
    let d = smax(e - r, q.z.abs() - r * 0.4, r * 0.25);
    s(d + r * 0.2 * ss(r * 0.7, r * 0.55, e), rgb(c), 0.35, 0.)
}

const CREAM: u32 = 0xfff3dc;
const PEACH: u32 = 0xf9bd94;
const RED: u32 = 0xe8432f;

const MARLA: Frame = Frame {
    hips: 0.78,
    chest: 0.95,
    head: v(0., 1.42, -0.02),
    size: 0.185,
    arm: [v(0.15, 1.12, 0.), v(0.235, 0.94, 0.02), v(0.255, 0.76, -0.05)],
    foot: 0.105,
    wide: 0.14,
};
const MARLA_FACE: Face = Face {
    skin: PEACH,
    blush: 0xf47a63,
    eye: (0.19, 0.225),
    iris: 0x3aa58a,
    nose: 0.125,
    mouth: 1.05,
    round: 0.35,
    brow: 0x8a4320,
    thick: 1.,
    shining: false,
    grim: false,
};

/// Hair of a head of radius 1: cap, fringe, two braids with ribbons.
fn braids(h: V, hair: u32, bows: u32) -> S {
    let mut d = egg(h, v(0., 0.1, 0.09), v(1.0, 1.0, 0.98));
    d = smax(d, -egg(h, v(0., -0.35, -0.95), v(0.86, 0.95, 0.78)), 0.12);
    d = smax(d, -0.62 - h.y, 0.1);
    for (x0, x1, y1) in [(0.05, 0.42, 0.42), (0.0, -0.3, 0.47), (-0.2, -0.62, 0.3), (0.3, 0.72, 0.2)] {
        let tip = v(x1, y1, -0.84 + 0.35 * x1 * x1);
        let lock = [(v(x0, 0.82, -0.52), 0.15), (v((x0 + x1) * 0.55, 0.66, -0.8), 0.13), (tip, 0.03)];
        d = smin(d, path(h, &lock, 0.08), 0.05);
    }
    d += 0.022 * strands(h, 9.);
    // Nothing comes through the hat.
    let t = (h - v(0., 0.5, 0.06)).rx(-0.2);
    let brim = t.y + (t.x.hypot(t.z) - 0.8).max(0.) * (0.18 + 0.65 * ss(-0.2, 1., t.z));
    d = smax(d, egg(t, v(0., -0.02, 0.02), v(0.93, 0.66, 0.93)).min(brim + 0.04), 0.02);
    let q = mx(h);
    let line = [v(0.86, -0.3, 0.18), v(1.02, -0.6, 0.04), v(0.99, -0.85, -0.12), v(0.93, -1.12, -0.26)];
    let mut braid = 9f32;
    for i in 0..8 {
        let t = i as f32 / 7. * 2.999;
        let k = t as usize;
        let side = v(if i % 2 == 0 { 0.045 } else { -0.045 }, 0., 0.);
        let c = line[k].lerp(line[k + 1], t - k as f32) + side;
        braid = smin(braid, egg(q, c, v(0.165, 0.16, 0.15) * (1. - 0.09 * t)), 0.03);
    }
    braid += 0.014 * strands(h, 14.);
    let end = line[3] - v(0., 0.13, 0.);
    braid = smin(braid, limb(q, end, end + v(0.02, -0.21, -0.02), 0.07, 0.035), 0.03);
    let c = rgb(hair) * (1. + 0.45 * strands(h, 9.));
    let bow =
        |x: f32| egg((q - end - v(x * 0.11, 0., -0.1)).rz(-x * 0.35), V::default(), v(0.12, 0.075, 0.05));
    let ribbon = egg(q, end, v(0.12, 0.055, 0.12)).min(bow(1.)).min(bow(-1.));
    s(smin(d, braid, 0.06), c, 0.6, 0.4).of(HAIR).u(s(ribbon, rgb(bows), 0.6, 0.2).of(CLOTH), 0.)
}

/// Yellow sou'wester for a head of radius 1, tilted back.
fn hat(h: V, c: u32, trim: u32) -> S {
    let t = (h - v(0., 0.5, 0.06)).rx(-0.2);
    let (r, a) = (t.x.hypot(t.z), t.x.atan2(-t.z));
    let back = ss(-0.2, 1., t.z);
    let y = t.y + (r - 0.8).max(0.) * (0.18 + 0.65 * back) - 0.02 * (a * 3.).sin() * r;
    let brim = smax(y.abs() * 0.8 - 0.035, r - 1.28 - 0.22 * back, 0.05);
    let seam = ss(0.05, 0., ((a * 3.).sin() / 3.).abs() * r);
    let dome = smax(egg(t, v(0., -0.02, 0.02), v(1.0, 0.72, 1.0)), -t.y, 0.03) + 0.02 * seam;
    let d = smax(smin(brim, dome, 0.06), -egg(h, v(0., 0.1, 0.06), v(0.93, 0.95, 0.93)), 0.02);
    let band = smax((r - 1.0).abs() - 0.05, (t.y - 0.1).abs() - 0.055, 0.03);
    let band = band.min(egg(t, v(0., 0.71, 0.02), v(0.1, 0.06, 0.1)));
    s(d, rgb(c), 0.35, 0.05).u(s(band, rgb(trim), 0.4, 0.05), 0.)
}

const YELLOW: u32 = 0xffb70a;

/// Collects what the sea throws out: raincoat, sou'wester, one boot.
fn marla(p: V) -> S {
    let q = mx(p);
    let h = (p - MARLA.head) * (1. / MARLA.size);
    let mut m = scaled(braids(h, 0xa8552a, RED).u(hat(h, YELLOW, 0xe89a10), 0.), MARLA.size);
    m = m.u(s(limb(p, v(0., 1.12, 0.), v(0., 1.3, 0.), 0.058, 0.052), rgb(PEACH), 0.55, 0.1).of(SKIN), 0.);
    let foot = q - v(MARLA.foot, 0., 0.);
    m = m.u(if p.x < 0. { boot(foot, 0.2, RED, CREAM) } else { sock(foot, 0.19) }, 0.);
    let teal = |d, c| s(d, rgb(c), 0.85, 0.4).of(CLOTH);
    let legs = path(
        q,
        &[(v(0.07, 0.72, 0.), 0.105), (v(0.095, 0.42, -0.01), 0.075), (v(0.105, 0.2, 0.005), 0.07)],
        0.03,
    ) + 0.004 * (p.y * 48. + noise(p * 9.) * 3.).sin();
    m = m.u(teal(legs, 0x2f8f96), 0.);
    m = m.u(teal(smax(legs - 0.012, (p.y - 0.22).abs() - 0.03, 0.01), 0x51b0b2), 0.);
    let shirt = smin(
        egg(p, v(0., 0.98, 0.), v(0.135, 0.22, 0.105)),
        egg(p, v(0., 0.76, 0.), v(0.13, 0.13, 0.11)),
        0.06,
    );
    let stripes = rgb(CREAM).lerp(rgb(0x2d6f9e), ss(-0.2, 0.2, (p.y * 105.).sin()));
    m = m.u(s(shirt, stripes, 0.9, 0.3).of(CLOTH), 0.);
    let rows = [
        [1.2, 0.09, 0.085],
        [1.13, 0.165, 0.12],
        [0.95, 0.155, 0.135],
        [0.8, 0.165, 0.145],
        [0.5, 0.25, 0.215],
    ];
    let rubber = s(0., rgb(YELLOW), 0.35, 0.08);
    m = m.u(S { d: coat(p, &rows, 0.085, 0.011), ..rubber }, 0.);
    let pocket = (q.x - 0.145).abs().max((p.y - 0.68).abs() - 0.012).max(p.z) - 0.042;
    let pocket = smax(coat(p, &rows, 0., 0.02), pocket, 0.012);
    m = m.u(S { d: pocket, c: rgb(0xf5a60c), ..rubber }, 0.);
    for (y, x, z) in [(1.06, 0.06, -0.128), (0.96, 0.063, -0.136), (0.82, 0.07, -0.143)] {
        m = m.u(button(p, v(x, y, z), 0.018, 0x2d6f9e), 0.);
    }
    let round = v(p.x / 0.155, 0., p.z / 0.135).len();
    let belt = smax((round - 1.07).abs() * 0.14 - 0.014, (p.y - 0.885).abs() - 0.02, 0.006);
    m = m.u(s(belt, rgb(0x8a5530), 0.5, 0.2), 0.);
    let buckle = smax((p.x.hypot(p.y - 0.885) - 0.028).abs() - 0.008, (p.z + 0.153).abs() - 0.012, 0.004);
    m = m.u(s(buckle, rgb(0xf2c75a), 0.25, 0.), 0.);
    m = m.u(arm(q, MARLA.arm, 0.05, 0.86, 0.058, rubber, 0xe89a10, PEACH), 0.01);
    m.u(scarf(p, v(0., 1.215, -0.005), RED, CREAM), 0.)
}

/// Marla's arms on the crutches.
const LAME: Frame = Frame { arm: [v(0.15, 1.12, 0.), v(0.262, 0.955, 0.06), v(0.262, 0.79, -0.02)], ..MARLA };
const DARK_FACE: Face =
    Face { skin: 0xb4c0b0, blush: 0x93878a, iris: 0x3a8a80, brow: 0x3e4a44, mouth: -1., ..MARLA_FACE };
/// Where a crutch begins under the arm and where it stands, and how far down the hand holds it.
const CRUTCH: [V; 2] = [v(0.21, 1.045, 0.01), v(0.365, 0.02, -0.04)];
const GRIP: f32 = 0.3;

/// Marla in the worlds below home, marked by the sea: kelp and barnacles, one leg, two crutches (chosen by the user).
fn marla_dark(p: V) -> S {
    let q = mx(p);
    let h = (p - MARLA.head) * (1. / MARLA.size);
    let on = |x: S| scaled(x, MARLA.size);
    let cloth = |d, c: u32| s(d, rgb(c), 0.9, 0.4).of(CLOTH);
    let brass = |d| s(d, rgb(0x9a8048), 0.35, 0.1);
    let skin = |d| s(d, rgb(DARK_FACE.skin), 0.55, 0.1).of(SKIN);
    let mut m = on(braids(h, 0x3e4a44, 0x6b7f5a).u(hat(h, 0x47584f, 0x2c3b35), 0.));
    m = m.u(skin(limb(p, v(0., 1.12, 0.), v(0., 1.3, 0.), 0.058, 0.052)), 0.);
    // One leg in a boot, the empty trouser leg is tied in a knot.
    let folds = 0.004 * (p.y * 48. + noise(p * 9.) * 3.).sin();
    if p.x < 0. {
        m = m.u(boot(q - v(MARLA.foot, 0., 0.), 0.2, 0x3a3038, 0x6f6470), 0.);
    }
    let leg = [(v(-0.07, 0.72, 0.), 0.105), (v(-0.095, 0.42, -0.01), 0.075), (v(-0.105, 0.2, 0.005), 0.07)];
    let short = [(v(0.07, 0.72, 0.), 0.105), (v(0.09, 0.5, -0.005), 0.08), (v(0.095, 0.39, -0.005), 0.04)];
    let ends =
        [(v(0.095, 0.36, -0.005), 0.026), (v(0.09, 0.31, -0.02), 0.034), (v(0.085, 0.275, -0.03), 0.026)];
    let flat = path(p, &ends, 0.02) + 0.004 * (p.x * 150.).sin();
    let knot = v(0.095, 0.365, -0.005);
    let tied = smin(path(p, &short, 0.03), smin(egg(p, knot, v(0.048, 0.034, 0.046)), flat, 0.012), 0.015);
    m = m.u(cloth(path(p, &leg, 0.03).min(tied) + folds, 0x232e31), 0.);
    let shirt = smin(
        egg(p, v(0., 0.98, 0.), v(0.135, 0.22, 0.105)),
        egg(p, v(0., 0.76, 0.), v(0.13, 0.13, 0.11)),
        0.06,
    );
    let stripes = rgb(0xa9a6b0).lerp(rgb(0x3b3f58), ss(-0.2, 0.2, (p.y * 105.).sin()));
    m = m.u(S { c: stripes, ..cloth(shirt, 0) }, 0.);
    // The coat is torn by rocks and pale with salt.
    let rows = [
        [1.2, 0.09, 0.085],
        [1.13, 0.165, 0.12],
        [0.95, 0.155, 0.135],
        [0.8, 0.165, 0.145],
        [0.42, 0.255, 0.22],
    ];
    let rubber = s(0., rgb(0x264541), 0.35, 0.1);
    let a = p.x.atan2(-p.z);
    let tear = 0.42 + 0.07 * noise(v(a * 3.5, 0., 3.)).abs() + 0.05 * (a * 9.).sin().max(0.);
    let salt = 0.5 * ss(0.1, 0.5, noise(p * 14.)) * ss(0.95, 0.5, p.y);
    let shell = smax(coat(p, &rows, 0.085, 0.011), tear - p.y, 0.008);
    m = m.u(S { d: shell, c: rubber.c.lerp(rgb(0x7f9a86), salt), ..rubber }, 0.);
    let pocket = (q.x - 0.145).abs().max((p.y - 0.68).abs() - 0.012).max(p.z) - 0.042;
    m = m.u(S { d: smax(coat(p, &rows, 0., 0.02), pocket, 0.012), c: rubber.c * 0.75, ..rubber }, 0.);
    for (y, x, z) in [(1.06, 0.06, -0.128), (0.96, 0.063, -0.136), (0.82, 0.07, -0.143)] {
        m = m.u(button(p, v(x, y, z), 0.018, 0x9a8048), 0.);
    }
    let round = v(p.x / 0.155, 0., p.z / 0.135).len();
    let belt = smax((round - 1.07).abs() * 0.14 - 0.014, (p.y - 0.885).abs() - 0.02, 0.006);
    m = m.u(s(belt, rgb(0x3b2d2c), 0.5, 0.2), 0.);
    let buckle = smax((p.x.hypot(p.y - 0.885) - 0.028).abs() - 0.008, (p.z + 0.153).abs() - 0.012, 0.004);
    m = m.u(brass(buckle), 0.);
    m = m.u(arm(q, LAME.arm, 0.05, 0.86, 0.034, rubber, 0x182b29, DARK_FACE.skin), 0.01);
    m = m.u(skin(fist(q - CRUTCH[0].lerp(CRUTCH[1], GRIP))), 0.);
    m = m.u(scarf(p, v(0., 1.215, -0.005), 0x43593f, 0x2f4433), 0.);
    // Kelp hangs from the hat and lies across the chest.
    let kelp = |d: f32| s(d, rgb(0x4f7a3f) * (0.8 + 0.4 * noise(p * 30.)), 0.3, 0.2);
    let hanging = [
        (-0.95f32, -0.75f32, 0.9f32),
        (0.8, -0.95, 0.5),
        (1.15, 0.1, 1.1),
        (-1.2, 0.2, 1.3),
        (0.3, 1.2, 1.2),
    ];
    for (x, z, long) in hanging {
        let sway = |y: f32| 0.08 * (y * 6. + x * 5.).sin();
        let line: [(V, f32); 5] = std::array::from_fn(|i| {
            let y = -long * i as f32 / 4.;
            (v(x + sway(y), 0.42 + y, z + sway(y + 1.)), 0.075 - 0.012 * i as f32)
        });
        m = m.u(on(kelp(path(h, &line, 0.04))), 0.01);
    }
    let across = [
        (v(-0.16, 1.14, -0.04), 0.02),
        (v(-0.03, 1.0, -0.155), 0.022),
        (v(0.1, 0.86, -0.165), 0.02),
        (v(0.17, 0.7, -0.15), 0.012),
    ];
    m = m.u(kelp(path(p, &across, 0.02) + 0.004 * (p.y * 90.).sin()), 0.004);
    let barnacles = [
        (v(-0.62, 1.12, -0.55), 0.15),
        (v(-0.4, 1.2, -0.62), 0.1),
        (v(-0.72, 0.98, -0.35), 0.09),
        (v(0.7, 1.05, 0.1), 0.13),
    ];
    for (c, r) in barnacles {
        m = m.u(on(barnacle(h - c, (c - v(0., 0.4, 0.)).norm(), r)), 0.02);
    }
    m
}

/// A small crater of radius `r` that opens towards `up`.
fn barnacle(p: V, up: V, r: f32) -> S {
    let ribs = 0.08 * r * (p.x.atan2(p.z) * 9.).sin();
    let d = smax(p.len() - r + ribs, -ball(p, up * r, r * 0.55), 0.13 * r);
    s(d, rgb(0xcfc9b8), 0.8, 0.4)
}

/// A hand around a bar along z.
fn fist(p: V) -> f32 {
    let palm = egg(p, v(0., 0.012, 0.), v(0.028, 0.03, 0.04));
    let fingers = (0..4).fold(9f32, |d, i| {
        let z = (i as f32 - 1.5) * 0.019;
        let round = [
            (v(0.016, 0.02, z), 0.0125),
            (v(0.028, 0., z), 0.012),
            (v(0.012, -0.022, z), 0.0115),
            (v(-0.012, -0.018, z), 0.01),
        ];
        d.min(path(p, &round, 0.006))
    });
    let thumb = [
        (v(-0.018, 0.018, -0.02), 0.013),
        (v(-0.02, -0.004, -0.04), 0.0125),
        (v(0.004, -0.018, -0.044), 0.011),
    ];
    smin(smin(palm, fingers, 0.006), path(p, &thumb, 0.01), 0.008)
}

/// Two of driftwood: forked down to below the hand, wrapped with cloth under the arm and with rope at the fork.
fn crutches(p: V) -> S {
    let q = mx(p);
    let [top, foot] = CRUTCH;
    let along = |t: f32| top.lerp(foot, t);
    let grain = 0.0016 * noise(v(q.x * 60., q.y * 9., q.z * 60.));
    let wood = |d: f32| s(d + grain, rgb(0x8a7a66) * (0.85 + 90. * grain), 0.8, 0.4).of(WOOD);
    let side = |z: f32| {
        let z = v(0., 0., z);
        path(q, &[(top + z, 0.0125), (along(GRIP) + z * 0.95, 0.0135), (along(0.56), 0.014)], 0.01)
    };
    let shafts = smin(side(0.055), side(-0.055), 0.01);
    let stick = limb(q, along(0.52), foot, 0.0175, 0.014) + 0.003 * noise(q * 14.);
    let bar = limb(q, along(GRIP) - v(0., 0., 0.055), along(GRIP) + v(0., 0., 0.055), 0.0125, 0.0125);
    let mut m = wood(smin(shafts, stick, 0.012).min(bar));
    let pad = limb(q, top - v(0., 0., 0.062), top + v(0., 0., 0.062), 0.024, 0.024);
    m = m.u(s(pad + 0.0025 * (q.z * 260.).sin(), rgb(0x5a4a5e), 0.95, 0.4).of(CLOTH), 0.);
    let (a, axis) = (along(0.56), (foot - top).norm());
    let t = (q - a).dot(axis);
    let rope =
        smax((q - a - axis * t).len() - 0.025 + 0.003 * (t * 420.).sin().abs(), t.abs() - 0.028, 0.004);
    m = m.u(s(rope, rgb(0xa39a7c), 0.9, 0.5).of(CLOTH), 0.);
    let tip = limb(q, foot + v(0., -0.002, 0.), along(0.95), 0.021, 0.019);
    m = m.u(s(smax(tip, -q.y, 0.004), rgb(0x26282b), 0.6, 0.1), 0.);
    m.u(barnacle(q - along(0.8) - v(0.012, 0., -0.008), v(0.8, 0.3, -0.5).norm(), 0.016), 0.004)
}

/// The sock where the other boot is missing: striped, the big toe looks out.
fn sock(p: V, k: f32) -> S {
    let q = p * (1. / k);
    let mut d = limb(q, v(0., 0.9, 0.02), v(0., 0.25, 0.05), 0.25, 0.23);
    d = smin(d, egg(q, v(0., 0.2, -0.24), v(0.27, 0.2, 0.42)), 0.12);
    d = smax(d, 0.01 - q.y, 0.03);
    let along = if q.z < -0.1 { -q.z * 1.1 + 0.2 } else { q.y + 0.1 };
    let c = rgb(RED).lerp(rgb(CREAM), ss(-0.15, 0.15, (along * 19.).sin()));
    let toe = s(ball(q, v(-0.06, 0.17, -0.66), 0.12), rgb(PEACH), 0.55, 0.1).of(SKIN);
    scaled(s(d, c, 0.95, 0.4).of(CLOTH).u(toe, 0.), k)
}

fn scarf(p: V, c: V, wool: u32, stripe: u32) -> S {
    const THICK: f32 = 0.036;
    let k = p - c;
    let a = k.x.atan2(-k.z);
    let ring = (k.x.hypot(k.z) - 0.088).hypot((k.y - 0.012 * (a * 2.).sin()) * 0.8) - THICK;
    let e = c + v(0.045, -0.01, -0.106);
    let tail =
        path(p, &[(e, 0.029), (e + v(0.03, -0.09, -0.022), 0.025), (e + v(0.05, -0.18, -0.03), 0.031)], 0.02);
    let end = e.z - 0.15 * (e.y - p.y).clamp(0., 0.2);
    let d = smin(ring, smax(tail, (p.z - end).abs() - 0.02, 0.012), 0.012);
    let d = smin(d, ball(p, e, 0.034), 0.015) + 0.0022 * (a * 34. + k.y * 60.).sin();
    let light = ss(-0.13, -0.133, k.y) * ss(-0.166, -0.163, k.y);
    s(d, rgb(wool).lerp(rgb(stripe), light), 0.95, 0.6).of(CLOTH)
}

const BOLKO: Frame = Frame {
    hips: 0.74,
    chest: 0.95,
    head: v(0., 1.44, -0.03),
    size: 0.195,
    arm: [v(0.2, 1.13, 0.), v(0.315, 0.94, 0.0), v(0.33, 0.75, -0.06)],
    foot: 0.125,
    wide: 0.2,
};
const BOLKO_FACE: Face = Face {
    skin: 0xf6ae86,
    blush: 0xec6a50,
    eye: (0.165, 0.195),
    iris: 0x4a86c8,
    nose: 0.2,
    mouth: 0.9,
    round: 1.,
    brow: GINGER,
    thick: 1.9,
    shining: false,
    grim: false,
};
const GINGER: u32 = 0xd96a24;

/// Straps of the apron over the shoulders.
const STRAP: [(V, f32); 7] = [
    (v(0.09, 1.13, -0.13), 0.017),
    (v(0.115, 1.215, -0.05), 0.017),
    (v(0.09, 1.17, 0.12), 0.017),
    (v(0.05, 1.0, 0.165), 0.017),
    (v(0.13, 0.82, 0.185), 0.017),
    (v(0.215, 0.76, 0.06), 0.017),
    (v(0.215, 0.76, -0.1), 0.017),
];

/// Round inventor: leather apron, rolled up sleeves, goggles pushed up into wild hair.
fn bolko(p: V) -> S {
    let q = mx(p);
    let h = (p - BOLKO.head) * (1. / BOLKO.size);
    let mut m = scaled(wild(h, GINGER).u(goggles(h), 0.).u(moustache(h, GINGER), 0.), BOLKO.size);
    m = m.u(boot(q - v(BOLKO.foot, 0., 0.), 0.215, 0x7a4a2a, 0x4a2f1e), 0.);
    let legs = path(
        q,
        &[(v(0.09, 0.7, 0.), 0.14), (v(0.118, 0.42, -0.005), 0.104), (v(0.125, 0.21, 0.008), 0.096)],
        0.03,
    ) + 0.004 * (p.y * 46. + noise(p * 9.) * 3.).sin();
    let trunk = smin(
        egg(p, v(0., 0.86, -0.02), v(0.25, 0.25, 0.225)),
        egg(p, v(0., 1.06, 0.), v(0.2, 0.17, 0.145)),
        0.08,
    );
    // Trousers up over the lower half of a proud belly.
    let seat = smax(trunk - 0.012, p.y - 0.8 - 0.03 * p.z, 0.012);
    m = m.u(s(smin(legs, seat, 0.03), rgb(0x3f6f9f), 0.85, 0.4).of(CLOTH), 0.);
    let shirt = s(0., rgb(0xfff0d0), 0.9, 0.3).of(CLOTH);
    let check = ss(0.6, 0.85, (p.x * 58.).sin().max((p.y * 58.).sin()));
    let checked = rgb(0xfff0d0).lerp(rgb(0xe2574a), check * 0.8);
    m = m.u(S { d: trunk, c: checked, ..shirt }, 0.);
    m = m.u(arm(q, BOLKO.arm, 0.064, 0.18, 0.066, shirt, 0xe2574a, BOLKO_FACE.skin), 0.015);
    m = m.u(
        s(limb(p, v(0., 1.15, 0.), v(0., 1.33, 0.), 0.085, 0.08), rgb(BOLKO_FACE.skin), 0.55, 0.1).of(SKIN),
        0.,
    );
    let k = p - v(0., 1.215, 0.);
    let collar = (k.x.hypot(k.z) - 0.105).hypot(k.y * 0.7) - 0.03;
    m = m.u(S { d: collar, c: rgb(0xe2574a), ..shirt }, 0.01);
    // Apron: in front only, wide below, sewn edge, pocket with tools.
    let below = coat(p, &[[0.95, 0.2, 0.2], [0.8, 0.262, 0.255], [0.4, 0.25, 0.245]], 0., 0.);
    let over = smin(trunk, below, 0.03);
    let side = 0.105 + 0.1 * ss(1.12, 0.9, p.y);
    let edge = (q.x - side).max((p.y - 1.16).max(0.41 - p.y));
    let leather = rgb(0xb8702f);
    let sewn = ss(0.009, 0.005, (edge + 0.018).abs());
    let apron = smax(smax(over.abs() - 0.016, edge, 0.012), p.z + 0.03, 0.01);
    m = m.u(s(apron, leather.lerp(rgb(CREAM), sewn), 0.6, 0.2), 0.);
    let frame = (q.x - 0.1).max((p.y - 0.72).abs() - 0.062);
    let pocket = smax(smax(over - 0.03, frame, 0.01), p.z, 0.01);
    m = m.u(s(pocket, rgb(0x95571f), 0.6, 0.2), 0.);
    let z = -0.262;
    let pencil = limb(p, v(0.05, 0.72, z), v(0.062, 0.86, z - 0.004), 0.011, 0.011);
    m = m.u(s(pencil, rgb(0xffc52e), 0.5, 0.), 0.);
    let tip = limb(p, v(0.062, 0.86, z - 0.004), v(0.065, 0.885, z - 0.004), 0.0105, 0.003);
    m = m.u(s(tip, rgb(0xf3d9ae), 0.6, 0.), 0.);
    let handle = limb(p, v(-0.045, 0.72, z), v(-0.05, 0.84, z - 0.006), 0.011, 0.011);
    m = m.u(s(handle, rgb(0xd8533f), 0.4, 0.), 0.);
    let w = p - v(-0.052, 0.872, z - 0.006);
    let spanner = smax(ball(w, V::default(), 0.027), w.z.abs() - 0.008, 0.004);
    let spanner = smax(spanner, -(w.x.abs() - 0.01).max(-w.y), 0.004);
    m = m.u(s(spanner, rgb(0xaebac2), 0.3, 0.), 0.);
    m = m.u(s(path(q, &STRAP, 0.02), leather, 0.6, 0.2), 0.);
    m.u(button(q, v(0.088, 1.125, -0.155), 0.018, 0xf2c75a), 0.)
}

const IRON_FACE: Face =
    Face { skin: 0xb3b8a6, blush: 0x94827c, iris: 0x6f8f9a, brow: 0x565a5e, mouth: 0., ..BOLKO_FACE };

/// Bolko in the worlds below home: the one project he finished is himself (chosen by the user).
fn bolko_dark(p: V) -> S {
    let q = mx(p);
    let h = (p - BOLKO.head) * (1. / BOLKO.size);
    let on = |x: S| scaled(x, BOLKO.size);
    let cloth = |d, c: u32| s(d, rgb(c), 0.9, 0.35).of(CLOTH);
    let metal = |d: f32, c: u32| {
        let old = ss(0.05, 0.5, noise(p * 22.) + 0.4 * noise(p * 60.));
        s(d, rgb(c).lerp(rgb(0x4a3226), 0.6 * old), 0.35 + 0.3 * old, 0.1)
    };
    let mut worn = goggles(h);
    worn.c = if worn.c.z > worn.c.x { rgb(0x1f3a40) } else { worn.c * 0.55 };
    let grey = IRON_FACE.brow;
    let mut m = on(wild(h, grey).u(worn, 0.).u(moustache(h, grey), 0.));
    // A lens instead of one eye, with a strap around the head.
    let e = (h - v(EYE + 0.01, 0.0, -0.9)).ry(0.3);
    let (r, z) = (e.x.hypot(e.y), e.z);
    let tube = smax((r - 0.25).abs() - 0.05, z.abs() - 0.2, 0.03);
    let rim = smax((r - 0.27).abs() - 0.06, (z + 0.17).abs() - 0.05, 0.03);
    m = m.u(on(metal(tube, 0x8c7440).u(metal(rim, 0xb0904a), 0.)), 0.);
    let light = ss(0.24, 0.0, r);
    let c = rgb(0x7a1f08).lerp(rgb(0xffc060), light * light);
    let lens = lit(smax(r - 0.23, (z + 0.08).abs() - 0.05, 0.02), c, v(1.3, 0.42, 0.06) * (0.15 + light));
    m = m.u(on(lens), 0.);
    for i in 0..6 {
        let a = i as f32 * 1.047;
        let b = ball(e, v(0.27 * a.cos(), 0.27 * a.sin(), -0.225), 0.03);
        m = m.u(on(metal(b, 0x6a5a3a)), 0.);
    }
    // Plate over the temple.
    let shell = (egg(h, v(0., 0.06, 0.04), v(0.94, 0.98, 0.95))).abs() - 0.03;
    let plate = smax(shell, (h - v(0.85, -0.02, -0.35)).len() - 0.42, 0.04);
    m = m.u(on(metal(plate, 0x8c7440)), 0.);
    // His own leg, the other one ends above the knee.
    let iron = p.x > 0.;
    if !iron {
        m = m.u(boot(q - v(BOLKO.foot, 0., 0.), 0.215, 0x33302f, 0x1c1816), 0.);
    }
    let folds = 0.004 * (p.y * 46. + noise(p * 9.) * 3.).sin();
    let low = v(0.125, if iron { 0.47 } else { 0.21 }, 0.008);
    let legs =
        path(q, &[(v(0.09, 0.7, 0.), 0.14), (v(0.118, 0.5, -0.005), 0.108), (low, 0.096)], 0.03) + folds;
    let trunk = smin(
        egg(p, v(0., 0.86, -0.02), v(0.25, 0.25, 0.225)),
        egg(p, v(0., 1.06, 0.), v(0.2, 0.17, 0.145)),
        0.08,
    );
    let seat = smax(trunk - 0.012, p.y - 0.8 - 0.03 * p.z, 0.012);
    m = m.u(cloth(smin(legs, seat, 0.03), 0x2f3337), 0.);
    let (pale, deep) = (0x6f7468, 0x4a3a34);
    let check = ss(0.6, 0.85, (p.x * 58.).sin().max((p.y * 58.).sin()));
    let dirt = ss(0., 0.5, noise(p * 11.));
    let shirt = S { c: rgb(pale).lerp(rgb(deep), check * 0.8) * (1. - 0.45 * dirt), ..cloth(0., 0) };
    m = m.u(S { d: trunk, ..shirt }, 0.);
    let neck = limb(p, v(0., 1.15, 0.), v(0., 1.33, 0.), 0.085, 0.08);
    m = m.u(s(neck, rgb(IRON_FACE.skin), 0.55, 0.1).of(SKIN), 0.);
    let k = p - v(0., 1.215, 0.);
    let collar = (k.x.hypot(k.z) - 0.105).hypot(k.y * 0.7) - 0.03;
    m = m.u(S { d: collar, c: rgb(deep), ..shirt }, 0.01);
    let [a, b, c] = BOLKO.arm;
    let own = v(-p.x, p.y, p.z);
    m = m.u(arm(own, BOLKO.arm, 0.064, 0.18, 0.066, shirt, deep, IRON_FACE.skin), 0.015);
    // Brass from the shoulder on.
    m = m.u(metal(smax(ball(p, a + v(0.005, 0.01, 0.), 0.088), a.y - 0.05 - p.y, 0.012), 0xa08444), 0.);
    m = m.u(metal(limb(p, a, b, 0.043, 0.043), 0x7c7a78), 0.);
    for i in 0..4 {
        let e = a.lerp(b, 0.42 + 0.13 * i as f32);
        m = m.u(metal(egg(p, e, v(0.056, 0.014, 0.056)), 0xa08444), 0.004);
    }
    let joint = p - b;
    m = m.u(metal(smax(joint.y.hypot(joint.z) - 0.058, joint.x.abs() - 0.056, 0.012), 0xa08444), 0.);
    m = m.u(metal(smax(joint.y.hypot(joint.z) - 0.024, joint.x.abs() - 0.066, 0.006), 0x55524f), 0.);
    m = m.u(metal(limb(p, b.lerp(c, 0.2), b.lerp(c, 0.9), 0.05, 0.062), 0x9a7c40), 0.);
    m = m.u(metal(limb(p, b.lerp(c, 0.84), b.lerp(c, 0.92), 0.069, 0.069), 0x55524f), 0.);
    let dir = (c - b).norm();
    m = m.u(metal(hand(p - c - dir * 0.03, 0.072), 0x8a8478), 0.);
    // A spring leg on an iron foot.
    let x = v(BOLKO.foot, 0., 0.005);
    m = m.u(metal(limb(p, x + v(0., 0.46, 0.), x + v(0., 0.4, 0.), 0.1, 0.09), 0xa08444), 0.);
    m = m.u(metal(limb(p, x + v(0., 0.42, 0.), x + v(0., 0.06, 0.), 0.026, 0.026), 0x7c7a78), 0.);
    let e = p - x;
    let turn = (e.y - e.x.atan2(e.z) / std::f32::consts::TAU * 0.058).rem_euclid(0.058) - 0.029;
    let coil = smax((e.x.hypot(e.z) - 0.06).hypot(turn) - 0.0125, (e.y - 0.24).abs() - 0.14, 0.006);
    m = m.u(metal(coil * 0.8, 0xa9a6a0), 0.);
    let foot = egg(p, x + v(0., 0.02, -0.045), v(0.085, 0.075, 0.13));
    m = m.u(metal(smax(foot, -p.y, 0.008), 0x6d6a68), 0.);
    let below = coat(p, &[[0.95, 0.2, 0.2], [0.8, 0.262, 0.255], [0.4, 0.25, 0.245]], 0., 0.);
    let over = smin(trunk, below, 0.03);
    let side = 0.105 + 0.1 * ss(1.12, 0.9, p.y);
    let edge = (q.x - side).max((p.y - 1.16).max(0.41 - p.y));
    let hide = rgb(0x453a33) * (1. - 0.35 * dirt);
    let apron = smax(smax(over.abs() - 0.016, edge, 0.012), p.z + 0.03, 0.01);
    m = m.u(s(apron, hide, 0.6, 0.2), 0.);
    // A window in the chest: gear wheels before a fire.
    let e = p - v(0., 0.94, -0.225);
    let r = e.x.hypot(e.y);
    let tilt = e.z - 0.12 * e.y;
    let frame = smax((r - 0.092).abs() - 0.017, tilt.abs() - 0.034, 0.008);
    m.d = smax(m.d, -smax(r - 0.085, tilt.abs() - 0.05, 0.004), 0.004);
    m = m.u(
        lit(
            smax(r - 0.09, (tilt - 0.035).abs() - 0.01, 0.004),
            rgb(0xb04010),
            v(1.3, 0.4, 0.05) * ss(0.12, 0., r),
        ),
        0.,
    );
    for (x, y, big, n) in [(-0.026f32, 0.02f32, 0.044f32, 10.), (0.036, -0.03, 0.034, 8.)] {
        let (gx, gy) = (e.x - x, e.y - y);
        let g = gx.hypot(gy);
        let teeth = 0.006 * ((gx.atan2(gy) * n).sin() * 3.).clamp(-1., 1.);
        let wheel = smax(
            smax(g - big - teeth, (big * 0.38 - g).min(g - 0.008), 0.002),
            (tilt - 0.005).abs() - 0.008,
            0.003,
        );
        m = m.u(metal(wheel * 0.8, 0xa08444), 0.);
    }
    m = m.u(metal(frame, 0xa08444), 0.);
    for i in 0..8 {
        let a = i as f32 * 0.785;
        m = m.u(
            metal(ball(e, v(0.092 * a.cos(), 0.092 * a.sin(), -0.034 + 0.011 * a.sin()), 0.008), 0x55524f),
            0.,
        );
    }
    // The hole for the key, which is a part of its own (`iron.rs` in the game), and two pipes.
    let e = p - v(0., 1.0, 0.19);
    let round = e.x.hypot(e.y);
    m = m.u(metal(smax((round - 0.038).abs() - 0.014, e.z.abs() - 0.035, 0.006), 0xa08444), 0.);
    m = m.u(s(smax(round - 0.03, e.z.abs() - 0.022, 0.004), rgb(0x0c0a0a), 0.8, 0.), 0.);
    for (x, top) in [(-0.13, 1.42), (-0.07, 1.33)] {
        let line = [(v(x, 0.98, 0.17), 0.026), (v(x, 1.08, 0.235), 0.026), (v(x * 1.35, top, 0.25), 0.026)];
        let hole = ball(p, line[2].0 + v(0., 0.03, 0.), 0.024);
        m = m.u(metal(smax(path(p, &line, 0.02), -hole, 0.003), 0x6d6a68), 0.);
    }
    let frame = (q.x - 0.1).max((p.y - 0.72).abs() - 0.062);
    let pocket = smax(smax(over - 0.03, frame, 0.01), p.z, 0.01);
    m = m.u(s(pocket, hide * 0.7, 0.6, 0.2), 0.);
    m = m.u(s(path(q, &STRAP, 0.02), hide, 0.6, 0.2), 0.);
    m.u(button(q, v(0.088, 1.125, -0.155), 0.018, 0x9a8048), 0.)
}

/// Hair that stands off to all sides, high above the forehead.
fn wild(h: V, c: u32) -> S {
    let mut d = egg(h, v(0., 0.14, 0.14), v(1.0, 0.98, 0.94));
    d = smax(d, -egg(h, v(0., -0.25, -0.95), v(0.95, 0.98, 0.85)), 0.12);
    d = smax(d, -0.5 - h.y, 0.1);
    for i in 0..17 {
        // Around the head and up over the top.
        let a = i as f32 * 2.4;
        let up = 0.1 + 0.85 * hash(i, 3, 1, 5);
        let dir = v(a.cos() * (1.1 - up), up, a.sin() * (1.1 - up) + 0.15).norm();
        let dir = if dir.z < -0.35 { v(dir.x, dir.y + 0.5, -0.35).norm() } else { dir };
        let long = 1.28 + 0.2 * hash(i, 5, 2, 5);
        let from = v(0., 0.14, 0.12) + dir * 0.75;
        let mid = v(0., 0.14, 0.12) + dir * (long - 0.2);
        let to = v(0., 0.2, 0.12) + dir * long + v(0.12 * a.sin(), 0.05, 0.);
        d = smin(d, path(h, &[(from, 0.27), (mid, 0.15), (to, 0.03)], 0.08), 0.07);
    }
    let q = mx(h);
    // Whiskers in front of the ears.
    d = smin(d, limb(q, v(0.84, 0.2, -0.12), v(0.83, -0.34, -0.2), 0.14, 0.07), 0.08);
    let hair = strands(h, 9.);
    s(d + 0.025 * hair, rgb(c) * (1. + 0.4 * hair), 0.7, 0.4).of(HAIR)
}

fn moustache(h: V, c: u32) -> S {
    let line = [
        (v(0.03, -0.35, -0.99), 0.1),
        (v(0.25, -0.41, -0.95), 0.115),
        (v(0.48, -0.37, -0.83), 0.075),
        (v(0.62, -0.22, -0.78), 0.04),
        (v(0.56, -0.11, -0.84), 0.022),
    ];
    let hair = strands(h.rz(1.4), 11.);
    s(path(mx(h), &line, 0.07) + 0.012 * hair, rgb(c) * (1.05 + 0.4 * hair), 0.7, 0.4).of(HAIR)
}

fn goggles(h: V) -> S {
    let g = (h - v(0., 0.56, 0.)).rx(-0.24);
    let round = (v(g.x / 1.0, 0., (g.z - 0.1) / 0.98).len() - 1.).abs();
    let mut m = s(smax(round - 0.04, g.y.abs() - 0.09, 0.03), rgb(0x5a3a24), 0.7, 0.2);
    let e = (mx(g) - v(0.35, 0.02, -0.86)).ry(0.32);
    let (r, z) = (e.x.hypot(e.y), e.z);
    m = m.u(s(smax((r - 0.27).abs() - 0.055, z.abs() - 0.13, 0.03), rgb(0xf0b440), 0.28, 0.), 0.);
    let glass = rgb(0x67c9de).lerp(rgb(0xe8fbff), ss(0.05, 0.02, (e.x + e.y * 0.7 - 0.04).abs()));
    m = m.u(s(smax(r - 0.25, z.abs() - 0.07, 0.02), glass, 0.1, 0.), 0.);
    m.u(s(limb(g, v(-0.1, 0.02, -0.93), v(0.1, 0.02, -0.93), 0.05, 0.05), rgb(0xf0b440), 0.28, 0.), 0.)
}

const NIMM: Frame = Frame {
    hips: 0.42,
    chest: 0.55,
    head: v(0., 0.9, -0.03),
    size: 0.2,
    arm: [v(0.125, 0.66, 0.), v(0.2, 0.52, 0.0), v(0.215, 0.4, -0.05)],
    foot: 0.085,
    wide: 0.13,
};
const NIMM_FACE: Face = Face {
    skin: 0xb9d6ff,
    blush: 0xf08fb4,
    eye: (0.24, 0.285),
    iris: 0x24b8a4,
    nose: 0.085,
    mouth: 0.,
    round: 0.9,
    brow: 0x9fb4e6,
    thick: 0.9,
    shining: false,
    grim: false,
};

/// Small and shy, from the worlds below: a cloak that is too long, a hood, glowing mushrooms.
fn nimm(p: V) -> S {
    let q = mx(p);
    let h = (p - NIMM.head) * (1. / NIMM.size);
    let (cloak, inside, gold) = (rgb(0x8a63d2), rgb(0x54389a), rgb(0xffcf6a));
    let cloth = |d, c| s(d, c, 0.9, 0.4).of(CLOTH);
    let f = q - v(NIMM.foot, 0., 0.);
    let shoe = smin(
        egg(f, v(0., 0.05, -0.03), v(0.066, 0.056, 0.105)),
        path(
            f,
            &[(v(0., 0.045, -0.12), 0.034), (v(0., 0.09, -0.165), 0.018), (v(0., 0.115, -0.15), 0.012)],
            0.02,
        ),
        0.03,
    );
    let mut m = cloth(smax(shoe, 0.003 - p.y, 0.008), rgb(0x3aa79a));
    m = m.u(cloth(limb(q, v(0.07, 0.4, 0.), v(0.085, 0.08, 0.), 0.075, 0.052), inside), 0.);
    m = m.u(cloth(egg(p, v(0., 0.5, 0.), v(0.13, 0.2, 0.115)), rgb(0xf3e6cf)), 0.);
    let rows = [[0.75, 0.09, 0.085], [0.68, 0.145, 0.125], [0.5, 0.165, 0.15], [0.12, 0.25, 0.235]];
    let shell = coat(p, &rows, 0.075, 0.012);
    // A golden seam, and stars that shine a little.
    let hem = ss(0.008, 0.005, (p.y - 0.152).abs());
    let mut c = cloak.lerp(gold, hem);
    let a = p.x.atan2(-p.z) * 5. / std::f32::consts::PI;
    let n = a.round();
    let (x, y) = ((a - n) * 0.14, p.y - 0.26 - 0.07 * (n as i32).rem_euclid(2) as f32);
    let star = x.hypot(y) - 0.012 - 0.008 * (x.atan2(y) * 5.).cos();
    let star = ss(0.003, -0.002, star);
    c = c.lerp(gold, star);
    m = m.u(S { glow: gold * (0.25 * star), ..cloth(shell, c) }, 0.);
    m = m.u(arm(q, NIMM.arm, 0.047, 1., 0.05, cloth(0., cloak), 0xffcf6a, NIMM_FACE.skin), 0.015);
    m = m.u(scaled(hood(h, cloak, gold), NIMM.size), 0.01);
    let clasp = p - v(0., 0.683, -0.135);
    m = m.u(s(egg(clasp, V::default(), v(0.026, 0.026, 0.014)), gold, 0.25, 0.), 0.);
    // Rope belt with a glowing mushroom.
    let ring = (v(p.x / 0.17, 0., p.z / 0.155).len() - 1.) * 0.16;
    let twist = 0.002 * (p.x.atan2(p.z) * 34. + p.y * 260.).sin();
    m = m.u(s(ring.abs().hypot(p.y - 0.5) - 0.013 + twist, rgb(0xe2bd7c), 0.9, 0.3).of(HAIR), 0.);
    m.u(mushroom(p - v(0.095, 0.41, -0.18), 0.045), 0.)
}

/// Stem from the origin upwards, `k` is the radius of the cap.
fn mushroom(p: V, k: f32) -> S {
    let q = p * (1. / k);
    let stem = s(limb(q, v(0., 0., 0.), v(0.05, 1.1, 0.), 0.32, 0.24), rgb(0xfff2dc), 0.6, 0.);
    let cap = smax(egg(q, v(0.05, 1.05, 0.), v(1., 0.95, 1.)), 1. - q.y, 0.12);
    let dots =
        [v(0.05, 1.95, -0.3), v(-0.6, 1.5, -0.6), v(0.7, 1.4, -0.6), v(0.1, 1.45, -0.95), v(0.2, 1.6, 0.8)];
    let dot = dots.iter().map(|&d| ball(q, d, 0.2)).fold(9f32, f32::min);
    let c = rgb(0x49e0c4).lerp(rgb(0xf4fff8), ss(0.05, -0.02, dot));
    scaled(stem.u(lit(cap, c, c * 0.45), 0.), k)
}

/// Hood with a long tip, and pale hair that looks out.
fn hood(h: V, cloak: V, gold: V) -> S {
    let mut d = egg(h, v(0., 0.06, 0.12), v(1.14, 1.16, 1.12));
    let tip = [
        (v(0., 0.75, 0.3), 0.6),
        (v(0., 1.3, 0.6), 0.36),
        (v(0.1, 1.55, 1.0), 0.23),
        (v(0.2, 1.35, 1.42), 0.15),
        (v(0.26, 0.95, 1.56), 0.09),
    ];
    d = smin(d, path(h, &tip, 0.12), 0.25);
    d = smin(d, limb(h, v(0., -0.75, 0.1), v(0., -1.05, 0.08), 0.6, 0.7), 0.3);
    let hole = egg(h, v(0., -0.04, -1.0), v(0.84, 0.92, 0.95));
    let folds = 0.03 * (h.y * 5. + h.z * 7. + noise(h * 1.6) * 2.).sin() * ss(-0.5, 0.4, h.z);
    let shell = smax((d + folds).abs() - 0.07, -hole, 0.08);
    let trim = ss(0.11, 0.08, hole) * ss(-0.12, -0.08, d);
    let mut m = s(shell, cloak.lerp(gold, trim), 0.9, 0.4).of(CLOTH);
    m = m.u(scaled(mushroom((h - v(0.27, 0.72, 1.58)).rx(std::f32::consts::PI) * (1. / 0.2), 1.), 0.2), 0.);
    m.u(fringe(h, 0xeef4ff), 0.)
}

/// Hair that looks out of a hood.
fn fringe(h: V, c: u32) -> S {
    let mut hair = 9f32;
    for (x0, x1, y1) in [(0.12, 0.5, 0.55), (0.1, 0.16, 0.47), (0.0, -0.3, 0.5), (-0.2, -0.62, 0.5)] {
        let lock = [
            (v(x0, 0.78, -0.5), 0.15),
            (v((x0 + x1) * 0.6, 0.68, -0.74), 0.15),
            (v(x1, y1, -0.86 + 0.3 * x1 * x1), 0.05),
        ];
        hair = smin(hair, path(h, &lock, 0.08), 0.08);
    }
    let w = strands(h, 9.);
    s(hair + 0.02 * w, rgb(c) * (1. + 0.15 * w), 0.7, 0.3).of(HAIR)
}

const LUMM: Frame = Frame {
    hips: 0.5,
    chest: 0.66,
    head: v(0., 1.05, -0.03),
    size: 0.2,
    arm: [v(0.135, 0.8, 0.), v(0.215, 0.64, 0.0), v(0.235, 0.49, -0.05)],
    foot: 0.09,
    wide: 0.14,
};
const LUMM_FACE: Face = Face {
    skin: 0xb9d6ff,
    blush: 0xf08fb4,
    eye: (0.215, 0.25),
    iris: 0xe08a1e,
    nose: 0.1,
    mouth: 0.95,
    round: 0.6,
    brow: 0x8fa4dc,
    thick: 1.3,
    shining: false,
    grim: false,
};

/// Nimm's siblings, chosen by the user from pictures: Lumm the scout (0), Fenn who paints (1) and Ilk in furs (2).
fn sibling(p: V, style: usize) -> S {
    let q = mx(p);
    let h = (p - LUMM.head) * (1. / LUMM.size);
    let cloth = |d, c| s(d, c, 0.9, 0.4).of(CLOTH);
    let gold = rgb(0xffcf6a);
    let (main, trim, legs) = [
        (rgb(0xf08a32), rgb(0x2f8f96), rgb(0x3b4f8f)),
        (rgb(0x3f9d6a), rgb(0xffe08a), rgb(0x7a4f34)),
        (rgb(0x4f9be0), rgb(0xffffff), rgb(0x44508c)),
    ][style];
    let mut m = boot(
        q - v(LUMM.foot, 0., 0.),
        0.17,
        [0x6b4630, 0xb5532f, 0xe8f0fa][style],
        [0xf0c878, 0xf0c878, 0x5f7fc0][style],
    );
    let leg = limb(q, v(0.065, 0.48, 0.), v(0.09, 0.15, 0.), 0.085, 0.06) + 0.003 * (p.y * 60.).sin();
    m = m.u(cloth(leg, legs), 0.);
    let stripes = rgb(CREAM).lerp(trim, ss(-0.2, 0.2, (p.y * 100.).sin()) * if style == 0 { 1. } else { 0. });
    m = m.u(cloth(egg(p, v(0., 0.64, 0.), v(0.135, 0.21, 0.12)), stripes), 0.);
    m = m.u(
        s(limb(p, v(0., 0.8, 0.), v(0., 0.9, 0.), 0.05, 0.05), rgb(LUMM_FACE.skin), 0.55, 0.1).of(SKIN),
        0.,
    );
    let low = [0.42, 0.2, 0.32][style];
    let wide = [0.19, 0.25, 0.225][style];
    let rows = [[0.89, 0.09, 0.085], [0.82, 0.155, 0.13], [0.64, 0.165, 0.15], [low, wide, wide * 0.93]];
    let shell = coat(p, &rows, [0.1, 0.09, 0.02][style], 0.012);
    let hem = ss(0.012, 0.009, (p.y - low - 0.035).abs());
    m = m.u(cloth(shell, main.lerp(trim, hem)), 0.);
    let sleeve = cloth(0., main);
    m = m.u(
        arm(q, LUMM.arm, 0.05, 0.92, 0.054, sleeve, [0x2f8f96, 0xffe08a, 0xffffff][style], LUMM_FACE.skin),
        0.015,
    );
    // Belt with a golden buckle.
    let ring = (v(p.x / 0.178, 0., p.z / 0.162).len() - 1.) * 0.17;
    m = m.u(s(smax(ring.abs() - 0.012, (p.y - 0.6).abs() - 0.018, 0.006), rgb(0x7a4a2c), 0.5, 0.2), 0.);
    let buckle = smax((p.x.hypot(p.y - 0.6) - 0.026).abs() - 0.008, (p.z + 0.172).abs() - 0.012, 0.004);
    m = m.u(s(buckle, gold, 0.25, 0.), 0.);
    let on = |x: S| scaled(x, LUMM.size);
    match style {
        0 => {
            // Hair in all directions, a lamp of crystal on the forehead, a bag with a rolled blanket.
            m = m.u(on(wild(h, 0xe6efff)), 0.01);
            let g = (h - v(0., 0.5, 0.)).rx(-0.2);
            let band = (v(g.x, 0., g.z - 0.08).len() - 1.0).abs();
            m = m.u(on(cloth(smax(band - 0.05, g.y.abs() - 0.1, 0.03), trim)), 0.);
            let lamp = g - v(0., 0.02, -0.98);
            let crystal = (lamp.x.abs() * 0.9 + lamp.y.abs() * 0.7 + lamp.z.abs() * 0.8 - 0.17) * 0.7;
            let light = rgb(0x7ff0ff);
            m = m.u(on(lit(crystal, light, light * 0.7)), 0.);
            let hold = smax((lamp.x.hypot(lamp.y) - 0.21).abs() - 0.035, lamp.z.abs() - 0.07, 0.03);
            m = m.u(on(s(hold, gold, 0.25, 0.)), 0.);
            let bag = egg(p, v(0., 0.66, 0.2), v(0.12, 0.14, 0.085));
            m = m.u(s(bag, rgb(0x9a6238), 0.7, 0.3), 0.);
            let roll = limb(p, v(-0.13, 0.5, 0.2), v(0.13, 0.5, 0.2), 0.05, 0.05);
            m.u(cloth(roll + 0.003 * (p.x * 160.).sin(), rgb(RED)), 0.)
        }
        1 => {
            // A painter's beret full of splashes, a brush with shining paint stuck in.
            m = m.u(on(fringe(h, 0xffd9ec)), 0.);
            let back = smax(
                egg(h, v(0., 0.05, 0.12), v(1.02, 1.05, 1.0)),
                -egg(h, v(0., -0.3, -0.9), v(0.86, 1.1, 0.8)),
                0.1,
            );
            let hair = strands(h, 9.);
            m = m.u(
                on(s(
                    smax(back, -0.55 - h.y, 0.1) + 0.02 * hair,
                    rgb(0xffd9ec) * (1. + 0.15 * hair),
                    0.7,
                    0.3,
                )
                .of(HAIR)),
                0.,
            );
            let t = (h - v(0., 0.6, 0.1)).rx(-0.2).rz(0.2);
            let soft = 0.02 * (t.x * 5. + noise(t * 2.) * 4.).sin();
            let cap = egg(t, v(0.16, 0.2, 0.08), v(1.26, 0.42, 1.2)) + soft;
            let cap = smin(cap, limb(t, v(0.16, 0.55, 0.08), v(0.2, 0.78, 0.1), 0.07, 0.05), 0.06);
            let yellow = rgb(0xf6b93b);
            let splash = [
                (v(-0.5, 0.4, -0.75), 0.15, 0xe8432f),
                (v(0.35, 0.45, -0.85), 0.2, 0x2fa7a0),
                (v(0.8, 0.5, -0.4), 0.13, 0xfff8e8),
                (v(-0.25, 0.58, -0.35), 0.1, 0xfff8e8),
                (v(0.0, 0.5, 0.75), 0.2, 0xe8432f),
                (v(-0.75, 0.42, 0.3), 0.16, 0x7a5fd0),
            ];
            let mut c = yellow;
            for (at, r, paint) in splash {
                c = c.lerp(rgb(paint), ss(0.02, -0.02, ball(t, at, r) + 0.06 * noise(t * 7.)));
            }
            m = m.u(on(cloth(cap, c)), 0.);
            let ring = (v(t.x, 0., t.z).len() - 0.98).hypot((t.y + 0.05) * 0.8) - 0.1;
            m = m.u(on(cloth(ring, yellow * 0.75)), 0.05);
            let (a, b) = (v(0.98, 0.1, -0.5), v(1.42, 1.05, -0.35));
            m = m.u(on(s(limb(h, a, b, 0.045, 0.05), rgb(0x9a6238), 0.6, 0.2).of(WOOD)), 0.);
            let tip = b + (b - a).norm() * 0.22;
            m = m.u(on(s(limb(h, b, b.lerp(tip, 0.4), 0.06, 0.07), gold, 0.25, 0.)), 0.);
            let paint = rgb(0x49e0ff);
            m.u(on(lit(limb(h, b.lerp(tip, 0.5), tip, 0.085, 0.015), paint, paint * 0.7)), 0.01)
        }
        _ => {
            // Hood with white fur around the face and two round ears.
            m = m.u(on(fringe(h, 0x6fd0ff)), 0.);
            let d = egg(h, v(0., 0.06, 0.12), v(1.14, 1.16, 1.12));
            let d = smin(d, limb(h, v(0., -0.75, 0.1), v(0., -1.05, 0.08), 0.6, 0.7), 0.3);
            let hole = egg(h, v(0., -0.04, -1.0), v(0.84, 0.92, 0.95));
            m = m.u(on(cloth(smax(d.abs() - 0.07, -hole, 0.08), main)), 0.);
            let e = mx(h) - v(0.72, 1.02, 0.16);
            let ear = smax(ball(e, V::default(), 0.34), -ball(e, v(0., 0.02, -0.34), 0.24), 0.05);
            m = m.u(on(cloth(ear, main.lerp(rgb(0xf7b6cf), ss(-0.05, -0.12, e.z)))), 0.03);
            let tuft = |k: f32| 0.05 * strands(h * k, 7.);
            let fur = (hole - 0.03).hypot(d) - 0.17 + tuft(1.);
            m = m.u(on(s(fur, rgb(0xffffff) * (0.95 + tuft(1.)), 0.9, 0.5).of(HAIR)), 0.02);
            let hem = coat(p, &rows, 0.02, 0.012).max((p.y - low - 0.02).abs() - 0.03) - 0.018
                + 0.006 * strands(p * 6., 7.);
            m.u(s(hem, rgb(0xffffff), 0.9, 0.5).of(HAIR), 0.01)
        }
    }
}

const OLD: V = v(0., 1.5, -0.03);
const OLD_SIZE: f32 = 0.19;
/// Shoulder, elbow, wrist, and how high the hand holds the pole.
const PULLS: ([V; 3], f32) = ([v(0.165, 1.2, 0.01), v(0.36, 0.99, -0.05), v(0.355, 1.17, -0.3)], 1.2);
const RESTS: ([V; 3], f32) = ([v(-0.165, 1.2, 0.01), v(-0.24, 0.94, -0.17), v(0.19, 0.9, -0.345)], 0.92);

/// The old man of the river: oilskin, a proud beard, a hat with a feather. In the worlds below the same
/// man is silent and pale, with light in his eyes.
pub fn ferryman() -> Vec<Vec<(Part, usize)>> {
    let build = |(name, dark): (&'static str, bool)| {
        let face = Face {
            skin: if dark { 0xa9b8a8 } else { 0xf6b48c },
            blush: if dark { 0x8b8f92 } else { 0xec6a50 },
            eye: (0.17, 0.195),
            iris: 0x3f9ad0,
            nose: 0.19,
            mouth: if dark { 0. } else { 0.9 },
            round: 0.8,
            brow: if dark { 0xb9c4bd } else { 0xfffaf0 },
            thick: 1.9,
            shining: dark,
            grim: false,
        };
        let part = |name, lo, hi, cell, f| Part {
            name,
            bones: old_bones(),
            lo,
            hi,
            cell,
            f,
            paint: Box::new(move |_, _, q, _| friendly(q, if dark { 0.008 } else { 0.026 })),
        };
        let r = OLD_SIZE * 1.12;
        let head = move |p: V| scaled(head((p - OLD) * (1. / OLD_SIZE), &face), OLD_SIZE);
        let body = move |p: V| old_man(p, dark);
        vec![
            (part(name, v(-0.48, -0.02, -0.5), v(0.48, 2.62, 0.42), 0.005, Box::new(body)), 32_000),
            (part("face", OLD - v(r, r, r), OLD + v(r, r, r), 0.0022, Box::new(head)), 11_000),
        ]
    };
    [("ferryman", false), ("ferryman_dark", true)].map(build).into()
}

/// Coat and legs, chest with arms and pole, head.
fn old_bones() -> Vec<Bone> {
    let mut chest = vec![(v(0., 0.98, 0.), v(0., 1.16, 0.), 0.17), (POLE, POLE + v(0., 2.5, 0.), 0.05)];
    for ([a, b, c], _) in [PULLS, RESTS] {
        chest.extend([(a, b, 0.07), (b, c, 0.07)]);
    }
    let beard = (OLD + v(0., -0.14, -0.12), OLD + v(0., -0.34, -0.17), 0.08);
    let skull = vec![(OLD - v(0., 0.04, 0.), OLD + v(0., 0.14, 0.02), OLD_SIZE), beard];
    vec![
        Bone { parent: -1, pivot: V::default(), segments: vec![(v(0., 0.1, 0.), v(0., 0.7, 0.), 0.25)] },
        Bone { parent: 0, pivot: v(0., 0.85, 0.), segments: chest },
        Bone { parent: 1, pivot: v(0., 1.31, 0.), segments: skull },
    ]
}

fn old_man(p: V, dark: bool) -> S {
    let pick = move |friendly: u32, gloomy: u32| if dark { gloomy } else { friendly };
    let cloth = |d, c: u32| s(d, rgb(c), 0.85, 0.35).of(CLOTH);
    let q = mx(p);
    let h = (p - OLD) * (1. / OLD_SIZE);
    let white = pick(0xf6f1e6, 0x9fb0aa);
    let mut m = beard(h, white).u(moustache(h, white), 0.);
    m = scaled(m.u(old_hat(h, dark), 0.), OLD_SIZE);
    m = m.u(boot(q - v(0.115, 0., 0.), 0.215, pick(0x3f7a4c, 0x26332f), pick(0x2a5535, 0x1a2422)), 0.);
    let legs = path(q, &[(v(0.08, 0.72, 0.), 0.12), (v(0.112, 0.2, 0.005), 0.085)], 0.03);
    m = m.u(cloth(legs + 0.004 * (p.y * 48. + noise(p * 9.) * 3.).sin(), pick(0x5b4a8a, 0x2a3140)), 0.);
    let jumper = smin(
        egg(p, v(0., 1.04, 0.), v(0.15, 0.24, 0.125)),
        egg(p, v(0., 0.8, -0.01), v(0.165, 0.18, 0.15)),
        0.06,
    );
    m = m.u(cloth(jumper + 0.003 * (p.x.atan2(-p.z) * 40.).sin(), pick(0xfff0d6, 0x59676a)), 0.);
    // Long oilskin, open in front, with turned up cuffs.
    let oil = s(0., rgb(pick(0xf4a51c, 0x3d5a58)), 0.4, 0.08);
    let trim = pick(0xd9820c, 0x2c4443);
    let rows = [
        [1.3, 0.09, 0.085],
        [1.21, 0.175, 0.13],
        [1.0, 0.17, 0.15],
        [0.86, 0.185, 0.168],
        [0.26, 0.295, 0.265],
    ];
    m = m.u(S { d: coat(p, &rows, 0.12, 0.012), ..oil }, 0.);
    let pocket = (q.x - 0.165).abs().max((p.y - 0.64).abs() - 0.012).max(p.z) - 0.046;
    m = m.u(S { d: smax(coat(p, &rows, 0., 0.022), pocket, 0.012), c: rgb(trim), ..oil }, 0.);
    let skin = pick(0xf6b48c, 0xa9b8a8);
    for ([a, b, c], y) in [PULLS, RESTS] {
        let end = b.lerp(c, 0.72);
        let folds = 0.003 * (p.y * 60. + noise(p * 9.) * 3.).sin();
        let sleeve = smin(limb(p, a, b, 0.064, 0.062), limb(p, b, end, 0.062, 0.07), 0.03) + folds;
        let dir = (c - b).norm();
        let along = (p - end).dot(dir);
        let off = (p - end - dir * along).len();
        m = m.u(S { d: smax(sleeve, along - 0.012, 0.01), ..oil }, 0.012);
        let cuff = smax((off - 0.066).abs() - 0.012, along.abs() - 0.024, 0.01);
        m = m.u(S { d: cuff, c: rgb(trim), ..oil }, 0.);
        let bare = smin(limb(p, b, c, 0.044, 0.032), grip(p, c, y, 0.0185), 0.02);
        m = m.u(s(bare, rgb(skin), 0.55, 0.1).of(SKIN), 0.);
    }
    // Short cape over the shoulders.
    let cape = [[1.31, 0.1, 0.1], [1.23, 0.215, 0.165], [1.06, 0.268, 0.215]];
    let blue = pick(0x1f8a9c, 0x2a3f46);
    m = m.u(cloth(coat(p, &cape, 0.09, 0.012), blue), 0.008);
    let hem = smax(coat(p, &cape, 0.09, 0.018), p.y - 1.082, 0.006);
    m = m.u(cloth(hem, pick(0xffd98a, 0x54706c)), 0.);
    // Belt with a buckle, and a purse for the fare.
    let round = v(p.x / 0.2, 0., p.z / 0.18).len();
    let belt = smax((round - 1.0).abs() * 0.18 - 0.016, (p.y - 0.885).abs() - 0.024, 0.006);
    m = m.u(s(belt, rgb(pick(0x8a5530, 0x2b2622)), 0.5, 0.2), 0.);
    let gold = |d| s(d, rgb(pick(0xf2c75a, 0x7f9a8a)), 0.25, 0.);
    let (x, y) = (p.x.abs(), (p.y - 0.885).abs());
    let buckle = smax((x.max(y * 1.1) - 0.03).abs() - 0.008, (p.z + 0.187).abs() - 0.014, 0.004);
    m = m.u(gold(buckle), 0.);
    let purse = smin(
        egg(p, v(-0.13, 0.785, -0.2), v(0.052, 0.06, 0.042)),
        limb(p, v(-0.13, 0.84, -0.195), v(-0.13, 0.875, -0.185), 0.02, 0.032),
        0.018,
    );
    m = m.u(s(purse, rgb(pick(0xa8642c, 0x3b332b)), 0.7, 0.2), 0.);
    m = m.u(gold(ball(p, v(-0.13, 0.842, -0.222), 0.012)), 0.);
    let k = p - v(0., 1.315, -0.005);
    let ring = (k.x.hypot(k.z) - 0.1).hypot(k.y * 0.8) - 0.04;
    m = m.u(cloth(ring + 0.0022 * (k.x.atan2(-k.z) * 34. + k.y * 60.).sin(), pick(RED, 0x5a3a3a)), 0.);
    m.u(pole(p), 0.)
}

/// Full beard and hair of a head of radius 1; the mouth stays free.
fn beard(h: V, c: u32) -> S {
    let q = mx(h);
    let jaw = [(v(0.88, 0.2, -0.05), 0.12), (v(0.84, -0.3, -0.25), 0.2), (v(0.5, -0.75, -0.6), 0.27)];
    let mut d = path(q, &jaw, 0.1);
    d = smin(d, egg(h, v(0., -1.0, -0.66), v(0.6, 0.5, 0.36)), 0.2);
    // Three curls at the end.
    d = smin(
        d,
        path(
            h,
            &[(v(0., -1.2, -0.72), 0.36), (v(0.03, -1.65, -0.9), 0.2), (v(-0.04, -2., -1.02), 0.05)],
            0.1,
        ),
        0.12,
    );
    let side = [(v(0.3, -1.15, -0.7), 0.25), (v(0.42, -1.5, -0.8), 0.14), (v(0.36, -1.75, -0.95), 0.04)];
    d = smin(d, path(q, &side, 0.08), 0.08);
    d = smax(d, -egg(h, v(0., -0.5, -1.05), v(0.42, 0.36, 0.44)), 0.08);
    let mut back = egg(h, v(0., 0.0, 0.16), v(1.02, 0.98, 0.94));
    back = smax(back, -egg(h, v(0., -0.1, -0.95), v(0.96, 1.2, 0.95)), 0.1);
    back = smax(smax(back, -0.72 - h.y, 0.1), h.y - 0.5, 0.05);
    let w = strands(h, 8.);
    s(smin(d, back, 0.08) + 0.035 * w, rgb(c) * (0.95 + 0.25 * w), 0.75, 0.35).of(HAIR)
}

/// Wide brim that has seen much rain, for a head of radius 1.
fn old_hat(h: V, dark: bool) -> S {
    let t = (h - v(0., 0.5, 0.05)).rx(if dark { 0.1 } else { -0.16 }).rz(0.05);
    let (r, a) = (t.x.hypot(t.z), t.x.atan2(-t.z));
    let wave = (0.09 * (a * 2. + 0.6).cos() + 0.04 * (a * 3.).sin()) * ss(0.9, 1.8, r);
    let brim = smax((t.y - wave).abs() * 0.8 - 0.045, r - 1.6, 0.05);
    let mut crown = egg(t, v(0., 0.02, 0.02), v(1.02, 0.98, 1.02));
    crown = smax(crown, -egg(t, v(0., 1.12, -0.1), v(0.32, 0.38, 0.8)), 0.25);
    crown = smax(crown, -t.y, 0.03);
    let felt = |d, c: u32| s(d, rgb(c), 0.9, 0.35).of(CLOTH);
    let hollow = egg(h, v(0., 0.1, 0.06), v(0.93, 0.95, 0.93));
    let mut m = felt(smax(smin(brim, crown, 0.1), -hollow, 0.02), if dark { 0x37413c } else { 0xa06a38 });
    let band = smax((r - 1.0).abs() - 0.06, (t.y - 0.14).abs() - 0.085, 0.03);
    m = m.u(felt(band, if dark { 0x24403f } else { RED }), 0.);
    // The feather leans back.
    let quill = [
        (v(-0.98, 0.12, 0.0), 0.035),
        (v(-1.12, 0.6, 0.18), 0.15),
        (v(-1.18, 1.05, 0.5), 0.17),
        (v(-1.1, 1.4, 1.0), 0.03),
    ];
    let near = path(t, &quill, 0.1);
    let flat = smax(near, (t.x + 1.0 + 0.16 * t.y).abs() - 0.045, 0.03);
    let stripes = ss(-0.3, 0.3, ((t.y + t.z) * 14.).sin()) * ss(0.7, 1.2, t.y);
    let c = rgb(if dark { 0x4a5a58 } else { 0x2f9fd6 })
        .lerp(rgb(if dark { 0x2a3636 } else { 0xfff3dc }), stripes);
    m.u(s(flat, c, 0.7, 0.2).of(HAIR), 0.)
}

const KORBIN: Frame = Frame {
    hips: 0.8,
    chest: 1.0,
    head: v(0., 1.5, -0.03),
    size: 0.185,
    arm: [v(0.15, 1.2, 0.), v(0.235, 0.99, 0.01), v(0.25, 0.78, -0.06)],
    foot: 0.105,
    wide: 0.14,
};
const KORBIN_FACE: Face = Face {
    skin: 0xe2a176,
    blush: 0xcf6a4c,
    eye: (0.155, 0.18),
    iris: 0x6f8f2e,
    nose: 0.19,
    mouth: 0.,
    round: 0.25,
    brow: 0x8d8570,
    thick: 2.1,
    shining: false,
    grim: false,
};
const HUNGRY_FACE: Face = Face {
    skin: 0xa9a08c,
    blush: 0x7d6a5c,
    eye: (0.16, 0.18),
    iris: 0x9a8f4a,
    round: -0.35,
    brow: 0x6b675a,
    mouth: -1.,
    grim: true,
    ..KORBIN_FACE
};

/// A flat leaf from `a` to `b`.
fn leaf(p: V, a: V, b: V, wide: f32, c: u32) -> S {
    let m = a.lerp(b, 0.5);
    let axis = (b - a).norm();
    let w = p - m;
    let along = w.dot(axis);
    let off = (w - axis * along).len();
    let half = (b - a).len() * 0.5;
    let t = (along / half).clamp(-1., 1.);
    let d = (off - wide * (1. - t * t).max(0.).powf(0.8) * (1. - 0.25 * t)).max(along.abs() - half) * 0.6;
    s(d, rgb(c) * (0.85 + 0.3 * ss(0.15, 0., off / wide)), 0.6, 0.1)
}

/// A flower of five petals that looks along `n`.
fn blossom(p: V, at: V, r: f32, c: u32) -> S {
    let petals = (0..5)
        .map(|i| {
            let (y, x) = (i as f32 * 1.257).sin_cos();
            egg(p, at + v(x, y, 0.) * (r * 0.62), v(r * 0.45, r * 0.45, r * 0.25))
        })
        .fold(9f32, f32::min);
    s(petals, rgb(c), 0.7, 0.).u(s(ball(p, at - v(0., 0., r * 0.15), r * 0.33), rgb(0xffc83a), 0.6, 0.), 0.)
}

/// A bone with two knobs at each end.
fn bone(p: V, a: V, b: V, r: f32) -> S {
    let side = v(1., 0.3, 0.).norm() * (r * 0.9);
    let d = [a, b].iter().fold(limb(p, a, b, r * 0.7, r * 0.7), |d, &e| {
        smin(d, ball(p, e + side, r).min(ball(p, e - side, r)), r * 0.5)
    });
    s(d, rgb(0xd8ccb0) * (0.85 + 0.2 * noise(p * 60.)), 0.6, 0.3)
}

/// Legs, jumper and neck of the thin man, the same for all.
fn thin(p: V, trousers: u32, jumper: u32, skin: u32) -> S {
    let q = mx(p);
    let cloth = |d, c: u32| s(d, rgb(c), 0.9, 0.4).of(CLOTH);
    let folds = 0.004 * (p.y * 48. + noise(p * 9.) * 3.).sin();
    let legs = [(v(0.07, 0.78, 0.), 0.1), (v(0.095, 0.45, -0.01), 0.07), (v(0.105, 0.2, 0.005), 0.066)];
    let chest = smin(
        egg(p, v(0., 1.05, 0.), v(0.135, 0.23, 0.105)),
        egg(p, v(0., 0.82, 0.), v(0.13, 0.13, 0.11)),
        0.06,
    );
    let knit = 0.003 * (p.x.atan2(-p.z) * 40.).sin();
    cloth(path(q, &legs, 0.03) + folds, trousers)
        .u(cloth(chest + knit, jumper), 0.)
        .u(s(limb(p, v(0., 1.2, 0.), v(0., 1.4, 0.), 0.055, 0.05), rgb(skin), 0.55, 0.1).of(SKIN), 0.)
}

fn rope(p: V, y: f32, w: f32, dp: f32, c: u32) -> S {
    let ring = (v(p.x / w, 0., p.z / dp).len() - 1.) * dp;
    let twist = 0.002 * (p.x.atan2(p.z) * 34. + p.y * 260.).sin();
    s(ring.abs().hypot(p.y - y) - 0.014 + twist, rgb(c), 0.9, 0.3).of(HAIR)
}

/// The hermit above, Korbin Moos: in a cloak of moss, half a piece of the wood (chosen by the user from three).
fn korbin(p: V) -> S {
    let q = mx(p);
    let h = (p - KORBIN.head) * (1. / KORBIN.size);
    let on = |x: S| scaled(x, KORBIN.size);
    let cloth = |d: f32, c: V| s(d, c, 0.9, 0.4).of(CLOTH);
    let hair = 0x9a8f72;
    let mut m = thin(p, 0x6a5638, 0xd9c79a, KORBIN_FACE.skin);
    m = m.u(boot(q - v(KORBIN.foot, 0., 0.), 0.2, 0x6b4a2e, 0x3f2c1c), 0.);
    m = m.u(on(beard(h, hair).u(moustache(h, hair), 0.)), 0.);
    // What has caught in the beard.
    let caught = [
        (v(0.3, -1.05, -1.06), 0xffffff),
        (v(-0.32, -0.95, -1.04), 0xf7b6cf),
        (v(0.02, -1.5, -1.06), 0xffe08a),
    ];
    for (at, c) in caught {
        m = m.u(on(blossom(h, at, 0.13, c)), 0.);
    }
    m = m.u(
        arm(q, KORBIN.arm, 0.046, 0.9, 0.056, cloth(0., rgb(0x7a8a4a)), 0x6b5232, KORBIN_FACE.skin),
        0.012,
    );
    m = m.u(on(wild(h, hair)), 0.02);
    // A cloak that has become a piece of the wood.
    let rows = [[1.31, 0.1, 0.1], [1.22, 0.19, 0.15], [1.0, 0.235, 0.2], [0.42, 0.3, 0.27]];
    let lumps = 0.02 * noise(p * 22.) + 0.011 * noise(p * 60.);
    let green = rgb(0x4f7a2c).lerp(rgb(0x93ad45), ss(-0.2, 0.5, noise(p * 13.)));
    let green = green.lerp(rgb(0x5a4428), ss(0.15, 0.5, noise(p * 7. + v(9., 0., 0.))) * 0.7);
    let ragged = 0.05 * noise(v(p.x.atan2(-p.z) * 4., 0., 1.)) + 0.03 * (p.x.atan2(-p.z) * 13.).sin();
    let cloak = smax(coat(p, &rows, 0.2, 0.02) + lumps, 0.5 + ragged - p.y, 0.02);
    m = m.u(s(cloak, green, 0.95, 1.).of(HAIR), 0.01);
    for (i, a) in [0.9f32, -1.2, 1.9, -2.3, 2.9, -0.75].into_iter().enumerate() {
        let y = 1.16 - 0.1 * (i % 3) as f32;
        let (x, z) = (a.sin() * 0.235, -a.cos() * 0.2);
        let top = v(x * 1.25, y + 0.07, z * 1.25);
        m = m.u(leaf(p, v(x, y, z), top + v(x * 0.45, 0.02, z * 0.45), 0.032, 0x6fa03a), 0.);
    }
    for (x, y, z) in [(0.2, 1.17, -0.13), (-0.215, 1.1, -0.13), (0.26, 0.85, -0.13)] {
        m = m.u(mushroom_red(p - v(x, y, z), 0.032), 0.);
    }
    // Twigs in the hair.
    for (a, b) in [
        (v(0.5, 0.85, 0.1), v(1.0, 1.65, 0.1)),
        (v(0.78, 1.3, 0.1), v(1.15, 1.3, -0.1)),
        (v(-0.6, 0.8, 0.1), v(-1.15, 1.45, 0.2)),
    ] {
        m = m.u(on(s(limb(h, a, b, 0.06, 0.03), rgb(0x6b4a2e), 0.8, 0.5).of(WOOD)), 0.);
        let tip = b + (b - a).norm() * 0.3;
        m = m.u(on(leaf(h, b, tip, 0.11, 0x8fc04a)), 0.);
        m = m.u(on(leaf(h, b, b + v(0.18, 0.2, -0.12), 0.09, 0x7ab03e)), 0.);
    }
    m.u(rope(p, 0.9, 0.16, 0.135, 0xc9a86a), 0.)
}

/// Red cap with white dots.
fn mushroom_red(p: V, k: f32) -> S {
    let m = mushroom(p, k);
    let pale = m.c.x > 0.6;
    S { c: if pale { rgb(0xfff2dc) } else { rgb(0xd8402a) }, glow: v(0., 0., 0.), ..m }
}

/// His mirror image below, who lives on worms: a hunter without prey in a coat of patches (chosen by the user from three).
fn korbin_dark(p: V) -> S {
    let q = mx(p);
    let h = (p - KORBIN.head) * (1. / KORBIN.size);
    let on = |x: S| scaled(x, KORBIN.size);
    let cloth = |d: f32, c: V| s(d, c, 0.95, 0.6).of(CLOTH);
    let skin = HUNGRY_FACE.skin;
    let hair = 0x8a8676;
    let mut m = thin(p, 0x3a332c, 0x57534a, skin);
    // Rags around the shins, and bare feet in them.
    let wraps = path(q, &[(v(0.097, 0.42, -0.01), 0.072), (v(0.105, 0.08, 0.005), 0.062)], 0.02);
    let wind = 0.006 * (p.y * 85. + q.x * 30.).sin();
    m = m.u(cloth(wraps + wind, rgb(0x857a62) * (1. + 30. * wind)), 0.);
    m = m.u(boot(q - v(KORBIN.foot, 0., 0.), 0.18, 0x41362a, 0x2a221a), 0.);
    m = m.u(on(beard(h, hair).u(moustache(h, hair), 0.)), 0.);
    let bare = cloth(0., rgb(0x57534a));
    m = m.u(arm(q, KORBIN.arm, 0.04, 0.35, 0.054, bare, 0x332b22, skin), 0.012);
    let a = p.x.atan2(-p.z);
    let ragged = 0.06 * noise(v(a * 4., 0., 3.)) + 0.045 * (a * 11.).sin();
    let knife = |m: S| {
        // A hunting knife at the belt.
        let (top, end) = (v(-0.17, 0.93, -0.11), v(-0.2, 0.68, -0.15));
        let grip = limb(p, top, top.lerp(end, 0.35), 0.016, 0.016);
        let blade = smax(
            limb(p, top.lerp(end, 0.38), end, 0.024, 0.004),
            (p.z + 0.13 + 0.16 * (0.8 - p.y)).abs() - 0.007,
            0.004,
        );
        m.u(s(grip, rgb(0xcfc2a2), 0.6, 0.3), 0.).u(s(blade, rgb(0x9aa0a2), 0.25, 0.1), 0.)
    };
    m = m.u(on(wild(h, hair)), 0.02);
    // A long coat of patches, a quiver of spears on the back, bones for luck.
    let rows = [[1.3, 0.09, 0.085], [1.22, 0.165, 0.125], [1.0, 0.16, 0.14], [0.36, 0.25, 0.23]];
    let cell = v((a * 3.).floor(), (p.y * 7.).floor(), 0.);
    let tone = hash(cell.x as i32, cell.y as i32, 0, 4);
    let seam =
        ss(0.06, 0.02, ((a * 3.).fract().abs() - 0.5).abs().min(((p.y * 7.).fract() - 0.5).abs()) - 0.43);
    let c = rgb(0x4f4436).lerp(rgb(0x7f6c4e), tone) * (1. - 0.3 * seam);
    let shell = smax(coat(p, &rows, 0.1, 0.014), 0.48 + ragged - p.y, 0.012);
    m = m.u(s(shell, c, 0.8, 0.5), 0.01);
    // Fur at the collar.
    let k = p - v(0., 1.28, 0.);
    let ring = (k.x.hypot(k.z) - 0.11).hypot(k.y * 0.8) - 0.05 + 0.03 * strands(p * 6., 7.);
    m = m.u(s(ring, rgb(0x4a3a2c), 0.95, 1.).of(FUR), 0.01);
    let g = (h - v(0., 0.42, 0.)).rx(-0.2);
    let band = (v(g.x, 0., g.z - 0.08).len() - 1.02).abs();
    m = m.u(on(cloth(smax(band - 0.06, g.y.abs() - 0.12, 0.04), rgb(0x6a3a2c))), 0.);
    for (x, tilt) in [(-0.08, -0.12), (0., 0.02), (0.07, 0.14)] {
        let (a, b) = (v(x, 0.75, 0.2), v(x + tilt, 1.72, 0.2));
        m = m.u(s(limb(p, a, b, 0.012, 0.011), rgb(0x6b5232), 0.8, 0.5).of(WOOD), 0.);
        m = m.u(s(limb(p, b, b + (b - a).norm() * 0.12, 0.024, 0.002), rgb(0xd8ccb0), 0.5, 0.2), 0.);
    }
    for (x, y) in [(-0.05, 1.1), (0.02, 1.08), (0.07, 1.11)] {
        m = m.u(bone(p, v(x, y, -0.15), v(x + 0.008, y - 0.075, -0.16), 0.012), 0.);
    }
    knife(m.u(rope(p, 0.9, 0.18, 0.16, 0x5a4a34), 0.))
}

/// Small and round.
const KNUT: Frame = Frame {
    hips: 0.62,
    chest: 0.82,
    head: v(0., 1.27, -0.03),
    size: 0.2,
    arm: [v(0.2, 1.0, 0.), v(0.325, 0.83, 0.), v(0.345, 0.65, -0.06)],
    foot: 0.12,
    wide: 0.21,
};
const KNUT_FACE: Face = Face {
    skin: 0xf0a87e,
    blush: 0xe8684c,
    eye: (0.16, 0.185),
    iris: 0x8a5a24,
    nose: 0.215,
    mouth: 0.85,
    round: 0.9,
    brow: 0xa9a59c,
    thick: 1.9,
    shining: false,
    grim: false,
};
/// The same man without an ounce to spare.
const MISER: Frame = Frame {
    arm: [v(0.14, 1.0, 0.), v(0.225, 0.82, 0.01), v(0.24, 0.63, -0.07)],
    foot: 0.1,
    wide: 0.13,
    ..KNUT
};
const MISER_FACE: Face = Face {
    skin: 0xa8a892,
    blush: 0x85685c,
    iris: 0xb08a30,
    mouth: -1.,
    round: -0.45,
    brow: 0x77756c,
    grim: true,
    ..KNUT_FACE
};

/// Whiskers from the ears along the cheeks, and hair at the back; chin and mouth stay free.
fn whiskers(h: V, c: u32, long: f32) -> S {
    let q = mx(h);
    let side = [
        (v(0.86, 0.22, -0.02), 0.13),
        (v(0.88, -0.2, -0.2), 0.2),
        (v(0.8, -0.55, -0.42), 0.25),
        (v(0.86 + 0.1 * long, -0.72 - 0.5 * long, -0.5), 0.07),
    ];
    let curl = [(v(0.76, -0.4, -0.5), 0.17), (v(1.02, -0.42, -0.55), 0.1), (v(1.14, -0.22, -0.52), 0.04)];
    let mut d = smin(path(q, &side, 0.1), path(q, &curl, 0.06), 0.08);
    let mut back = egg(h, v(0., 0.0, 0.16), v(1.02, 0.98, 0.94));
    back = smax(back, -egg(h, v(0., -0.1, -0.95), v(0.96, 1.2, 0.95)), 0.1);
    back = smax(smax(back, -0.7 - h.y, 0.1), h.y - 0.5, 0.05);
    d = smin(d, back, 0.08);
    let w = strands(h, 8.);
    s(d + 0.035 * w, rgb(c) * (0.95 + 0.25 * w), 0.75, 0.35).of(HAIR)
}

/// A sailor's cap, pulled down to the brows, for a head of radius 1.
fn cap(h: V) -> S {
    let t = (h - v(0., 0.36, 0.05)).rx(-0.14).rz(0.05);
    let r = t.x.hypot(t.z);
    let felt = |d, c: u32| s(d, rgb(c), 0.9, 0.35).of(CLOTH);
    let hollow = egg(h, v(0., 0.1, 0.06), v(0.93, 0.95, 0.93));
    // The crown sags over the band.
    let sag = 0.05 * (t.x.atan2(-t.z) * 5.).sin();
    let crown = egg(t, v(0., 0.5, 0.06), v(1.24, 0.34 + 0.4 * sag, 1.22));
    let wall = smax((r - 0.98).abs() - 0.07, (t.y - 0.2).abs() - 0.2, 0.04);
    let mut m = felt(smax(smin(crown, wall, 0.06), -hollow, 0.02), 0x24476e);
    let ribbon = smax((r - 1.03).abs() - 0.05, (t.y - 0.14).abs() - 0.07, 0.03);
    m = m.u(felt(ribbon, 0xf2c75a), 0.);
    let e = t - v(0., 0.02, -0.98);
    let peak = smax(
        (e.y + 0.42 * (-e.z).max(0.) + 0.3 * t.x * t.x).abs() * 0.8 - 0.03,
        (t.x / 0.82).hypot((t.z + 0.72) / 0.78) - 1.,
        0.04,
    );
    m = m.u(s(smax(peak, -(r - 0.9), 0.03), rgb(0x1b2c44), 0.3, 0.05), 0.);
    // A small anchor of brass.
    let a = v(t.x, t.y - 0.27, 0.);
    let anchor = smax(
        (a.x.abs().max(a.y.abs() - 0.1) - 0.018)
            .min((a.x.hypot(a.y + 0.02) - 0.1).abs().max(a.y + 0.03) - 0.018)
            .min((a.x.hypot(a.y - 0.13) - 0.03).abs() - 0.014),
        (t.z + 1.07).abs() - 0.06,
        0.01,
    );
    m.u(s(anchor, rgb(0xf2c75a), 0.3, 0.), 0.)
}

/// The retired smuggler above, Knut Ballast: a coat with far too many pockets, and something in each of them.
fn knut(p: V) -> S {
    let q = mx(p);
    let h = (p - KNUT.head) * (1. / KNUT.size);
    let cloth = |d: f32, c: V| s(d, c, 0.9, 0.35).of(CLOTH);
    let mut m = scaled(whiskers(h, 0xc9c6bd, 0.1).u(cap(h), 0.), KNUT.size);
    m = m.u(boot(q - v(KNUT.foot, 0., 0.), 0.21, 0x3d4a58, 0xd9a441), 0.);
    let folds = 0.004 * (p.y * 46. + noise(p * 9.) * 3.).sin();
    let legs = path(q, &[(v(0.09, 0.6, 0.), 0.13), (v(0.115, 0.2, 0.005), 0.095)], 0.03) + folds;
    m = m.u(cloth(legs, rgb(0x4c6484)), 0.);
    let trunk = smin(
        egg(p, v(0., 0.73, -0.02), v(0.245, 0.24, 0.225)),
        egg(p, v(0., 0.93, 0.), v(0.2, 0.16, 0.145)),
        0.08,
    );
    let stripes = rgb(CREAM).lerp(rgb(0x2d5f93), ss(-0.2, 0.2, (p.y * 92.).sin()));
    m = m.u(cloth(trunk, stripes), 0.);
    let neck = limb(p, v(0., 1.0, 0.), v(0., 1.16, 0.), 0.085, 0.08);
    m = m.u(s(neck, rgb(KNUT_FACE.skin), 0.55, 0.1).of(SKIN), 0.);
    let red = rgb(0xa63a4e);
    let rows =
        [[1.13, 0.1, 0.1], [1.06, 0.2, 0.155], [0.86, 0.25, 0.235], [0.66, 0.285, 0.27], [0.2, 0.35, 0.32]];
    let wool = cloth(0., red);
    m = m.u(S { d: coat(p, &rows, 0.2, 0.013), ..wool }, 0.);
    // Golden lining along the open edge and the hem.
    let hem = smax(coat(p, &rows, 0.2, 0.018), p.y - 0.225, 0.006);
    m = m.u(cloth(hem, rgb(0xf0b548)), 0.);
    m = m.u(arm(q, KNUT.arm, 0.066, 0.82, 0.064, wool, 0xf0b548, KNUT_FACE.skin), 0.015);
    // Pockets of whatever cloth was there, four on each side and three behind.
    let face = coat(p, &rows, 0., 0.024);
    let deep = coat(p, &rows, 0., 0.034);
    let pockets: [(f32, f32, f32, f32); 7] = [
        (0.185, 0.9, 0.04, 1.),
        (0.17, 0.745, 0.05, 1.),
        (0.2, 0.55, 0.062, 1.),
        (0.215, 0.36, 0.062, 1.),
        (0.0, 0.8, 0.06, -1.),
        (0.13, 0.52, 0.065, -1.),
        (0.13, 0.32, 0.06, -1.),
    ];
    let colors = [0xd98a3c, 0x3f8f8a, 0xc9b27a, 0x5b6fa8, 0x7d9a4a];
    for (i, (x, y, r, ahead)) in pockets.into_iter().enumerate() {
        let own = i * 2 + (p.x < 0. && x > 0.) as usize;
        let flat = (if x == 0. { p.x } else { q.x - x }).abs();
        let edge = (flat - r).max((p.y - y).abs() - r * 0.95);
        let side = p.z * ahead;
        let patch = smax(smax(face, edge, 0.01), side, 0.01);
        let c = rgb(colors[own * 3 % 5]);
        let sewn = ss(0.005, 0.002, (edge + 0.009).abs()) * ss(0.3, 0.5, ((p.y + q.x) * 130.).sin());
        m = m.u(cloth(patch, c.lerp(rgb(CREAM), sewn)), 0.);
        let flap = (flat - r * 1.08).max((p.y - y - r * 0.78).abs() - r * 0.3);
        m = m.u(cloth(smax(smax(deep, flap, 0.008), side, 0.01), c * 0.72), 0.);
    }
    for (x, y, z) in [(0.17, 0.79, -0.212), (0.2, 0.608, -0.222), (0.215, 0.418, -0.238)] {
        m = m.u(button(q, v(x, y - 0.006, z), 0.014, 0xf2c75a), 0.);
    }
    // A spoon, a rolled map and a bottle look out.
    let silver = |d| s(d, rgb(0xc8d2dc), 0.2, 0.);
    m = m.u(silver(limb(p, v(0.19, 0.9, -0.165), v(0.2, 1.0, -0.185), 0.007, 0.007)), 0.);
    m = m.u(silver(egg(p, v(0.203, 1.025, -0.19), v(0.02, 0.032, 0.01))), 0.);
    let map = limb(p, v(-0.155, 0.75, -0.225), v(-0.2, 0.9, -0.24), 0.02, 0.02);
    m = m.u(s(map, rgb(0xf3dfae) * (0.9 + 0.1 * (p.y * 60.).sin()), 0.8, 0.2), 0.);
    m = m.u(
        s(limb(p, v(-0.165, 0.81, -0.232), v(-0.185, 0.84, -0.238), 0.023, 0.023), rgb(RED), 0.6, 0.1),
        0.,
    );
    let flask = smin(
        egg(p, v(0.23, 0.63, -0.2), v(0.035, 0.05, 0.035)),
        limb(p, v(0.23, 0.66, -0.2), v(0.235, 0.72, -0.205), 0.014, 0.012),
        0.015,
    );
    m = m.u(s(flask, rgb(0x4fa07a), 0.1, 0.), 0.);
    m = m.u(
        s(limb(p, v(0.235, 0.72, -0.205), v(0.236, 0.735, -0.206), 0.011, 0.011), rgb(0xb98a54), 0.9, 0.3),
        0.,
    );
    // Neckerchief.
    let k = p - v(0., 1.075, -0.005);
    let ring = (k.x.hypot(k.z) - 0.098).hypot(k.y * 0.8) - 0.032;
    m = m.u(cloth(ring, rgb(0x2f9a94)), 0.);
    let knot = ball(p, v(0., 1.05, -0.125), 0.026).min(limb(
        q,
        v(0.01, 1.04, -0.13),
        v(0.045, 0.96, -0.165),
        0.014,
        0.028,
    ));
    m.u(cloth(knot, rgb(0x2f9a94)), 0.008)
}

/// A hat with three corners that has seen better days, for a head of radius 1.
fn tricorn(h: V) -> S {
    let t = (h - v(0., 0.42, 0.05)).rx(-0.1).rz(-0.06);
    let (r, a) = (t.x.hypot(t.z), t.x.atan2(-t.z));
    let felt = |d, c: V| s(d, c, 0.9, 0.5).of(CLOTH);
    // Turned up between the corners, one of them in front.
    let up = 0.5 - 0.5 * (a * 3.).cos();
    let wide = 1.62 - 0.34 * up + 0.05 * noise(v(a * 5., 0., 2.));
    let brim = smax((t.y - up * 0.95 * ss(0.95, 1.5, r)).abs() * 0.55 - 0.04, r - wide, 0.05);
    let crown = smax(egg(t, v(0., 0.05, 0.02), v(1.0, 0.72, 1.0)), -t.y, 0.03);
    let hollow = egg(h, v(0., 0.1, 0.06), v(0.93, 0.95, 0.93));
    let worn = ss(0.1, 0.5, noise(t * 5.));
    let c = rgb(0x2d2a30)
        .lerp(rgb(0x55504a), 0.6 * worn)
        .lerp(rgb(0x8f7a42), 0.9 * ss(0.1, 0.05, (wide - r).abs()));
    felt(smax(smin(brim, crown, 0.08), -hollow, 0.02), c)
}

/// His mirror image below: a pirate who cannot let go of anything, hung with chains, keys and spoons.
fn knut_dark(p: V) -> S {
    let q = mx(p);
    let h = (p - MISER.head) * (1. / MISER.size);
    let cloth = |d: f32, c: V| s(d, c, 0.95, 0.5).of(CLOTH);
    let skin = MISER_FACE.skin;
    let mut m = scaled(whiskers(h, 0x8a887e, 0.9).u(tricorn(h), 0.), MISER.size);
    m = m.u(boot(q - v(MISER.foot, 0., 0.), 0.2, 0x3a3230, 0x211c1b), 0.);
    let folds = 0.005 * (p.y * 46. + noise(p * 9.) * 3.).sin();
    let legs = path(q, &[(v(0.06, 0.6, 0.), 0.09), (v(0.098, 0.2, 0.005), 0.066)], 0.03) + folds;
    m = m.u(cloth(legs, rgb(0x3b3a42)), 0.);
    let trunk = smin(
        egg(p, v(0., 0.85, 0.), v(0.13, 0.22, 0.1)),
        egg(p, v(0., 0.65, 0.), v(0.125, 0.13, 0.105)),
        0.06,
    );
    let dirt = ss(0., 0.5, noise(p * 11.));
    let stripes = rgb(0x8f8c7c).lerp(rgb(0x3c4450), ss(-0.2, 0.2, (p.y * 92.).sin())) * (1. - 0.35 * dirt);
    m = m.u(cloth(trunk, stripes), 0.);
    let neck = limb(p, v(0., 1.0, 0.), v(0., 1.16, 0.), 0.05, 0.048);
    m = m.u(s(neck, rgb(skin), 0.55, 0.1).of(SKIN), 0.);
    let a = p.x.atan2(-p.z);
    let rows = [
        [1.11, 0.085, 0.08],
        [1.04, 0.155, 0.12],
        [0.84, 0.155, 0.14],
        [0.66, 0.175, 0.155],
        [0.2, 0.27, 0.235],
    ];
    let tear = 0.3 + 0.07 * noise(v(a * 3.5, 0., 5.)).abs() + 0.05 * (a * 8.).sin().max(0.);
    let red = rgb(0x5c2a32).lerp(rgb(0x3b2a2a), 0.7 * dirt);
    let wool = cloth(0., red);
    m = m.u(S { d: smax(coat(p, &rows, 0.13, 0.012), tear - p.y, 0.008), ..wool }, 0.);
    m = m.u(arm(q, MISER.arm, 0.046, 0.8, 0.05, wool, 0x7d6a3a, skin), 0.012);
    for (x, y) in [(0.085, 0.93), (0.092, 0.84), (0.1, 0.75), (0.108, 0.66)] {
        m = m.u(button(q, v(x, y, -0.128 - 0.1 * (0.9 - y)), 0.015, 0xa08a48), 0.);
    }
    let gold = |d: f32| {
        let old = ss(0.0, 0.5, noise(p * 40.));
        s(d, rgb(0xd9ab46).lerp(rgb(0x6b5a34), 0.6 * old), 0.25 + 0.3 * old, 0.1)
    };
    let silver = |d: f32| s(d, rgb(0xa9b0b2) * (0.75 + 0.3 * noise(p * 50.)), 0.25, 0.1);
    // Chains around the neck, each one longer.
    for (i, (wide, low)) in [(0.085f32, 0.93f32), (0.11, 0.84), (0.125, 0.73)].into_iter().enumerate() {
        let line: [(V, f32); 9] = std::array::from_fn(|k| {
            let t = k as f32 / 4. - 1.;
            let y = low + (1.07 - low) * t * t;
            (v(wide * t * (1.25 - 0.25 * t * t), y, -0.125 - 0.012 * i as f32 - 0.06 * (1. - t * t)), 0.0085)
        });
        let links = 0.0035 * (p.y * 210. + p.x * 130.).sin();
        m = m.u(
            if i == 1 { silver(path(p, &line, 0.) + links) } else { gold(path(p, &line, 0.) + links) },
            0.,
        );
        let at = line[4].0 - v(0., 0.03, 0.006);
        let coin = smax((p - at).len() - 0.027, (p.z - at.z).abs() - 0.008, 0.004);
        m = m.u(gold(coin), 0.);
    }
    // Belt, and on it all around keys and spoons.
    let round = v(p.x / 0.172, 0., p.z / 0.152).len();
    let belt = smax((round - 1.06).abs() * 0.15 - 0.014, (p.y - 0.665).abs() - 0.022, 0.006);
    m = m.u(s(belt, rgb(0x2b2120), 0.5, 0.2), 0.);
    for i in 0..13 {
        let b = i as f32 / 13. * std::f32::consts::TAU + 0.24;
        let out = |y: f32| 1.16 + (0.65 - y) * 1.05;
        let at = |y: f32| v(b.sin() * 0.172 * out(y), y, -b.cos() * 0.152 * out(y));
        let low = 0.5 - 0.05 * hash(i, 3, 1, 9);
        let stem = limb(p, at(0.655), at(low), 0.006, 0.006);
        let e = p - at(low - 0.015);
        if i % 2 == 0 {
            // The bowl of a spoon, flat towards the body.
            let (side, out) = (v(b.cos(), 0., b.sin()), v(b.sin(), 0., -b.cos()));
            let bowl = egg(v(e.dot(side), e.y + 0.012, e.dot(out)), V::default(), v(0.021, 0.034, 0.009));
            m = m.u(silver(stem.min(bowl)), 0.);
        } else {
            let side = v(b.cos(), 0., b.sin());
            let bit = limb(p, at(low), at(low) + side * 0.024, 0.007, 0.007).min(limb(
                p,
                at(low + 0.022),
                at(low + 0.022) + side * 0.02,
                0.007,
                0.007,
            ));
            let bow = ((p - at(0.63)).len() - 0.02).abs() - 0.006;
            m = m.u(gold(stem.min(bit).min(bow)), 0.);
        }
    }
    // Rings on every finger he has, and one in the ear.
    let hand = q - MISER.arm[2] - v(0.003, -0.045, -0.018);
    m = m.u(gold(smax((hand.x.hypot(hand.z) - 0.033).abs() - 0.006, hand.y.abs() - 0.008, 0.004)), 0.);
    let ear = (p - MISER.head) - v(0.2, -0.06, 0.0);
    m.u(gold((ear.y.hypot(ear.z) - 0.026).hypot(ear.x) - 0.0065), 0.)
}
