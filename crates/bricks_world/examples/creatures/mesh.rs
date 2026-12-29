//! From distance function to a small file: surface, colours, simplification, bones.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::sdf::*;

/// Moves the part of the skin that is nearest to its segments (from, to, thickness).
pub struct Bone {
    pub parent: i8,
    pub pivot: V,
    pub segments: Vec<(V, V, f32)>,
}

type Paint = Box<dyn Fn(V, V, S, f32) -> S + Sync>;

pub struct Part {
    pub name: &'static str,
    pub bones: Vec<Bone>,
    pub lo: V,
    pub hi: V,
    pub cell: f32,
    pub f: Box<dyn Fn(V) -> S + Sync>,
    /// Colours a surface point: position, normal, what the shape says, how open it lies (0..1).
    pub paint: Paint,
}

/// x y z, normal, r g b, glow, roughness, openness, alpha, bumps, kind.
const N: usize = 15;
type Point = [f32; N];

/// Surface through the zero points of the grid (surface nets).
fn net(m: &Part) -> (Vec<V>, Vec<u32>) {
    let c = m.cell;
    let e = m.hi - m.lo;
    let n = [(e.x / c) as usize + 2, (e.y / c) as usize + 2, (e.z / c) as usize + 2];
    let at = |i: usize, j: usize, k: usize| m.lo + v(i as f32, j as f32, k as f32) * c;
    let id = |i: usize, j: usize, k: usize| (k * n[1] + j) * n[0] + i;
    let mut g = vec![0f32; n[0] * n[1] * n[2]];
    let slab = n[0] * n[1];
    std::thread::scope(|t| {
        for (w, chunk) in g.chunks_mut(slab * (n[2] / 5 + 1)).enumerate() {
            let first = w * (n[2] / 5 + 1);
            let at = &at;
            t.spawn(move || {
                for (q, o) in chunk.iter_mut().enumerate() {
                    let (k, r) = (q / slab + first, q % slab);
                    *o = (m.f)(at(r % n[0], r / n[0], k)).d
                }
            });
        }
    });
    let mut index = vec![u32::MAX; g.len()];
    let mut pts: Vec<V> = vec![];
    for k in 0..n[2] - 1 {
        for j in 0..n[1] - 1 {
            for i in 0..n[0] - 1 {
                let (mut sum, mut cnt) = (V::default(), 0);
                for a in 0..8usize {
                    for b in [1usize, 2, 4] {
                        if a & b == 0 {
                            let o = a | b;
                            let q = |a: usize| (i + (a & 1), j + (a >> 1 & 1), k + (a >> 2));
                            let (p1, p2) = (q(a), q(o));
                            let (d1, d2) = (g[id(p1.0, p1.1, p1.2)], g[id(p2.0, p2.1, p2.2)]);
                            if (d1 < 0.) != (d2 < 0.) {
                                sum = sum + at(p1.0, p1.1, p1.2).lerp(at(p2.0, p2.1, p2.2), d1 / (d1 - d2));
                                cnt += 1
                            }
                        }
                    }
                }
                if cnt > 0 {
                    index[id(i, j, k)] = pts.len() as u32;
                    pts.push(sum * (1. / cnt as f32))
                }
            }
        }
    }
    let mut tris = vec![];
    for k in 1..n[2] - 1 {
        for j in 1..n[1] - 1 {
            for i in 1..n[0] - 1 {
                let inside = g[id(i, j, k)] < 0.;
                let mut quad = |o: usize, q: [usize; 4]| {
                    if inside != (g[o] < 0.) {
                        let q = q.map(|x| index[x]);
                        if inside {
                            tris.extend([q[0], q[1], q[2], q[0], q[2], q[3]])
                        } else {
                            tris.extend([q[0], q[2], q[1], q[0], q[3], q[2]])
                        }
                    }
                };
                quad(id(i + 1, j, k), [id(i, j - 1, k - 1), id(i, j, k - 1), id(i, j, k), id(i, j - 1, k)]);
                quad(id(i, j + 1, k), [id(i - 1, j, k - 1), id(i - 1, j, k), id(i, j, k), id(i, j, k - 1)]);
                quad(id(i, j, k + 1), [id(i - 1, j - 1, k), id(i, j - 1, k), id(i, j, k), id(i - 1, j, k)]);
            }
        }
    }
    (pts, tris)
}

fn points(m: &Part, net: &[V]) -> Vec<Point> {
    let c = m.cell;
    let d = |p: V| (m.f)(p).d;
    let grad = |p: V, h: f32| {
        let corners = [v(1.0, -1.0, -1.0), v(-1.0, -1.0, 1.0), v(-1.0, 1.0, -1.0), v(1.0, 1.0, 1.0)];
        corners.iter().fold(V::default(), |g, &e| g + e * d(p + e * h)) * (0.25 / h)
    };
    let point = |&start: &V| {
        // Onto the exact surface.
        let mut p = start;
        for _ in 0..2 {
            let g = grad(p, c * 0.3);
            let step = g * (d(p) / g.dot(g).max(0.05));
            p = p - step * (c * 0.5 / step.len().max(c * 0.5));
        }
        let n = grad(p, c * 0.35).norm();
        let (mut hidden, mut w) = (0.0, 0.42);
        for r in [0.02, 0.05, 0.1, 0.18, 0.3] {
            hidden += w * (r - d(p + n * r)).max(0.0) / r;
            w *= 0.8;
        }
        let open = (1.0 - hidden).clamp(0.05, 1.0);
        let q = (m.paint)(p, n, (m.f)(p), open);
        // Light has the colour of the skin, so that one number is enough for it.
        let glow = q.glow.x.max(q.glow.y).max(q.glow.z);
        let hue = q.glow * (1.0 / glow.max(1e-6));
        let c = q.c.lerp(hue, ss(0.03, 0.35, glow));
        [p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, glow, q.rough, open, q.alpha, q.bump, q.kind as f32]
    };
    let mut out = vec![[0.0; N]; net.len()];
    let step = net.len() / 5 + 1;
    std::thread::scope(|t| {
        for (from, to) in net.chunks(step).zip(out.chunks_mut(step)) {
            t.spawn(move || from.iter().zip(to).for_each(|(p, o)| *o = point(p)));
        }
    });
    out
}

fn at(p: &Point) -> V {
    v(p[0], p[1], p[2])
}

fn cross(a: V, b: V) -> V {
    v(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

/// Squared distance to a set of planes, weighted by their area.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: V, d: f32, w: f32) -> Self {
        let p = [n.x, n.y, n.z, d].map(f64::from);
        let (mut q, mut k) = ([0.0; 10], 0);
        for i in 0..4 {
            for j in i..4 {
                q[k] = p[i] * p[j] * w as f64;
                k += 1;
            }
        }
        Self(q)
    }
    fn plus(self, o: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
    fn cost(&self, p: V) -> f64 {
        let (p, mut sum, mut k) = ([p.x, p.y, p.z, 1.0].map(f64::from), 0.0, 0);
        for i in 0..4 {
            for j in i..4 {
                sum += self.0[k] * p[i] * p[j] * if i == j { 1.0 } else { 2.0 };
                k += 1;
            }
        }
        sum.max(0.0)
    }
}

/// Merges neighbouring points, cheapest first, until `target` triangles are left. Edges of colour
/// and light cost extra, so they stay sharp.
fn simplify(points: &mut Vec<Point>, tris: &mut Vec<u32>, target: usize) {
    const COLOUR: f32 = 0.08;
    let mut faces: Vec<[u32; 3]> = tris.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
    let mut of: Vec<Vec<u32>> = vec![vec![]; points.len()];
    let mut quadrics = vec![Quadric::default(); points.len()];
    let normal = |points: &[Point], f: [u32; 3]| {
        let [a, b, c] = f.map(|i| at(&points[i as usize]));
        cross(b - a, c - a)
    };
    for (i, &f) in faces.iter().enumerate() {
        let n = normal(points, f);
        let unit = n.norm();
        let q = Quadric::plane(unit, -unit.dot(at(&points[f[0] as usize])), n.len());
        for p in f {
            of[p as usize].push(i as u32);
            quadrics[p as usize] = quadrics[p as usize].plus(q);
        }
    }
    let mut version = vec![0u32; points.len()];
    // Best place of the merged point (0 = a, 1 = b) and its cost.
    let best = |points: &[Point], quadrics: &[Quadric], a: usize, b: usize| {
        let (p, q) = (&points[a], &points[b]);
        let sum = quadrics[a].plus(quadrics[b]);
        let places = [0.0, 0.5, 1.0].map(|t| (sum.cost(at(p).lerp(at(q), t)), t));
        let (cost, t) = places.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let differ: f32 = (6..10).map(|k| (p[k].max(0.0).sqrt() - q[k].max(0.0).sqrt()).powi(2)).sum();
        let far = (at(p) - at(q)).len();
        (cost + (COLOUR * differ * far.powi(3) + 1e-5 * far.powi(4)) as f64, t)
    };
    let mut heap = BinaryHeap::new();
    let push = |heap: &mut BinaryHeap<_>,
                points: &[Point],
                quadrics: &[Quadric],
                version: &[u32],
                a: u32,
                b: u32| {
        let (cost, _) = best(points, quadrics, a as usize, b as usize);
        heap.push(Reverse((cost.to_bits(), a, b, version[a as usize], version[b as usize])));
    };
    for f in &faces {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            if a < b {
                push(&mut heap, points, &quadrics, &version, a, b);
            }
        }
    }
    let mut left = faces.len();
    while left > target {
        let Some(Reverse((_, a, b, va, vb))) = heap.pop() else { break };
        let (ai, bi) = (a as usize, b as usize);
        if version[ai] != va || version[bi] != vb {
            continue;
        }
        let (_, t) = best(points, &quadrics, ai, bi);
        let mut merged: Point = std::array::from_fn(|k| mix(points[ai][k], points[bi][k], t));
        let n = v(merged[3], merged[4], merged[5]).norm();
        merged[3..6].copy_from_slice(&[n.x, n.y, n.z]);
        merged[14] = points[if t < 0.6 { ai } else { bi }][14];
        // No triangle may turn over.
        let turns = [ai, bi].iter().any(|&p| {
            of[p].iter().any(|&f| {
                let f = faces[f as usize];
                if f.contains(&a) && f.contains(&b) {
                    return false;
                }
                let [q, r, s] =
                    f.map(|i| if i == a || i == b { at(&merged) } else { at(&points[i as usize]) });
                let (old, new) = (normal(points, f), cross(r - q, s - q));
                old.dot(new) < 0.3 * old.len() * new.len() || new.dot(n) < 0.0
            })
        });
        if turns {
            continue;
        }
        points[ai] = merged;
        quadrics[ai] = quadrics[ai].plus(quadrics[bi]);
        version[bi] += 1;
        for f in std::mem::take(&mut of[bi]) {
            let face = &mut faces[f as usize];
            if face.contains(&a) {
                // Gone: remove it from its third corner as well.
                for p in *face {
                    of[p as usize].retain(|&x| x != f);
                }
                *face = [0; 3];
                left -= 1;
            } else {
                face.iter_mut().filter(|p| **p == b).for_each(|p| *p = a);
                of[ai].push(f);
            }
        }
        version[ai] += 1;
        let mut near: Vec<u32> = of[ai].iter().flat_map(|&f| faces[f as usize]).filter(|&p| p != a).collect();
        near.sort_unstable();
        near.dedup();
        for p in near {
            push(&mut heap, points, &quadrics, &version, a, p);
        }
    }
    // Number the points in the order of use.
    let mut number = vec![u32::MAX; points.len()];
    let mut kept = vec![];
    tris.clear();
    for p in faces.into_iter().filter(|f| f[0] != f[1]).flatten() {
        if number[p as usize] == u32::MAX {
            number[p as usize] = kept.len() as u32;
            kept.push(points[p as usize]);
        }
        tris.push(number[p as usize]);
    }
    *points = kept;
}

/// The two bones that move a point, and how much belongs to the first.
fn weights(bones: &[Bone], p: V) -> (u8, u8, f32) {
    let mut near: Vec<(f32, u8)> = (bones.iter().enumerate())
        .map(|(i, b)| {
            let far = b.segments.iter().map(|&(a, e, r)| limb(p, a, e, r, r)).fold(9.0, f32::min);
            (far.max(0.0) + 0.012, i as u8)
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (a, b) = (near[0], near[1]);
    let much = 1.0 / (1.0 + (a.0 / b.0).powi(3));
    (a.1, b.1, much)
}

/// Triangles before and after, and the file as `beasts.rs` reads it. All parts, each with its number of
/// triangles, become one body with the bones of the first.
pub fn file(parts: &[(Part, usize)]) -> (usize, usize, Vec<u8>) {
    let m = &parts[0].0;
    let (mut before, mut points, mut tris) = (0, vec![], vec![]);
    for (part, target) in parts {
        let (surface, mut faces) = net(part);
        let mut skin = self::points(part, &surface);
        before += faces.len() / 3;
        simplify(&mut skin, &mut faces, *target);
        tris.extend(faces.iter().map(|i| i + points.len() as u32));
        points.extend(skin);
    }
    assert!(points.len() < 65536);
    let mut out = vec![];
    for n in [points.len(), tris.len(), m.bones.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    for b in &m.bones {
        for x in [b.parent as f32, b.pivot.x, b.pivot.y, b.pivot.z] {
            out.extend(x.to_le_bytes());
        }
    }
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    for p in &points {
        for x in &p[..3] {
            out.extend(((x * 8192.0).round() as i16).to_le_bytes());
        }
        out.extend(p[3..6].iter().map(|n| (n * 127.0).round() as i8 as u8));
        // Square roots keep dark colours and weak light exact.
        out.extend(p[6..9].iter().map(|c| byte(c.max(0.0).sqrt())));
        out.push(byte((p[9] / 6.0).max(0.0).sqrt()));
        out.extend([p[10], p[11], p[12], p[13] / 3.0].map(byte));
        let (a, b, much) = weights(&m.bones, at(p));
        // Few bones: the upper three bits are free for the kind.
        out.extend([a | (p[14] as u8) << 5, b, byte(much)]);
    }
    for i in &tris {
        out.extend((*i as u16).to_le_bytes());
    }
    (before, tris.len() / 3, out)
}
