//! Friendly animals of all worlds, most of them above. Nobody can hurt them (user decision 2026-12-29).

use crate::generate::Biome;
use crate::noise::hash2;
use crate::parts::Aabb;
use crate::physics::{Body, MoveInput, WALK_SPEED};
use crate::showcase::SHOWCASE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Stag,
    Doe,
    Fawn,
    Reindeer,
    Hare,
    SnowHare,
    Fox,
    Fennec,
    Hedgehog,
    Squirrel,
    Duck,
    Penguin,
}

use Species::*;

pub struct Traits {
    /// Word for the console, also the file of the model.
    pub id: &'static str,
    pub name: &'static str,
    /// Strolling and running away, in m/s.
    pace: f32,
    run: f32,
    /// Runs away when the player walks up to it this close; sooner from a runner, never from
    /// someone who stands still. 0 = trusts everyone.
    shy: f32,
}

impl Species {
    pub const ALL: [Species; 12] =
        [Stag, Doe, Fawn, Reindeer, Hare, SnowHare, Fox, Fennec, Hedgehog, Squirrel, Duck, Penguin];

    pub fn traits(self) -> Traits {
        let t = |id, name, pace, run, shy| Traits { id, name, pace, run, shy };
        match self {
            Stag => t("stag", "Hirsch", 1.1, 8.0, 7.0),
            Doe => t("doe", "Reh", 1.1, 8.0, 7.0),
            Fawn => t("fawn", "Kitz", 1.0, 7.5, 7.0),
            Reindeer => t("reindeer", "Rentier", 1.0, 7.5, 5.0),
            Hare => t("hare", "Hase", 1.3, 7.5, 5.0),
            SnowHare => t("snow_hare", "Schneehase", 1.3, 7.5, 5.0),
            Fox => t("fox", "Fuchs", 1.2, 7.0, 6.0),
            Fennec => t("fennec", "Wüstenfuchs", 1.2, 7.0, 4.0),
            Hedgehog => t("hedgehog", "Igel", 0.35, 0.35, 0.0),
            Squirrel => t("squirrel", "Eichhörnchen", 1.2, 6.0, 4.0),
            Duck => t("duck", "Ente", 0.5, 2.5, 2.5),
            Penguin => t("penguin", "Pinguin", 0.5, 0.5, 0.0),
        }
    }

    pub fn swims(self) -> bool {
        self == Duck
    }
}

/// Who lives together in this place, from random numbers (0..1); `shore` is the distance to the water,
/// negative on it. The worlds below have few animals.
pub fn group(world: i32, biome: Biome, shore: f32, [here, who, size]: [f32; 3]) -> Vec<Species> {
    if world == SHOWCASE || here > if world < 0 { 0.12 } else { 0.4 } {
        return vec![];
    }
    let some = |s: Species, from: usize, to: usize| vec![s; from + (size * (to + 1 - from) as f32) as usize];
    let deer = || {
        let mut herd = some(Doe, 1, 3);
        herd.extend([Fawn, Stag].into_iter().take((size * 7.0) as usize % 3));
        herd
    };
    match biome {
        // Not far out, where nobody sees them.
        Biome::River if shore > -14.0 => some(Duck, 2, 4),
        Biome::River => vec![],
        Biome::Snow | Biome::Ice if shore < 30.0 => some(Penguin, 3, 5),
        Biome::Ice => some(Penguin, 2, 4),
        Biome::Snow if who < 0.5 => some(Reindeer, 2, 4),
        Biome::Snow => some(SnowHare, 1, 3),
        Biome::Desert | Biome::Ash => some(Fennec, 1, 2),
        Biome::Mountains if who < 0.5 => some(Stag, 1, 2),
        Biome::Mountains => some(Hare, 1, 2),
        Biome::Forest if who < 0.4 => deer(),
        Biome::Forest if who < 0.55 => some(Fox, 1, 1),
        Biome::Forest if who < 0.8 => some(Squirrel, 1, 2),
        Biome::Steppe if who < 0.35 => deer(),
        Biome::Steppe if who < 0.85 => some(Hare, 1, 4),
        Biome::Gloomwood if who < 0.5 => some(Hare, 1, 1),
        _ => some(Hedgehog, 1, 1),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    /// Stands and looks around.
    Rest,
    /// Head down to the ground.
    Graze,
    Stroll,
    Flee,
}

/// Strolls this far from its place.
const ROAM: f32 = 6.0;
const PART_SECONDS: f32 = 3.5;
const FLEE_SECONDS: f32 = 3.0;
/// Looks at the player from this close.
const WATCH: f32 = 7.0;
/// Never goes where it is further down than this.
const DROP: i32 = 3;

#[derive(Clone, Debug)]
pub struct Animal {
    pub species: Species,
    pub body: Body,
    pub yaw: f32,
    pub doing: Doing,
    /// On the water.
    pub afloat: bool,
    /// Where the player is, when it looks there (direction like `yaw`).
    pub watch: Option<f32>,
    /// Its place; a new one after running away.
    home: [f32; 2],
    fear: f32,
    age: f32,
    seed: u64,
}

impl Animal {
    pub fn new(species: Species, pos: [f32; 3], seed: u64) -> Self {
        let start = |salt| hash2(seed, salt, 7);
        Self {
            species,
            body: Body::new(pos),
            yaw: start(1) * std::f32::consts::TAU,
            doing: Doing::Rest,
            afloat: false,
            watch: None,
            home: [pos[0], pos[2]],
            fear: 0.0,
            age: start(2) * 100.0,
            seed,
        }
    }

    /// Runs away for a while. True if it was calm before.
    pub fn scare(&mut self) -> bool {
        let calm = self.fear == 0.0;
        if self.species.traits().shy > 0.0 {
            self.fear = FLEE_SECONDS;
        }
        calm
    }

    /// Move for `dt` seconds. `player` is where the player is and how fast. Returns true when it takes fright.
    pub fn step(
        &mut self,
        dt: f32,
        player: Option<([f32; 3], f32)>,
        water: &impl Fn(i32, i32, i32) -> bool,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) -> bool {
        let t = self.species.traits();
        let [x, y, z] = self.body.pos;
        self.age += dt;
        self.fear = (self.fear - dt).max(0.0);
        let to = player.map(|([px, py, pz], v)| ([px - x, pz - z], (py - y).abs(), v));
        let near = |reach: f32| to.filter(|&([dx, dz], up, _)| dx.hypot(dz) < reach && up < 8.0);
        let mut frightened = false;
        if let Some((.., v)) = to
            && near(t.shy * (v / WALK_SPEED).min(1.8)).is_some()
        {
            frightened = self.scare();
        }

        let part = (self.age / PART_SECONDS) as i32;
        let r = |salt| hash2(self.seed, part, salt);
        let back = [self.home[0] - x, self.home[1] - z];
        let (way, speed) = if self.fear > 0.0 {
            self.home = [x, z];
            self.doing = Doing::Flee;
            (to.map_or([1.0, 0.0], |([dx, dz], ..)| [-dx, -dz]), t.run)
        } else if r(1) < 0.4 {
            self.doing = Doing::Stroll;
            let turn = r(2) * std::f32::consts::TAU;
            (if back[0].hypot(back[1]) > ROAM { back } else { [turn.sin(), turn.cos()] }, t.pace)
        } else {
            self.doing = if r(1) < 0.75 { Doing::Graze } else { Doing::Rest };
            ([0.0; 2], 0.0)
        };
        self.watch = near(WATCH).filter(|_| self.fear == 0.0).map(|([dx, dz], ..)| (-dx).atan2(-dz));

        // Water carries those that swim; the others never go there.
        let ground = |x: i32, y: i32, z: i32| solid(x, y, z) || water(x, y, z);
        let ahead = |[dx, dz]: [f32; 2], far: f32| {
            [(x + dx * far).floor(), (y + 0.1).floor(), (z + dz * far).floor()].map(|v| v as i32)
        };
        let fits = |way: [f32; 2]| {
            [0.7, 1.4].into_iter().all(|far| {
                let [cx, cy, cz] = ahead(way, far);
                // One block up is a jump, more is a wall.
                let up = solid(cx, cy, cz) as i32;
                let open = !solid(cx, cy + up, cz) && !solid(cx, cy + up + 1, cz);
                let floor = (0..=DROP).map(|d| cy + up - 1 - d).find(|&y| ground(cx, y, cz));
                open && floor.is_some_and(|y| self.species.swims() || !water(cx, y, cz))
            })
        };
        let mut wish = [0.0; 2];
        let far = way[0].hypot(way[1]);
        if far > 0.01 {
            let [dx, dz] = way.map(|v| v / far);
            // The nearest direction that is free.
            let turned = [0.0f32, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, 2.6, -2.6].map(|a| {
                let (s, c) = a.sin_cos();
                [dx * c - dz * s, dx * s + dz * c]
            });
            if let Some([dx, dz]) = turned.into_iter().find(|&w| fits(w)) {
                wish = [dx * speed, dz * speed];
                self.yaw = (-dx).atan2(-dz);
            } else if self.doing == Doing::Stroll {
                self.doing = Doing::Rest;
            }
        }
        let jump = self.body.blocked && wish != [0.0; 2];
        if jump && self.fear == 0.0 {
            // A fence or another thing that is no block: something else next.
            let [cx, cy, cz] = ahead([wish[0] / speed, wish[1] / speed], 0.7);
            if !solid(cx, cy, cz) && self.body.on_ground {
                self.age += PART_SECONDS;
            }
        }
        self.body.step_among(MoveInput { wish, jump, ..Default::default() }, dt, &ground, boxes);
        let [x, y, z] = self.body.pos.map(|v| v.floor() as i32);
        self.afloat = water(x, y - 1, z);
        frightened
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat land; a river begins at x = 10.
    fn river(x: i32, y: i32, _: i32) -> bool {
        x >= 10 && y == -1
    }

    fn land(x: i32, y: i32, _: i32) -> bool {
        y < if x >= 10 { -1 } else { 0 }
    }

    fn live(a: &mut Animal, player: Option<([f32; 3], f32)>, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            a.step(1.0 / 30.0, player, &river, &land, &[]);
        }
    }

    #[test]
    fn every_biome_has_its_animals() {
        let mut seen = vec![];
        for biome in [
            Biome::River,
            Biome::Steppe,
            Biome::Forest,
            Biome::Mountains,
            Biome::Snow,
            Biome::Desert,
            Biome::Ice,
            Biome::Ash,
            Biome::Gloomwood,
            Biome::Mire,
        ] {
            for i in 0..400 {
                let r = [i % 20, i / 20, i * 7 % 20].map(|v| v as f32 / 20.0);
                let shore = if biome == Biome::River { -5.0 } else { 50.0 };
                let all = group(1, biome, shore, [0.0, r[1], r[0]]);
                assert!((1..=5).contains(&all.len()), "{biome:?}: {all:?}");
                assert!(all.iter().all(|s| s.swims() == (biome == Biome::River)));
                assert!(group(-1, biome, shore, [0.2, r[1], r[0]]).is_empty(), "fewer below");
                seen.extend(all);
            }
        }
        assert!(Species::ALL.iter().all(|s| seen.contains(s)));
        assert!(group(SHOWCASE, Biome::Forest, 99.0, [0.0; 3]).is_empty());
    }

    #[test]
    fn they_stroll_about_their_place_and_never_into_the_water() {
        for species in Species::ALL {
            let mut a = Animal::new(species, [if species.swims() { 14.5 } else { 7.5 }, 0.0, 0.5], 5);
            let start = a.body.pos;
            let (mut done, mut furthest) = (vec![], 0.0f32);
            for _ in 0..240 {
                live(&mut a, None, 0.5);
                let [x, y, z] = a.body.pos;
                assert!(species.swims() || !a.afloat, "{species:?} at {x}");
                assert!(y.abs() < 0.1, "{species:?} at height {y}");
                furthest = furthest.max((x - start[0]).hypot(z - start[2]));
                done.push(a.doing);
            }
            assert!((0.5..13.0).contains(&furthest), "{species:?} went {furthest} m");
            assert!([Doing::Rest, Doing::Graze, Doing::Stroll].iter().all(|d| done.contains(d)));
        }
    }

    #[test]
    fn shy_ones_run_from_someone_fast_but_not_from_someone_still() {
        let mut hare = Animal::new(Species::Hare, [0.0; 3], 1);
        let near = [3.0, 0.0, 0.0];
        live(&mut hare, Some((near, 0.0)), 5.0);
        assert!(hare.doing != Doing::Flee && hare.watch.is_some());
        hare = Animal::new(Species::Hare, [0.0; 3], 1);
        assert!(hare.step(0.03, Some((near, WALK_SPEED)), &river, &land, &[]), "takes fright");
        live(&mut hare, Some((near, WALK_SPEED)), 2.0);
        assert!(hare.body.pos[0] < -4.0, "{:?}", hare.body.pos);
        // Afterwards it stays where it got to.
        live(&mut hare, None, 20.0);
        assert!(hare.doing != Doing::Flee && hare.body.pos[0] < -3.0);
        let mut hedgehog = Animal::new(Species::Hedgehog, [0.0; 3], 1);
        live(&mut hedgehog, Some(([0.5, 0.0, 0.0], 9.0)), 3.0);
        assert!(hedgehog.doing != Doing::Flee);
    }

    #[test]
    fn fleeing_ones_turn_at_the_water_and_jump_up_steps() {
        let mut doe = Animal::new(Species::Doe, [8.0, 0.0, 0.0], 1);
        live(&mut doe, Some(([5.0, 0.0, 0.0], WALK_SPEED)), 2.0);
        assert!(!doe.afloat && doe.body.pos[2].abs() > 4.0, "{:?}", doe.body.pos);
        let step = |x: i32, y: i32, _: i32| y < (x <= -3) as i32;
        let mut doe = Animal::new(Species::Doe, [0.0; 3], 1);
        for _ in 0..60 {
            doe.step(1.0 / 30.0, Some(([3.0, 0.0, 0.0], WALK_SPEED)), &|_, _, _| false, &step, &[]);
        }
        assert!(doe.body.pos[0] < -4.0 && doe.body.pos[1] >= 1.0, "{:?}", doe.body.pos);
    }
}
