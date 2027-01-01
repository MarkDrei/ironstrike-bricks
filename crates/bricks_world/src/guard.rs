//! Parrying: what a raised sword or shield keeps off, and the right moment for it.

use crate::items::{BAR, Inventory, Item, Material, Tool};

/// A hit on its way to the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub damage: f32,
    /// Where the attacker stands, or where a shot came from.
    pub from: [f32; 3],
    pub ranged: bool,
}

/// Share that is kept off: of blows from close by, and of what flies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub near: f32,
    pub far: f32,
    pub shield: bool,
}

impl Cover {
    /// With this in the right hand and this shield on the left arm; None if there is nothing to parry with.
    pub fn of(held: Option<Item>, shield: Option<Material>) -> Option<Self> {
        let weapon = match held {
            Some(Item::Tool(Tool::Sword, m)) => (0.45 + 0.2 * quality(m), 0.15 + 0.1 * quality(m)),
            Some(Item::StarHammer) => (0.5, 0.15),
            Some(Item::Tool(..)) => (0.3, 0.1),
            _ => (0.0, 0.0),
        };
        let board = shield.map_or(0.0, |m| 0.65 + 0.25 * quality(m));
        let (near, far) = (board.max(weapon.0), board.max(weapon.1));
        (near > 0.0).then_some(Self { near, far, shield: shield.is_some() })
    }
}

/// From wood to star, 0..1.
fn quality(m: Material) -> f32 {
    match m {
        Material::Wood => 0.0,
        Material::Stone => 0.1,
        Material::Granite => 0.2,
        Material::Copper => 0.3,
        Material::Iron => 0.45,
        Material::Silver => 0.6,
        Material::Diamond => 0.8,
        Material::Star => 1.0,
    }
}

/// The best shield in the bar hangs on the left arm.
pub fn shield(bag: &Inventory) -> Option<Material> {
    let all = bag.slots[..BAR].iter().flatten();
    let all = all.filter_map(|(item, _)| if let Item::Shield(m) = item { Some(*m) } else { None });
    all.max_by(|a, b| quality(*a).total_cmp(&quality(*b)))
}

/// Raised no longer than this before the hit: the right moment.
pub const MOMENT: f32 = 0.3;
/// Who raises it again and again does not find the moment by chance.
const AGAIN: f32 = 0.45;
/// Breath for a hit that is kept off, and for each point of its damage.
const COST: f32 = 4.0;
const COST_OF_DAMAGE: f32 = 0.6;
/// Kept off in the right moment it is easy.
const COST_OF_MOMENT: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guard {
    pub up: bool,
    /// Seconds since it was raised, or since it was lowered.
    since: f32,
    /// It was down for long enough before.
    fresh: bool,
}

impl Default for Guard {
    fn default() -> Self {
        Self { up: false, since: AGAIN, fresh: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caught {
    No,
    /// Some of the damage comes through.
    Part,
    /// In the right moment: throws the attacker back.
    Moment,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken {
    pub damage: f32,
    pub breath: f32,
    pub caught: Caught,
}

impl Guard {
    pub fn step(&mut self, dt: f32, wants: bool) {
        if wants != self.up {
            self.fresh = wants && self.since >= AGAIN;
            (self.up, self.since) = (wants, 0.0);
        } else {
            self.since += dt;
        }
    }

    /// What is left of a hit for a player who stands at `feet` and looks in the direction `yaw`.
    pub fn take(&self, blow: &Blow, feet: [f32; 3], yaw: f32, cover: Option<Cover>) -> Taken {
        let [dx, dz] = [blow.from[0] - feet[0], blow.from[2] - feet[2]];
        let ahead = -yaw.sin() * dx - yaw.cos() * dz;
        let Some(cover) = cover.filter(|_| self.up && ahead > 0.3 * dx.hypot(dz)) else {
            return Taken { damage: blow.damage, breath: 0.0, caught: Caught::No };
        };
        let share = if blow.ranged { cover.far } else { cover.near };
        if self.fresh && self.since <= MOMENT {
            // A sword alone never stops all of what flies.
            let share = if blow.ranged && !cover.shield { 2.0 * share } else { 1.0 };
            return Taken {
                damage: blow.damage * (1.0 - share),
                breath: COST_OF_MOMENT,
                caught: Caught::Moment,
            };
        }
        let breath = COST + COST_OF_DAMAGE * blow.damage;
        Taken { damage: blow.damage * (1.0 - share), breath, caught: Caught::Part }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWORD: Option<Item> = Some(Item::Tool(Tool::Sword, Material::Iron));
    /// The player looks at -z.
    const NEAR: Blow = Blow { damage: 20.0, from: [0.3, 0.0, -1.5], ranged: false };
    const SHOT: Blow = Blow { damage: 20.0, from: [0.0, 0.0, -8.0], ranged: true };

    fn held(seconds: f32) -> Guard {
        let mut g = Guard::default();
        g.step(0.01, true);
        g.step(seconds, true);
        g
    }

    fn take(seconds: f32, blow: Blow, shield: Option<Material>) -> Taken {
        held(seconds).take(&blow, [0.0; 3], 0.0, Cover::of(SWORD, shield))
    }

    #[test]
    fn a_parry_keeps_off_a_part_and_everything_in_the_right_moment() {
        let late = take(1.0, NEAR, None);
        assert!(late.caught == Caught::Part && (5.0..12.0).contains(&late.damage) && late.breath > 10.0);
        let right = take(0.2, NEAR, None);
        assert_eq!((right.caught, right.damage), (Caught::Moment, 0.0));
        assert!(right.breath < late.breath);
    }

    #[test]
    fn a_sword_only_weakens_shots_and_a_shield_stops_them() {
        assert!((14.0..18.0).contains(&take(1.0, SHOT, None).damage));
        assert!((8.0..15.0).contains(&take(0.2, SHOT, None).damage));
        let wood = take(1.0, SHOT, Some(Material::Wood)).damage;
        let star = take(1.0, SHOT, Some(Material::Star)).damage;
        assert!(wood < 8.0 && star < wood && star > 0.0);
        assert_eq!(take(0.2, SHOT, Some(Material::Wood)).damage, 0.0);
    }

    #[test]
    fn nothing_helps_against_hits_from_behind_or_with_empty_hands() {
        let behind = Blow { from: [0.0, 0.0, 2.0], ..NEAR };
        assert_eq!(take(0.2, behind, Some(Material::Star)).caught, Caught::No);
        assert!(Cover::of(None, None).is_none() && Cover::of(Some(Item::Stick), None).is_none());
        assert_eq!(held(0.2).take(&NEAR, [0.0; 3], 0.0, None).damage, 20.0);
    }

    #[test]
    fn hammering_the_button_does_not_find_the_moment() {
        let mut g = held(0.1);
        g.step(0.1, false);
        g.step(0.1, true);
        g.step(0.1, true);
        assert_eq!(g.take(&NEAR, [0.0; 3], 0.0, Cover::of(SWORD, None)).caught, Caught::Part);
        g.step(0.1, false);
        g.step(0.5, false);
        g.step(0.1, true);
        assert_eq!(g.take(&NEAR, [0.0; 3], 0.0, Cover::of(SWORD, None)).caught, Caught::Moment);
    }

    #[test]
    fn the_best_shield_of_the_bar_is_used() {
        let mut bag = Inventory::default();
        bag.slots[BAR] = Some((Item::Shield(Material::Star), 1));
        assert_eq!(shield(&bag), None);
        bag.slots[2] = Some((Item::Shield(Material::Wood), 1));
        bag.slots[5] = Some((Item::Shield(Material::Iron), 1));
        assert_eq!(shield(&bag), Some(Material::Iron));
    }
}
