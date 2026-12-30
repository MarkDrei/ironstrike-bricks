//! Creatures of the worlds below home. The worlds above stay peaceful (user decision 2026-12-28).

use std::collections::HashMap;

use crate::generate::Biome;
use crate::noise::hash2;
use crate::parts::Aabb;
use crate::physics::{Body, MoveInput};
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
                life: 30.0,
                damage: 7.0,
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
                life: 26.0,
                damage: 6.0,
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
                life: 38.0,
                damage: 8.0,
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
                life: 45.0,
                damage: 12.0,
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
                life: 110.0,
                damage: 22.0,
                speed: 1.9,
                sight: 8.0,
                half: 0.65,
                height: 1.95,
                drop: Some((Item::Block(Block::Granite), 3)),
                treasure: Some((Item::StoneHeart, 0.8)),
            },
            Kind::Hooded => Traits {
                name: "Kapuzenwache",
                strong_name: "Kapuzenwache",
                life: 60.0,
                damage: 13.0,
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
                life: 60.0,
                damage: 11.0,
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

const ATTACK_REACH: f32 = 1.5;
/// It still hits someone who is this far away when the attack lands.
const HIT_REACH: f32 = 1.9;
const ATTACK_SECONDS: f32 = 1.6;
/// An attack is seen coming for this long.
pub const WINDUP_SECONDS: f32 = 0.45;
/// Until the body is back at rest.
const SWING_SECONDS: f32 = 0.9;
const STAGGER_SECONDS: f32 = 0.3;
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
    /// Seconds until the next attack.
    rest: f32,
    /// Seconds since an attack began.
    pub attack: Option<f32>,
    /// Pushed back by a hit for this long.
    pub stagger: f32,
    push: [f32; 2],
    age: f32,
    hop: f32,
    seed: u64,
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
            rest: 0.8,
            attack: None,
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

    /// Move for `dt` seconds. `prey` are the player's feet if they can be hunted, `lit` tells whether
    /// a fire or torch is close, `boxes` are parts of buildings nearby. Returns the damage done to the player.
    pub fn step(
        &mut self,
        dt: f32,
        prey: Option<[f32; 3]>,
        lit: bool,
        water_depth: f32,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) -> f32 {
        let t = self.kind.traits();
        self.age += dt;
        self.rest = (self.rest - dt).max(0.0);
        self.stagger = (self.stagger - dt).max(0.0);
        let [x, y, z] = self.body.pos;
        let to = prey.map(|p| [p[0] - x, p[1] - y, p[2] - z]);
        let seen = to.filter(|d| d[0].hypot(d[2]) < t.sight && d[1].abs() < 8.0);
        let afraid = lit && self.kind == Kind::Shade;

        let mut speed = t.speed;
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
        if far > 0.01 && (seen.is_none() || afraid || far > 0.8) {
            wish = [dx / far * speed, dz / far * speed];
        }
        if far > 0.01 {
            self.yaw = (-dx).atan2(-dz);
        }
        let mut jump = self.body.blocked;
        // It stops to strike, which leaves a moment to step back.
        if self.attack.is_some_and(|t| t < WINDUP_SECONDS) {
            wish = [0.0; 2];
        }
        if self.kind == Kind::Toad {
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
        if self.stagger > 0.0 {
            wish = self.push;
        }
        // The river spirit follows to the ground and rests there.
        let dive = self.kind == Kind::Spirit && seen.is_none_or(|d| d[1] < -0.3);
        self.body.step_among(MoveInput { wish, jump, water_depth, dive }, dt, solid, boxes);

        let within = |reach: f32| seen.is_some_and(|d| d[0].hypot(d[2]) < reach && d[1].abs() < 1.7);
        if afraid || self.stagger > 0.0 {
            self.attack = None;
        } else if let Some(since) = self.attack {
            let now = since + dt;
            self.attack = (now < SWING_SECONDS).then_some(now);
            if since < WINDUP_SECONDS && now >= WINDUP_SECONDS && within(HIT_REACH) {
                return t.damage * if self.strong { 1.5 } else { 1.0 };
            }
        } else if within(ATTACK_REACH) && self.rest == 0.0 {
            self.rest = ATTACK_SECONDS;
            self.attack = Some(0.0);
        }
        0.0
    }

    /// Take a hit from someone at `from`; true when this was the last one.
    pub fn hurt(&mut self, damage: f32, from: [f32; 3]) -> bool {
        self.life -= damage;
        let [dx, dz] = [self.body.pos[0] - from[0], self.body.pos[2] - from[2]];
        let far = dx.hypot(dz).max(0.01);
        let strength = if self.kind == Kind::Golem { 1.5 } else { 5.0 };
        self.push = [dx / far * strength, dz / far * strength];
        self.stagger = STAGGER_SECONDS;
        self.rest = self.rest.max(0.5);
        self.life <= 0.0
    }

    /// Distance at which a ray (normalised direction) meets this creature.
    pub fn hit_by(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(_: i32, y: i32, _: i32) -> bool {
        y < 0
    }

    fn walk(c: &mut Creature, prey: Option<[f32; 3]>, lit: bool, seconds: f32) -> f32 {
        (0..(seconds * 30.0) as usize).map(|_| c.step(1.0 / 30.0, prey, lit, 0.0, &floor, &[])).sum()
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
            let done = walk(&mut c, Some([6.0, 0.0, 0.0]), false, 9.0);
            assert!((c.body.pos[0] - 6.0).abs() < 1.6, "{kind:?} at {:?}", c.body.pos);
            assert!(done >= 2.0 * kind.traits().damage, "{kind:?} did {done}");
        }
    }

    #[test]
    fn far_away_or_without_prey_nothing_happens() {
        let mut c = Creature::new(Kind::Golem, false, [0.0; 3], -2, 3);
        assert_eq!(walk(&mut c, Some([60.0, 0.0, 0.0]), false, 5.0), 0.0);
        assert_eq!(walk(&mut c, None, false, 5.0), 0.0);
    }

    #[test]
    fn shades_shun_the_light() {
        let mut c = Creature::new(Kind::Shade, false, [2.0, 0.0, 0.0], -1, 1);
        assert_eq!(walk(&mut c, Some([0.0; 3]), true, 3.0), 0.0);
        assert!(c.body.pos[0] > 8.0);
    }

    #[test]
    fn attacks_are_seen_coming_and_can_be_dodged() {
        let mut c = Creature::new(Kind::Crab, false, [0.0; 3], -1, 1);
        let near = Some([1.2, 0.0, 0.0]);
        while c.attack.is_none() {
            assert_eq!(c.step(0.05, near, false, 0.0, &floor, &[]), 0.0);
        }
        assert_eq!(walk(&mut c, near, false, 0.3), 0.0, "still winding up");
        assert_eq!(walk(&mut c, Some([4.0, 0.0, 0.0]), false, 0.4), 0.0, "stepped back");
    }

    #[test]
    fn board_walls_keep_them_out() {
        let wall = Aabb { min: [2.0, 0.0, -9.0], max: [2.1, 3.0, 9.0] };
        let mut c = Creature::new(Kind::Crawler, false, [0.0; 3], -1, 1);
        for _ in 0..200 {
            c.step(1.0 / 30.0, Some([5.0, 0.0, 0.0]), false, 0.0, &floor, &[wall]);
        }
        assert!((1.0..2.0).contains(&c.body.pos[0]), "{:?}", c.body.pos);
    }

    #[test]
    fn a_hit_pushes_back_and_enough_hits_kill() {
        let mut c = Creature::new(Kind::Toad, false, [2.0, 0.0, 0.0], -1, 1);
        assert!(!c.hurt(10.0, [0.0; 3]));
        c.step(0.1, Some([0.0; 3]), false, 0.0, &floor, &[]);
        assert!(c.body.pos[0] > 2.3);
        assert!(!c.hurt(10.0, [0.0; 3]) && c.hurt(10.0, [0.0; 3]));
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
