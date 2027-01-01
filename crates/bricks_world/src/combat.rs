//! How creatures attack: every kind has moves of its own, all of them seen coming, and what they throw.

use crate::creatures::Kind;
use crate::physics::{PLAYER_HALF_WIDTH, PLAYER_HEIGHT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    /// A plain blow from close by.
    Strike,
    /// Golem: both arms on the ground, with a shock wave.
    Slam,
    /// Golem: a boulder.
    Hurl,
    /// Crawler: cowers, then flies at the player.
    Leap,
    /// Crab: two quick snaps, afterwards it is open.
    Pincers,
    /// Shade: turns to mist and comes out of it somewhere else.
    Ambush,
    /// Toad: mud that leaves puddles.
    Spit,
    /// Hooded guard: three lights.
    Cast,
}

/// Times are seconds since the move began.
pub struct Script {
    /// Begins this far from the player.
    pub range: [f32; 2],
    /// When it hits or throws something.
    pub lands: &'static [f32],
    pub seconds: f32,
    pub reach: f32,
    /// Share of the damage of the creature.
    pub harm: f32,
    pub throws: Option<Missile>,
}

/// The crawler is in the air for this time.
pub const FLIGHT: [f32; 2] = [0.76, 1.26];
/// The shade is only mist for this time, and comes out somewhere else in the middle of it.
pub const MIST: [f32; 2] = [0.5, 1.1];
/// The middle of the shock wave lies this far in front of the golem.
pub const SLAM_AHEAD: f32 = 1.15;

impl Move {
    pub fn script(self) -> Script {
        let script = |range, lands, seconds, reach, harm, throws| Script {
            range,
            lands,
            seconds,
            reach,
            harm,
            throws,
        };
        match self {
            Move::Strike => script([0.0, 1.5], &[0.6], 1.05, 1.9, 1.0, None),
            Move::Slam => script([0.0, 2.0], &[1.27], 2.7, 2.6, 1.0, None),
            Move::Hurl => script([5.0, 12.0], &[1.87], 3.1, 0.0, 0.8, Some(Missile::Rock)),
            Move::Leap => script([2.2, 4.5], &[FLIGHT[1]], 1.9, 1.25, 1.3, None),
            Move::Pincers => script([0.0, 1.7], &[0.45, 0.85], 2.2, 2.0, 0.9, None),
            Move::Ambush => script([2.2, 9.0], &[1.7], 2.7, 2.5, 1.0, None),
            Move::Spit => script([3.0, 8.0], &[1.35, 2.05, 2.45], 2.9, 0.0, 0.6, Some(Missile::Mud)),
            Move::Cast => script([3.5, 10.0], &[1.7, 2.0, 2.3], 3.3, 0.0, 0.5, Some(Missile::Bolt)),
        }
    }

    /// What this kind does from close by, and its special move, which takes a longer rest.
    pub fn of(kind: Kind) -> (Move, Option<Move>) {
        match kind {
            Kind::Toad => (Move::Strike, Some(Move::Spit)),
            Kind::Crawler => (Move::Strike, Some(Move::Leap)),
            Kind::Crab => (Move::Pincers, None),
            Kind::Shade => (Move::Strike, Some(Move::Ambush)),
            Kind::Golem => (Move::Slam, Some(Move::Hurl)),
            Kind::Hooded => (Move::Strike, Some(Move::Cast)),
            Kind::Spirit => (Move::Strike, None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Missile {
    Mud,
    Rock,
    Bolt,
}

impl Missile {
    pub const ALL: [Missile; 3] = [Missile::Mud, Missile::Rock, Missile::Bolt];

    pub fn radius(self) -> f32 {
        match self {
            Missile::Mud => 0.15,
            Missile::Rock => 0.3,
            Missile::Bolt => 0.1,
        }
    }

    /// Speed over the ground, and how fast it falls.
    fn flight(self) -> (f32, f32) {
        match self {
            Missile::Mud => (9.0, 12.0),
            Missile::Rock => (12.0, 14.0),
            Missile::Bolt => (10.0, 0.0),
        }
    }

    /// Where it leaves the creature: ahead and up.
    pub fn muzzle(self) -> [f32; 2] {
        match self {
            Missile::Mud => [0.5, 0.45],
            Missile::Rock => [0.6, 2.0],
            Missile::Bolt => [0.5, 1.8],
        }
    }
}

/// Something in the air on its way to where the player stood.
#[derive(Clone, Debug)]
pub struct Shot {
    pub what: Missile,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub damage: f32,
    age: f32,
}

/// Where a shot ended, and whether at the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub at: [f32; 3],
    pub hit: bool,
}

/// Whether nothing solid is between two points.
pub type Clear<'a> = dyn Fn([f32; 3], [f32; 3]) -> bool + 'a;

impl Shot {
    /// `feet` are those of the player.
    pub fn new(what: Missile, from: [f32; 3], feet: [f32; 3], damage: f32) -> Self {
        let (speed, fall) = what.flight();
        let [dx, dy, dz] = [feet[0] - from[0], feet[1] + 1.0 - from[1], feet[2] - from[2]];
        let time = (dx.hypot(dz) / speed).max(0.2);
        let vel = [dx / time, dy / time + 0.5 * fall * time, dz / time];
        Self { what, pos: from, vel, damage, age: 0.0 }
    }

    pub fn step(&mut self, dt: f32, prey: Option<[f32; 3]>, clear: &Clear) -> Option<Landed> {
        let (_, fall) = self.what.flight();
        self.age += dt;
        let speed = self.vel.iter().map(|v| v.abs()).fold(0.0, f32::max);
        let n = (speed * dt / 0.2).ceil().clamp(1.0, 32.0);
        for _ in 0..n as usize {
            let h = dt / n;
            let before = self.pos;
            self.pos = std::array::from_fn(|a| before[a] + self.vel[a] * h);
            self.vel[1] -= fall * h;
            let wide = PLAYER_HALF_WIDTH + self.what.radius() + 0.05;
            let hit = prey.is_some_and(|p| {
                (self.pos[0] - p[0]).hypot(self.pos[2] - p[2]) < wide
                    && (p[1] - 0.1..p[1] + PLAYER_HEIGHT + 0.1).contains(&self.pos[1])
            });
            if hit || !clear(before, self.pos) || self.age > 5.0 {
                return Some(Landed { at: before, hit });
            }
        }
        None
    }
}

/// Mud on the ground slows down whoever stands in it.
pub const PUDDLE_SECONDS: f32 = 7.0;
pub const PUDDLE_RADIUS: f32 = 0.9;
pub const PUDDLE_FACTOR: f32 = 0.45;

/// At most this many attack at the same time; the others circle around the player.
pub const ATTACKERS: usize = 2;

/// How fast creatures move through their attacks: slower in the first world below, where they are learned.
pub fn pace(world: i32) -> f32 {
    (0.9 + 0.1 * (-world - 1) as f32).clamp(0.9, 1.3)
}

/// Rest between two special moves.
pub fn special_rest(world: i32) -> f32 {
    (7.0 + world as f32).clamp(3.0, 6.0)
}

/// How many come together; `r` is random (0..1).
pub fn pack(world: i32, kind: Kind, r: f32) -> usize {
    if !matches!(kind, Kind::Toad | Kind::Crawler | Kind::Crab) {
        return 1;
    }
    let likely = (0.3 + 0.1 * (-world - 1) as f32).min(0.6);
    1 + (r < likely) as usize + (r < likely * 0.4) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_attack_can_be_seen_coming() {
        for kind in Kind::ALL {
            let (near, special) = Move::of(kind);
            for m in [Some(near), special].into_iter().flatten() {
                let s = m.script();
                assert!(s.lands[0] >= 0.45 && s.lands.is_sorted(), "{m:?}");
                assert!(s.lands.last().unwrap() + 0.4 < s.seconds, "{m:?} leaves a gap to hit back");
            }
        }
        assert!(pace(-1) < pace(-2) && special_rest(-1) > special_rest(-3));
    }

    #[test]
    fn shots_hit_who_stands_still_and_miss_who_steps_aside() {
        for what in Missile::ALL {
            for far in [4.0, 11.0] {
                let ground = |_: [f32; 3], to: [f32; 3]| to[1] > 0.0;
                let fly = |player: [f32; 3]| {
                    let mut shot = Shot::new(what, [0.0, 1.5, 0.0], [far, 0.0, 0.0], 5.0);
                    (0..400).find_map(|_| shot.step(1.0 / 60.0, Some(player), &ground)).unwrap()
                };
                assert!(fly([far, 0.0, 0.0]).hit, "{what:?} over {far} m");
                assert!(!fly([far, 0.0, 1.5]).hit);
                let wall = |_: [f32; 3], to: [f32; 3]| to[0] < 2.0;
                let mut shot = Shot::new(what, [0.0, 1.5, 0.0], [far, 0.0, 0.0], 5.0);
                let end = (0..400).find_map(|_| shot.step(1.0 / 20.0, Some([far, 0.0, 0.0]), &wall)).unwrap();
                assert!(!end.hit && end.at[0] < 2.0, "a wall stops it");
            }
        }
    }

    #[test]
    fn groups_get_more_common_below() {
        let mean = |world| (0..100).map(|i| pack(world, Kind::Toad, i as f32 / 100.0)).sum::<usize>();
        assert!(mean(-1) > 120 && mean(-1) < 150 && mean(-4) > mean(-1));
        assert_eq!(pack(-4, Kind::Golem, 0.0), 1);
    }
}
