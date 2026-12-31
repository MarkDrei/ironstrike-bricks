//! Bolko's mirror image: half machine, he stands still on a bank in world -1 until somebody brings the key for his back, which
//! lies in the workshop he left (user decision 2026-12-31). He knows nothing of the Bolko above.

use std::sync::Mutex;

use crate::generate::Generator;
use crate::ruins;
use crate::wreck::{CLEAR, DEEP, find_place, flat_bank};

pub const WORLD: i32 = -1;

/// Shown when he is addressed without the key.
pub const STILL: &str = "Er rührt sich nicht. In seinem Rücken fehlt der Aufziehschlüssel.";

/// The free cells where he stands, and in the middle of the workshop close by, where the key lies.
pub fn places(seed: u64) -> [[i32; 3]; 2] {
    // The log book asks often.
    static FOUND: Mutex<Option<(u64, [[i32; 3]; 2])>> = Mutex::new(None);
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, places)) = found.filter(|f| f.0 == seed) {
        return places;
    }
    let g = Generator::new(seed, WORLD);
    let [x, z] = Generator::new(seed, 0).start();
    let [wx, _, wz] = find_place(seed, DEEP.first);
    let mut taken = vec![(ruins::bank(&g), CLEAR), ([wx, wz], CLEAR)];
    let he = flat_bank(&g, [x, z + 60], 4.0..9.0, [1, 1], &taken);
    taken.push(([he[0], he[2]], 14.0));
    let shop = flat_bank(&g, [he[0], he[2] + 18], 4.0..12.0, [3, 2], &taken);
    *found = Some((seed, [he, shop]));
    [he, shop]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_stands_close_to_his_workshop() {
        for seed in [731, 1234, 7, 99] {
            let [he, shop] = places(seed);
            let far = ((he[0] - shop[0]) as f32).hypot((he[2] - shop[2]) as f32);
            assert!((14.0..70.0).contains(&far), "seed {seed}: {far}");
            let g = Generator::new(seed, WORLD);
            for [x, y, z] in [he, shop] {
                assert!(
                    y >= 0 && g.block(x, y - 1, z).is_solid() && !g.block(x, y, z).is_solid(),
                    "seed {seed}: {y}"
                );
            }
        }
    }
}
