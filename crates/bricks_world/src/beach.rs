//! The place at the beach near the start: campfires, and benches around one of them. Later the residents meet here.

use crate::{Block, Generator};

/// Fire spots relative to the start point (x, z).
const SPOTS: [[i32; 2]; 3] = [[-5, -6], [3, -9], [-2, -15]];
/// The two halves of every bench, seen from the fire.
const BENCHES: [[[i32; 2]; 2]; 4] =
    [[[2, 0], [2, 1]], [[-2, 0], [-2, -1]], [[0, 2], [-1, 2]], [[0, -2], [1, -2]]];

/// The free cell on the ground of home, not in the river or in a plant.
fn ground(g: &Generator, [x, z]: [i32; 2]) -> Option<[i32; 3]> {
    let y = g.height(x, z) + 1;
    (y >= 0 && (0..2).all(|up| g.block(x, y + up, z) == Block::Air)).then_some([x, y, z])
}

/// Where the campfires burn.
pub fn fires(home: &Generator) -> Vec<[i32; 3]> {
    let [x, z] = home.start();
    SPOTS.iter().filter_map(|[dx, dz]| ground(home, [x + dx, z + dz])).collect()
}

/// Benches around the fire that has room for most of them.
pub fn benches(home: &Generator) -> Vec<([i32; 3], Block)> {
    let around = |[x, y, z]: [i32; 3]| {
        let fits = |halves: &[[i32; 2]; 2]| {
            let cells = halves.map(|[dx, dz]| ground(home, [x + dx, z + dz]));
            // Level, and nobody has to climb up to it.
            cells.iter().flatten().filter(|c| c[1] == y).count() == 2
        };
        let halves = BENCHES.iter().filter(|b| fits(b)).flatten();
        halves.map(|[dx, dz]| ([x + dx, y, z + dz], Block::Bench)).collect::<Vec<_>>()
    };
    fires(home).into_iter().map(around).max_by_key(Vec::len).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_benches_at_a_fire() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let home = Generator::new(seed, 0);
            let (fires, benches) = (fires(&home), benches(&home));
            assert!(benches.len() >= 4, "seed {seed}: {fires:?} {benches:?}");
            assert!(benches.iter().all(|(c, _)| !fires.contains(c)), "seed {seed}");
        }
    }
}
