//! A boat on the water surface: rowing, steering, drifting with the current and bumping into banks.

/// Rowing speed in still water, about twice as fast as walking.
pub const BOAT_SPEED: f32 = 10.0;
const REVERSE_FACTOR: f32 = 0.4;
const TURN_SPEED: f32 = 1.3;
/// The hull counts as a circle, so turning on the spot never collides.
const HULL_RADIUS: f32 = 1.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boat {
    /// Centre (x, z); the boat always floats at y = 0.
    pub pos: [f32; 2],
    /// 0 points north (-z), like the player's view.
    pub yaw: f32,
    pub speed: f32,
}

/// Whether a hull fits here. `navigable(x, z)` tells whether a cell has open water.
fn fits([x, z]: [f32; 2], navigable: &impl Fn(i32, i32) -> bool) -> bool {
    (0..8).all(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        navigable((x + c * HULL_RADIUS).floor() as i32, (z + s * HULL_RADIUS).floor() as i32)
    }) && navigable(x.floor() as i32, z.floor() as i32)
}

impl Boat {
    /// Put a boat on the closest open water within `reach` metres.
    pub fn launch(
        near: [f32; 2],
        yaw: f32,
        reach: f32,
        navigable: &impl Fn(i32, i32) -> bool,
    ) -> Option<Self> {
        let n = (reach * 2.0) as i32;
        let mut spots: Vec<[f32; 2]> = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |k| [i as f32 * 0.5, k as f32 * 0.5]))
            .filter(|d| d[0].hypot(d[1]) <= reach)
            .collect();
        spots.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        let pos =
            spots.into_iter().map(|d| [near[0] + d[0], near[1] + d[1]]).find(|&p| fits(p, navigable))?;
        Some(Self { pos, yaw, speed: 0.0 })
    }

    /// Whether it still lies on open water.
    pub fn floats(&self, navigable: &impl Fn(i32, i32) -> bool) -> bool {
        fits(self.pos, navigable)
    }

    /// `throttle` and `turn` (positive = right) are -1..1, `current` is in m/s.
    pub fn step(
        &mut self,
        throttle: f32,
        turn: f32,
        current: [f32; 2],
        dt: f32,
        navigable: &impl Fn(i32, i32) -> bool,
    ) {
        let want = BOAT_SPEED * if throttle < 0.0 { throttle * REVERSE_FACTOR } else { throttle };
        self.speed += (want - self.speed) * (1.0 - (-dt).exp());
        let grip = 0.4 + 0.6 * (self.speed / BOAT_SPEED).abs().min(1.0);
        self.yaw -= turn * TURN_SPEED * grip * dt;
        let (sin, cos) = self.yaw.sin_cos();
        let v = [-sin * self.speed + current[0], -cos * self.speed + current[1]];
        // Axis by axis, so the boat slides along a bank.
        for axis in 0..2 {
            let mut next = self.pos;
            next[axis] += v[axis] * dt;
            if fits(next, navigable) {
                self.pos = next;
            } else {
                self.speed *= 1.0 - (2.0 * dt).min(1.0);
            }
        }
    }
}

/// Roman numerals; nothing for 0, a sign without end for worlds without number.
pub fn roman(n: u32) -> String {
    const SIGNS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    if n > 3999 {
        return "∞".into();
    }
    let (mut rest, mut all) = (n, String::new());
    for (value, sign) in SIGNS {
        while rest >= value {
            rest -= value;
            all += sign;
        }
    }
    all
}

/// What is engraved in the glass of the lantern: (below home, the number of this world or how far the boat gets, numerals).
/// Home is empty, and worlds below have another colour instead of a minus.
pub fn engraving(world: i32, reach: [i32; 2]) -> Vec<(bool, bool, String)> {
    let all = [(true, world), (false, reach[0]), (false, reach[1])];
    all.into_iter().filter(|(_, n)| *n != 0).map(|(big, n)| (n < 0, big, roman(n.unsigned_abs()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight river, 20 m wide, running north to south.
    fn river(x: i32, _: i32) -> bool {
        (0..20).contains(&x)
    }

    #[test]
    fn the_lantern_shows_worlds_in_roman_numerals() {
        assert_eq!([1, 4, 9, 14, 48, 1999].map(roman), ["I", "IV", "IX", "XIV", "XLVIII", "MCMXCIX"]);
        assert_eq!(engraving(0, [0, 0]), []);
        assert_eq!(engraving(2, [0, 3]), [(false, true, "II".into()), (false, false, "III".into())]);
        let below = [(true, true, "I".into()), (true, false, "∞".into()), (false, false, "I".into())];
        assert_eq!(engraving(-1, [i32::MIN, 1]), below);
    }

    #[test]
    fn launches_on_the_closest_water() {
        let b = Boat::launch([-2.0, 5.0], 0.0, 6.0, &river).unwrap();
        assert!((1.0..2.0).contains(&b.pos[0]) && b.pos[1] == 5.0, "{:?}", b.pos);
        assert!(Boat::launch([-20.0, 5.0], 0.0, 6.0, &river).is_none());
    }

    #[test]
    fn rows_north_and_drifts_south() {
        let mut b = Boat { pos: [10.0, 0.0], ..Default::default() };
        for _ in 0..300 {
            b.step(1.0, 0.0, [0.0, 1.0], 1.0 / 60.0, &river);
        }
        assert!((-44.0..-30.0).contains(&b.pos[1]), "{:?}", b.pos);
        let mut b = Boat { pos: [10.0, 0.0], ..Default::default() };
        for _ in 0..300 {
            b.step(0.0, 0.0, [0.0, 1.0], 1.0 / 60.0, &river);
        }
        assert!((b.pos[1] - 5.0).abs() < 0.01);
    }

    #[test]
    fn never_leaves_the_water() {
        let mut b = Boat { pos: [10.0, 0.0], yaw: 1.0, speed: 0.0 };
        for i in 0..2000 {
            b.step(1.0, if i % 300 < 100 { 1.0 } else { -0.2 }, [0.5, 1.0], 1.0 / 30.0, &river);
            assert!(fits(b.pos, &river), "{:?}", b.pos);
        }
    }
}
