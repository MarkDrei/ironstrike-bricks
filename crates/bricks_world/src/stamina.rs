//! Breath for running and fighting. Practice makes both cheaper (`Skills::factor`).

pub const FULL: f32 = 100.0;
/// Running costs this much per second for a beginner: about seven seconds without a pause.
const RUN: f32 = 14.0;
/// One blow.
pub const BLOW: f32 = 6.0;
/// Breath comes back after this pause, slowly while walking and faster at rest.
const PAUSE: f32 = 0.7;
const WALKING: f32 = 5.0;
const RESTING: f32 = 18.0;
/// Who was out of breath can run again from here on.
const RECOVERED: f32 = 30.0;
/// Blows without breath do this much of their damage.
const WEAK: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamina {
    pub left: f32,
    /// Out of breath: no running, weak blows.
    pub winded: bool,
    pause: f32,
}

impl Default for Stamina {
    fn default() -> Self {
        Self { left: FULL, winded: false, pause: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    Rest,
    /// Sword or shield raised: nothing comes back.
    Guard,
    Walk,
    Run,
}

impl Stamina {
    /// Use some up; `skill` is how good the player is at it (`Skills::factor`).
    pub fn spend(&mut self, cost: f32, skill: f32) {
        self.left = (self.left - cost / skill).max(0.0);
        self.pause = PAUSE;
        self.winded |= self.left == 0.0;
    }

    /// `recovery`: how fast breath comes back (`Needs::recovery`).
    pub fn step(&mut self, dt: f32, effort: Effort, skill: f32, recovery: f32) {
        if effort == Effort::Run {
            return self.spend(RUN * dt, skill);
        }
        self.pause = (self.pause - dt).max(0.0);
        if self.pause == 0.0 && effort != Effort::Guard {
            let back = if effort == Effort::Walk { WALKING } else { RESTING };
            self.left = (self.left + back * recovery * dt).min(FULL);
        }
        self.winded &= self.left < RECOVERED;
    }

    /// Strength of a blow.
    pub fn force(&self) -> f32 {
        if self.winded { WEAK } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(s: &mut Stamina, effort: Effort, skill: f32, seconds: f32) {
        (0..(seconds * 60.0) as usize).for_each(|_| s.step(1.0 / 60.0, effort, skill, 1.0));
    }

    /// Seconds until out of breath.
    fn lasts(skill: f32) -> f32 {
        let mut s = Stamina::default();
        (1..)
            .find(|_| {
                s.step(0.1, Effort::Run, skill, 1.0);
                s.winded
            })
            .unwrap() as f32
            * 0.1
    }

    #[test]
    fn running_takes_breath_and_practice_makes_it_last() {
        assert!((6.0..9.0).contains(&lasts(1.0)));
        assert!(lasts(2.5) > 2.4 * lasts(1.0));
    }

    #[test]
    fn breath_comes_back_while_walking_and_faster_at_rest() {
        let after = |effort| {
            let mut s = Stamina { left: 20.0, ..Stamina::default() };
            go(&mut s, effort, 1.0, 3.0);
            s.left
        };
        assert!(after(Effort::Walk) > 30.0 && after(Effort::Rest) > after(Effort::Walk) + 20.0);
    }

    #[test]
    fn out_of_breath_needs_a_while_and_weakens_blows() {
        let mut s = Stamina::default();
        (0..17).for_each(|_| s.spend(BLOW, 1.0));
        assert!(s.winded && s.force() < 1.0 && s.left == 0.0);
        go(&mut s, Effort::Rest, 1.0, 1.5);
        assert!(s.winded, "not yet");
        go(&mut s, Effort::Rest, 1.0, 1.5);
        assert!(!s.winded && s.force() == 1.0);
        // Blows at full speed from a master still cost less than half as much.
        let mut s = Stamina::default();
        s.spend(BLOW, 2.0);
        assert_eq!(s.left, FULL - BLOW / 2.0);
    }
}
