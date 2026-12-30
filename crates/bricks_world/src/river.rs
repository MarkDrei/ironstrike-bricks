//! The river network. It depends on the seed only, so water is in the same place in every parallel
//! world. A jittered diamond lattice: from every node one river runs south-west and one south-east,
//! so rivers always flow south, split and join, and enclose land of limited size.

use crate::noise::{fbm2, hash2, hash64, value2};

/// Mean width (west-east) of the land between rivers; its north-south extent is 2 * ROW.
pub const SPACING: f32 = 960.0;
const ROW: f32 = 480.0;
/// Nodes move up to this share of the spacing, which bounds the land size from below and above.
const JITTER: f32 = 0.22;
/// Share of land cells that are filled with water.
const LAKES: f32 = 0.06;

#[derive(Clone, Copy, Debug)]
pub struct Rivers {
    seed: u64,
}

impl Rivers {
    pub fn new(seed: u64) -> Self {
        Self { seed: hash64(seed ^ 0x0052_1BE5) }
    }

    /// Node `i` of row `j`; odd rows are shifted by half a cell.
    fn node(&self, i: i32, j: i32) -> [f32; 2] {
        let shift = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let jitter = |salt: u64| (hash2(self.seed ^ salt, i, j) * 2.0 - 1.0) * JITTER;
        [(i as f32 + shift + jitter(1)) * SPACING, (j as f32 + jitter(2)) * ROW]
    }

    /// The two nodes that node `i` of row `j` flows to: (south-west, south-east) in row `j + 1`.
    fn below(i: i32, j: i32) -> (i32, i32) {
        if j.rem_euclid(2) == 1 { (i, i + 1) } else { (i - 1, i) }
    }

    /// Position on the straight lattice: bending it gives rivers natural curves.
    fn bend(&self, x: i32, z: i32) -> [f32; 2] {
        let (fx, fz) = (x as f32, z as f32);
        let bend = |salt: u64| (fbm2(self.seed ^ salt, fx / 260.0, fz / 260.0, 3) - 0.5) * 170.0;
        [fx + bend(3), fz + bend(4)]
    }

    /// Lattice row and column of a bent position.
    fn cell(p: [f32; 2]) -> (i32, i32) {
        ((p[1] / ROW).floor() as i32, (p[0] / SPACING).floor() as i32)
    }

    /// The closest river piece: (distance to its middle line, start, end).
    fn nearest(&self, p: [f32; 2]) -> (f32, [f32; 2], [f32; 2]) {
        let (row, col) = Self::cell(p);
        let mut best = (f32::INFINITY, [0.0; 2], [0.0; 2]);
        for j in row - 1..=row + 1 {
            for i in col - 1..=col + 2 {
                let a = self.node(i, j);
                let (w, e) = Self::below(i, j);
                for b in [self.node(w, j + 1), self.node(e, j + 1)] {
                    let d = segment_distance(p, a, b);
                    if d < best.0 {
                        best = (d, a, b);
                    }
                }
            }
        }
        best
    }

    /// The land between the rivers around this place (or the lake): the node north of it, and its middle.
    pub fn plot(&self, x: i32, z: i32) -> ([i32; 2], [f32; 2]) {
        let p = self.bend(x, z);
        let (row, col) = Self::cell(p);
        for j in [row - 1, row, row - 2, row + 1] {
            for i in [col, col + 1, col - 1, col + 2] {
                let quad = self.diamond(i, j);
                if inside(p, quad) {
                    return ([i, j], [0, 1].map(|a| quad.iter().map(|q| q[a]).sum::<f32>() / 4.0));
                }
            }
        }
        // Only for rounding errors in the middle of a river.
        ([col, row], p)
    }

    /// The corners of the land below a node.
    fn diamond(&self, i: i32, j: i32) -> [[f32; 2]; 4] {
        let (w, e) = Self::below(i, j);
        let south = Self::below(w, j + 1).1;
        [self.node(i, j), self.node(e, j + 1), self.node(south, j + 2), self.node(w, j + 1)]
    }

    /// Direction and strength (up to 1) of the current; still water in lakes.
    pub fn flow(&self, x: i32, z: i32) -> [f32; 2] {
        let (d, a, b) = self.nearest(self.bend(x, z));
        let v = [b[0] - a[0], b[1] - a[1]];
        let k = (1.0 - (d - 17.0) / 20.0).clamp(0.0, 1.0) / v[0].hypot(v[1]);
        [v[0] * k, v[1] * k]
    }

    /// Distance to the nearest shore in metres (roughly): positive on land, negative in water.
    pub fn shore(&self, x: i32, z: i32) -> f32 {
        let (fx, fz) = (x as f32, z as f32);
        let p = self.bend(x, z);
        let half_width = 8.0 + 9.0 * value2(self.seed ^ 5, fx / 300.0, fz / 300.0);

        let (row, col) = Self::cell(p);
        let nearest = self.nearest(p).0;
        // A lake cell is the diamond below a node.
        for j in row - 2..=row + 1 {
            for i in col - 1..=col + 2 {
                if hash2(self.seed ^ 6, i, j) < LAKES && inside(p, self.diamond(i, j)) {
                    return -nearest - half_width;
                }
            }
        }
        nearest - half_width
    }
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
    let d = [ap[0] - ab[0] * t, ap[1] - ab[1] * t];
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

/// Whether a point lies in a convex quad with corners in order.
fn inside(p: [f32; 2], quad: [[f32; 2]; 4]) -> bool {
    (0..4).all(|k| {
        let (a, b) = (quad[k], quad[(k + 1) % 4]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rivers_flow_south_and_never_straight_east_west() {
        let r = Rivers::new(3);
        for j in -20..20 {
            for i in -20..20 {
                let a = r.node(i, j);
                let (w, e) = Rivers::below(i, j);
                for k in [w, e] {
                    let b = r.node(k, j + 1);
                    assert!(b[1] - a[1] > 0.4 * ROW, "row {j}, node {i}");
                    assert!((b[0] - a[0]).abs() < SPACING);
                }
                assert!(r.node(w, j + 1)[0] < r.node(e, j + 1)[0]);
            }
        }
    }

    #[test]
    fn land_size_is_limited() {
        // Along any west-east line, river follows land after a bounded distance.
        let r = Rivers::new(7);
        let (mut longest, mut water, mut total) = (0, 0, 0);
        for z in (0..12_000).step_by(700) {
            let mut run = 0;
            for x in (0..12_000).step_by(6) {
                total += 1;
                if r.shore(x, z) < 0.0 {
                    water += 1;
                    run = 0;
                } else {
                    run += 6;
                    longest = longest.max(run);
                }
            }
        }
        assert!((600..2200).contains(&longest), "longest land stretch {longest}");
        let share = water as f32 / total as f32;
        assert!((0.03..0.25).contains(&share), "water share {share}");
    }

    #[test]
    fn current_runs_south_in_rivers() {
        let r = Rivers::new(3);
        let wet = (0..4000).map(|x| (x, 900)).filter(|&(x, z)| (-20.0..0.0).contains(&r.shore(x, z)));
        let mut n = 0;
        for (x, z) in wet {
            let [vx, vz] = r.flow(x, z);
            assert!(vz >= 0.0 && vx.hypot(vz) <= 1.01);
            n += (vz > 0.3) as i32;
        }
        assert!(n > 20);
    }

    #[test]
    fn some_cells_are_lakes() {
        let r = Rivers::new(11);
        let deep = (0..200).flat_map(|i| (0..200).map(move |j| (i * 60, j * 60)));
        assert!(deep.into_iter().any(|(x, z)| r.shore(x, z) < -60.0));
    }
}
