//! The place at the beach near the start: campfires, and benches around one of them. People who look for a home come to
//! such a place in the evening. The player may take it apart and build another one anywhere at home.

use crate::{Block, Generator, World};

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

/// What a new game has there.
pub fn camp(home: &Generator) -> Vec<([i32; 3], Block)> {
    fires(home).into_iter().map(|c| (c, Block::Campfire)).chain(benches(home)).collect()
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

/// What a place can lack; one bit each in `Fireside::lacks`.
const LACKS: [&str; 3] =
    ["ein Lagerfeuer", "Sitzbänke für vier rund ums Feuer", "freier Boden rund ums Feuer"];
/// Benches and free ground count this far around the fire.
const AROUND: i32 = 3;
const SEATS: usize = 4;
const FREE: usize = 8;

/// The names of what is missing.
pub fn lacks(bits: u8) -> String {
    let names: Vec<_> = LACKS.iter().enumerate().filter(|(i, _)| bits & 1 << i != 0).map(|l| *l.1).collect();
    names.join(", ")
}

/// The best place around a campfire at home.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fireside {
    pub fire: [i32; 3],
    /// Halves of benches; the first ones are far from each other.
    pub seats: Vec<[i32; 3]>,
    pub lacks: u8,
}

impl Fireside {
    /// From a seat one step towards the fire.
    pub fn front(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        let (dx, dz) = (self.fire[0] - x, self.fire[2] - z);
        if dx.abs() > dz.abs() { [x + dx.signum(), y, z] } else { [x, y, z + dz.signum()] }
    }
}

impl World {
    /// Works from every world and without loaded chunks. A complete place comes first, then the one next to the start.
    pub fn fireside(&self) -> Fireside {
        let home = Generator::new(self.generator.seed, 0);
        let edits = self.edits.get(&0);
        let at = |[x, y, z]: [i32; 3]| {
            let (pos, [lx, ly, lz]) = Self::split(x, y, z);
            let edit = edits.and_then(|e| e.get(&pos)?.get(&(crate::Chunk::index(lx, ly, lz) as u16)));
            edit.copied().unwrap_or_else(|| home.block(x, y, z))
        };
        let look = |fire @ [x, y, z]: [i32; 3]| {
            let cells =
                || (-AROUND..=AROUND).flat_map(move |dx| (-AROUND..=AROUND).map(move |dz| [x + dx, z + dz]));
            let benches = cells().flat_map(|[x, z]| [y - 1, y, y + 1].map(|y| [x, y, z]));
            let mut open: Vec<_> = benches
                .filter(|&c @ [x, y, z]| at(c) == Block::Bench && !at([x, y + 1, z]).is_solid())
                .collect();
            let count = open.len();
            // Whoever comes next sits as far as possible from the others.
            let mut seats: Vec<[i32; 3]> = Vec::new();
            let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|i| (a[i] - b[i]).pow(2)).sum::<i32>();
            while let Some(i) = (0..open.len())
                .max_by_key(|&i| (seats.iter().map(|s| far(*s, open[i])).min().unwrap_or(0), usize::MAX - i))
            {
                seats.push(open.swap_remove(i));
            }
            let free = cells().filter(|&[x, z]| {
                at([x, y - 1, z]).is_solid() && [y, y + 1].iter().all(|&y| at([x, y, z]) == Block::Air)
            });
            let lacks = ((count < SEATS) as u8) << 1 | ((free.count() < FREE) as u8) << 2;
            Fireside { fire, seats, lacks }
        };
        let [sx, sz] = home.start();
        let fires = edits.into_iter().flatten().flat_map(|(pos, blocks)| {
            let [ox, oy, oz] = pos.origin();
            blocks.iter().filter(|(_, b)| **b == Block::Campfire).map(move |(&i, _)| {
                let [x, y, z] = crate::Chunk::local(i as usize);
                [ox + x as i32, oy + y as i32, oz + z as i32]
            })
        });
        let nothing = Fireside { lacks: 1, ..Default::default() };
        fires
            .map(look)
            .min_by_key(|p| {
                let [x, y, z] = p.fire;
                (p.lacks.count_ones(), (x - sx).pow(2) + (z - sz).pow(2), y)
            })
            .unwrap_or(nothing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_can_be_taken_apart_and_built_elsewhere() {
        for seed in [731, 1234, 1, 2, 3, 7, 42, 99] {
            let home = Generator::new(seed, 0);
            let mut w = World::new(home);
            assert_eq!(lacks(w.fireside().lacks), "ein Lagerfeuer");
            w.furnish(0, camp(&home));
            let place = w.fireside();
            assert_eq!(place.lacks, 0, "seed {seed}: {place:?}");
            let [a, b] = [place.seats[0], place.seats[1]];
            assert!((0..3).any(|i| (a[i] - b[i]).abs() > 1), "seed {seed}: {place:?}");
            // Without the benches; seen from another world.
            w.furnish(0, benches(&home).into_iter().map(|(c, _)| (c, Block::Air)));
            w.enter(1);
            assert_eq!(lacks(w.fireside().lacks), "Sitzbänke für vier rund ums Feuer");
            // High above everything on a floor of planks.
            let floor = (0..49).map(|i| ([500 + i % 7, 90, 500 + i / 7], Block::Planks));
            w.furnish(0, floor);
            w.furnish(0, [([503, 91, 503], Block::Campfire)]);
            w.furnish(
                0,
                [[501, 503], [501, 504], [505, 503], [505, 504]].map(|[x, z]| ([x, 91, z], Block::Bench)),
            );
            let place = w.fireside();
            assert_eq!((place.fire, place.lacks), ([503, 91, 503], 0), "seed {seed}");
            // Walls all around leave no room.
            w.furnish(
                0,
                (0..49)
                    .filter(|i| i % 7 < 2 || i % 7 > 4)
                    .map(|i| ([500 + i % 7, 92, 500 + i / 7], Block::Stone)),
            );
            assert_ne!(w.fireside().fire, [503, 91, 503]);
        }
    }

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
