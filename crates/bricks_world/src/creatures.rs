//! Creatures of the worlds below home. The worlds above stay peaceful (user decision 2026-12-28).

use std::collections::HashMap;

use crate::combat::{Clear, FLIGHT, MIST, Move, SLAM_AHEAD, Shot, pace, special_rest};
use crate::generate::Biome;
use crate::noise::hash2;
use crate::parts::Aabb;
use crate::physics::{Body, GRAVITY, MoveInput};
use crate::{Block, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Hops through the mire.
    Toad,
    /// Roots that walk, in the woods.
    Crawler,
    /// Lives in a skull near water.
    Crab,
    /// Glides through the night and shuns light.
    Shade,
    /// Slow and heavy, from the second world down.
    Golem,
    /// These two guard old buildings (`ruins.rs`) and live nowhere else.
    Hooded,
    Spirit,
}

pub struct Traits {
    pub name: &'static str,
    /// Name of the stronger version, full of light.
    pub strong_name: &'static str,
    pub life: f32,
    pub damage: f32,
    speed: f32,
    /// Notices the player within this many metres; always far less than `NEAREST`.
    sight: f32,
    /// Half width and height for being hit.
    pub half: f32,
    pub height: f32,
    pub drop: Option<(Item, u32)>,
    /// Something for the sky tree besides, with its chance.
    treasure: Option<(Item, f32)>,
}

impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Toad, Kind::Crawler, Kind::Crab, Kind::Shade, Kind::Golem, Kind::Hooded, Kind::Spirit];

    pub fn traits(self) -> Traits {
        match self {
            Kind::Toad => Traits {
                name: "Moorkröte",
                strong_name: "Leuchtkröte",
                life: 40.0,
                damage: 10.0,
                speed: 3.0,
                sight: 8.0,
                half: 0.5,
                height: 0.85,
                drop: Some((Item::Tallow, 1)),
                treasure: Some((Item::BogPearl, 0.5)),
            },
            Kind::Crawler => Traits {
                name: "Wurzelkriecher",
                strong_name: "Glutwurzel",
                life: 36.0,
                damage: 11.0,
                speed: 3.2,
                sight: 9.0,
                half: 0.55,
                height: 0.95,
                drop: Some((Item::Stick, 2)),
                treasure: Some((Item::ToughRoot, 0.5)),
            },
            Kind::Crab => Traits {
                name: "Schädelkrabbe",
                strong_name: "Kristallkrabbe",
                life: 48.0,
                damage: 10.0,
                speed: 2.4,
                sight: 7.0,
                half: 0.6,
                height: 0.85,
                drop: Some((Item::Tallow, 1)),
                treasure: None,
            },
            Kind::Shade => Traits {
                name: "Schatten",
                strong_name: "Hirschgeist",
                life: 60.0,
                damage: 13.0,
                speed: 3.4,
                sight: 11.0,
                half: 0.4,
                height: 1.9,
                drop: None,
                treasure: Some((Item::SkyShard, 1.0)),
            },
            Kind::Golem => Traits {
                name: "Steinling",
                strong_name: "Kristallsteinling",
                life: 140.0,
                damage: 28.0,
                speed: 1.9,
                sight: 12.0,
                half: 0.65,
                height: 1.95,
                drop: Some((Item::Block(Block::Granite), 3)),
                treasure: Some((Item::StoneHeart, 0.8)),
            },
            Kind::Hooded => Traits {
                name: "Kapuzenwache",
                strong_name: "Kapuzenwache",
                life: 80.0,
                damage: 16.0,
                speed: 2.9,
                sight: 10.0,
                half: 0.4,
                height: 1.95,
                drop: Some((Item::Tallow, 2)),
                treasure: Some((Item::SkyShard, 0.5)),
            },
            Kind::Spirit => Traits {
                name: "Flussgeist",
                strong_name: "Flussgeist",
                life: 80.0,
                damage: 14.0,
                speed: 2.4,
                sight: 11.0,
                half: 0.45,
                height: 1.95,
                drop: None,
                treasure: Some((Item::BogPearl, 1.0)),
            },
        }
    }
}

/// Which creature lives in this place, if any; `shore` is the distance to the water, `r` random (0..1).
/// `night` asks for those that only come in the dark.
pub fn pick(world: i32, night: bool, biome: Biome, shore: f32, r: f32) -> Option<Kind> {
    match biome {
        _ if world >= 0 => None,
        _ if night => Some(Kind::Shade),
        _ if world <= -2 && r > 0.75 => Some(Kind::Golem),
        _ if shore < 12.0 => Some(Kind::Crab),
        Biome::Mire => Some(Kind::Toad),
        _ => Some(Kind::Crawler),
    }
}

/// Whether they are about now: in the first world below only at night (user decision 2026-12-29).
pub fn awake(world: i32, kind: Kind, night: bool) -> bool {
    night || (world < -1 && kind != Kind::Shade)
}

/// Stronger versions begin in this world and get more common below it (user decision 2026-12-29).
pub const STRONG_WORLD: i32 = -3;

pub fn is_strong(world: i32, r: f32) -> bool {
    r < 0.5 + 0.25 * (STRONG_WORLD - world) as f32 && world <= STRONG_WORLD
}

/// The land is settled in squares of this size.
const CELL: f32 = 24.0;
/// Nobody appears closer to the player than this.
pub const NEAREST: f32 = 25.0;
/// Squares are settled when their middle is within this distance.
const FURTHEST: f32 = 66.0;
/// After this time (one day) a square may be settled again.
const QUIET_SECONDS: f32 = 600.0;

/// Where a creature belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Home {
    /// A square of land, and whether it is about its night creatures.
    Land([i32; 2], bool),
    /// A guard at its post in an old building, by day too.
    Post([i32; 3]),
}

/// Remembers which squares had their creatures, so that a cleared place stays quiet to work in.
#[derive(Default)]
pub struct Habitat {
    quiet_until: HashMap<Home, f32>,
}

impl Habitat {
    /// Squares around the player that get creatures now; everyone of them only once a day.
    pub fn due(&mut self, [x, z]: [f32; 2], now: f32, night: bool) -> Vec<Home> {
        let reach = (FURTHEST / CELL).ceil() as i32;
        let [cx, cz] = [x, z].map(|v| (v / CELL).floor() as i32);
        let mut due = vec![];
        for cell in (-reach..=reach).flat_map(|i| (-reach..=reach).map(move |j| [cx + i, cz + j])) {
            let [mx, mz] = cell.map(|c| (c as f32 + 0.5) * CELL);
            let far = (mx - x).hypot(mz - z);
            for (home, dark) in [(Home::Land(cell, false), false), (Home::Land(cell, true), true)] {
                let quiet = self.quiet_until.get(&home).is_some_and(|&until| now < until);
                if far > FURTHEST || quiet || (dark && !night) {
                    continue;
                }
                self.quiet_until.insert(home, now + QUIET_SECONDS);
                // Squares around the player stay empty instead.
                if far > NEAREST + CELL * 0.71 {
                    due.push(home);
                }
            }
        }
        due
    }

    /// Whether a guard comes to its post now: also once a day, and not in front of the player.
    pub fn post_due(&mut self, post: [i32; 3], [x, z]: [f32; 2], now: f32) -> bool {
        let far = (post[0] as f32 - x).hypot(post[2] as f32 - z);
        let quiet = self.quiet_until.get(&Home::Post(post)).is_some_and(|&until| now < until);
        let due = (NEAREST..FURTHEST).contains(&far) && !quiet;
        if due {
            self.quiet_until.insert(Home::Post(post), now + QUIET_SECONDS);
        }
        due
    }

    /// A place in the square, from two random numbers (0..1).
    pub fn place(home: Home, r: [f32; 2]) -> [f32; 2] {
        match home {
            Home::Land([i, j], _) => [(i as f32 + r[0]) * CELL, (j as f32 + r[1]) * CELL],
            Home::Post([x, _, z]) => [x as f32 + 0.5, z as f32 + 0.5],
        }
    }

    /// The creature went out of sight unbeaten (or the land was not loaded yet): it can come again.
    pub fn free(&mut self, home: Home) {
        self.quiet_until.remove(&home);
    }

    /// Someone was beaten here: quiet for a day, all around.
    pub fn beaten(&mut self, [x, z]: [f32; 2], now: f32) {
        let [cx, cz] = [x, z].map(|v| (v / CELL).floor() as i32);
        for cell in (-1..=1).flat_map(|i| (-1..=1).map(move |j| [cx + i, cz + j])) {
            for night in [false, true] {
                self.quiet_until.insert(Home::Land(cell, night), now + QUIET_SECONDS);
            }
        }
    }
}

/// How likely a square has a creature.
pub fn density(world: i32) -> f32 {
    0.28 + 0.05 * (-world - 1).clamp(0, 4) as f32
}

const STAGGER_SECONDS: f32 = 0.3;
/// After it staggered no hit throws it off balance for this long, so nobody is helpless under quick blows.
const STEADY_SECONDS: f32 = 2.0;
/// Helpless after a parry in the right moment; blows do this much more then.
const STUN_SECONDS: f32 = 1.6;
const OPEN_FACTOR: f32 = 1.5;
/// Rest between two attacks.
const REST_SECONDS: f32 = 0.8;
/// It cannot turn any more this long before it hits: time to step aside.
const LOCK_SECONDS: f32 = 0.25;
/// The crab hides behind its claws when the player is this close; they let through this much.
const GUARD_REACH: f32 = 5.0;
const GUARD_LEAK: f32 = 0.2;
/// Those who wait for their turn keep this far away.
const CIRCLE: f32 = 3.4;
const HOP_SECONDS: f32 = 1.1;

#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: Kind,
    /// The version full of light.
    pub strong: bool,
    pub body: Body,
    pub yaw: f32,
    pub life: f32,
    pub max_life: f32,
    world: i32,
    /// Seconds until the next attack, and until the next special one.
    rest: f32,
    special: f32,
    /// What it does, and the seconds since it began (`Script`).
    pub attack: Option<(Move, f32)>,
    /// Speed of a leap.
    leap: [f32; 2],
    /// This leap has hit already.
    touched: bool,
    /// Hides behind its claws.
    pub guards: bool,
    /// No hit throws it off balance for this long.
    steady: f32,
    /// Its attack was parried in the right moment: helpless for this long.
    pub stunned: f32,
    /// Pushed back by a hit for this long.
    pub stagger: f32,
    push: [f32; 2],
    age: f32,
    hop: f32,
    seed: u64,
}

/// What a creature has around it.
pub struct Around<'a> {
    /// The player's feet, if they can be hunted.
    pub prey: Option<[f32; 3]>,
    /// A fire or torch is close.
    pub lit: bool,
    /// Not too many attack already.
    pub turn: bool,
    pub water_depth: f32,
    pub solid: &'a dyn Fn(i32, i32, i32) -> bool,
    /// Parts of buildings near by.
    pub boxes: &'a [Aabb],
    pub clear: &'a Clear<'a>,
}

/// What a creature did in a step.
#[derive(Debug, Default)]
pub struct Done {
    /// Of a hit at the player.
    pub damage: f32,
    pub shot: Option<Shot>,
    /// Hit the ground with force here.
    pub thud: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub last: bool,
    /// Caught by the claws of a crab.
    pub blocked: bool,
}

impl Creature {
    pub fn new(kind: Kind, strong: bool, pos: [f32; 3], world: i32, seed: u64) -> Self {
        // Deeper worlds have tougher creatures.
        let deep = 1.0 + 0.3 * (-world - 1).max(0) as f32;
        let life = kind.traits().life * deep * if strong { 1.6 } else { 1.0 };
        Self {
            kind,
            strong,
            body: Body::new(pos),
            yaw: 0.0,
            life,
            max_life: life,
            world,
            rest: 0.0,
            special: 0.3,
            attack: None,
            leap: [0.0; 2],
            touched: false,
            guards: false,
            steady: 0.0,
            stunned: 0.0,
            stagger: 0.0,
            push: [0.0; 2],
            age: 0.0,
            hop: 0.0,
            seed,
        }
    }

    pub fn name(&self) -> &'static str {
        let t = self.kind.traits();
        if self.strong { t.strong_name } else { t.name }
    }

    /// What is left of it, twice as much from a strong one; `r` is random (0..1).
    pub fn drops(&self, r: f32) -> impl Iterator<Item = (Item, u32)> {
        let Traits { drop, treasure, .. } = self.kind.traits();
        let treasure = treasure.filter(|(_, chance)| r < *chance).map(|(item, _)| (item, 1));
        let more = 1 + self.strong as u32;
        drop.into_iter().chain(treasure).map(move |(item, n)| (item, n * more))
    }

    /// Which way it looks (x, z).
    fn ahead(&self) -> [f32; 2] {
        [-self.yaw.sin(), -self.yaw.cos()]
    }

    /// Mist cannot be hit.
    fn is_mist(&self) -> bool {
        self.attack.is_some_and(|(m, t)| m == Move::Ambush && (MIST[0]..MIST[1]).contains(&t))
    }

    /// Move for `dt` seconds.
    pub fn step(&mut self, dt: f32, around: &Around) -> Done {
        let &Around { prey, lit, turn, water_depth, solid, boxes, .. } = around;
        let t = self.kind.traits();
        self.age += dt;
        for timer in
            [&mut self.rest, &mut self.special, &mut self.stagger, &mut self.steady, &mut self.stunned]
        {
            *timer = (*timer - dt).max(0.0);
        }
        let [x, y, z] = self.body.pos;
        let to = prey.map(|p| [p[0] - x, p[1] - y, p[2] - z]);
        let seen = to.filter(|d| d[0].hypot(d[2]) < t.sight && d[1].abs() < 8.0);
        let afraid = lit && self.kind == Kind::Shade;
        let helpless = self.stagger > 0.0 || self.stunned > 0.0;
        if afraid || helpless {
            self.attack = None;
        }
        let near = seen.map_or(f32::MAX, |d| d[0].hypot(d[2]));
        self.guards = self.kind == Kind::Crab && self.attack.is_none() && !helpless && near < GUARD_REACH;

        let mut speed = t.speed * if self.guards { 0.7 } else { 1.0 };
        let [dx, dz] = match seen {
            _ if afraid => {
                // Away from the player, who stands in the light.
                let [dx, _, dz] = to.unwrap_or([1.0, 0.0, 0.0]);
                [-dx, -dz]
            }
            Some([dx, _, dz]) => [dx, dz],
            None => {
                // Stroll, with a new direction every few seconds, and stand around in between.
                let part = (self.age / 3.0) as i32;
                let turn = hash2(self.seed, part, 0) * 6.3;
                speed *= if hash2(self.seed, part, 1) < 0.5 { 0.0 } else { 0.35 };
                [turn.sin(), turn.cos()]
            }
        };
        let far = dx.hypot(dz);
        let mut wish = [0.0; 2];
        // Near enough to strike, but not so near that nobody sees it any more.
        let stand = Move::of(self.kind).0.script().range[1] - 0.15;
        let retreats = self.rest > 0.0 && matches!(self.kind, Kind::Crawler | Kind::Shade | Kind::Hooded);
        if far > 0.01 && (seen.is_none() || afraid || far > stand) {
            wish = [dx / far * speed, dz / far * speed];
        }
        if far > 0.01 && seen.is_some() && !afraid && (far < stand - 0.3 || retreats && far < CIRCLE) {
            wish = [-dx / far * speed * 0.7, -dz / far * speed * 0.7];
        }
        if seen.is_some() && !afraid && !turn && self.attack.is_none() && (0.01..CIRCLE + 1.0).contains(&far)
        {
            // Around the player until it is its turn.
            let side = if self.seed % 2 == 0 { 0.6 } else { -0.6 };
            let closer = (far - CIRCLE).clamp(-0.7, 0.7);
            wish = [closer * dx - side * dz, closer * dz + side * dx].map(|v| v / far * speed);
        }
        let locked = self.attack.is_some_and(|(m, since)| {
            let last =
                if m == Move::Leap { FLIGHT[0] } else { m.script().lands.last().unwrap() - LOCK_SECONDS };
            since > last
        });
        if far > 0.01 && !locked && !helpless {
            self.yaw = (-dx).atan2(-dz);
        }
        let mut jump = self.body.blocked;
        // It stands still to attack, which leaves a moment to step back.
        if let Some((m, since)) = self.attack {
            wish =
                if m == Move::Leap && (FLIGHT[0]..FLIGHT[1]).contains(&since) { self.leap } else { [0.0; 2] };
            jump = false;
        } else if self.kind == Kind::Toad {
            // Only moves by hopping.
            self.hop += dt;
            if self.body.on_ground {
                jump = self.hop > HOP_SECONDS && wish != [0.0; 2];
                wish = if jump { wish } else { [0.0; 2] };
            }
            if jump {
                self.hop = 0.0;
            }
        }
        if helpless {
            wish = if self.stagger > 0.0 { self.push } else { [0.0; 2] };
            jump = false;
        }
        // The river spirit follows to the ground and rests there.
        let dive = self.kind == Kind::Spirit && seen.is_none_or(|d| d[1] < -0.3);
        let input = MoveInput { wish, jump, water_depth, dive };
        self.body.step_among(input, dt, &|x, y, z| solid(x, y, z), boxes);
        if afraid || helpless {
            return Done::default();
        }
        if self.attack.is_some() {
            return self.attack_on(dt, seen.and(prey), around);
        }
        if let Some(d) = seen.filter(|_| turn && self.rest == 0.0) {
            self.begin(near, d[1].abs() < 1.7, prey, around);
        }
        Done::default()
    }

    /// Choose an attack for this distance.
    fn begin(&mut self, near: f32, level: bool, prey: Option<[f32; 3]>, around: &Around) {
        let fits = |m: Move| (m.script().range[0]..m.script().range[1]).contains(&near);
        let (plain, special) = Move::of(self.kind);
        let sees = || prey.is_some_and(|p| (around.clear)(lifted(self.body.pos, 0.8), lifted(p, 1.2)));
        let special = special.filter(|&m| {
            let reaches = level || m.script().throws.is_some();
            self.special == 0.0 && self.body.on_ground && fits(m) && reaches && sees()
        });
        if special.is_some() {
            self.special = special_rest(self.world);
        }
        self.attack = special.or((level && fits(plain)).then_some(plain)).map(|m| (m, 0.0));
        self.touched = false;
    }

    /// Goes on with its attack.
    fn attack_on(&mut self, dt: f32, prey: Option<[f32; 3]>, around: &Around) -> Done {
        let mut done = Done::default();
        let Some((m, since)) = self.attack else { return done };
        let script = m.script();
        let speed = pace(self.world);
        let now = since + dt * speed;
        self.attack = (now < script.seconds).then_some((m, now));
        if self.attack.is_none() {
            self.rest = REST_SECONDS;
        }
        let begins = |at: f32| since < at && now >= at;
        let lands = script.lands.iter().any(|&at| begins(at));
        let damage = self.kind.traits().damage * script.harm * if self.strong { 1.5 } else { 1.0 };
        let pos = self.body.pos;
        let [ax, az] = self.ahead();
        if m == Move::Slam && lands {
            done.thud = Some([pos[0] + ax * SLAM_AHEAD, pos[1], pos[2] + az * SLAM_AHEAD]);
        }
        if m == Move::Leap && lands {
            done.thud = Some(pos);
        }
        let Some(p) = prey else { return done };
        let [dx, dy, dz] = [p[0] - pos[0], p[1] - pos[1], p[2] - pos[2]];
        let far = dx.hypot(dz);
        match m {
            Move::Leap => {
                if begins(FLIGHT[0]) {
                    // Down right in front of the player, and up just high enough for this time in the air.
                    let time = (FLIGHT[1] - FLIGHT[0]) / speed;
                    self.leap = [dx, dz].map(|v| v / far.max(0.01) * (far - 0.9).clamp(0.0, 4.0) / time);
                    self.body.vel[1] = GRAVITY * time * 0.5;
                }
                let flies = (FLIGHT[0]..=FLIGHT[1] + 0.1).contains(&now);
                if flies && !self.touched && far < script.reach && dy.abs() < 1.3 {
                    (self.touched, done.damage) = (true, damage);
                }
            }
            Move::Ambush if begins((MIST[0] + MIST[1]) * 0.5) => {
                if let Some(place) = self.other_side(p, around) {
                    self.body.pos = place;
                    self.yaw = (place[0] - p[0]).atan2(place[2] - p[2]);
                }
            }
            _ if !lands => {}
            Move::Slam => {
                let [x, _, z] = done.thud.unwrap_or(pos);
                // Whoever is in the air jumps over the wave.
                if (p[0] - x).hypot(p[2] - z) < script.reach && (-1.5..0.45).contains(&dy) {
                    done.damage = damage;
                }
            }
            _ => {
                if let Some(what) = script.throws {
                    let [ahead, up] = what.muzzle();
                    let from = [pos[0] + ax * ahead, pos[1] + up, pos[2] + az * ahead];
                    done.shot = Some(Shot::new(what, from, p, damage));
                } else if far < script.reach && dy.abs() < 1.7 && (far < 0.6 || ax * dx + az * dz > far * 0.4)
                {
                    done.damage = damage;
                }
            }
        }
        // Not through walls.
        let eye = self.kind.traits().height * 0.7;
        if done.damage > 0.0 && !(around.clear)(lifted(self.body.pos, eye), lifted(p, 1.2)) {
            done.damage = 0.0;
        }
        done
    }

    /// A free place behind or beside the player, seen from here.
    fn other_side(&self, p: [f32; 3], around: &Around) -> Option<[f32; 3]> {
        let from = (self.body.pos[2] - p[2]).atan2(self.body.pos[0] - p[0]);
        let side = if (self.age * 10.0) as i32 % 2 == 0 { 1.0 } else { -1.0 };
        [2.4, -2.4, 3.1, 1.6, -1.6].into_iter().find_map(|turn| {
            let (sin, cos) = (from + turn * side).sin_cos();
            let (x, z) = (p[0] + cos * 2.1, p[2] + sin * 2.1);
            let solid = |y: i32| (around.solid)(x.floor() as i32, y, z.floor() as i32);
            let feet = p[1].floor() as i32;
            let y = (feet - 2..=feet + 1).rev().find(|&y| solid(y - 1) && !solid(y) && !solid(y + 1))?;
            let place = [x, y as f32 + 0.01, z];
            (around.clear)(lifted(p, 1.2), lifted(place, 1.0)).then_some(place)
        })
    }

    /// Take a hit from someone at `from`; a heavy one throws off balance whoever it is.
    pub fn hurt(&mut self, damage: f32, from: [f32; 3], heavy: bool) -> Hit {
        let (way, far) = self.away_from(from);
        let [ax, az] = self.ahead();
        let blocked = self.guards && ax * way[0] + az * way[1] < -0.3 && far > 0.0;
        let open = if self.stunned > 0.0 { OPEN_FACTOR } else { 1.0 };
        self.life -= damage * if blocked { GUARD_LEAK } else { open };
        let light = self.kind != Kind::Golem && (heavy || self.steady == 0.0);
        if !blocked && (light || heavy && self.steady == 0.0) {
            self.push = way.map(|v| v * if self.kind == Kind::Golem { 1.5 } else { 5.0 });
            self.stagger = STAGGER_SECONDS;
            self.steady = STEADY_SECONDS * if self.kind == Kind::Golem { 2.0 } else { 1.0 };
            self.rest = self.rest.max(0.5);
        }
        Hit { last: self.life <= 0.0, blocked }
    }

    /// Its attack was parried in the right moment by someone at `from`.
    pub fn stun(&mut self, from: [f32; 3]) {
        let (way, _) = self.away_from(from);
        self.push = way.map(|v| v * if self.kind == Kind::Golem { 2.5 } else { 5.5 });
        (self.stagger, self.stunned, self.attack) = (STAGGER_SECONDS, STUN_SECONDS, None);
    }

    fn away_from(&self, from: [f32; 3]) -> ([f32; 2], f32) {
        let [dx, dz] = [self.body.pos[0] - from[0], self.body.pos[2] - from[2]];
        let far = dx.hypot(dz);
        ([dx, dz].map(|v| v / far.max(0.01)), far)
    }

    /// Distance at which a ray (normalised direction) meets this creature.
    pub fn hit_by(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        if self.is_mist() {
            return None;
        }
        let t = self.kind.traits();
        let [x, y, z] = self.body.pos;
        // Generous, so that low ones are not missed all the time.
        let (half, top) = (t.half + 0.25, y + t.height + 0.25);
        let (low, high) = ([x - half, y, z - half], [x + half, top, z + half]);
        let (mut near, mut far) = (0.0f32, f32::MAX);
        for a in 0..3 {
            // Division by zero gives infinities, which compare correctly.
            let (p, q) = ((low[a] - origin[a]) / dir[a], (high[a] - origin[a]) / dir[a]);
            near = near.max(p.min(q));
            far = far.min(p.max(q));
        }
        (near <= far).then_some(near)
    }
}

fn lifted([x, y, z]: [f32; 3], up: f32) -> [f32; 3] {
    [x, y + up, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(_: i32, y: i32, _: i32) -> bool {
        y < 0
    }

    fn meadow(prey: Option<[f32; 3]>) -> Around<'static> {
        let clear = &|_: [f32; 3], to: [f32; 3]| to[1] > 0.0;
        Around { prey, lit: false, turn: true, water_depth: 0.0, solid: &floor, boxes: &[], clear }
    }

    /// Damage by hits and shots after some seconds.
    fn walk(c: &mut Creature, around: &Around, seconds: f32) -> f32 {
        let mut shots: Vec<Shot> = vec![];
        let mut sum = 0.0;
        for _ in 0..(seconds * 30.0) as usize {
            let done = c.step(1.0 / 30.0, around);
            sum += done.damage;
            shots.extend(done.shot);
            shots.retain_mut(|s| {
                let landed = s.step(1.0 / 30.0, around.prey, around.clear);
                sum += landed.filter(|l| l.hit).map_or(0.0, |_| s.damage);
                landed.is_none()
            });
        }
        sum
    }

    /// Steps until it is this far into this move.
    fn until(c: &mut Creature, around: &Around, m: Move, t: f32) {
        if c.attack.is_none() {
            (c.rest, c.special) = (0.0, 0.0);
        }
        for _ in 0..3000 {
            if c.attack.is_some_and(|(now, since)| now == m && since >= t) {
                return;
            }
            c.step(1.0 / 60.0, around);
        }
        panic!("{:?} never does {m:?}", c.kind);
    }

    #[test]
    fn worlds_above_are_peaceful_and_every_place_has_its_own() {
        for r in [0.0, 0.5, 0.99] {
            assert!(pick(0, true, Biome::Mire, 50.0, r).is_none() && !is_strong(-2, r) && is_strong(-5, r));
            assert_eq!(pick(-1, false, Biome::Mire, 50.0, r), Some(Kind::Toad));
            assert_eq!(pick(-1, false, Biome::Gloomwood, 50.0, r), Some(Kind::Crawler));
            assert_eq!(pick(-1, false, Biome::Mire, 5.0, r), Some(Kind::Crab));
            assert_eq!(pick(-1, true, Biome::Mire, 5.0, r), Some(Kind::Shade));
        }
        assert_eq!(pick(-2, false, Biome::Mire, 50.0, 0.9), Some(Kind::Golem));
        assert!(is_strong(-3, 0.4) && !is_strong(-3, 0.6));
        assert!(Kind::ALL.iter().all(|&k| awake(-1, k, true) && !awake(-1, k, false)));
        assert!(awake(-2, Kind::Toad, false) && !awake(-2, Kind::Shade, false));
    }

    #[test]
    fn creatures_appear_out_of_sight_and_cleared_land_stays_quiet() {
        assert!(Kind::ALL.iter().all(|k| k.traits().sight * 2.0 < NEAREST));
        let mut land = Habitat::default();
        let me = [100.0, -40.0];
        let first = land.due(me, 0.0, false);
        assert!(first.len() > 5);
        for (home, r) in first.iter().flat_map(|&h| [0.0, 0.5, 0.999].map(|r| (h, r))) {
            let [x, z] = Habitat::place(home, [r, 0.999 - r]);
            assert!((x - me[0]).hypot(z - me[1]) >= NEAREST);
        }
        // Working here for most of a day: nobody new, also when walking about a little.
        assert!((1..590).all(|s| land.due(me, s as f32, false).is_empty()));
        // Shades still come at dusk, but not where someone was beaten.
        let [x, z] = Habitat::place(first[0], [0.5; 2]);
        land.beaten([x, z], 300.0);
        let dusk = land.due(me, 310.0, true);
        assert!(
            !dusk.is_empty()
                && dusk.iter().all(|h| matches!(h, Home::Land(c, true) if Home::Land(*c, false) != first[0]))
        );
        // One that was left behind is there again.
        land.free(first[1]);
        assert_eq!(land.due(me, 320.0, false), [first[1]]);
        assert!(!land.due(me, 1000.0, false).is_empty());
    }

    #[test]
    fn hunters_come_close_and_hit_again_and_again() {
        for kind in Kind::ALL {
            let mut c = Creature::new(kind, false, [0.0, 0.0, 0.0], -1, 1);
            let done = walk(&mut c, &meadow(Some([6.0, 0.0, 0.0])), 16.0);
            assert!((c.body.pos[0] - 6.0).abs() < 4.0, "{kind:?} at {:?}", c.body.pos);
            assert!(done >= 2.0 * kind.traits().damage, "{kind:?} did {done}");
        }
    }

    #[test]
    fn one_alone_is_easy_in_the_first_world_and_a_group_is_not() {
        for kind in [Kind::Toad, Kind::Crawler, Kind::Crab, Kind::Shade] {
            // Someone who only stands there and does nothing at all.
            let around = meadow(Some([4.0, 0.0, 0.0]));
            let one = walk(&mut Creature::new(kind, false, [0.0; 3], -1, 1), &around, 10.0);
            assert!((10.0..75.0).contains(&one), "{kind:?} did {one}");
            let mut group: Vec<_> =
                (0..3).map(|i| Creature::new(kind, false, [0.0, 0.0, i as f32 * 2.0], -1, i)).collect();
            let mut all = 0.0;
            for _ in 0..300 {
                for i in 0..3 {
                    let busy = group.iter().filter(|c| c.attack.is_some()).count();
                    let around = Around { turn: busy < crate::combat::ATTACKERS, ..meadow(around.prey) };
                    all += walk(&mut group[i], &around, 0.034);
                }
                assert!(group.iter().filter(|c| c.attack.is_some()).count() <= crate::combat::ATTACKERS);
            }
            // Shots are not counted here, they end after one step.
            assert!(kind == Kind::Toad || all > one * 1.3, "{kind:?}: {all} and {one}");
        }
    }

    #[test]
    fn far_away_or_without_prey_nothing_happens() {
        let mut c = Creature::new(Kind::Golem, false, [0.0; 3], -2, 3);
        assert_eq!(walk(&mut c, &meadow(Some([60.0, 0.0, 0.0])), 5.0), 0.0);
        assert_eq!(walk(&mut c, &meadow(None), 5.0), 0.0);
    }

    #[test]
    fn shades_shun_the_light() {
        let mut c = Creature::new(Kind::Shade, false, [2.0, 0.0, 0.0], -1, 1);
        assert_eq!(walk(&mut c, &Around { lit: true, ..meadow(Some([0.0; 3])) }, 3.0), 0.0);
        assert!(c.body.pos[0] > 8.0);
    }

    #[test]
    fn attacks_can_be_dodged() {
        // Stepping back, or aside after it leapt; nobody can turn in the last moment.
        for (kind, m, near, away) in [
            (Kind::Spirit, Move::Strike, [1.2, 0.0, 0.0], [4.0, 0.0, 0.0]),
            (Kind::Spirit, Move::Strike, [1.2, 0.0, 0.0], [-1.2, 0.0, 0.0]),
            (Kind::Crawler, Move::Leap, [3.5, 0.0, 0.0], [3.5, 0.0, 1.6]),
            (Kind::Golem, Move::Slam, [1.5, 0.0, 0.0], [1.5, 1.0, 0.0]),
            (Kind::Golem, Move::Slam, [1.5, 0.0, 0.0], [5.0, 0.0, 0.0]),
        ] {
            let lands = m.script().lands[0];
            for dodges in [false, true] {
                let mut c = Creature::new(kind, false, [0.0; 3], -1, 1);
                until(&mut c, &meadow(Some(near)), m, if m == Move::Leap { FLIGHT[0] } else { lands - 0.1 });
                let to = if dodges { away } else { near };
                let done = walk(&mut c, &meadow(Some(to)), 0.6);
                assert_eq!(done == 0.0, dodges, "{kind:?} {m:?} did {done} at {to:?}");
            }
        }
    }

    #[test]
    fn the_shade_comes_out_of_the_mist_somewhere_else() {
        let me = Some([5.0, 0.0, 0.0]);
        let mut c = Creature::new(Kind::Shade, false, [0.0; 3], -1, 1);
        until(&mut c, &meadow(me), Move::Ambush, 0.7);
        let before = c.body.pos;
        assert!(c.hit_by([-3.0, 1.0, 0.0], [1.0, 0.0, 0.0]).is_none(), "only mist");
        until(&mut c, &meadow(me), Move::Ambush, 1.2);
        assert!((c.body.pos[0] - before[0]).hypot(c.body.pos[2] - before[2]) > 1.5);
        let far = (c.body.pos[0] - 5.0).hypot(c.body.pos[2]);
        assert!((1.5..2.5).contains(&far));
        assert!(walk(&mut c.clone(), &meadow(me), 1.0) > 0.0, "and strikes");
        // Behind walls all around the player it stays where it was.
        let shut = |_: [f32; 3], _: [f32; 3]| false;
        assert_eq!(c.other_side([5.0, 0.0, 0.0], &Around { clear: &shut, ..meadow(me) }), None);
    }

    #[test]
    fn the_claws_of_a_crab_stop_blows_until_it_has_snapped() {
        let me = [1.5, 0.0, 0.0];
        let mut c = Creature::new(Kind::Crab, false, [0.0; 3], -1, 1);
        c.step(0.02, &meadow(Some(me)));
        assert!(c.hurt(10.0, me, false).blocked && c.life == c.max_life - 2.0 && c.stagger == 0.0);
        assert!(!c.clone().hurt(10.0, [-1.5, 0.0, 0.0], false).blocked, "from behind");
        until(&mut c, &meadow(Some(me)), Move::Pincers, 1.0);
        assert!(!c.hurt(10.0, me, false).blocked);
    }

    #[test]
    fn a_parried_golem_is_helpless_and_heavy_blows_move_it() {
        let me = [1.5, 0.0, 0.0];
        let mut c = Creature::new(Kind::Golem, false, [0.0; 3], -2, 1);
        until(&mut c, &meadow(Some(me)), Move::Slam, 1.0);
        assert!(!c.hurt(10.0, me, false).last && c.attack.is_some() && c.stagger == 0.0);
        c.stun(me);
        assert_eq!(walk(&mut c, &meadow(Some(me)), 1.5), 0.0);
        assert!(c.body.pos[0] < -0.3, "thrown back");
        let before = c.life;
        c.hurt(10.0, me, false);
        assert_eq!(before - c.life, 15.0);
        walk(&mut c, &meadow(Some(me)), 1.0);
        c.hurt(10.0, me, true);
        assert!(c.stagger > 0.0);
    }

    #[test]
    fn board_walls_keep_them_out() {
        let wall = Aabb { min: [2.0, 0.0, -9.0], max: [2.1, 3.0, 9.0] };
        let mut c = Creature::new(Kind::Crawler, false, [0.0; 3], -1, 1);
        let clear = |from: [f32; 3], to: [f32; 3]| (from[0] < 2.05) == (to[0] < 2.05);
        let around = Around { boxes: &[wall], clear: &clear, ..meadow(Some([5.0, 0.0, 0.0])) };
        assert_eq!(walk(&mut c, &around, 7.0), 0.0);
        assert!((1.0..2.0).contains(&c.body.pos[0]), "{:?}", c.body.pos);
    }

    #[test]
    fn a_hit_pushes_back_and_enough_hits_kill() {
        let mut c = Creature::new(Kind::Toad, false, [2.0, 0.0, 0.0], -1, 1);
        assert!(!c.hurt(15.0, [0.0; 3], false).last && c.stagger > 0.0);
        c.step(0.1, &meadow(Some([0.0; 3])));
        assert!(c.body.pos[0] > 2.3);
        walk(&mut c, &meadow(Some([0.0; 3])), 0.4);
        assert!(!c.hurt(15.0, [0.0; 3], false).last && c.stagger == 0.0, "not helpless under quick blows");
        assert!(c.hurt(15.0, [0.0; 3], false).last);
        assert!(Creature::new(Kind::Toad, true, [0.0; 3], -1, 1).life > c.max_life);
    }

    #[test]
    fn rays_find_the_body() {
        let c = Creature::new(Kind::Golem, false, [5.0, 0.0, 0.0], -2, 1);
        let d = c.hit_by([0.0, 1.6, 0.0], [1.0, 0.0, 0.0]).unwrap();
        assert!((d - 4.1).abs() < 1e-3);
        assert!(c.hit_by([0.0, 1.6, 0.0], [-1.0, 0.0, 0.0]).is_none());
        assert!(c.hit_by([0.0, 2.5, 0.0], [1.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn only_some_carry_what_a_sky_tree_needs() {
        let loot = |kind, r| -> Vec<Item> {
            Creature::new(kind, false, [0.0; 3], -1, 1).drops(r).map(|(item, _)| item).collect()
        };
        assert_eq!(loot(Kind::Shade, 0.99), [Item::SkyShard]);
        assert_eq!(loot(Kind::Toad, 0.2), [Item::Tallow, Item::BogPearl]);
        assert_eq!(loot(Kind::Crawler, 0.2), [Item::Stick, Item::ToughRoot]);
        assert_eq!(loot(Kind::Crawler, 0.8), [Item::Stick]);
    }
}
