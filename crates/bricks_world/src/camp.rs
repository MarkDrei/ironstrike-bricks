//! The camp that Fiete left behind on the bank of another world: tent, fire and two cups.

use crate::story::ferryman_place;
use crate::{Block, Generator};

/// Four worlds above home.
pub const CAMP_WORLD: i32 = 4;
/// Level ground this far around the fire.
const ROOM: i32 = 3;

/// The free cell of the fire: on the bank, not far from where the ferryman waits at home.
pub fn camp_place(seed: u64) -> [i32; 3] {
    let [x, z] = ferryman_place(&Generator::new(seed, 0)).map(|v| v as i32);
    let g = Generator::new(seed, CAMP_WORLD);
    let level = |[x, z]: [i32; 2]| {
        if !(6.0..16.0).contains(&g.shore(x, z)) {
            return false;
        }
        let y = g.height(x, z);
        let mut around = (-ROOM..=ROOM).flat_map(|dx| (-ROOM..=ROOM).map(move |dz| [x + dx, z + dz]));
        around.all(|[x, z]| g.height(x, z) == y && (1..4).all(|up| g.block(x, y + up, z) == Block::Air))
    };
    let rings = (0..200i32)
        .step_by(2)
        .flat_map(|r| (-r..=r).step_by(2).flat_map(move |a| [[a, -r], [a, r], [-r, a], [r, a]]));
    let [x, z] = rings.map(|[dx, dz]| [x + dx, z + dz]).find(|&p| level(p)).unwrap_or([x, z]);
    [x, g.height(x, z).max(-1) + 1, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camp_stands_on_dry_level_ground() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let [x, y, z] = camp_place(seed);
            let g = Generator::new(seed, CAMP_WORLD);
            assert!((6.0..16.0).contains(&g.shore(x, z)), "seed {seed}: {x} {z}");
            assert!(g.block(x + 3, y - 1, z - 3).is_solid() && g.block(x - 3, y, z + 3) == Block::Air);
            let [fx, fz] = ferryman_place(&Generator::new(seed, 0));
            assert!((fx - x as f32).hypot(fz - z as f32) < 200.0, "seed {seed}: {x} {z}");
        }
    }
}
