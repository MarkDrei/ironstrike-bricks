//! Creatures of the worlds below home. The worlds above stay peaceful (user decision 2026-12-28).

use crate::noise::hash2;
use crate::physics::{Body, MoveInput};
use crate::{Block, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Hops around, harmless enough for the first fight.
    Slime,
    /// Glides through the night and shuns light.
    Shade,
    /// Slow and strong, from the second world down.
    Golem,
}

pub struct Traits {
    pub name: &'static str,
    pub life: f32,
    pub damage: f32,
    speed: f32,
    /// Notices the player within this many metres.
    sight: f32,
    /// Half width and height for being hit.
    pub half: f32,
    pub height: f32,
    pub drop: Option<(Item, u32)>,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Slime, Kind::Shade, Kind::Golem];

    pub fn traits(self) -> Traits {
        match self {
            Kind::Slime => Traits {
                name: "Schleim",
                life: 30.0,
                damage: 7.0,
                speed: 3.0,
                sight: 9.0,
                half: 0.45,
                height: 0.75,
                drop: Some((Item::Slime, 1)),
            },
            Kind::Shade => Traits {
                name: "Schatten",
                life: 45.0,
                damage: 12.0,
                speed: 3.4,
                sight: 16.0,
                half: 0.4,
                height: 1.8,
                drop: None,
            },
            Kind::Golem => Traits {
                name: "Steinling",
                life: 110.0,
                damage: 22.0,
                speed: 1.9,
                sight: 12.0,
                half: 0.6,
                height: 1.9,
                drop: Some((Item::Block(Block::Granite), 3)),
            },
        }
    }
}

/// Which creature appears in this world, if any; `r` is random (0..1).
pub fn pick(world: i32, night: bool, r: f32) -> Option<Kind> {
    match world {
        0.. => None,
        ..=-2 if r > 0.75 => Some(Kind::Golem),
        _ if night && r > 0.4 => Some(Kind::Shade),
        _ => Some(Kind::Slime),
    }
}

/// How many may be around the player at once.
pub fn limit(world: i32, night: bool) -> usize {
    match world {
        0.. => 0,
        _ => 3 + 3 * night as usize + (-world - 1).min(4) as usize,
    }
}

const ATTACK_REACH: f32 = 1.5;
const ATTACK_SECONDS: f32 = 1.4;
const STAGGER_SECONDS: f32 = 0.3;
const HOP_SECONDS: f32 = 1.1;

#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: Kind,
    pub body: Body,
    pub yaw: f32,
    pub life: f32,
    pub max_life: f32,
    /// Seconds until the next attack.
    rest: f32,
    /// Pushed back by a hit for this long.
    pub stagger: f32,
    push: [f32; 2],
    age: f32,
    hop: f32,
    seed: u64,
}

impl Creature {
    pub fn new(kind: Kind, pos: [f32; 3], world: i32, seed: u64) -> Self {
        // Deeper worlds have tougher creatures.
        let life = kind.traits().life * (1.0 + 0.3 * (-world - 1).max(0) as f32);
        Self {
            kind,
            body: Body::new(pos),
            yaw: 0.0,
            life,
            max_life: life,
            rest: 0.8,
            stagger: 0.0,
            push: [0.0; 2],
            age: 0.0,
            hop: 0.0,
            seed,
        }
    }

    /// Move for `dt` seconds. `prey` are the player's feet if they can be hunted, `lit` tells whether
    /// a fire or torch is close. Returns the damage done to the player.
    pub fn step(
        &mut self,
        dt: f32,
        prey: Option<[f32; 3]>,
        lit: bool,
        water_depth: f32,
        solid: &impl Fn(i32, i32, i32) -> bool,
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
                // Stroll, with a new direction every few seconds.
                let turn = hash2(self.seed, (self.age / 3.0) as i32, 0) * 6.3;
                speed *= 0.35;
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
        if self.kind == Kind::Slime {
            // Only moves by hopping.
            self.hop += dt;
            if self.body.on_ground {
                jump = self.hop > HOP_SECONDS;
                wish = if jump { wish } else { [0.0; 2] };
            }
            if jump {
                self.hop = 0.0;
            }
        }
        if self.stagger > 0.0 {
            wish = self.push;
        }
        self.body.step(MoveInput { wish, jump, water_depth, dive: false }, dt, solid);

        let near = seen.is_some_and(|d| d[0].hypot(d[2]) < ATTACK_REACH && d[1].abs() < 1.7);
        if near && !afraid && self.rest == 0.0 && self.stagger == 0.0 {
            self.rest = ATTACK_SECONDS;
            return t.damage;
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
        let (low, high) = ([x - t.half, y, z - t.half], [x + t.half, y + t.height, z + t.half]);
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
        (0..(seconds * 30.0) as usize).map(|_| c.step(1.0 / 30.0, prey, lit, 0.0, &floor)).sum()
    }

    #[test]
    fn worlds_above_are_peaceful() {
        for r in [0.0, 0.5, 0.99] {
            assert!(pick(0, true, r).is_none() && pick(3, true, r).is_none());
            assert_eq!(pick(-1, false, r), Some(Kind::Slime));
        }
        assert_eq!(limit(1, true), 0);
        assert!(limit(-1, false) < limit(-1, true) && limit(-1, true) < limit(-3, true));
        assert_eq!(pick(-2, false, 0.9), Some(Kind::Golem));
    }

    #[test]
    fn hunters_come_close_and_hit_again_and_again() {
        for kind in Kind::ALL {
            let mut c = Creature::new(kind, [0.0, 0.0, 0.0], -1, 1);
            let done = walk(&mut c, Some([6.0, 0.0, 0.0]), false, 9.0);
            assert!((c.body.pos[0] - 6.0).abs() < 1.6, "{kind:?} at {:?}", c.body.pos);
            assert!(done >= 2.0 * kind.traits().damage, "{kind:?} did {done}");
        }
    }

    #[test]
    fn far_away_or_without_prey_nothing_happens() {
        let mut c = Creature::new(Kind::Golem, [0.0; 3], -2, 3);
        assert_eq!(walk(&mut c, Some([60.0, 0.0, 0.0]), false, 5.0), 0.0);
        assert_eq!(walk(&mut c, None, false, 5.0), 0.0);
    }

    #[test]
    fn shades_shun_the_light() {
        let mut c = Creature::new(Kind::Shade, [2.0, 0.0, 0.0], -1, 1);
        assert_eq!(walk(&mut c, Some([0.0; 3]), true, 3.0), 0.0);
        assert!(c.body.pos[0] > 8.0);
    }

    #[test]
    fn a_hit_pushes_back_and_enough_hits_kill() {
        let mut c = Creature::new(Kind::Slime, [2.0, 0.0, 0.0], -1, 1);
        assert!(!c.hurt(10.0, [0.0; 3]));
        c.step(0.1, Some([0.0; 3]), false, 0.0, &floor);
        assert!(c.body.pos[0] > 2.3);
        assert!(!c.hurt(10.0, [0.0; 3]) && c.hurt(10.0, [0.0; 3]));
        assert!(Creature::new(Kind::Slime, [0.0; 3], -4, 1).life > c.max_life);
    }

    #[test]
    fn rays_find_the_body() {
        let c = Creature::new(Kind::Golem, [5.0, 0.0, 0.0], -2, 1);
        let d = c.hit_by([0.0, 1.6, 0.0], [1.0, 0.0, 0.0]).unwrap();
        assert!((d - 4.4).abs() < 1e-3);
        assert!(c.hit_by([0.0, 1.6, 0.0], [-1.0, 0.0, 0.0]).is_none());
        assert!(c.hit_by([0.0, 2.5, 0.0], [1.0, 0.0, 0.0]).is_none());
    }
}
