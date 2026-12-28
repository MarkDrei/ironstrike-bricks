//! How the player is doing: food and unease. Both run from 0 to 100.

pub const FULL: f32 = 100.0;
/// Seconds from full to starving (two and a half days).
const FOOD_SECONDS: f32 = 1500.0;
/// Seconds from calm to the maximum in the worst place, and back in a good one.
const DREAD_SECONDS: f32 = 240.0;
const REST_SECONDS: f32 = 60.0;
/// Hunger slows the player down below this much food.
const HUNGRY: f32 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub food: f32,
    /// Only measured and shown for now; effects follow later (user decision 2026-12-28).
    pub unease: f32,
}

impl Default for Needs {
    fn default() -> Self {
        Self { food: FULL, unease: 0.0 }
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
        let strain = around.strain();
        let change = if strain > 0.0 { strain / 2.0 / DREAD_SECONDS } else { -1.0 / REST_SECONDS };
        self.unease = (self.unease + dt * change * FULL).clamp(0.0, FULL);
    }

    /// Eat something; false when already full, so nothing is wasted.
    pub fn eat(&mut self, food: f32) -> bool {
        if self.food > FULL - 1.0 {
            return false;
        }
        self.food = (self.food + food).min(FULL);
        true
    }

    /// A night in a bed.
    pub fn sleep(&mut self) {
        self.food = (self.food - 15.0).max(0.0);
        self.unease = 0.0;
    }

    /// Walking and working speed.
    pub fn strength(&self) -> f32 {
        if self.food < HUNGRY { 0.6 } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunger_comes_slowly_and_berries_help() {
        let mut n = Needs::default();
        assert!(!n.eat(8.0));
        n.step(600.0, &Surroundings::default());
        assert!((n.food - 60.0).abs() < 0.1 && n.strength() == 1.0);
        assert!(n.eat(8.0) && (n.food - 68.0).abs() < 0.1);
        n.step(1e5, &Surroundings::default());
        assert!(n.food == 0.0 && n.strength() < 1.0);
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
        assert_eq!((n.food, n.unease), (100.0 - 180.0 / 15.0 - 15.0, 0.0));
    }
}
