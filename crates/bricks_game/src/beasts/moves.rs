//! How creatures move while they attack and when they are beaten: curves through key moments.

use super::*;
use bricks_world::combat::Move;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Do(Move),
    /// Beaten: heavily on the face, into the own robe, on the back, or blown away.
    Fall,
    Sink,
    Flip(Kind),
    Vanish,
}

#[derive(Default)]
pub struct Pose {
    pub up: f32,
    pub ahead: f32,
    pub lean: f32,
    pub roll: f32,
    pub turn: f32,
    pub size: Option<Vec3>,
    /// Turned to mist, and dissolved.
    pub faded: f32,
    pub gone: f32,
    pub joints: Vec<Quat>,
    /// One joint is blown up.
    pub puff: Option<(usize, f32)>,
}

/// The body in this second of an attack (`Script`).
pub fn attack(m: Move, since: f32) -> Pose {
    // The curves begin a little later than the attacks.
    let start = match m {
        Move::Slam => 1.0,
        Move::Pincers => 1.55,
        Move::Hurl | Move::Leap => 0.2,
        _ => 0.3,
    };
    draft(Act::Do(m), start + since)
}

/// The body so many seconds after the last blow, and None once nothing is left.
pub fn defeat(kind: Kind, since: f32) -> Option<Pose> {
    let (act, start, end) = match kind {
        Kind::Golem => (Act::Fall, 1.35, 4.3),
        Kind::Hooded | Kind::Spirit => (Act::Sink, 1.2, 3.9),
        Kind::Shade => (Act::Vanish, 0.0, 1.4),
        Kind::Toad | Kind::Crawler | Kind::Crab => (Act::Flip(kind), 0.0, 2.5),
    };
    (start + since < end).then(|| draft(act, start + since))
}

/// When a beaten one hits the ground, and how hard.
pub fn drop_down(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Golem => (1.5, 1.0),
        Kind::Toad | Kind::Crawler | Kind::Crab => (0.45, 0.25),
        _ => (99.0, 0.0),
    }
}

/// Smooth curve through (moment, value).
pub fn key(t: f32, keys: &[(f32, f32)]) -> f32 {
    let i = keys.partition_point(|k| k.0 <= t);
    if i == 0 {
        return keys[0].1;
    }
    let Some(&(t1, b)) = keys.get(i) else { return keys[i - 1].1 };
    let (t0, a) = keys[i - 1];
    let u = (t - t0) / (t1 - t0);
    a + (b - a) * u * u * (3.0 - 2.0 * u)
}

/// How a body stands in a moment of an act, as it was drawn for the videos the user chose from.
fn draft(act: Act, t: f32) -> Pose {
    let rx = Quat::from_rotation_x;
    let ry = Quat::from_rotation_y;
    let rz = Quat::from_rotation_z;
    let breath = (t * 2.2).sin();
    let sides = [1.0f32, -1.0];
    match act {
        Act::Do(Move::Strike) => Pose::default(),
        Act::Do(Move::Slam | Move::Hurl) | Act::Fall => {
            // Body, head, arms, forearms, legs (thigh, shin).
            let mut p = Pose::default();
            let (mut torso, mut twist, mut head) = (0.03 * breath, 0.0, 0.03 * breath);
            let mut arm = [0.05 * breath; 2];
            let mut fore = [0.15; 2];
            let mut spread = 0.0;
            let mut knee = 0.12;
            let mut step = [0.0f32; 2];
            match act {
                Act::Do(Move::Hurl) => {
                    // Digs a stone out of the ground, lifts it with a heave and hurls it.
                    torso += key(
                        t,
                        &[
                            (0.2, 0.0),
                            (0.85, -0.85),
                            (1.05, -0.8),
                            (1.55, 0.22),
                            (1.95, 0.3),
                            (2.12, -0.5),
                            (2.5, -0.42),
                            (3.3, 0.0),
                        ],
                    );
                    twist = key(
                        t,
                        &[
                            (0.2, 0.0),
                            (0.85, 0.25),
                            (1.05, 0.25),
                            (1.55, -0.5),
                            (1.95, -0.65),
                            (2.14, 0.6),
                            (2.6, 0.5),
                            (3.3, 0.0),
                        ],
                    );
                    arm[1] += key(
                        t,
                        &[
                            (0.2, 0.0),
                            (0.85, 0.75),
                            (1.1, 0.85),
                            (1.55, 2.5),
                            (1.95, 2.8),
                            (2.07, 2.0),
                            (2.18, 0.5),
                            (2.6, 0.25),
                            (3.3, 0.0),
                        ],
                    );
                    fore[1] +=
                        key(t, &[(0.2, 0.0), (0.85, 0.2), (1.55, 0.7), (1.95, 0.9), (2.1, 0.0), (3.3, 0.0)]);
                    // The other arm keeps the balance.
                    arm[0] += key(
                        t,
                        &[
                            (0.2, 0.0),
                            (0.85, -0.5),
                            (1.55, 0.6),
                            (1.95, 1.1),
                            (2.15, -0.7),
                            (2.7, -0.4),
                            (3.3, 0.0),
                        ],
                    );
                    head += key(t, &[(0.2, 0.0), (0.85, 0.35), (1.55, 0.1), (2.1, 0.4), (3.3, 0.0)]);
                    knee += key(
                        t,
                        &[
                            (0.2, 0.0),
                            (0.85, 0.75),
                            (1.1, 0.8),
                            (1.55, 0.05),
                            (1.95, 0.1),
                            (2.12, 0.45),
                            (3.3, 0.0),
                        ],
                    );
                    let stride = key(t, &[(1.7, 0.0), (2.1, 1.0), (2.8, 1.0), (3.4, 0.0)]);
                    step = [0.4 * stride, -0.35 * stride];
                    p.ahead = 0.35 * stride;
                }
                Act::Fall => {
                    let hit = key(t, &[(1.35, 1.0), (1.75, 0.0)]);
                    torso += 0.3 * hit;
                    twist = 0.4 * hit;
                    // To the knees, a last breath, then on the face with a bounce.
                    let down = key(t, &[(1.4, 0.0), (1.95, 1.0)]);
                    knee += 1.15 * down;
                    torso += key(t, &[(1.4, 0.0), (1.6, 0.35), (2.0, -0.2), (2.4, -0.12), (2.7, 0.0)]);
                    head += key(t, &[(1.5, 0.0), (1.7, 0.3), (2.1, -0.4), (2.5, -0.5), (3.0, 0.2)]);
                    arm = [0.5 * hit + 0.3 * down, 0.2 * down];
                    p.lean = key(t, &[(2.35, 0.0), (2.85, -1.5), (2.97, -1.38), (3.1, -1.5)]);
                    p.up = key(t, &[(2.4, 0.0), (2.85, 0.4), (3.1, 0.36)]);
                    p.gone = ((t - 3.4) / 0.9).clamp(0.0, 1.0);
                }
                _ => {
                    // Arms go back first, then high up; a held breath; down.
                    let shiver =
                        key(t, &[(1.8, 0.0), (1.95, 1.0), (2.15, 1.0), (2.2, 0.0)]) * (t * 70.0).sin() * 0.02;
                    torso += shiver
                        + key(
                            t,
                            &[
                                (1.0, 0.0),
                                (1.3, -0.2),
                                (1.85, 0.3),
                                (2.15, 0.36),
                                (2.27, -0.78),
                                (2.33, -0.7),
                                (2.4, -0.76),
                                (2.95, -0.7),
                                (3.7, 0.0),
                            ],
                        );
                    let up = key(
                        t,
                        &[
                            (1.0, 0.0),
                            (1.3, -0.5),
                            (1.85, 2.75),
                            (2.15, 2.95),
                            (2.27, 0.95),
                            (2.95, 0.85),
                            (3.7, 0.0),
                        ],
                    );
                    arm = [up + shiver * 2.0; 2];
                    fore = [0.15
                        + key(
                            t,
                            &[(1.0, 0.0), (1.85, 0.6), (2.15, 0.7), (2.27, -0.1), (2.95, 0.0), (3.7, 0.0)],
                        ); 2];
                    spread = key(t, &[(1.3, 0.0), (1.85, -0.22), (2.27, 0.0)]);
                    head += key(
                        t,
                        &[
                            (1.0, 0.0),
                            (1.3, 0.2),
                            (1.85, -0.2),
                            (2.27, 0.5),
                            (2.95, 0.45),
                            (3.4, -0.1),
                            (3.7, 0.0),
                        ],
                    );
                    knee += key(
                        t,
                        &[
                            (1.0, 0.0),
                            (1.3, 0.35),
                            (1.85, -0.08),
                            (2.15, -0.1),
                            (2.27, 0.75),
                            (2.95, 0.6),
                            (3.7, 0.0),
                        ],
                    );
                }
            }
            p.up -= 0.72 * (1.0 - knee.cos()) + 0.1 * torso.abs();
            let legs = [0, 1].map(|i| rx(knee + step[i]) * rx(-torso));
            p.joints = vec![rx(torso) * ry(twist), rx(head) * ry(-twist * 0.6)];
            p.joints.extend([0, 1].map(|i| rx(arm[i]) * rz(sides[i] * (0.05 + spread))));
            p.joints.extend(fore.map(rx));
            p.joints.extend(legs.map(|q| ry(-twist) * q));
            p.joints.extend([0, 1].map(|i| rx(-2.0 * knee + (-step[i]).max(0.0) * -0.8)));
            p
        }
        Act::Do(Move::Spit) => {
            // Pumps itself up, throws itself forward, and wobbles after it.
            let blown = key(
                t,
                &[
                    (0.3, 0.0),
                    (0.6, 0.45),
                    (0.75, 0.35),
                    (1.1, 0.8),
                    (1.22, 0.7),
                    (1.5, 1.0),
                    (1.58, 1.0),
                    (1.68, -0.1),
                    (2.1, 0.0),
                    (2.28, 0.55),
                    (2.37, 0.0),
                    (2.55, 0.0),
                    (2.68, 0.5),
                    (2.78, -0.05),
                    (3.2, 0.0),
                ],
            );
            let kick = |at: f32, much: f32| {
                much * key(t, &[(at - 0.05, 0.0), (at + 0.05, 1.0), (at + 0.35, -0.25), (at + 0.55, 0.0)])
            };
            let kicks = kick(1.65, 1.0) + kick(2.35, 0.55) + kick(2.75, 0.55);
            let shiver = (blown - 0.8).max(0.0) * (t * 80.0).sin() * 0.06;
            let head = 0.5 * kicks + 0.1 * blown + shiver;
            Pose {
                lean: 0.42 * blown.max(0.0) - 0.28 * kicks,
                up: 0.05 * blown.max(0.0) - 0.05 * kicks,
                ahead: -0.16 * blown + 0.14 * kicks,
                size: Some(Vec3::new(
                    1.0 + 0.1 * blown - 0.06 * kicks,
                    1.0 + 0.05 * blown - 0.1 * kicks,
                    1.0 + 0.12 * kicks,
                )),
                joints: vec![
                    Quat::IDENTITY,
                    rx(head),
                    rx(-0.55 * kicks.max(0.0) - 0.1 * blown),
                    rx(-0.42 * blown + 0.2 * kicks),
                    rx(-0.42 * blown + 0.2 * kicks),
                    rx(-0.4 * blown),
                    rx(-0.4 * blown),
                    Quat::IDENTITY,
                    Quat::IDENTITY,
                ],
                puff: Some((2, 1.0 + 0.55 * blown.max(0.0))),
                ..default()
            }
        }
        Act::Do(Move::Leap | Move::Pincers) => {
            let crab = act == Act::Do(Move::Pincers);
            let mut p = Pose::default();
            // For each leg: how it swings (1 = forward) and how high it is.
            let mut legs = [(0.0f32, 0.0f32); 6];
            if crab {
                // Out of its guard two quick snaps, and a gap to hit it.
                let guard = key(t, &[(0.2, 0.0), (0.5, 1.0), (1.65, 1.0), (1.85, 0.0)]);
                let snap = |at: f32| {
                    (
                        key(t, &[(at - 0.35, 0.0), (at - 0.08, 1.0), (at, 0.0)]),
                        key(t, &[(at - 0.08, 0.0), (at, 1.0), (at + 0.1, 0.9), (at + 0.35, 0.0)]),
                    )
                };
                let snaps = [snap(2.0), snap(2.4)];
                p.ahead = snaps.iter().map(|s| 0.4 * s.1 - 0.15 * s.0).sum();
                p.turn = 0.35 * (snaps[0].0 - snaps[0].1) - 0.35 * (snaps[1].0 - snaps[1].1);
                let tired = key(t, &[(2.6, 0.0), (2.9, 1.0), (3.4, 1.0), (3.8, 0.0)]);
                p.up = -0.05 * guard - 0.07 * tired;
                p.lean = 0.12 * guard - 0.1 * (snaps[0].1 + snaps[1].1);
                p.joints = vec![Quat::IDENTITY];
                p.joints.extend([0, 1].map(|i| {
                    let (back, out) = snaps[i];
                    rx(0.75 * guard + 0.8 * back + 0.35 * out - 0.25 * tired + 0.05 * breath)
                        * ry(sides[i] * (0.5 * guard - 0.6 * back + 0.75 * out))
                }));
            } else {
                // Cowers and shakes, flies with spread claws, digs in. The body itself flies by `Creature::step`.
                let low = key(t, &[(0.2, 0.0), (0.7, 1.0), (0.93, 1.1), (1.0, 0.0)]);
                let air = key(t, &[(0.95, 0.0), (1.1, 1.0), (1.36, 1.0), (1.47, 0.0)]);
                let land = key(t, &[(1.42, 0.0), (1.5, 1.0), (1.75, 0.35), (2.0, 0.0)]);
                p.ahead = -0.25 * low;
                p.up = -0.2 * low - 0.18 * land;
                p.lean = 0.22 * low + key(t, &[(0.95, 0.0), (1.1, 0.5), (1.45, -0.35), (1.8, 0.0)]);
                p.roll = low * (t * 60.0).sin() * 0.02;
                for (i, leg) in legs.iter_mut().enumerate() {
                    let front = [1.0, 0.0, -1.0][i / 2];
                    leg.0 += 0.35 * front * low + 0.4 * front * air;
                    leg.1 += 0.42 * low + 0.3 * land + air * [1.0, 0.45, -0.5][i / 2];
                }
                p.joints = vec![Quat::IDENTITY];
            }
            let s = |i: usize| sides[i % 2];
            p.joints.extend(legs.iter().enumerate().map(|(i, l)| ry(s(i) * l.0) * rz(s(i) * l.1)));
            p.joints.extend(legs.iter().enumerate().map(|(i, l)| rz(-s(i) * l.1 * 0.8)));
            p
        }
        Act::Do(Move::Cast) | Act::Sink => {
            let mut p = Pose { up: 0.02 * breath, ..default() };
            let mut chest = 0.02 * breath;
            let (twist, head, arms);
            if act != Act::Sink {
                // Draws the pole back in a circle, lifts it, lets the lights gather, and throws them.
                let lift = key(
                    t,
                    &[
                        (0.3, 0.0),
                        (0.6, -0.15),
                        (1.3, 1.0),
                        (1.9, 1.08),
                        (2.02, 0.1),
                        (2.12, 0.55),
                        (2.32, 0.1),
                        (2.42, 0.5),
                        (2.62, 0.05),
                        (3.0, 0.1),
                        (3.6, 0.0),
                    ],
                );
                chest += 0.2 * lift - key(t, &[(1.9, 0.0), (2.04, 0.28), (2.8, 0.24), (3.5, 0.0)]);
                twist = key(
                    t,
                    &[
                        (0.3, 0.0),
                        (0.7, -0.45),
                        (1.3, -0.25),
                        (1.9, -0.35),
                        (2.05, 0.25),
                        (3.0, 0.2),
                        (3.6, 0.0),
                    ],
                );
                arms = rx(0.55 * lift
                    - key(
                        t,
                        &[
                            (1.9, 0.0),
                            (2.04, 0.55),
                            (2.15, 0.35),
                            (2.34, 0.55),
                            (2.45, 0.35),
                            (2.64, 0.6),
                            (3.0, 0.5),
                            (3.6, 0.0),
                        ],
                    ))
                    * rz(0.25 * (t * 5.0).sin() * key(t, &[(0.3, 0.0), (0.7, 1.0), (1.3, 0.0)]));
                head = key(t, &[(0.5, 0.0), (1.2, -0.25), (1.8, -0.3), (2.0, 0.2), (3.4, 0.0)]);
                p.up += 0.14 * lift.max(0.0);
                p.ahead = key(t, &[(1.8, 0.0), (2.05, 0.25), (3.0, 0.25), (3.7, 0.0)]);
            } else {
                let hit = key(t, &[(1.2, 1.0), (1.65, 0.0)]);
                chest += 0.3 * hit;
                twist = -0.4 * hit;
                p.ahead = -0.15 * hit;
                // Holds on to the pole, then the robe falls in on itself and turns to mist.
                let down = key(t, &[(1.5, 0.0), (2.1, 0.35), (2.5, 0.4), (3.3, 1.0)]);
                head = -0.7 * down;
                chest -= 0.5 * down;
                arms = rx(0.35 * down);
                p.size = Some(Vec3::new(1.0 + 0.3 * down, 1.0 - 0.62 * down, 1.0 + 0.3 * down));
                p.faded = key(t, &[(2.6, 0.0), (3.9, 1.0)]);
            }
            p.joints = vec![Quat::IDENTITY, rx(chest) * ry(twist), rx(head) * ry(-twist * 0.7), arms];
            p
        }
        Act::Do(Move::Ambush) => {
            // Becomes mist, comes out of it somewhere else with raised claws, cuts crosswise, drifts off.
            let faded = key(
                t,
                &[(0.4, 0.0), (0.95, 1.0), (1.25, 1.0), (1.65, 0.0), (3.2, 0.0), (3.6, 0.45), (4.4, 0.0)],
            );
            let raise = key(t, &[(0.3, 0.0), (0.8, 0.4), (1.2, 0.9), (1.85, 1.1), (1.97, -0.1), (2.6, 0.0)]);
            let cut = key(t, &[(1.88, 0.0), (2.02, 1.0), (2.3, 0.85), (2.9, 0.0)]);
            let arm = |s: f32| {
                rx(0.07 * (t * 1.3 + s).sin() + 2.0 * raise + 0.9 * cut) * rz(s * (0.6 * raise - 0.75 * cut))
            };
            let flow = |late: f32| 0.13 * (t * 3.0 - late).sin();
            let rush = key(t, &[(1.75, 0.0), (2.02, 1.0), (2.6, 0.9), (3.4, 0.0)]);
            Pose {
                up: 0.12 + 0.07 * (t * 2.3).sin() + 0.18 * raise - 0.12 * cut,
                ahead: 0.8 * rush,
                lean: 0.2 * raise - 0.5 * cut,
                size: Some(Vec3::new(1.0 - 0.35 * faded, 1.0 + 0.3 * faded, 1.0 - 0.35 * faded)),
                faded,
                joints: vec![
                    rz(0.04 * (t * 1.1).sin()),
                    rx(-0.15 * raise + 0.3 * cut) * rz(0.12 * (t * 1.2).sin()),
                    arm(1.0),
                    arm(-1.0),
                    rx(0.7 * raise - 0.2 * cut),
                    rx(0.7 * raise - 0.2 * cut),
                    rx(flow(0.0) - 0.5 * rush) * rz(flow(0.7)),
                    rx(flow(1.0) - 0.6 * rush) * rz(flow(1.7)),
                ],
                ..default()
            }
        }
        Act::Vanish => {
            // Is drawn out thin and blows away.
            let thin = key(t, &[(0.0, 0.0), (0.25, -0.25), (1.3, 1.0)]);
            let arm = |s: f32| rx(1.6 * thin) * rz(s * (0.5 + 0.6 * thin));
            Pose {
                up: 0.12 + 0.5 * thin.max(0.0),
                lean: 0.35 * (1.0 - thin),
                size: Some(Vec3::new(1.0 - 0.6 * thin, 1.0 + 0.5 * thin, 1.0 - 0.6 * thin)),
                faded: key(t, &[(0.3, 0.0), (1.4, 1.0)]),
                joints: vec![Quat::IDENTITY, rx(0.4 * thin), arm(1.0), arm(-1.0), rx(0.8), rx(0.8)],
                ..default()
            }
        }
        Act::Flip(kind) => {
            // Thrown on its back with a hop, kicks a few times, lies still.
            let over = key(t, &[(0.0, 0.0), (0.45, 1.0), (0.58, 0.93), (0.7, 1.0)]);
            let hop = key(t, &[(0.0, 0.0), (0.2, 0.45), (0.45, 0.0)]);
            let kick = key(t, &[(0.4, 0.0), (0.6, 1.0), (1.3, 0.0)]) * (t * 26.0).sin() * 0.35;
            let curl = key(t, &[(0.5, 0.0), (1.4, 1.0)]);
            let mut p = Pose {
                up: hop + over * kind.traits().height * 0.8,
                roll: over * PI,
                ahead: -0.5 * key(t, &[(0.0, 0.0), (0.45, 1.0)]),
                gone: ((t - 1.7) / 0.8).clamp(0.0, 1.0),
                ..default()
            };
            p.joints = if kind == Kind::Toad {
                let limb = |s: f32| rx(-0.5 * curl + s * kick);
                let still = Quat::IDENTITY;
                vec![still, rx(0.3 * curl), still, limb(1.0), limb(-1.0), limb(-1.0), limb(1.0)]
            } else {
                let mut all = vec![Quat::IDENTITY];
                if kind == Kind::Crab {
                    all.extend(sides.map(|s| rx(0.9 * curl) * ry(s * 0.6 * curl)));
                }
                let lift = |i: usize| if i % 3 == 0 { kick } else { -kick } + 0.25 + 0.35 * curl;
                all.extend((0..6).map(|i| rz(sides[i % 2] * lift(i))));
                all.extend((0..6).map(|i| rz(sides[i % 2] * 0.7 * curl)));
                all
            };
            p
        }
    }
}
