//! Ilk's song in the ice hall of world -4: five crystals ring, the player plays after Ilk what lights up, a little more
//! each time. The same melody is hummed over the whole land, so who walks there by ear already knows it.

/// Semitones of the crystals above an A, from left to right.
pub const TONES: [i32; 5] = [0, 2, 4, 7, 9];
/// Which crystals ring one after the other.
pub const SONG: [usize; 5] = [2, 3, 4, 1, 0];
/// So many of them in each round.
const ROUNDS: [usize; 3] = [3, 4, 5];
/// From here on the humming gets louder.
const FAR: f32 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    Right,
    Wrong,
    /// One round is done, or all of them.
    Round,
    Done,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Song {
    round: usize,
    at: usize,
}

impl Song {
    /// What has to be played now.
    pub fn now(&self) -> &'static [usize] {
        &SONG[..ROUNDS[self.round.min(ROUNDS.len() - 1)]]
    }

    pub fn hit(&mut self, crystal: usize) -> Heard {
        if self.now()[self.at] != crystal {
            self.at = 0;
            return Heard::Wrong;
        }
        self.at += 1;
        if self.at < self.now().len() {
            return Heard::Right;
        }
        self.at = 0;
        self.round += 1;
        if self.round < ROUNDS.len() { Heard::Round } else { Heard::Done }
    }
}

/// How fast a recorded A is played for this crystal.
pub fn speed(crystal: usize) -> f32 {
    2f32.powf(TONES[crystal] as f32 / 12.0)
}

/// How loud the humming is for somebody who looks along `yaw` when it comes from this far along x and z, and from which
/// side: -1 is left, 1 is right. Never silent, and softer from behind.
pub fn heard([dx, dz]: [f32; 2], yaw: f32) -> [f32; 2] {
    let far = dx.hypot(dz);
    let (sin, cos) = yaw.sin_cos();
    let [ahead, right] = [-dx * sin - dz * cos, dx * cos - dz * sin].map(|v| v / far.max(6.0));
    let near = (1.0 - far / FAR).max(0.0);
    [(0.14 + 0.86 * near * near) * (0.8 + 0.2 * ahead), right]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_song_grows_and_a_wrong_note_only_repeats_the_round() {
        let mut s = Song::default();
        assert_eq!(s.now(), [2, 3, 4]);
        assert_eq!(
            [2, 3, 0, 2, 3, 4].map(|c| s.hit(c))[2..],
            [Heard::Wrong, Heard::Right, Heard::Right, Heard::Round]
        );
        assert_eq!(s.now().len(), 4);
        assert_eq!([2, 3, 4, 1].map(|c| s.hit(c))[3], Heard::Round);
        assert_eq!(SONG.map(|c| s.hit(c))[4], Heard::Done);
        // It may be played again afterwards.
        assert_eq!(s.hit(2), Heard::Right);
    }

    #[test]
    fn the_humming_leads_the_way() {
        // Looking north (-z) and it comes from the east: right. Looking east: ahead.
        let [_, side] = heard([100.0, 0.0], 0.0);
        assert!(side > 0.9);
        let [ahead, side] = heard([100.0, 0.0], -std::f32::consts::FRAC_PI_2);
        assert!(side.abs() < 0.01 && ahead > heard([100.0, 0.0], std::f32::consts::FRAC_PI_2)[0]);
        let loud = [600.0, 300.0, 100.0, 10.0].map(|d| heard([0.0, -d], 0.0)[0]);
        assert!(loud[0] > 0.1 && loud.is_sorted() && loud[3] > 0.9, "{loud:?}");
    }
}
