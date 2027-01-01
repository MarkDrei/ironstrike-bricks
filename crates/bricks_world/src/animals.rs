//! Friendly animals of all worlds, most of them above. Nobody can hurt them (user decision 2026-12-29), except the lean
//! game below home (2027-01-01, `hunt.rs`).

use crate::Item;
use crate::generate::Biome;
use crate::noise::hash2;
use crate::parts::Aabb;
use crate::physics::{Body, MoveInput, WALK_SPEED};
use crate::showcase::SHOWCASE;
use crate::sound::Sound;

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
    // Of the lands above home.
    RedPanda,
    Peacock,
    Sheep,
    Bear,
    Owl,
    Ibex,
    Turtle,
    Flamingo,
    // Game of the worlds below.
    GauntHare,
    GauntStag,
    Boar,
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
    pub const ALL: [Species; 23] = [
        Stag, Doe, Fawn, Reindeer, Hare, SnowHare, Fox, Fennec, Hedgehog, Squirrel, Duck, Penguin, RedPanda,
        Peacock, Sheep, Bear, Owl, Ibex, Turtle, Flamingo, GauntHare, GauntStag, Boar,
    ];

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
            RedPanda => t("red_panda", "Roter Panda", 0.8, 4.0, 3.0),
            Peacock => t("peacock", "Pfau", 0.6, 2.0, 0.0),
            Sheep => t("sheep", "Schaf", 0.8, 4.5, 3.0),
            Bear => t("bear", "Bär", 1.0, 1.0, 0.0),
            Owl => t("owl", "Eule", 0.35, 0.35, 0.0),
            Ibex => t("ibex", "Steinbock", 1.1, 7.5, 5.0),
            Turtle => t("turtle", "Schildkröte", 0.25, 0.25, 0.0),
            Flamingo => t("flamingo", "Flamingo", 0.6, 3.0, 3.0),
            GauntHare => t("gaunt_hare", "Dürrer Hase", 1.3, 8.0, 6.0),
            GauntStag => t("gaunt_stag", "Dürrer Hirsch", 1.1, 8.5, 7.5),
            Boar => t("mire_boar", "Moorschwein", 0.8, 8.5, 0.0),
        }
    }

    /// Half width and height for being pointed at.
    pub fn size(self) -> [f32; 2] {
        match self {
            Stag | Doe | Reindeer | GauntStag => [0.55, 1.6],
            Boar => [0.55, 1.1],
            Bear => [0.65, 1.3],
            Peacock | Ibex => [0.5, 1.3],
            Flamingo => [0.35, 1.5],
            Fawn | Fox | Sheep => [0.4, 0.9],
            Penguin => [0.3, 0.65],
            _ => [0.3, 0.5],
        }
    }

    /// Its voice, how high and how loud.
    pub fn voice(self) -> (Sound, f32, f32) {
        match self {
            Stag => (Sound::Bell, 1.0, 0.8),
            Reindeer => (Sound::Bell, 1.35, 0.6),
            Doe => (Sound::Bleat, 0.85, 0.7),
            Fawn => (Sound::Bleat, 1.3, 0.6),
            Hare => (Sound::Squeak, 1.0, 0.5),
            SnowHare => (Sound::Squeak, 1.1, 0.5),
            Fox => (Sound::Yap, 1.0, 0.7),
            Fennec => (Sound::Yap, 1.5, 0.6),
            Hedgehog => (Sound::Snuffle, 1.0, 0.6),
            Squirrel => (Sound::Chatter, 1.0, 0.6),
            Duck => (Sound::Quack, 1.0, 0.7),
            Penguin => (Sound::Honk, 1.0, 0.7),
            RedPanda => (Sound::Squeak, 0.7, 0.5),
            Peacock => (Sound::Honk, 1.7, 0.6),
            Sheep => (Sound::Bleat, 0.7, 0.7),
            Bear => (Sound::Snuffle, 0.45, 0.9),
            Owl => (Sound::Owl, 1.0, 0.7),
            Ibex => (Sound::Bleat, 0.55, 0.7),
            Turtle => (Sound::Snuffle, 0.8, 0.4),
            Flamingo => (Sound::Honk, 1.35, 0.5),
            GauntHare => (Sound::Squeak, 0.8, 0.5),
            GauntStag => (Sound::Bell, 0.75, 0.8),
            Boar => (Sound::Snuffle, 0.6, 1.0),
        }
    }

    /// What can be hunted: its life, and the meat it gives.
    pub fn game(self) -> Option<(f32, Item, u32)> {
        match self {
            GauntHare => Some((12.0, Item::RawHare, 1)),
            GauntStag => Some((60.0, Item::RawVenison, 2)),
            Boar => Some((150.0, Item::RawBoar, 2)),
            _ => None,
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
    // Game is rare (user decision 2027-01-01).
    let (prey, rare) = match world {
        -1 => (GauntHare, 0.05),
        -2 => (GauntStag, 0.035),
        _ => (Boar, 0.05),
    };
    if world < 0 && biome != Biome::River && here < rare {
        return vec![prey];
    }
    let some = |s: Species, from: usize, to: usize| vec![s; from + (size * (to + 1 - from) as f32) as usize];
    let deer = || {
        let mut herd = some(Doe, 1, 3);
        herd.extend([Fawn, Stag].into_iter().take((size * 7.0) as usize % 3));
        herd
    };
    let all = match biome {
        // Not far out, where nobody sees them.
        Biome::River if shore > -14.0 => some(Duck, 2, 4),
        Biome::River => vec![],
        Biome::Snow | Biome::Ice if shore < 30.0 => some(Penguin, 3, 5),
        Biome::Ice => some(Penguin, 2, 4),
        Biome::Snow if who < 0.5 => some(Reindeer, 2, 4),
        Biome::Snow => some(SnowHare, 1, 3),
        Biome::Desert => some(Fennec, 1, 2),
        Biome::Mountains if who < 0.5 => some(Stag, 1, 2),
        Biome::Mountains => some(Hare, 1, 2),
        Biome::Lowland | Biome::Forest if who < 0.4 => deer(),
        Biome::Lowland | Biome::Forest if who < 0.55 => some(Fox, 1, 1),
        Biome::Lowland | Biome::Forest if who < 0.8 => some(Squirrel, 1, 2),
        Biome::Steppe if who < 0.35 => deer(),
        Biome::Steppe if who < 0.85 => some(Hare, 1, 4),
        Biome::Cherry if who < 0.6 => some(RedPanda, 1, 2),
        Biome::Cherry => some(Peacock, 1, 2),
        Biome::Lavender => some(Sheep, 3, 5),
        Biome::Giants if who < 0.35 => some(Bear, 1, 2),
        Biome::Giants if who < 0.7 => some(Owl, 1, 1),
        Biome::Giants => deer(),
        Biome::Crystal => some(Ibex, 2, 4),
        Biome::Lagoon if who < 0.4 => some(Turtle, 1, 3),
        Biome::Lagoon => some(Flamingo, 3, 5),
        _ => some(Hedgehog, 1, 1),
    };
    // Below these are only there as game.
    let gone = |s: &Species| matches!(s, Stag | Doe | Fawn | Reindeer | Hare | SnowHare);
    if world < 0 && all.iter().any(gone) { some(Hedgehog, 1, 1) } else { all }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    /// Stands and looks around.
    Rest,
    /// Head down to the ground.
    Graze,
    Stroll,
    /// To the player, for berries or as a friend.
    Come,
    Flee,
    /// Paws the ground before it charges.
    Paw,
    Charge,
}

/// A boar that was hurt paws the ground, charges straight ahead and gets its breath back, again and again.
const PAW_SECONDS: f32 = 1.0;
const CHARGE_SECONDS: f32 = 1.3;
const BREATH_SECONDS: f32 = 1.6;
/// Calms down when the player is further away than this.
const GRUDGE: f32 = 24.0;
/// Of its tusks; they reach this far.
pub const TUSKS: f32 = 24.0;
const TUSK_REACH: f32 = 1.35;
/// A blow that it does not see coming counts this many times.
const SURPRISE: f32 = 3.0;

/// Strolls this far from its place.
const ROAM: f32 = 6.0;
const PART_SECONDS: f32 = 3.5;
const FLEE_SECONDS: f32 = 3.0;
/// Looks at the player from this close.
const WATCH: f32 = 7.0;
/// Berries in the hand are noticed from here.
const LURE: f32 = 10.0;
/// One that knows the way waits until the player is this close.
const LEADS: f32 = 18.0;
/// A fed animal comes along for this long.
const FOLLOW_SECONDS: f32 = 120.0;
const CHEW_SECONDS: f32 = 2.5;
/// Never goes where it is further down than this.
const DROP: i32 = 3;

/// The player, as an animal sees them.
#[derive(Clone, Copy)]
pub struct Someone {
    pub pos: [f32; 3],
    /// In m/s.
    pub speed: f32,
    /// Holds berries in the hand.
    pub berries: bool,
}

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
    /// Makes its voice heard in this step.
    pub calls: bool,
    /// Was fed: never runs from the player again.
    pub tame: bool,
    /// Comes along with the player for this long.
    follow: f32,
    /// Away from others that stand too close, in m/s.
    pub shove: [f32; 2],
    /// Hops there when it is calm, as long as the player comes along (`korbin.rs`).
    pub leads: Option<[f32; 2]>,
    chew: f32,
    /// Seconds until the next call.
    silent: f32,
    /// Its place; a new one after running away.
    home: [f32; 2],
    fear: f32,
    life: f32,
    /// Seconds since a hurt boar began to paw the ground, and where it charges to.
    fury: Option<(f32, [f32; 2])>,
    /// Its tusks hit the player in this step.
    pub rams: bool,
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
            calls: false,
            tame: false,
            follow: 0.0,
            shove: [0.0; 2],
            leads: None,
            chew: 0.0,
            silent: 3.0 + start(3) * 25.0,
            home: [pos[0], pos[2]],
            fear: 0.0,
            life: species.game().map_or(0.0, |g| g.0),
            fury: None,
            rams: false,
            age: start(2) * 100.0,
            seed,
        }
    }

    /// Runs away for a while. True if it was calm before.
    pub fn scare(&mut self) -> bool {
        let shy = self.species.traits().shy > 0.0 && !self.tame;
        let calm = self.fear == 0.0;
        if shy {
            self.fear = FLEE_SECONDS;
        }
        shy && calm
    }

    /// Game that is no friend.
    pub fn is_prey(&self) -> bool {
        self.species.game().is_some() && !self.tame
    }

    /// Angry at the player.
    pub fn is_furious(&self) -> bool {
        self.fury.is_some()
    }

    /// A blow; true if it was the last one. Three times as hard while it has noticed nothing.
    pub fn hurt(&mut self, damage: f32) -> bool {
        let calm = self.fear == 0.0 && self.fury.is_none();
        self.life -= damage * if calm { SURPRISE } else { 1.0 };
        if self.species == Boar {
            self.fury = self.fury.or(Some((0.0, [0.0, 1.0])));
        }
        self.scare();
        self.life <= 0.0
    }

    /// Gets a berry: trusts the player from now on and comes along for a while.
    pub fn feed(&mut self) {
        self.tame = true;
        self.fear = 0.0;
        self.follow = FOLLOW_SECONDS;
        self.chew = CHEW_SECONDS;
    }

    /// Distance at which a ray (normalised direction) meets this animal.
    pub fn hit_by(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        let ([x, y, z], [half, height]) = (self.body.pos, self.species.size());
        Aabb::new([x - half, y - 0.1, z - half], [x + half, y + height, z + half])
            .hit(origin, dir)
            .map(|h| h.0)
    }

    /// Move for `dt` seconds. Returns true when it takes fright.
    pub fn step(
        &mut self,
        dt: f32,
        player: Option<Someone>,
        water: &impl Fn(i32, i32, i32) -> bool,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) -> bool {
        let t = self.species.traits();
        let [x, y, z] = self.body.pos;
        self.age += dt;
        self.fear = (self.fear - dt).max(0.0);
        self.follow = (self.follow - dt).max(0.0);
        self.chew = (self.chew - dt).max(0.0);
        let to = player.map(|p| ([p.pos[0] - x, p.pos[2] - z], (p.pos[1] - y).abs(), p));
        let near = |reach: f32| to.filter(|&([dx, dz], up, _)| dx.hypot(dz) < reach && up < 8.0);
        let mut frightened = false;
        if let Some((.., p)) = to
            && near(t.shy * (p.speed / WALK_SPEED).min(1.8)).is_some()
            // Someone with berries may walk, but not run.
            && !(p.berries && self.species.game().is_none() && p.speed < WALK_SPEED * 1.25)
        {
            frightened = self.scare();
        }
        self.silent -= dt;
        self.calls = self.silent <= 0.0 || frightened;
        if self.calls {
            self.silent = 12.0 + 30.0 * hash2(self.seed, (self.age * 10.0) as i32, 3);
        }
        // Berries draw everyone, a friend comes along from everywhere.
        let berries = self.species.game().is_none();
        let wanted = near(LURE).filter(|(.., p)| p.berries && berries).or(to.filter(|_| self.follow > 0.0));
        let close = if self.doing == Doing::Come { 1.7 } else { 2.6 };
        let wanted = wanted.map(|(to, ..)| (to, to[0].hypot(to[1]))).filter(|w| w.1 > close);

        let part = (self.age / PART_SECONDS) as i32;
        let r = |salt| hash2(self.seed, part, salt);
        let back = [self.home[0] - x, self.home[1] - z];
        self.rams = false;
        let foe = near(GRUDGE).map(|(to, ..)| to);
        if let (Some((t, way)), Some(to)) = (&mut self.fury, foe) {
            *t += dt;
            if *t < PAW_SECONDS {
                *way = to;
            } else if *t < PAW_SECONDS + CHARGE_SECONDS && to[0].hypot(to[1]) < TUSK_REACH {
                self.rams = true;
                *t = PAW_SECONDS + CHARGE_SECONDS;
            } else if *t > PAW_SECONDS + CHARGE_SECONDS + BREATH_SECONDS {
                *t = 0.0;
            }
        } else {
            self.fury = None;
        }
        let (way, speed) = if let Some((seconds, way)) = self.fury {
            self.home = [x, z];
            self.doing = match seconds {
                s if s < PAW_SECONDS => Doing::Paw,
                s if s < PAW_SECONDS + CHARGE_SECONDS => Doing::Charge,
                _ => Doing::Rest,
            };
            if self.doing == Doing::Paw {
                self.yaw = (-way[0]).atan2(-way[1]);
            }
            (way, if self.doing == Doing::Charge { t.run } else { 0.0 })
        } else if self.fear > 0.0 {
            self.home = [x, z];
            self.doing = Doing::Flee;
            (to.map_or([1.0, 0.0], |([dx, dz], ..)| [-dx, -dz]), t.run)
        } else if self.chew > 0.0 {
            self.doing = Doing::Graze;
            ([0.0; 2], 0.0)
        } else if let Some((to, far)) = wanted {
            self.home = [x, z];
            self.doing = Doing::Come;
            // Slow ones hurry a little; nobody unfed dares to run.
            let most = if self.tame { t.run.max(1.5) } else { t.pace * 1.3 };
            (to, ((far - 1.0) * 1.5).clamp(t.pace, most.max(t.pace)))
        } else if self.doing == Doing::Come || near(LURE).is_some_and(|(.., p)| p.berries && berries) {
            // Waits for the berry, or for the friend to walk on.
            self.doing = Doing::Rest;
            ([0.0; 2], 0.0)
        } else if let Some([gx, gz]) = self.leads {
            self.home = [x, z];
            let way = [gx - x, gz - z];
            if way[0].hypot(way[1]) < 3.0 {
                self.leads = None;
            }
            let comes = near(LEADS).is_some();
            self.doing = if comes { Doing::Stroll } else { Doing::Graze };
            (if comes { way } else { [0.0; 2] }, t.pace * 1.3)
        } else if r(1) < 0.4 {
            self.doing = Doing::Stroll;
            let turn = r(2) * std::f32::consts::TAU;
            (if back[0].hypot(back[1]) > ROAM { back } else { [turn.sin(), turn.cos()] }, t.pace)
        } else {
            self.doing = if r(1) < 0.75 { Doing::Graze } else { Doing::Rest };
            ([0.0; 2], 0.0)
        };
        self.watch = near(WATCH)
            .filter(|_| self.fear == 0.0 && self.chew == 0.0)
            .map(|([dx, dz], ..)| (-dx).atan2(-dz));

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
        if far > 0.01 && speed > 0.0 {
            let [dx, dz] = way.map(|v| v / far);
            // The nearest direction that is free.
            // A charge goes straight ahead or ends.
            let turns = if self.doing == Doing::Charge { 1 } else { 9 };
            let turned = [0.0f32, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, 2.6, -2.6].map(|a| {
                let (s, c) = a.sin_cos();
                [dx * c - dz * s, dx * s + dz * c]
            });
            if let Some([dx, dz]) = turned.into_iter().take(turns).find(|&w| fits(w)) {
                wish = [dx * speed, dz * speed];
                self.yaw = (-dx).atan2(-dz);
            } else if self.doing == Doing::Stroll {
                self.doing = Doing::Rest;
            }
        }
        let [dx, dz] = self.shove;
        let push = dx.hypot(dz);
        if push > 0.05 && fits([dx / push, dz / push]) {
            wish = [wish[0] + dx, wish[1] + dz];
        }
        let jump = self.body.blocked && wish != [0.0; 2];
        if jump && self.fear == 0.0 {
            // A fence or another thing that is no block: something else next.
            let v = wish[0].hypot(wish[1]);
            let [cx, cy, cz] = ahead([wish[0] / v, wish[1] / v], 0.7);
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

/// How the first is pushed away from the second, both given by place and half width.
pub fn apart((a, ra): ([f32; 3], f32), (b, rb): ([f32; 3], f32)) -> [f32; 2] {
    let [dx, dz] = [a[0] - b[0], a[2] - b[2]];
    let (far, room) = (dx.hypot(dz), (ra + rb) * 1.2);
    if far >= room || (a[1] - b[1]).abs() > 1.5 {
        return [0.0; 2];
    }
    // Exactly in the same place: any direction, but another one for the other.
    let [ux, uz] = if far > 0.01 { [dx / far, dz / far] } else { [1.0, 0.0] };
    [ux, uz].map(|u| u * 1.5 * (1.0 - far / room))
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

    fn someone(pos: [f32; 3], speed: f32) -> Option<Someone> {
        Some(Someone { pos, speed, berries: false })
    }

    fn live(a: &mut Animal, player: Option<Someone>, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            a.step(1.0 / 30.0, player, &river, &land, &[]);
        }
    }

    #[test]
    fn every_biome_has_its_animals() {
        let mut seen = vec![];
        for biome in [
            Biome::River,
            Biome::Lowland,
            Biome::Steppe,
            Biome::Forest,
            Biome::Mountains,
            Biome::Snow,
            Biome::Desert,
            Biome::Ice,
            Biome::Gloomwood,
            Biome::Mire,
            Biome::Cherry,
            Biome::Lavender,
            Biome::Giants,
            Biome::Crystal,
            Biome::Lagoon,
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
        // Game only below, one kind in each world, and none of the other deer and hares.
        for (world, prey) in [(-1, GauntHare), (-2, GauntStag), (-3, Boar), (-4, Boar)] {
            assert_eq!(group(world, Biome::Mountains, 50.0, [0.03, 0.2, 0.5]), [prey]);
            assert_eq!(group(world, Biome::Mountains, 50.0, [0.1, 0.2, 0.5]), [Hedgehog]);
            seen.push(prey);
        }
        assert!(Species::ALL.iter().all(|s| seen.contains(s)));
        assert!(group(SHOWCASE, Biome::Forest, 99.0, [0.0; 3]).is_empty());
    }

    #[test]
    fn a_stag_runs_from_steps_but_not_from_who_sneaks() {
        let near = |speed: f32| {
            let mut a = Animal::new(GauntStag, [0.5, 0.0, 0.5], 3);
            let mut far = 14.0;
            while a.fear == 0.0 && far > 3.2 {
                far -= speed / 30.0;
                let [x, y, z] = a.body.pos;
                live(&mut a, someone([x - far, y, z], speed), 1.0 / 30.0);
            }
            (far, a)
        };
        assert!(near(WALK_SPEED).0 > 6.0);
        let (far, mut a) = near(WALK_SPEED * crate::physics::SNEAK_FACTOR);
        assert!(far <= 3.2, "{far}");
        // A blow with the knife is enough now; one that sees it coming lives on.
        assert!(a.clone().hurt(20.0));
        a.scare();
        assert!(!a.hurt(20.0) && a.is_prey());
    }

    #[test]
    fn a_boar_paws_the_ground_and_charges_straight_ahead() {
        let mut a = Animal::new(Boar, [0.5, 0.0, 0.5], 3);
        live(&mut a, someone([-8.0, 0.0, 0.5], 4.0), 1.0);
        assert!(!a.is_furious(), "peaceful until somebody hurts it");
        assert!(!a.hurt(20.0));
        let (mut pawed, mut hits) = (0, 0);
        for _ in 0..90 {
            live(&mut a, someone([-5.0, 0.0, 0.5], 0.0), 1.0 / 30.0);
            (pawed, hits) = (pawed + (a.doing == Doing::Paw) as i32, hits + a.rams as i32);
        }
        assert!(pawed > 25 && hits == 1, "{pawed} {hits}");
        // Who steps aside once it runs is not hit.
        let mut a = Animal::new(Boar, [0.5, 0.0, 0.5], 3);
        a.hurt(20.0);
        for _ in 0..90 {
            let z = if a.doing == Doing::Charge { 3.5 } else { 0.5 };
            live(&mut a, someone([-5.0, 0.0, z], 0.0), 1.0 / 30.0);
            assert!(!a.rams);
        }
        live(&mut a, someone([60.0, 0.0, 0.5], 0.0), 0.1);
        assert!(!a.is_furious());
    }

    #[test]
    fn a_hare_leads_who_comes_along_slowly() {
        let mut a = Animal::new(Hare, [0.5, 0.0, 0.5], 3);
        a.leads = Some([-30.0, 0.5]);
        live(&mut a, someone([30.0, 0.0, 0.5], 0.0), 5.0);
        assert!(a.body.pos[0].abs() < 1.0, "waits");
        for _ in 0..1800 {
            let behind = [a.body.pos[0] + 8.0, 0.0, 0.5];
            live(&mut a, someone(behind, 2.0), 1.0 / 30.0);
        }
        assert!(a.leads.is_none() && a.body.pos[0] < -24.0, "{:?}", a.body.pos);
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
        live(&mut hare, someone(near, 0.0), 5.0);
        assert!(hare.doing != Doing::Flee && hare.watch.is_some());
        hare = Animal::new(Species::Hare, [0.0; 3], 1);
        assert!(hare.step(0.03, someone(near, WALK_SPEED), &river, &land, &[]), "takes fright");
        live(&mut hare, someone(near, WALK_SPEED), 2.0);
        assert!(hare.body.pos[0] < -4.0, "{:?}", hare.body.pos);
        // Afterwards it stays where it got to.
        live(&mut hare, None, 20.0);
        assert!(hare.doing != Doing::Flee && hare.body.pos[0] < -3.0);
        let mut hedgehog = Animal::new(Species::Hedgehog, [0.0; 3], 1);
        live(&mut hedgehog, someone([0.5, 0.0, 0.0], 9.0), 3.0);
        assert!(hedgehog.doing != Doing::Flee);
    }

    #[test]
    fn fleeing_ones_turn_at_the_water_and_jump_up_steps() {
        let mut doe = Animal::new(Species::Doe, [8.0, 0.0, 0.0], 1);
        live(&mut doe, someone([5.0, 0.0, 0.0], WALK_SPEED), 2.0);
        assert!(!doe.afloat && doe.body.pos[2].abs() > 4.0, "{:?}", doe.body.pos);
        let step = |x: i32, y: i32, _: i32| y < (x <= -3) as i32;
        let mut doe = Animal::new(Species::Doe, [0.0; 3], 1);
        for _ in 0..60 {
            doe.step(1.0 / 30.0, someone([3.0, 0.0, 0.0], WALK_SPEED), &|_, _, _| false, &step, &[]);
        }
        assert!(doe.body.pos[0] < -4.0 && doe.body.pos[1] >= 1.0, "{:?}", doe.body.pos);
    }

    #[test]
    fn berries_make_friends() {
        let mut doe = Animal::new(Species::Doe, [0.0; 3], 1);
        let with = |pos, speed, berries| Some(Someone { pos, speed, berries });
        live(&mut doe, with([-7.0, 0.0, 0.0], 0.0, true), 8.0);
        let far = doe.body.pos[0] + 7.0;
        assert!((1.0..3.0).contains(&far) && !doe.tame, "comes for berries: {far} m");
        let at = [doe.body.pos[0] - far, 1.6, doe.body.pos[2]];
        assert!(doe.hit_by(at, [1.0, 0.0, 0.0]).is_some() && doe.hit_by(at, [0.0, 1.0, 0.0]).is_none());
        doe.feed();
        // Without berries, and faster than a wild one bears.
        for i in 0..300 {
            let x = -7.0 - i as f32 / 30.0 * WALK_SPEED;
            assert!(!doe.step(1.0 / 30.0, with([x, 0.0, 0.0], WALK_SPEED, false), &river, &land, &[]));
        }
        let far = doe.body.pos[0] + 7.0 + 10.0 * WALK_SPEED;
        assert!(far < 8.0, "comes along: {far} m behind");
        // Later it stays, but keeps its trust.
        live(&mut doe, None, FOLLOW_SECONDS);
        let x = doe.body.pos[0];
        live(&mut doe, with([x - 25.0, 0.0, 0.0], 0.0, false), 10.0);
        assert!((doe.body.pos[0] - x).abs() < 13.0);
        assert!(!doe.scare());
        // Runners frighten the others in spite of the berries.
        let mut hare = Animal::new(Species::Hare, [0.0; 3], 1);
        assert!(hare.step(0.03, with([4.0, 0.0, 0.0], WALK_SPEED * 1.6, true), &river, &land, &[]));
        assert!(hare.calls);
    }

    #[test]
    fn they_call_now_and_then() {
        for species in Species::ALL {
            let mut a = Animal::new(species, [0.0; 3], 9);
            let calls = (0..3600).filter(|_| {
                a.step(1.0 / 30.0, None, &river, &land, &[]);
                a.calls
            });
            assert!((2..12).contains(&calls.count()), "{species:?}");
        }
    }

    #[test]
    fn they_keep_apart() {
        let mut all = [Species::Fox, Species::Fawn].map(|s| Animal::new(s, [0.0; 3], 1));
        all[1].body.pos[0] = 0.02;
        let berries = Some(Someone { pos: [-5.0, 0.0, 0.0], speed: 0.0, berries: true });
        for _ in 0..240 {
            let at = all.each_ref().map(|a| (a.body.pos, a.species.size()[0]));
            all[0].shove = apart(at[0], at[1]);
            all[1].shove = apart(at[1], at[0]);
            all.iter_mut().for_each(|a| {
                a.step(1.0 / 30.0, berries, &river, &land, &[]);
            });
        }
        let [a, b] = all.map(|a| a.body.pos);
        assert!((a[0] - b[0]).hypot(a[2] - b[2]) > 0.6, "{a:?} {b:?}");
    }
}
