//! How the player is doing: life, food and unease, all from 0 to 100.

pub const FULL: f32 = 100.0;
/// Seconds from full to starving (one and a half days; faster by the user's wish of 2027-01-01).
const FOOD_SECONDS: f32 = 900.0;
/// Seconds from calm to the maximum under a strain of 1, and back in a good place.
const DREAD_SECONDS: f32 = 480.0;
const REST_SECONDS: f32 = 60.0;
/// Below this much food wounds do not heal and breath comes back slowly.
pub const HUNGRY: f32 = 30.0;
/// Below this the player is slow and weak besides.
const STARVING: f32 = 10.0;
/// Unease from here on is seen and heard, costs breath, and shows shades that are not there (user decision 2027-01-01).
pub const TENSE: f32 = 40.0;
const UNEASY: f32 = 70.0;
pub const PHANTOMS: f32 = 90.0;
const TRIUMPH: f32 = 20.0;
/// Life comes back by itself this long after the last hit, unless hungry.
const HEAL_AFTER: f32 = 6.0;
const HEAL_PER_SECOND: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub life: f32,
    /// Seconds since the last hit.
    pub unhurt: f32,
    pub food: f32,
    pub unease: f32,
    /// Seconds for which good food still makes strong.
    pub strong: f32,
}

impl Default for Needs {
    fn default() -> Self {
        Self { life: FULL, unhurt: HEAL_AFTER, food: FULL, unease: 0.0, strong: 0.0 }
    }
}

/// Something that weakens or strengthens the player, shown as a symbol; fights may add more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Hungry,
    Starving,
    Strong,
    Uneasy,
}

impl Effect {
    pub const ALL: [Effect; 4] = [Effect::Hungry, Effect::Starving, Effect::Uneasy, Effect::Strong];

    /// Its name and what it does.
    pub fn text(self) -> [&'static str; 2] {
        match self {
            Effect::Hungry => ["Hungrig", "Wunden heilen nicht, Ausdauer kommt nur halb so schnell zurück"],
            Effect::Strong => ["Gestärkt", "Härtere Schläge, Ausdauer kommt schneller zurück"],
            Effect::Uneasy => {
                ["Beunruhigt", "Ausdauer kommt langsamer zurück. Such dir einen sicheren Ort zum Ausruhen"]
            }
            Effect::Starving => ["Ausgehungert", "Langsam und schwach, Wunden heilen nicht. Iss etwas!"],
        }
    }
}

/// What the player is surrounded by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surroundings {
    /// Number of the parallel world.
    pub world: i32,
    pub night: bool,
    /// Deep below the ground.
    pub cave: bool,
    /// A fire, torch or lantern close by; it also warms.
    pub light: bool,
    pub roof: bool,
    pub cold: bool,
    /// A creature that means harm is near.
    pub foe: bool,
    /// Residents or tame animals are near.
    pub company: bool,
    /// Around a sky tree.
    pub peace: bool,
}

impl Surroundings {
    /// How fast unease grows here; 1 = from calm to the maximum in `DREAD_SECONDS`. Not above 0: it calms down.
    /// At home and above light or company are enough, only cold nights want a roof, too. Below they just slow it down,
    /// and every world further down is worse (user decision 2027-01-01).
    pub fn strain(&self) -> f32 {
        if self.peace {
            return -2.0;
        }
        let part = |on: bool, much: f32| if on { much } else { 0.0 };
        let strain = part((self.night || self.cave) && !self.light, 1.0)
            + part(self.night && !self.light && !self.roof, 0.5)
            + part(self.cold && !self.roof && (self.night || !self.light), 0.5)
            + part(self.foe, 1.0);
        if self.world < 0 {
            let strain = strain + part(!(self.light && self.roof), 0.5);
            return strain * (1.0 - 0.5 * self.world as f32) / 1.5 * if self.company { 0.5 } else { 1.0 };
        }
        match strain {
            s if s > 0.0 && !self.company => s,
            // Warm light and friends calm down twice as fast.
            _ => -1.0 - part(self.light || self.company, 1.0),
        }
    }
}

impl Needs {
    pub fn step(&mut self, dt: f32, around: &Surroundings) {
        self.food = (self.food - dt * FULL / FOOD_SECONDS).max(0.0);
        self.strong = (self.strong - dt).max(0.0);
        self.unhurt = (self.unhurt + dt).min(HEAL_AFTER);
        if self.unhurt >= HEAL_AFTER && self.food >= HUNGRY {
            self.life = (self.life + dt * HEAL_PER_SECOND).min(FULL);
        }
        let strain = around.strain();
        let change = strain / if strain > 0.0 { DREAD_SECONDS } else { REST_SECONDS };
        self.unease = (self.unease + dt * change * FULL).clamp(0.0, FULL);
    }

    /// Take a hit; true if it was the last one.
    pub fn hit(&mut self, damage: f32) -> bool {
        self.life = (self.life - damage).max(0.0);
        self.unhurt = 0.0;
        self.life == 0.0
    }

    /// Awake at home after dying: healthy and not starving.
    pub fn wake(&mut self) {
        *self = Self { food: self.food.max(50.0), ..Self::default() };
    }

    /// Eat something that makes strong for some seconds; false when it would be wasted.
    pub fn eat(&mut self, food: f32, strong: f32) -> bool {
        if self.food > FULL - 1.0 && strong <= self.strong + 1.0 {
            return false;
        }
        self.food = (self.food + food).min(FULL);
        self.strong = self.strong.max(strong);
        true
    }

    /// A night in a bed.
    pub fn sleep(&mut self) {
        self.food = (self.food - 15.0).max(0.0);
        self.unease = 0.0;
    }

    /// Walking and working speed.
    pub fn strength(&self) -> f32 {
        if self.food < STARVING { 0.6 } else { 1.0 }
    }

    /// Of blows.
    pub fn force(&self) -> f32 {
        self.strength() * if self.strong > 0.0 { 1.35 } else { 1.0 }
    }

    /// How likely a blow misses, at creatures and blocks: a third of the unease (user decision 2027-01-01).
    pub fn misses(&self) -> f32 {
        self.unease / FULL / 3.0
    }

    /// How much the hands tremble, 0..1: hardly seen at first.
    pub fn tremor(&self) -> f32 {
        ((self.unease - 10.0) / 90.0).max(0.0).powf(1.3)
    }

    /// A beaten creature gives courage.
    pub fn triumph(&mut self) {
        self.unease = (self.unease - TRIUMPH).max(0.0);
    }

    /// How fast breath comes back.
    pub fn recovery(&self) -> f32 {
        (if self.food < HUNGRY || self.unease >= UNEASY { 0.5 } else { 1.0 })
            * if self.strong > 0.0 { 1.6 } else { 1.0 }
    }

    /// What weakens or strengthens the player now.
    pub fn effects(&self) -> Vec<Effect> {
        let hunger = match self.food {
            f if f < STARVING => Some(Effect::Starving),
            f if f < HUNGRY => Some(Effect::Hungry),
            _ => None,
        };
        let uneasy = (self.unease >= UNEASY).then_some(Effect::Uneasy);
        let strong = (self.strong > 0.0).then_some(Effect::Strong);
        [hunger, uneasy, strong].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunger_comes_slowly_and_berries_help() {
        let mut n = Needs::default();
        assert!(!n.eat(8.0, 0.0));
        n.step(600.0, &Surroundings::default());
        assert!((n.food - 33.3).abs() < 0.1 && n.effects().is_empty() && n.recovery() == 1.0);
        n.step(60.0, &Surroundings::default());
        assert!(n.effects() == [Effect::Hungry] && n.strength() == 1.0 && n.recovery() < 1.0);
        // Wounds stay open now.
        n.hit(50.0);
        n.step(60.0, &Surroundings::default());
        assert_eq!(n.life, 50.0);
        assert!(n.eat(40.0, 0.0) && n.effects().is_empty());
        n.step(1e5, &Surroundings::default());
        assert!(n.food == 0.0 && n.strength() < 1.0 && n.effects() == [Effect::Starving]);
    }

    #[test]
    fn wounds_heal_after_a_while() {
        let mut n = Needs::default();
        assert!(!n.hit(60.0));
        n.step(3.0, &Surroundings::default());
        assert_eq!(n.life, 40.0);
        for _ in 0..20 {
            n.step(1.0, &Surroundings::default());
        }
        assert!(n.life > 60.0 && n.life < FULL);
        n.food = 3.0;
        assert!(n.hit(500.0));
        n.wake();
        assert_eq!((n.life, n.food), (FULL, 50.0));
    }

    #[test]
    fn light_calms_above_but_not_below() {
        let night = Surroundings { night: true, ..Default::default() };
        let lit = Surroundings { light: true, ..night };
        assert!(night.strain() > 0.0 && lit.strain() < -1.0, "light is enough at home");
        let snow = Surroundings { cold: true, ..lit };
        assert!(snow.strain() > 0.0 && Surroundings { cold: true, ..night }.strain() > snow.strain());
        assert!(Surroundings { roof: true, ..snow }.strain() < 0.0);
        assert!(Surroundings { company: true, ..night }.strain() < 0.0);
        let cave = Surroundings { cave: true, roof: true, ..Default::default() };
        assert!(cave.strain() > 0.0 && Surroundings { light: true, ..cave }.strain() < 0.0);
        // Below it always grows, faster from world to world.
        for around in [Surroundings::default(), night, lit, Surroundings { company: true, ..lit }] {
            let strain = [-1, -2, -3, -4].map(|world| Surroundings { world, ..around }.strain());
            assert!(strain[0] > 0.0 && strain.is_sorted_by(|a, b| a < b), "{around:?} {strain:?}");
        }
        let below = Surroundings { world: -2, ..night };
        assert!(Surroundings { light: true, ..below }.strain() < below.strain(), "but light slows it down");
        assert_eq!(Surroundings { light: true, roof: true, ..below }.strain(), 0.0, "a lit shelter holds it");
        assert!(Surroundings { foe: true, ..below }.strain() > below.strain());
        assert!(Surroundings { peace: true, ..below }.strain() < 0.0, "a sky tree calms");
    }

    #[test]
    fn unease_grows_costs_breath_and_never_harms() {
        let mut n = Needs::default();
        let night = Surroundings { night: true, ..Default::default() };
        n.step(160.0, &night);
        assert!((n.unease - 50.0).abs() < 0.1 && n.recovery() == 1.0 && n.effects().is_empty());
        n.step(160.0, &night);
        assert!(n.unease > 99.0 && n.recovery() == 0.5 && n.effects() == [Effect::Uneasy] && n.life == FULL);
        n.step(30.0, &Surroundings { light: true, ..night });
        assert_eq!(n.unease, 0.0);
        n.unease = 40.0;
        let food = n.food;
        n.sleep();
        assert_eq!((n.food, n.unease), (food - 15.0, 0.0));
    }

    #[test]
    fn trembling_hands_miss_and_victories_calm() {
        let mut n = Needs { unease: 30.0, ..Needs::default() };
        assert!((n.misses() - 0.1).abs() < 1e-6 && n.tremor() > 0.0);
        n.triumph();
        assert_eq!((n.unease, n.tremor()), (10.0, 0.0));
        n.triumph();
        assert_eq!((n.unease, n.misses()), (0.0, 0.0));
    }

    #[test]
    fn meat_makes_strong_for_a_while() {
        let mut n = Needs::default();
        assert!(n.eat(40.0, 600.0) && !n.eat(40.0, 600.0), "also when full, but not twice");
        assert!(
            n.force() > 1.3 && n.recovery() > 1.5 && n.strength() == 1.0 && n.effects() == [Effect::Strong]
        );
        n.step(599.0, &Surroundings::default());
        assert!(n.force() > 1.3);
        n.step(2.0, &Surroundings::default());
        assert!(n.force() == 1.0 && !n.effects().contains(&Effect::Strong));
    }
}
