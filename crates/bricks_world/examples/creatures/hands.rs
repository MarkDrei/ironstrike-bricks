//! The gloved hands of the player, closed around a handle: right and left.
//! The handle is the y axis; the working end of the tool looks to -z, the player is at +z.

use crate::mesh::{Bone, Part};
use crate::sdf::*;

/// Distance of the single pieces of a hand.
struct Hand {
    palm: f32,
    fingers: f32,
    /// Padding on the back of the fingers.
    pads: f32,
    /// On the back of the hand: runs across (0 in the middle), away from it, and towards the fingers.
    back: V,
}

const WRIST: V = v(0.03, -0.047, 0.066);
/// From the wrist to the elbow.
const FOREARM: V = v(0.06, -0.62, 0.78);

pub fn all() -> Vec<Vec<(Part, usize)>> {
    let hand = |(name, left): (&'static str, bool)| {
        // Modelled as the right hand.
        let flip = move |p: V| if left { v(-p.x, p.y, p.z) } else { p };
        let dir = FOREARM.norm();
        let bone = |pivot: V, a: V, b: V, r: f32| Bone {
            parent: -1,
            pivot: flip(pivot),
            segments: vec![(flip(a), flip(b), r)],
        };
        let front = v(0., 0., -0.02);
        let bones = vec![
            bone(v(0., 0., 0.), WRIST.lerp(front, 0.3), front, 0.04),
            bone(WRIST, WRIST + dir * 0.03, WRIST + dir * 0.4, 0.035),
        ];
        let part = Part {
            name,
            bones,
            lo: v(-0.13, -0.3, -0.16),
            hi: v(0.13, 0.1, 0.43),
            cell: 0.0017,
            f: Box::new(move |p| dressed(flip(p), dir)),
            paint: Box::new(|_, _, q, _| q),
        };
        vec![(part, 18_000)]
    };
    [("hand_grip_r", false), ("hand_grip_l", true)].map(hand).into()
}

/// A pad on the outer side of a piece of a finger.
fn pad(p: V, (a, ra): (V, f32), (b, rb): (V, f32), out: V) -> f32 {
    let along = (b - a).norm();
    let out = (out - along * out.dot(along)).norm() * 0.5;
    limb(p, a.lerp(b, 0.2) + out * ra, a.lerp(b, 0.86) + out * rb, ra * 0.78, rb * 0.78)
}

/// The right hand around the y axis, the thumb above, seen from behind.
fn grip(p: V) -> Hand {
    let turn = |r: f32, a: f32, y: f32| {
        let (sin, cos) = a.to_radians().sin_cos();
        v(r * cos, y, -r * sin)
    };
    let (mut fingers, mut pads) = (9f32, 9f32);
    for i in 0..4 {
        let y = 0.034 - 0.0228 * i as f32;
        let k = [1., 1.05, 1., 0.9][i];
        let r = 0.0118 * k;
        let knuckle = turn(0.0375 + 0.002 * k, 14., y * 1.02);
        let pts = [
            (knuckle, r * 1.12),
            (turn(0.0375 * k, 70., y), r * 1.04),
            (turn(0.0335, 130., y - 0.001), r * 0.97),
            (turn(0.0305, 200., y - 0.002), r * 0.88),
        ];
        let b = path(p, &pts, 0.004);
        // Hardly melted: the gaps between the fingers must stay.
        fingers = smin(fingers, b, 0.0022);
        for w in pts.windows(2) {
            let m = w[0].0.lerp(w[1].0, 0.5);
            pads = pads.min(pad(p, w[0], w[1], v(m.x, 0., m.z)));
        }
    }
    let wrist = WRIST;
    let body =
        path(p, &[(v(0.041, 0.02, -0.006), 0.0165), (v(0.036, -0.004, 0.032), 0.02), (wrist, 0.024)], 0.02)
            .min(path(
                p,
                &[(v(0.041, -0.03, -0.004), 0.015), (v(0.034, -0.041, 0.028), 0.018), (wrist, 0.024)],
                0.02,
            ));
    let fill = egg(p, v(0.036, -0.012, 0.018), v(0.018, 0.043, 0.042));
    let palm = smin(body, fill, 0.014);
    // Over the fingers, along the handle.
    let thumb = [
        (v(0.026, -0.008, 0.05), 0.021),
        (v(-0.006, 0.026, 0.044), 0.0158),
        (v(-0.036, 0.037, 0.02), 0.0132),
        (v(-0.045, 0.029, -0.01), 0.0112),
    ];
    let whole = path(p, &thumb, 0.004);
    let palm = smin(palm, path(p, &thumb[..2], 0.006), 0.014);
    for i in 1..3 {
        pads = pads.min(pad(p, thumb[i], thumb[i + 1], v(-0.7, 0.7, 0.1)));
    }
    Hand { palm, fingers: smin(fingers, whole, 0.002), pads, back: v(p.y + 0.004, p.x - 0.05, -p.z) }
}

/// Dark gloves and bracers with a stone: no skin is seen (user wish), and brown ones looked like skin.
fn dressed(p: V, dir: V) -> S {
    let (h, wrist) = (grip(p), WRIST);
    let t = (p - wrist).dot(dir);
    let axis = wrist + dir * t;
    let off = (p - axis).len();
    let full = smin(smin(h.palm, h.fingers, 0.005), limb(p, wrist, wrist + dir * 0.12, 0.0245, 0.031), 0.02)
        - 0.0025;
    // A cylinder around the arm from `a` to `b`.
    let ring =
        |a: f32, b: f32, r: f32, round: f32| smax(off - r, (t - (a + b) / 2.).abs() - (b - a) / 2., round);
    // An angle around the arm, for folds.
    let side = v(dir.z, 0., -dir.x).norm();
    let up =
        v(side.z * dir.y - side.y * dir.z, side.x * dir.z - side.z * dir.x, side.y * dir.x - side.x * dir.y);
    let round = (p - axis).dot(side).atan2((p - axis).dot(up));
    let sleeve = |from: f32, r: f32, colour: V| {
        let crease = 0.0028 * (t * 130. + 1.6 * (round * 2.).sin() + 3. * noise(p * 22.)).sin();
        let d = smax(off - r - 0.03 * (t - from) - crease - 0.003 * noise(p * 30.), from - t, 0.006);
        s(d, colour * (1. + 22. * crease), 0.9, 0.5).of(CLOTH)
    };
    // A plate on the back of the hand, with a seam around it.
    let b = h.back;
    let plate = smax(smax(b.x.abs() - 0.029, (b.z + 0.008).abs() - 0.021, 0.012), -b.y - 0.012, 0.004);
    let seam = |d: f32| ss(0.003, 0.0014, d.abs());
    let worn = 1. + 0.3 * fbm(p * 55., 3) + 0.14 * noise(p * 260.);
    let (main, second, thread) = (0x2c2a38, 0x25232f, 0x8a7040);
    let (main, second) = (rgb(main) * worn, rgb(second) * worn);
    let hide = main.lerp(second, ss(0.0006, -0.0006, plate)).lerp(rgb(thread), seam(plate));
    let glove = s(full - 0.0012 * ss(0.001, -0.001, plate), hide, 0.74, 0.6)
        .u(s(h.pads - 0.0032, second, 0.7, 0.5), 0.0015);
    let brace = ring(0.004, 0.15, 0.0325 + 0.075 * t.max(0.), 0.004);
    let gold = rgb(0xd9a94a);
    let rims = ring(0.0, 0.009, 0.035, 0.003).min(ring(0.143, 0.153, 0.0465, 0.003));
    let lace = ((t * 44.).fract() - 0.5).abs() / 44.;
    let bands = smax(ring(0.02, 0.13, 0.0345 + 0.075 * t.max(0.), 0.002), lace - 0.0036, 0.001);
    let at = wrist + dir * 0.034 + up * 0.036;
    let stone = ball(p, at, 0.011);
    let setting = ball(p, at - up * 0.004, 0.0145);
    glove
        .u(s(brace, rgb(0x5d3a26) * worn, 0.55, 0.35), 0.)
        .u(s(bands, rgb(0x2c1b14), 0.6, 0.3), 0.)
        .u(s(rims.min(setting), gold, 0.28, 0.), 0.)
        .u(lit(stone, rgb(0x6fd8ff), rgb(0x6fd8ff) * 0.9), 0.)
        .u(sleeve(0.14, 0.044, rgb(0x5a3f78)), 0.)
}
