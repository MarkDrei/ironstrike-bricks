//! All sounds of the game, computed like the textures: no audio files. `render` gives the samples of
//! one sound, `Composer` writes endless quiet music.

use std::f32::consts::{PI, TAU};

use crate::Block;

pub const RATE: u32 = 24_000;

/// What something is made of, for steps and breaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stuff {
    Grass,
    Sand,
    Snow,
    Stone,
    Wood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Step(Stuff),
    Break(Stuff),
    Place,
    Pick,
    Eat,
    Craft,
    LevelUp,
    Click,
    Splash,
    Row,
    /// Every swing of the hand, also into the air.
    Swish,
    Blow,
    Hurt,
    Defeat,
    Hop,
    Sleep,
    Dream,
    Travel,
    BirdA,
    BirdB,
    BirdC,
    Owl,
    Croak,
    // Voices of the animals.
    Bell,
    Bleat,
    Squeak,
    Yap,
    Snuffle,
    Chatter,
    Quack,
    Honk,
    /// A soft plucked note and a long, slow one, both an A (220 Hz).
    Pluck,
    Pad,
    /// Ilk hums, and a crystal rings: an A (440 Hz).
    Hum,
    Glass,
    /// The bell of a ship, and its clock.
    ShipBell,
    Tick,
    /// What the uneasy hear.
    Heart,
    Whisper,
    // Loops without an audible seam.
    River,
    Wind,
    Crickets,
    Fire,
    Gloom,
}

use Sound::*;

impl Sound {
    pub const ALL: [Sound; 52] = [
        Step(Stuff::Grass),
        Step(Stuff::Sand),
        Step(Stuff::Snow),
        Step(Stuff::Stone),
        Step(Stuff::Wood),
        Break(Stuff::Grass),
        Break(Stuff::Sand),
        Break(Stuff::Snow),
        Break(Stuff::Stone),
        Break(Stuff::Wood),
        Place,
        Pick,
        Eat,
        Craft,
        LevelUp,
        Click,
        Splash,
        Row,
        Blow,
        Hurt,
        Defeat,
        Hop,
        Sleep,
        Dream,
        Travel,
        BirdA,
        BirdB,
        BirdC,
        Owl,
        Croak,
        Pluck,
        Pad,
        River,
        Wind,
        Crickets,
        Fire,
        Gloom,
        Swish,
        Bell,
        Bleat,
        Squeak,
        Yap,
        Snuffle,
        Chatter,
        Quack,
        Honk,
        Hum,
        Glass,
        ShipBell,
        Tick,
        Heart,
        Whisper,
    ];
    pub const LOOPS: [Sound; 5] = [River, Wind, Crickets, Fire, Gloom];

    /// Position in `ALL`.
    pub fn id(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
}

impl Block {
    pub fn stuff(self) -> Stuff {
        match self {
            Block::Sand | Block::Gravel | Block::Ash | Block::Mud | Block::Quartz | Block::WhiteSand => {
                Stuff::Sand
            }
            Block::Snow => Stuff::Snow,
            Block::Wood
            | Block::SilverWood
            | Block::CherryWood
            | Block::Planks
            | Block::Workbench
            | Block::BedHead
            | Block::Board
            | Block::BedFoot
            | Block::Bench
            | Block::Campfire
            | Block::Torch
            | Block::Cactus => Stuff::Wood,
            Block::Stone
            | Block::Granite
            | Block::Slate
            | Block::Bedrock
            | Block::Sandstone
            | Block::Ice
            | Block::Ashlar
            | Block::Sunstone
            | Block::Mossstone
            | Block::Darkstone
            | Block::Redstone
            | Block::Nightstone
            | Block::Runestone
            | Block::Chalk
            | Block::Oven
            | Block::OvenEast
            | Block::OvenSouth
            | Block::OvenWest
            | Block::Grill
            | Block::CrystalRose
            | Block::CrystalBlue
            | Block::CrystalMint
            | Block::Coal
            | Block::CopperOre
            | Block::IronOre
            | Block::SilverOre
            | Block::DiamondOre
            | Block::StarOre => Stuff::Stone,
            _ => Stuff::Grass,
        }
    }
}

/// Random numbers, -1..1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// 0..1
    fn unit(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// Filter that keeps the frequencies around `hz` (state variable filter).
#[derive(Default)]
struct Band {
    low: f32,
    band: f32,
}

impl Band {
    fn pass(&mut self, x: f32, hz: f32, damping: f32) -> f32 {
        let f = 2.0 * (PI * hz / RATE as f32).sin();
        self.low += f * self.band;
        self.band += f * (x - self.low - damping * self.band);
        self.band
    }

    fn lowpass(&mut self, x: f32, hz: f32) -> f32 {
        self.pass(x, hz, 1.2);
        self.low
    }
}

fn samples(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * RATE as f32) as usize).map(|i| f(i as f32 / RATE as f32)).collect()
}

/// Fast rise, exponential fall.
fn decay(t: f32, rise: f32, fall: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (t / rise).min(1.0) * (-t / fall).exp() }
}

fn sine(t: f32, hz: f32) -> f32 {
    (t * hz * TAU).sin()
}

/// Noise in short grains: crunching, crackling, crumbling.
fn grains(seconds: f32, count: usize, hz: f32, damping: f32, fall: f32, seed: u32) -> Vec<f32> {
    let mut n = Noise(seed);
    let starts: Vec<(f32, f32)> = (0..count)
        .map(|i| (i as f32 / count as f32 * seconds * 0.6 * n.unit().sqrt(), 0.4 + 0.6 * n.unit()))
        .collect();
    let mut band = Band::default();
    samples(seconds, |t| {
        let level: f32 = starts.iter().map(|&(at, v)| v * decay(t - at, 0.002, fall)).sum();
        band.pass(n.next(), hz, damping) * level
    })
}

/// A gliding, trembling whistle per (start, length, from Hz, to Hz).
fn whistles(seconds: f32, calls: &[(f32, f32, f32, f32)], tremble: f32) -> Vec<f32> {
    let mut phase = 0.0;
    samples(seconds, |t| {
        let Some(&(at, length, from, to)) = calls.iter().find(|c| t >= c.0 && t < c.0 + c.1) else {
            return 0.0;
        };
        let u = (t - at) / length;
        let hz = from + (to - from) * u + tremble * (t * 38.0 * TAU).sin();
        phase += hz / RATE as f32;
        let shape = (u * PI).sin();
        ((phase * TAU).sin() + 0.15 * (phase * 2.0 * TAU).sin()) * shape * shape
    })
}

/// Calls of a throat, each (start, length, from Hz, to Hz): a buzz that two hollows (Hz) colour.
fn throat(seconds: f32, calls: &[(f32, f32, f32, f32)], hollows: [f32; 2], breath: f32) -> Vec<f32> {
    let (mut n, mut a, mut b, mut phase) = (Noise(77), Band::default(), Band::default(), 0.0f32);
    samples(seconds, |t| {
        let call = calls.iter().find(|c| t >= c.0 && t < c.0 + c.1);
        let (buzz, loud) = call.map_or((0.0, 0.0), |&(at, length, from, to)| {
            let u = (t - at) / length;
            phase = (phase + (from + (to - from) * u + 0.03 * from * sine(t, 11.0)) / RATE as f32).fract();
            (phase * 2.0 - 1.0 + breath * n.next(), (u * PI).sin().powf(0.7))
        });
        (a.pass(buzz * loud, hollows[0], 0.35) + 0.6 * b.pass(buzz * loud, hollows[1], 0.3)) * 0.5
    })
}

/// Notes (start, Hz) of a soft bell.
fn chime(seconds: f32, notes: &[(f32, f32)], fall: f32) -> Vec<f32> {
    samples(seconds, |t| {
        let note = |&(at, hz): &(f32, f32)| {
            let t = t - at;
            decay(t, 0.006, fall) * (sine(t, hz) + 0.3 * sine(t, hz * 2.0) * (-t * 6.0).exp())
        };
        notes.iter().map(note).sum()
    })
}

fn mix(mut a: Vec<f32>, b: &[f32], much: f32) -> Vec<f32> {
    a.resize(a.len().max(b.len()), 0.0);
    a.iter_mut().zip(b).for_each(|(a, b)| *a += b * much);
    a
}

/// Fade the end into the beginning, so it repeats without a seam.
fn seamless(seconds: f32, f: impl FnMut(f32) -> f32) -> Vec<f32> {
    const FADE: f32 = 0.8;
    let mut all = samples(seconds + FADE, f);
    let tail = all.split_off((seconds * RATE as f32) as usize);
    let n = tail.len() as f32;
    for (i, end) in tail.into_iter().enumerate() {
        // Equal power keeps noise equally loud.
        let u = i as f32 / n * PI / 2.0;
        all[i] = all[i] * u.sin() + end * u.cos();
    }
    all
}

/// Samples (mono, -1..1, `RATE` per second) of a sound.
pub fn render(sound: Sound) -> Vec<f32> {
    let mut n = Noise(0x9E37 + sound.id() as u32 * 7919);
    let (mut a, mut b) = (Band::default(), Band::default());
    let (loud, out) = match sound {
        Step(Stuff::Grass) => (0.35, grains(0.16, 4, 900.0, 1.2, 0.03, 5)),
        Step(Stuff::Sand) => (0.3, grains(0.2, 9, 2400.0, 1.3, 0.025, 6)),
        Step(Stuff::Snow) => (0.4, grains(0.22, 14, 1500.0, 0.7, 0.012, 7)),
        Step(Stuff::Stone) => {
            let thump = samples(0.12, |t| sine(t, 150.0) * decay(t, 0.002, 0.02));
            (0.35, mix(grains(0.12, 2, 2100.0, 0.6, 0.012, 8), &thump, 0.6))
        }
        Step(Stuff::Wood) => {
            let knock = samples(0.14, |t| (sine(t, 210.0) + 0.5 * sine(t, 470.0)) * decay(t, 0.002, 0.03));
            (0.4, mix(grains(0.14, 2, 900.0, 0.8, 0.01, 9), &knock, 0.8))
        }
        Break(Stuff::Grass) => (0.6, grains(0.35, 10, 700.0, 1.1, 0.05, 15)),
        Break(Stuff::Sand) => (0.55, grains(0.4, 24, 2000.0, 1.3, 0.04, 16)),
        Break(Stuff::Snow) => (0.55, grains(0.35, 26, 1300.0, 0.8, 0.02, 17)),
        Break(Stuff::Stone) => {
            let thump = samples(0.3, |t| sine(t, 95.0 - 60.0 * t) * decay(t, 0.003, 0.07));
            (0.7, mix(grains(0.5, 16, 1500.0, 0.5, 0.025, 18), &thump, 0.9))
        }
        Break(Stuff::Wood) => {
            let crack = samples(0.3, |t| (sine(t, 180.0) + 0.6 * sine(t, 390.0)) * decay(t, 0.002, 0.06));
            (0.65, mix(grains(0.35, 12, 1100.0, 0.5, 0.015, 19), &crack, 0.8))
        }
        Place => {
            let thump = samples(0.18, |t| sine(t, 170.0 - 300.0 * t) * decay(t, 0.003, 0.045));
            (0.5, mix(thump, &grains(0.1, 2, 1300.0, 1.0, 0.01, 20), 0.4))
        }
        Pick => (
            0.4,
            mix(
                chime(0.35, &[(0.0, 660.0), (0.08, 880.0)], 0.07),
                &grains(0.15, 5, 2600.0, 1.2, 0.015, 21),
                0.5,
            ),
        ),
        Eat => (0.5, grains(0.55, 22, 1200.0, 0.6, 0.014, 22)),
        Craft => {
            let knock = |at: f32| {
                move |t: f32| (sine(t - at, 320.0) + 0.6 * sine(t - at, 810.0)) * decay(t - at, 0.002, 0.03)
            };
            let knocks = samples(0.9, |t| knock(0.0)(t) + knock(0.17)(t));
            (0.55, mix(knocks, &chime(0.9, &[(0.36, 587.3), (0.46, 880.0)], 0.16), 0.6))
        }
        LevelUp => (
            0.5,
            chime(1.5, &[(0.0, 440.0), (0.11, 554.4), (0.22, 659.3), (0.33, 880.0), (0.33, 1108.7)], 0.32),
        ),
        Click => (0.25, samples(0.05, |t| sine(t, 900.0) * decay(t, 0.001, 0.008))),
        Splash => (
            0.6,
            samples(0.7, |t| {
                a.pass(n.next(), 1900.0 * (-t * 3.0).exp() + 350.0, 0.9) * decay(t, 0.015, 0.16)
            }),
        ),
        Row => (
            0.4,
            samples(0.8, |t| {
                a.pass(n.next(), 500.0 + 500.0 * (t * 4.0).sin(), 0.8) * (t / 0.8 * PI).sin().powi(2)
            }),
        ),
        Swish => (
            0.4,
            samples(0.2, |t| {
                let u = t / 0.2;
                a.pass(n.next(), 600.0 + 1900.0 * (u * PI).sin(), 0.5) * (u * PI).sin().powi(2)
            }),
        ),
        Blow => {
            let thud = samples(0.2, |t| sine(t, 130.0 - 200.0 * t) * decay(t, 0.002, 0.05));
            (0.65, mix(thud, &grains(0.15, 3, 1000.0, 0.9, 0.02, 23), 0.8))
        }
        Hurt => (
            0.55,
            samples(0.3, |t| {
                let saw = ((t * (190.0 - 220.0 * t)) % 1.0) * 2.0 - 1.0;
                a.lowpass(saw, 750.0) * decay(t, 0.01, 0.09)
            }),
        ),
        Defeat => (0.5, whistles(0.6, &[(0.0, 0.55, 420.0, 90.0)], 25.0)),
        Hop => (0.35, whistles(0.22, &[(0.0, 0.2, 150.0, 340.0)], 12.0)),
        Sleep => (0.45, chime(2.4, &[(0.0, 659.3), (0.35, 554.4), (0.7, 440.0), (1.2, 329.6)], 0.5)),
        Dream => (
            0.55,
            samples(2.2, |t| {
                // A swell that breaks off.
                let swell = (t / 1.6).min(1.0).powi(3) * (1.0 - smooth(1.6, 2.2, t));
                (sine(t, 110.0) + sine(t, 116.5) + 0.6 * sine(t, 155.6) + 0.5 * a.pass(n.next(), 600.0, 0.6))
                    * swell
            }),
        ),
        Travel => (
            0.6,
            samples(1.8, |t| {
                let u = t / 1.8;
                let air = a.pass(n.next(), 250.0 + 1700.0 * (u * PI).sin(), 0.35);
                (air + 0.25 * sine(t, 220.0) + 0.2 * sine(t, 330.0)) * (u * PI).sin().powi(2)
            }),
        ),
        BirdA => (
            0.3,
            whistles(
                0.9,
                &[(0.0, 0.12, 3100.0, 3900.0), (0.18, 0.12, 3100.0, 3900.0), (0.4, 0.35, 4200.0, 2900.0)],
                60.0,
            ),
        ),
        BirdB => {
            let calls: Vec<_> =
                (0..7).map(|i| (i as f32 * 0.1, 0.07, 4600.0, 3700.0 + 60.0 * i as f32)).collect();
            (0.25, whistles(0.8, &calls, 0.0))
        }
        BirdC => (
            0.3,
            whistles(
                1.1,
                &[(0.0, 0.3, 2300.0, 2500.0), (0.42, 0.3, 1900.0, 1850.0), (0.8, 0.2, 2300.0, 2700.0)],
                25.0,
            ),
        ),
        Owl => (
            0.35,
            whistles(
                1.9,
                &[(0.0, 0.35, 390.0, 370.0), (0.6, 0.16, 400.0, 390.0), (0.85, 0.8, 400.0, 350.0)],
                7.0,
            ),
        ),
        Croak => (
            0.35,
            samples(0.5, |t| {
                let pulse = decay((t * 32.0) % 1.0, 0.05, 0.25);
                (sine(t, 240.0) + 0.6 * sine(t, 520.0)) * pulse * (t / 0.5 * PI).sin()
            }),
        ),
        Bell => (0.4, throat(1.1, &[(0.0, 1.0, 105.0, 78.0)], [420.0, 900.0], 0.5)),
        Bleat => (0.3, throat(0.5, &[(0.0, 0.45, 520.0, 400.0)], [1000.0, 2300.0], 0.15)),
        Squeak => (0.2, whistles(0.4, &[(0.0, 0.12, 1500.0, 2100.0), (0.2, 0.15, 1700.0, 1300.0)], 40.0)),
        Yap => {
            (0.35, throat(0.7, &[(0.0, 0.13, 420.0, 640.0), (0.3, 0.2, 480.0, 380.0)], [950.0, 1900.0], 0.3))
        }
        Snuffle => (0.3, grains(0.8, 9, 1500.0, 0.6, 0.03, 31)),
        Chatter => {
            let calls: Vec<_> = (0..6).map(|i| (i as f32 * 0.085, 0.045, 900.0, 650.0)).collect();
            (0.25, throat(0.6, &calls, [1900.0, 3300.0], 0.5))
        }
        Quack => {
            (0.35, throat(0.8, &[(0.0, 0.2, 250.0, 190.0), (0.3, 0.2, 240.0, 180.0)], [1100.0, 2000.0], 0.2))
        }
        Honk => {
            (0.35, throat(1.0, &[(0.0, 0.3, 230.0, 300.0), (0.4, 0.5, 300.0, 210.0)], [700.0, 1500.0], 0.35))
        }
        Hum => (
            0.4,
            samples(0.62, |t| {
                // A closed mouth: hardly any overtones, a little breath, and a voice that settles on the note.
                let hz = 440.0 * (1.0 - 0.03 * (-t * 18.0).exp());
                let shake = 0.012 * sine(t, 5.5) * smooth(0.15, 0.5, t);
                let phase = t * hz + shake * 12.0;
                let tone =
                    (phase * TAU).sin() + 0.22 * (phase * 2.0 * TAU).sin() + 0.1 * (phase * 3.0 * TAU).sin();
                (tone + 0.12 * a.pass(n.next(), 900.0, 0.6))
                    * smooth(0.0, 0.07, t)
                    * (1.0 - smooth(0.36, 0.62, t))
            }),
        ),
        Glass => (
            0.5,
            samples(2.6, |t| {
                let ring = [(1.0, 1.0, 0.7), (2.0, 0.3, 0.4), (2.76, 0.22, 0.22), (5.4, 0.1, 0.08)];
                ring.iter().map(|&(k, loud, fall)| loud * sine(t, 440.0 * k) * decay(t, 0.003, fall)).sum()
            }),
        ),
        ShipBell => (
            0.5,
            samples(2.8, |t| {
                // Strike note, minor third and fifth of a real bell, beating a little.
                let ring = [
                    (0.5, 0.5, 1.3),
                    (1.0, 1.0, 0.9),
                    (1.004, 0.5, 0.9),
                    (1.2, 0.5, 0.6),
                    (1.5, 0.3, 0.5),
                    (2.0, 0.6, 0.4),
                    (2.7, 0.25, 0.2),
                    (4.1, 0.15, 0.08),
                ];
                ring.iter().map(|&(k, loud, fall)| loud * sine(t, 740.0 * k) * decay(t, 0.002, fall)).sum()
            }),
        ),
        Tick => (
            0.4,
            samples(0.12, |t| {
                let wood = sine(t, 1350.0) + 0.6 * sine(t, 2900.0) + 0.3 * sine(t, 420.0);
                wood * decay(t, 0.001, 0.014)
            }),
        ),
        // High enough for the small speakers of a phone.
        Heart => (
            0.55,
            samples(0.5, |t| {
                let thump = |t: f32| {
                    decay(t, 0.012, 0.055) * (sine(t, 64.0) + 0.6 * sine(t, 118.0) + 0.2 * sine(t, 190.0))
                };
                thump(t) + 0.7 * thump(t - 0.19)
            }),
        ),
        // Breath without words, shaped like syllables.
        Whisper => (
            0.3,
            samples(1.9, |t| {
                let u = t * 5.3 + 0.6 * sine(t, 0.9);
                let (i, open) = (u.floor(), (u.rem_euclid(1.0) * PI).sin().max(0.0).powf(1.5));
                let tone = (i * 0.37 + 0.2).rem_euclid(1.0);
                let x = n.next();
                let mouth =
                    a.pass(x, 900.0 + 900.0 * tone, 0.25) + 0.7 * b.pass(x, 2600.0 + 1500.0 * tone, 0.4);
                mouth * open * (t / 1.9 * PI).sin().max(0.0)
            }),
        ),
        Pluck => (
            0.5,
            samples(3.0, |t| {
                let tone = sine(t, 220.0)
                    + 0.35 * sine(t, 440.0) * (-t * 2.5).exp()
                    + 0.12 * sine(t, 880.0) * (-t * 6.0).exp();
                tone * decay(t, 0.008, 0.75)
            }),
        ),
        Pad => (
            0.4,
            samples(6.0, |t| {
                // Three slightly different strings that beat slowly.
                let tone: f32 =
                    [219.2, 220.0, 220.9].iter().map(|hz| sine(t, *hz) + 0.25 * sine(t, hz * 2.0)).sum();
                tone * smooth(0.0, 1.8, t) * (1.0 - smooth(3.4, 6.0, t))
            }),
        ),
        River => (
            0.35,
            seamless(8.0, |t| {
                let x = n.next();
                let swirl = 0.75 + 0.25 * sine(t, 0.31) * sine(t, 0.83);
                0.8 * a.lowpass(x, 420.0) + 0.35 * b.pass(x, 1300.0 + 350.0 * sine(t, 0.6), 0.9) * swirl
            }),
        ),
        Wind => (
            0.35,
            seamless(9.0, |t| {
                let gust = 0.55 + 0.45 * sine(t, 0.13) * sine(t, 0.29);
                a.pass(n.next(), 330.0 + 170.0 * gust, 0.25) * gust
            }),
        ),
        Crickets => (
            0.12,
            seamless(6.0, |t| {
                let chirp = |t: f32, hz: f32, every: f32| {
                    let u = t % every;
                    if u < 0.13 {
                        sine(t, hz) * (u / 0.13 * PI).sin() * (0.5 + 0.5 * sine(t, 55.0))
                    } else {
                        0.0
                    }
                };
                chirp(t, 4300.0, 0.5)
                    + 0.6 * chirp(t + 0.21, 4750.0, 0.6)
                    + 0.35 * chirp(t + 0.4, 3900.0, 0.75)
            }),
        ),
        Fire => {
            let mut pop = 0.0;
            (
                0.4,
                seamless(5.0, |_| {
                    if n.unit() < 0.0007 {
                        pop = 0.5 + n.unit();
                    }
                    pop *= 0.992;
                    let x = n.next();
                    0.5 * a.lowpass(x, 260.0) + b.pass(x, 1900.0, 0.7) * pop
                }),
            )
        }
        Gloom => (
            0.35,
            seamless(12.0, |t| {
                let slow = 0.6 + 0.4 * sine(t, 0.0833);
                sine(t, 55.0)
                    + 0.6 * sine(t, 82.5) * slow
                    + 0.35 * sine(t, 58.3) * (1.0 - slow)
                    + 0.5 * a.pass(n.next(), 240.0, 0.2) * slow
            }),
        ),
    };
    // Bring every sound to its own loudness, and to silence at the end if it does not repeat.
    let peak = out.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    let (length, looped) = (out.len(), Sound::LOOPS.contains(&sound));
    let fade = |i: usize| if looped { 1.0 } else { ((length - i) as f32 / 200.0).min(1.0) };
    out.iter().enumerate().map(|(i, v)| v / peak * loud * fade(i)).collect()
}

/// The samples as a WAV file (16 bit).
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    file
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One note: seconds after the start of the bar, playback speed (pitch), volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub sound: Sound,
    pub after: f32,
    pub speed: f32,
    pub volume: f32,
    /// -1 is left, 1 is right.
    pub side: f32,
}

/// Writes music bar by bar: slow chords with a wandering melody, and long rests between pieces.
pub struct Composer {
    noise: Noise,
    bar: u32,
    /// Step of the melody within the scale.
    step: i32,
}

pub const BAR_SECONDS: f32 = 4.0;
/// Bars of one piece and of the rest after it.
const PIECE: u32 = 16;
const REST: u32 = 9;

impl Composer {
    pub fn new(seed: u32) -> Self {
        Self { noise: Noise(seed | 1), bar: 0, step: 5 }
    }

    /// The next bar; dark worlds get sparse, low minor music.
    pub fn bar(&mut self, dark: bool) -> Vec<Note> {
        // Semitones above A: pentatonic scales, and the roots of four chords with their thirds.
        let (scale, chords): ([i32; 5], [[i32; 3]; 4]) = if dark {
            ([0, 3, 5, 7, 10], [[0, 3, 7], [-4, 0, 3], [-7, -4, 0], [-2, 1, 5]])
        } else {
            ([0, 2, 4, 7, 9], [[0, 4, 7], [-3, 0, 4], [5, 9, 12], [-5, -1, 2]])
        };
        let place = self.bar % (PIECE + REST);
        self.bar += 1;
        if place >= PIECE {
            return Vec::new();
        }
        let speed = |semitones: i32| 2f32.powf(semitones as f32 / 12.0);
        let chord = chords[(place / 2 % 4) as usize];
        let mut notes = Vec::new();
        if place.is_multiple_of(2) {
            let low = if dark { -12 } else { 0 };
            notes.extend(chord.map(|s| Note {
                sound: Pad,
                after: 0.0,
                speed: speed(s + low),
                volume: 0.35,
                side: 0.0,
            }));
        }
        let (beats, chance) = if dark { (4, 0.3) } else { (8, 0.45) };
        for beat in 0..beats {
            // The melody mostly moves in small steps.
            self.step = (self.step + (self.noise.next() * 2.6) as i32).clamp(0, 11);
            if self.noise.unit() < chance || beat == 0 && place.is_multiple_of(4) {
                let s = scale[(self.step % 5) as usize] + 12 * (self.step / 5) - if dark { 12 } else { 0 };
                let after = beat as f32 * BAR_SECONDS / beats as f32;
                notes.push(Note {
                    sound: Pluck,
                    after,
                    speed: speed(s),
                    volume: 0.3 + 0.25 * self.noise.unit(),
                    side: 0.0,
                });
            }
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_and_never_clips() {
        for sound in Sound::ALL {
            let s = render(sound);
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let power = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            assert!(s.iter().all(|v| v.is_finite()), "{sound:?}");
            assert!((0.1..=0.8).contains(&peak) && power > 0.005, "{sound:?}: peak {peak} power {power}");
            // No constant offset, which would click.
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(mean.abs() < 0.03, "{sound:?}: mean {mean}");
        }
    }

    #[test]
    fn sounds_end_silent_and_loops_have_no_jump() {
        for sound in Sound::ALL {
            let s = render(sound);
            if Sound::LOOPS.contains(&sound) {
                let inner = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
                assert!((s[0] - s[s.len() - 1]).abs() <= inner * 1.5, "{sound:?}");
            } else {
                assert!(s[s.len() - 1].abs() < 0.01, "{sound:?}");
            }
        }
    }

    #[test]
    fn music_has_pieces_and_rests() {
        for dark in [false, true] {
            let mut c = Composer::new(3);
            let bars: Vec<_> = (0..PIECE + REST).map(|_| c.bar(dark)).collect();
            let (piece, rest) = bars.split_at(PIECE as usize);
            assert!(rest.iter().all(|b| b.is_empty()));
            assert!(piece.iter().map(|b| b.len()).sum::<usize>() > 30);
            for n in piece.iter().flatten() {
                assert!((0.2..8.0).contains(&n.speed) && n.after < BAR_SECONDS && n.volume < 0.6);
            }
        }
    }
}
