//! A quick step aside: the same direction twice in short time.

/// The second push must come this soon after the first one.
const TWICE: f32 = 0.4;
/// Pushing ahead twice is no dodging.
const AHEAD: f32 = 0.6;
pub const SECONDS: f32 = 0.27;
/// Metres per second: about two and a half metres in all.
pub const SPEED: f32 = 9.5;
pub const COST: f32 = 15.0;
/// Rest before the next one.
const REST: f32 = 0.55;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dodge {
    /// The stick or keys rest: the next push counts.
    loose: bool,
    /// Direction of the last push and the seconds since then.
    last: Option<([f32; 2], f32)>,
    rest: f32,
}

impl Dodge {
    /// `push` is where the player wants to go (right, ahead), at most 1 long. Returns the direction of a dodge that begins.
    pub fn step(&mut self, dt: f32, push: [f32; 2]) -> Option<[f32; 2]> {
        self.rest = (self.rest - dt).max(0.0);
        self.last = self.last.map(|(way, t)| (way, t + dt)).filter(|(_, t)| *t < TWICE);
        let far = push[0].hypot(push[1]);
        if far < 0.3 {
            self.loose = true;
        }
        if far < 0.7 || !self.loose {
            return None;
        }
        self.loose = false;
        let way = push.map(|v| v / far);
        let again = self.last.is_some_and(|(w, _)| w[0] * way[0] + w[1] * way[1] > 0.75);
        self.last = Some((way, 0.0));
        if !again || way[1] > AHEAD || self.rest > 0.0 {
            return None;
        }
        (self.last, self.rest) = (None, SECONDS + REST);
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pushes with a pause between them; tells whether the second one starts a dodge.
    fn twice(first: [f32; 2], pause: f32, second: [f32; 2]) -> bool {
        let mut d = Dodge::default();
        d.step(0.05, [0.0; 2]);
        assert!(d.step(0.05, first).is_none() && d.step(0.05, first).is_none());
        d.step(pause, [0.0; 2]);
        d.step(0.05, second).is_some()
    }

    #[test]
    fn two_quick_pushes_aside_or_back_dodge() {
        let (left, right, back, ahead) = ([-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]);
        assert!(twice(left, 0.1, left) && twice(back, 0.1, back) && twice([0.9, 0.2], 0.1, right));
        assert!(!twice(left, 0.1, right) && !twice(left, 0.5, left) && !twice(ahead, 0.1, ahead));
    }

    #[test]
    fn it_needs_a_rest() {
        let mut d = Dodge::default();
        let mut dodges = 0;
        for i in 0..100 {
            let push = if i % 4 < 2 { [0.0; 2] } else { [1.0, 0.0] };
            dodges += d.step(0.05, push).is_some() as usize;
        }
        assert!((4..7).contains(&dodges), "{dodges} in five seconds");
    }
}
