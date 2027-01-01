//! The player gets better at what they do: using a skill earns practice, practice raises its level.

use crate::items::Tool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Pickaxe,
    Shovel,
    Axe,
    Running,
    Swimming,
    Rowing,
    Fighting,
    Sprinting,
}

pub const MAX_LEVEL: u32 = 100;

/// Skill, word used in saves, display name, bonus at the highest level (1.0 = twice as fast).
pub const SKILLS: [(Skill, &str, &str, f32); 8] = [
    (Skill::Pickaxe, "pickaxe", "Spitzhacke", 2.0),
    (Skill::Shovel, "shovel", "Schaufel", 2.0),
    (Skill::Axe, "axe", "Axt", 2.0),
    (Skill::Running, "running", "Laufen", 0.5),
    (Skill::Swimming, "swimming", "Schwimmen", 1.0),
    (Skill::Rowing, "rowing", "Rudern", 0.6),
    (Skill::Fighting, "fighting", "Kampf", 1.0),
    // Costs less breath, does not make faster.
    (Skill::Sprinting, "sprinting", "Rennen", 1.5),
];

impl From<Tool> for Skill {
    fn from(tool: Tool) -> Self {
        match tool {
            Tool::Pickaxe => Skill::Pickaxe,
            Tool::Shovel => Skill::Shovel,
            Tool::Axe => Skill::Axe,
            Tool::Sword => Skill::Fighting,
        }
    }
}

/// Practice needed from this level to the next.
fn step(level: u32) -> f32 {
    8.0 + 3.0 * level as f32
}

/// Practice collected per skill, in the order of `SKILLS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skills(pub [f32; SKILLS.len()]);

impl Skills {
    /// Level and progress (0..1) towards the next one.
    pub fn level(&self, skill: Skill) -> (u32, f32) {
        let mut left = self.0[skill as usize];
        for level in 0..MAX_LEVEL {
            if left < step(level) {
                return (level, left / step(level));
            }
            left -= step(level);
        }
        (MAX_LEVEL, 0.0)
    }

    /// How many times faster than a beginner.
    pub fn factor(&self, skill: Skill) -> f32 {
        1.0 + SKILLS[skill as usize].3 * self.level(skill).0 as f32 / MAX_LEVEL as f32
    }

    /// Practise; returns the new level if one was reached.
    pub fn practise(&mut self, skill: Skill, amount: f32) -> Option<u32> {
        let before = self.level(skill).0;
        self.0[skill as usize] += amount;
        let after = self.level(skill).0;
        (after > before).then_some(after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_in_order() {
        for (i, (skill, _, _, _)) in SKILLS.iter().enumerate() {
            assert_eq!(*skill as usize, i);
        }
    }

    #[test]
    fn practice_raises_only_that_skill() {
        let mut s = Skills::default();
        assert_eq!(s.practise(Skill::Shovel, 7.0), None);
        assert_eq!(s.practise(Skill::Shovel, 1.5), Some(1));
        let (level, progress) = s.level(Skill::Shovel);
        assert!(level == 1 && (progress - 0.5 / 11.0).abs() < 1e-5);
        assert_eq!(s.level(Skill::Pickaxe), (0, 0.0));
        assert!(s.factor(Skill::Shovel) > 1.0 && s.factor(Skill::Pickaxe) == 1.0);
    }

    #[test]
    fn levels_end_at_the_maximum() {
        let mut s = Skills::default();
        assert_eq!(s.practise(Skill::Axe, 1e6), Some(MAX_LEVEL));
        assert_eq!(s.practise(Skill::Axe, 1e6), None);
        assert_eq!(s.factor(Skill::Axe), 3.0);
    }
}
