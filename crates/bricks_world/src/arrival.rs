//! The ways on which travellers come to the fire for the first time: down the river, out of the wood, from the dark.

use std::collections::{HashMap, VecDeque};

use crate::{Block, World};

type Cell = [i32; 3];

/// Marla says this so far down the river.
pub const GRUMBLES: [(f32, &str); 2] =
    [(0.2, "Links! Ich habe links gesagt!"), (0.65, "Elf Jahre, und du triffst das Ufer immer noch nicht.")];
/// Bolko on his way.
pub const LOST: [&str; 2] = ["Moment. Wo wollte ich noch mal hin?", "Ach ja. Feuer!"];
/// How far down the river somebody drifts.
const DRIFT: usize = 30;
const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// Every cell from where one can walk to a place, with the number of steps and the next cell.
pub struct Ways(pub HashMap<Cell, (u32, Cell)>);

impl World {
    /// Feet fit here: solid ground, but no bench, and neither fire nor water.
    fn is_path(&self, [x, y, z]: Cell) -> bool {
        let free = |y| {
            self.block(x, y, z).is_some_and(|b| !b.is_solid() && !matches!(b, Block::Water | Block::Campfire))
        };
        free(y) && free(y + 1) && self.block(x, y - 1, z).is_some_and(|b| b.is_solid() && b != Block::Bench)
    }

    /// All ways to a cell; steps are one block high at most.
    pub fn ways(&self, to: Cell, reach: u32) -> Ways {
        let mut all = HashMap::from([(to, (0, to))]);
        let mut todo = VecDeque::from([to]);
        while let Some(cell @ [x, y, z]) = todo.pop_front() {
            let steps = all[&cell].0 + 1;
            if steps > reach {
                continue;
            }
            for [dx, dz] in SIDES {
                let next =
                    [0, 1, -1].map(|up| [x + dx, y + up, z + dz]).into_iter().find(|c| self.is_path(*c));
                if let Some(next) = next.filter(|c| !all.contains_key(c)) {
                    all.insert(next, (steps, cell));
                    todo.push_back(next);
                }
            }
        }
        Ways(all)
    }

    fn is_near_tree(&self, [x, y, z]: Cell) -> bool {
        (-2..=2).any(|dx| (-2..=2).any(|dz| self.block(x + dx, y + 1, z + dz) == Some(Block::Wood)))
    }
}

impl Ways {
    /// From a cell to the place.
    pub fn trail(&self, from: Cell) -> Vec<Cell> {
        let mut trail = vec![from];
        while let Some(&(steps, next)) = self.0.get(&trail[trail.len() - 1])
            && steps > 0
        {
            trail.push(next);
        }
        trail
    }

    /// Far away from the river, for somebody who comes on foot.
    pub fn inland(&self, world: &World) -> Option<Cell> {
        let far = |c: &Cell| self.0[c].0 as i32 + 3 * world.generator.shore(c[0], c[2]).min(20.0) as i32;
        self.0.keys().copied().max_by_key(|c| (far(c), *c))
    }

    /// Places between trees not far away, for somebody who only watches.
    pub fn hideouts(&self, world: &World) -> Vec<Cell> {
        let mut all: Vec<_> =
            self.0.iter().filter(|(_, w)| (9..=18).contains(&w.0)).map(|(c, _)| *c).collect();
        all.sort();
        let trees: Vec<_> = all.iter().copied().filter(|c| world.is_near_tree(*c)).collect();
        if trees.is_empty() { all } else { trees }
    }

    /// Down the river to the bank next to the place, one metre from point to point, and the dry cell there.
    pub fn drift(&self, world: &World) -> Option<(Vec<[f32; 2]>, Cell)> {
        let wet = |[x, z]: [i32; 2]| world.block(x, -1, z) == Some(Block::Water) && world.navigable(x, z);
        let banks = self.0.iter().flat_map(|(&c, &(steps, _))| {
            let water = SIDES.iter().map(move |[dx, dz]| [c[0] + dx, c[2] + dz]).find(|w| wet(*w));
            water.filter(|_| c[1] <= 1).map(|w| (steps, c, w))
        });
        let (_, bank, mut at) = banks.min()?;
        let mut path = vec![at];
        for _ in 0..DRIFT {
            // Against the current, a few metres from the bank.
            let next = [0, -1, 1].map(|dx| [at[0] + dx, at[1] - 1]).into_iter().filter(|w| wet(*w));
            let off = |[x, z]: &[i32; 2]| (world.generator.shore(*x, *z) + 4.0).abs();
            let Some(next) = next.min_by(|a, b| off(a).total_cmp(&off(b))) else { break };
            path.push(next);
            at = next;
        }
        path.reverse();
        Some((path.into_iter().map(|p| p.map(|v| v as f32 + 0.5)).collect(), bank))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Generator, beach};

    #[test]
    fn everybody_finds_a_way_to_the_fire() {
        for seed in [731, 1234, 1, 2, 3, 7, 42] {
            let home = Generator::new(seed, 0);
            let mut w = World::new(home);
            w.furnish(0, beach::camp(&home));
            let place = w.fireside();
            let [x, _, z] = place.fire.map(|v| v.div_euclid(32));
            (-2..=2).for_each(|a| (-2..=2).for_each(|b| w.load([x + a, z + b])));
            let to = place.front(place.seats[0]);
            let ways = w.ways(to, 40);
            let ends = |from: Cell| {
                let trail = ways.trail(from);
                let steady = trail.windows(2).all(|p| {
                    (p[0][0] - p[1][0]).abs() + (p[0][2] - p[1][2]).abs() == 1
                        && (p[0][1] - p[1][1]).abs() < 2
                });
                steady && trail.last() == Some(&to) && trail.len() as u32 == ways.0[&from].0 + 1
            };
            let inland = ways.inland(&w).unwrap();
            assert!(ends(inland) && ways.0[&inland].0 > 15, "seed {seed}: {inland:?}");
            let hideouts = ways.hideouts(&w);
            assert!(hideouts.len() > 5 && hideouts.iter().all(|c| ends(*c)), "seed {seed}");
            let (path, bank) = ways.drift(&w).unwrap_or_else(|| panic!("seed {seed}: no water"));
            assert!(path.len() > 12 && ends(bank), "seed {seed}: {} m", path.len());
            let end = path[path.len() - 1];
            assert!((end[0] - bank[0] as f32 - 0.5).hypot(end[1] - bank[2] as f32 - 0.5) < 1.1);
            assert!(path.windows(2).all(|p| p[1][1] == p[0][1] + 1.0), "with the current");
        }
    }
}
