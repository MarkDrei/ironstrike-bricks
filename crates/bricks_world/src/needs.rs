//! How the player is doing: life, food and unease, all from 0 to 100.

pub const FULL: f32 = 100.0;
/// Seconds from full to starving (one and a half days; faster by the user's wish of 2027-01-01).
const FOOD_SECONDS: f32 = 900.0;
/// Seconds from calm to the maximum in the worst place, and back in a good one.
const DREAD_SECONDS: f32 = 240.0;
const REST_SECONDS: f32 = 60.0;
/// Below this much food wounds do not heal and breath comes back slowly.
pub const HUNGRY: f32 = 30.0;
/// Below this the player is slow and weak besides.
const STARVING: f32 = 10.0;
/// Life comes back by itself this long after the last hit, unless hungry.
const HEAL_AFTER: f32 = 6.0;
const HEAL_PER_SECOND: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub life: f32,
    /// Seconds since the last hit.
    pub unhurt: f32,
    pub food: f32,
    /// Only measured and shown for now; effects follow later (user decision 2026-12-28).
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
}

impl Effect {
    pub const ALL: [Effect; 3] = [Effect::Hungry, Effect::Starving, Effect::Strong];

    /// Its name and what it does.
    pub fn text(self) -> [&'static str; 2] {
        match self {
            Effect::Hungry => ["Hungrig", "Wunden heilen nicht, Ausdauer kommt nur halb so schnell zurück"],
            Effect::Strong => ["Gestärkt", "Härtere Schläge, Ausdauer kommt schneller zurück"],
            Effect::Starving => ["Ausgehungert", "Langsam und schwach, Wunden heilen nicht. Iss etwas!"],
        }
    }
}

/// What the player is surrounded by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surroundings {
    pub night: bool,
    /// A fire, torch or lantern close by; it also warms.
    pub light: bool,
    pub roof: bool,
    pub cold: bool,
}

impl Surroundings {
    /// How uneasy this place makes, 0..=2.
    pub fn strain(&self) -> f32 {
        let part = |on: bool, much: f32| if on { much } else { 0.0 };
        part(self.night && !self.light, 1.0)
            + part(self.night && !self.roof, 0.5)
            + part(self.cold && !self.light && !self.roof, 0.5)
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
        let change = if strain > 0.0 { strain / 2.0 / DREAD_SECONDS } else { -1.0 / REST_SECONDS };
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

    /// How fast breath comes back.
    pub fn recovery(&self) -> f32 {
        (if self.food < HUNGRY { 0.5 } else { 1.0 }) * if self.strong > 0.0 { 1.6 } else { 1.0 }
    }

    /// What weakens or strengthens the player now.
    pub fn effects(&self) -> Vec<Effect> {
        let hunger = match self.food {
            f if f < STARVING => Some(Effect::Starving),
            f if f < HUNGRY => Some(Effect::Hungry),
            _ => None,
        };
        hunger.into_iter().chain((self.strong > 0.0).then_some(Effect::Strong)).collect()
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
    fn a_lit_shelter_is_calm_and_a_dark_night_outside_is_not() {
        let outside = Surroundings { night: true, cold: true, ..Default::default() };
        let torch = Surroundings { light: true, ..outside };
        let home = Surroundings { roof: true, ..torch };
        assert!(outside.strain() > torch.strain() && torch.strain() > home.strain());
        let mut n = Needs::default();
        n.step(120.0, &outside);
        assert!((n.unease - 50.0).abs() < 0.1);
        n.step(60.0, &home);
        assert_eq!(n.unease, 0.0);
        n.unease = 40.0;
        n.sleep();
        assert_eq!((n.food, n.unease), (100.0 - 180.0 / 9.0 - 15.0, 0.0));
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
