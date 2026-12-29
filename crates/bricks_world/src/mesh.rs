//! Turns a chunk into triangle meshes: only faces next to air or water, with per-vertex ambient
//! occlusion. Equal neighbouring faces become one rectangle. Water is a mesh of its own because it is transparent.

use crate::{Block, CHUNK_SIZE, Chunk};

/// Plain mesh buffers, ready to copy into any engine's mesh type.
/// Positions are local to the chunk origin. Triangles are counter-clockwise seen from outside.
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Linear RGB (block colour darkened by ambient occlusion) and the block number / 255.
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn face_count(&self) -> usize {
        self.indices.len() / 6
    }

    /// The same surface with as few quads as possible and without colours, for drawing shadows.
    /// Merged quads reach a hair over their edges, so no light falls through where they meet.
    pub fn merged(&self) -> (Vec<[f32; 3]>, Vec<u32>) {
        const S: usize = CHUNK_SIZE;
        const OVER: f32 = 0.002;
        // One bit per face: direction, plane, v; the bit is u.
        let mut rows = vec![0u32; FACES.len() * (S + 1) * S];
        let axis = |a: [i32; 3]| a.iter().position(|&c| c != 0).unwrap();
        for (quad, normal) in self.positions.as_chunks::<4>().0.iter().zip(self.normals.iter().step_by(4)) {
            let direction = FACES.iter().position(|(n, ..)| n.map(|c| c as f32) == *normal).unwrap();
            let (n, u, v) = FACES[direction];
            let span = |a: [i32; 3]| {
                let along = || quad.iter().map(|p| p[axis(a)].round() as usize);
                (along().min().unwrap(), along().max().unwrap())
            };
            let ((n, _), (u0, u1), (v0, v1)) = (span(n), span(u), span(v));
            let run = (u32::MAX >> (S - (u1 - u0))) << u0;
            let plane = (direction * (S + 1) + n) * S;
            rows[plane + v0..plane + v1].iter_mut().for_each(|row| *row |= run);
        }
        let (mut positions, mut indices) = (Vec::new(), Vec::new());
        for (i, plane) in rows.as_chunks_mut::<S>().0.iter_mut().enumerate() {
            let (n, u, v) = FACES[i / (S + 1)];
            for v0 in 0..S {
                while plane[v0] != 0 {
                    let u0 = plane[v0].trailing_zeros();
                    let width = (plane[v0] >> u0).trailing_ones();
                    let run = (u32::MAX >> (32 - width)) << u0;
                    let high = plane[v0..].iter().take_while(|&&row| row & run == run).count();
                    plane[v0..v0 + high].iter_mut().for_each(|row| *row &= !run);
                    let first = positions.len() as u32;
                    let ([u0, v0], [u1, v1]) =
                        ([u0 as f32, v0 as f32], [(u0 + width) as f32, (v0 + high) as f32]);
                    for (cu, cv) in [
                        (u0 - OVER, v0 - OVER),
                        (u1 + OVER, v0 - OVER),
                        (u1 + OVER, v1 + OVER),
                        (u0 - OVER, v1 + OVER),
                    ] {
                        let mut p = [0.0; 3];
                        p[axis(n)] = (i % (S + 1)) as f32;
                        p[axis(u)] = cu;
                        p[axis(v)] = cv;
                        positions.push(p);
                    }
                    indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
                }
            }
        }
        (positions, indices)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChunkMesh {
    pub solid: MeshData,
    /// Where water meets air.
    pub water: MeshData,
}

/// The water surface lies this far below the top of its block.
const WATER_DROP: f32 = 0.12;

/// Face directions: (normal, u axis, v axis) with u × v = normal.
const FACES: [([i32; 3], [i32; 3], [i32; 3]); 6] = [
    ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0]),
    ([0, 1, 0], [0, 0, 1], [1, 0, 0]),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
    ([0, 0, -1], [0, 1, 0], [1, 0, 0]),
];

/// Brightness per ambient-occlusion level (0 = darkest corner).
const AO_LIGHT: [f32; 4] = [0.45, 0.65, 0.82, 1.0];

#[inline]
fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn scale(a: [i32; 3], k: i32) -> [i32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// Mesh one chunk. `outside` answers for local coordinates outside 0..CHUNK_SIZE (the
/// neighbouring chunks), so faces on chunk borders are culled correctly.
pub fn mesh_chunk(chunk: &Chunk, outside: impl Fn(i32, i32, i32) -> Block) -> ChunkMesh {
    let mut mesh = ChunkMesh::default();
    if chunk.is_empty() {
        return mesh;
    }
    // The chunk with one more layer around it, so every neighbour is a plain step in one list.
    const WIDE: i32 = CHUNK_SIZE as i32 + 2;
    let s = CHUNK_SIZE as i32;
    let step = |[x, y, z]: [i32; 3]| ((y * WIDE + z) * WIDE + x) as isize;
    let mut cells = Vec::with_capacity((WIDE * WIDE * WIDE) as usize);
    for y in -1..=s {
        for z in -1..=s {
            let inside = (0..s).contains(&y) && (0..s).contains(&z);
            cells.extend((-1..=s).map(|x| {
                if inside && (0..s).contains(&x) {
                    chunk.get(x as usize, y as usize, z as usize)
                } else {
                    outside(x, y, z)
                }
            }));
        }
    }
    let solid: Vec<bool> = cells.iter().map(|b| b.is_cube()).collect();

    // Block and occlusion of the visible faces in one plane, by v and u.
    let mut plane = [[None::<Face>; CHUNK_SIZE]; CHUNK_SIZE];
    for &(n, u, v) in &FACES {
        for depth in 0..s {
            let mut any = false;
            let start = step(add(scale(n.map(i32::abs), depth), [1; 3]));
            for (j, row) in (0..).zip(&mut plane) {
                for (i, face) in (0..).zip(row) {
                    let here = start + step(u) * i + step(v) * j;
                    let block = cells[here as usize];
                    let water = block == Block::Water;
                    if !water && !solid[here as usize] {
                        continue;
                    }
                    let front = here + step(n);
                    if solid[front as usize] || water && cells[front as usize] == Block::Water {
                        continue;
                    }
                    let ao = CORNERS.map(|[cu, cv]| {
                        let (du, dv) = (step(u) * (cu * 2 - 1) as isize, step(v) * (cv * 2 - 1) as isize);
                        let [s1, s2, c] = [du, dv, du + dv].map(|d| solid[(front + d) as usize]);
                        if s1 && s2 { 0 } else { 3 - (s1 as u8 + s2 as u8 + c as u8) }
                    });
                    *face = Some(Face { block, ao });
                    any = true;
                }
            }
            if any {
                let far = (n.iter().sum::<i32>() > 0) as i32;
                merge(&mut plane, |face, [i, j], [width, height]| {
                    let water = face.block == Block::Water;
                    let m = if water { &mut mesh.water } else { &mut mesh.solid };
                    let base = face.block.linear();
                    let first = m.positions.len() as u32;
                    // Large faces reach a hair over their edges: they meet smaller ones there, and rounding
                    // would leave bright cracks.
                    let over = if width * height > 1 && !water { OVERLAP } else { 0.0 };
                    let cell = add(add(scale(n.map(i32::abs), depth), scale(u, i)), scale(v, j));
                    let corner = add(cell, scale(n, far));
                    for ([cu, cv], ao) in CORNERS.into_iter().zip(face.ao) {
                        let l = AO_LIGHT[ao as usize];
                        let reach = |c: i32, size: i32| (c * size) as f32 + (c * 2 - 1) as f32 * over;
                        let (cu, cv) = (reach(cu, width), reach(cv, height));
                        let mut p: [f32; 3] =
                            std::array::from_fn(|k| corner[k] as f32 + u[k] as f32 * cu + v[k] as f32 * cv);
                        if water && p[1] > cell[1] as f32 {
                            p[1] -= WATER_DROP;
                        }
                        m.positions.push(p);
                        m.normals.push(n.map(|c| c as f32));
                        m.colors.push([
                            base[0] * l,
                            base[1] * l,
                            base[2] * l,
                            face.block as u8 as f32 / 255.0,
                        ]);
                    }
                    // Split the quad along the brighter diagonal so AO interpolates evenly.
                    if face.ao[0] + face.ao[2] >= face.ao[1] + face.ao[3] {
                        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
                    } else {
                        m.indices.extend([1, 2, 3, 1, 3, 0].map(|i| first + i));
                    }
                });
            }
        }
    }
    mesh
}

/// Corners of a face in (u, v).
const CORNERS: [[i32; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];
/// How far merged faces reach over their edges, in metres.
const OVERLAP: f32 = 0.001;

#[derive(Clone, Copy, PartialEq)]
struct Face {
    block: Block,
    /// Light of the corners, 0 (dark) to 3.
    ao: [u8; 4],
}

/// Empties a plane of faces into rectangles of equal ones: calls `emit(face, [u, v], [width, height])`. The
/// patterns of blocks come from their place in the world, so a rectangle looks the same as single faces.
fn merge(
    plane: &mut [[Option<Face>; CHUNK_SIZE]; CHUNK_SIZE],
    mut emit: impl FnMut(Face, [i32; 2], [i32; 2]),
) {
    for j in 0..CHUNK_SIZE {
        for i in 0..CHUNK_SIZE {
            let Some(face) = plane[j][i] else { continue };
            let [a, b, c, d] = face.ao;
            let same = |f: &Option<Face>| *f == Some(face);
            // Shade that changes in a direction must not be stretched. Every water cell keeps its own corners.
            let solid = face.block != Block::Water;
            let width = if solid && a == b && c == d {
                plane[j][i..].iter().take_while(|f| same(f)).count()
            } else {
                1
            };
            let height = if solid && a == d && b == c {
                plane[j..].iter().take_while(|row| row[i..i + width].iter().all(same)).count()
            } else {
                1
            };
            plane[j..j + height].iter_mut().for_each(|row| row[i..i + width].fill(None));
            emit(face, [i as i32, j as i32], [width as i32, height as i32]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air(_: i32, _: i32, _: i32) -> Block {
        Block::Air
    }

    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }

    fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    #[test]
    fn single_block_has_six_faces() {
        let mut c = Chunk::default();
        c.set(4, 4, 4, Block::Stone);
        let m = mesh_chunk(&c, air).solid;
        assert_eq!(m.face_count(), 6);
        assert_eq!(m.positions.len(), 24);
        assert_eq!(m.indices.len(), 36);
        for p in &m.positions {
            assert!(p.iter().all(|&v| v == 4.0 || v == 5.0), "{p:?}");
        }
        // Lone block: no occlusion, full colour.
        let full = Block::Stone.linear();
        assert!(m.colors.iter().all(|c| c[0] == full[0]));
    }

    #[test]
    fn merged_faces_cover_the_same_surface() {
        let mut c = Chunk::default();
        // A floor of two kinds of block with a hole and a pillar.
        for x in 0..32 {
            for z in 0..32 {
                c.set(x, 0, z, if x < 9 { Block::Stone } else { Block::Dirt });
            }
        }
        c.set(20, 0, 7, Block::Air);
        c.set(5, 1, 5, Block::Wood);
        let full = mesh_chunk(&c, air).solid;
        let (positions, indices) = full.merged();
        // Area in each direction, triangle by triangle.
        let area = |p: &[[f32; 3]], indices: &[u32]| {
            let mut sum = [0.0f32; 6];
            for t in indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| p[t[i] as usize]);
                for (i, n) in cross(sub(b, a), sub(c, a)).into_iter().enumerate() {
                    sum[i * 2 + (n < 0.0) as usize] += n.abs() / 2.0;
                }
            }
            sum
        };
        // Square metres: the floor less the hole; its edge, the inside of the hole and the pillar.
        let want = [34.0, 34.0, 1023.0, 1023.0, 34.0, 34.0];
        for got in [area(&full.positions, &full.indices), area(&positions, &indices)] {
            assert!(want.iter().zip(got).all(|(a, b)| (a - b).abs() < 1.0), "{got:?}");
        }
        assert!(indices.len() < full.indices.len() && full.face_count() < 60, "{}", full.face_count());
    }

    #[test]
    fn triangles_face_outwards() {
        let mut c = Chunk::default();
        c.set(1, 1, 1, Block::Dirt);
        let m = mesh_chunk(&c, air).solid;
        for tri in m.indices.chunks(3) {
            let [a, b, cc] = [0, 1, 2].map(|i| m.positions[tri[i] as usize]);
            let n = cross(sub(b, a), sub(cc, a));
            let want = m.normals[tri[0] as usize];
            let dot = n[0] * want[0] + n[1] * want[1] + n[2] * want[2];
            assert!(dot > 0.0, "triangle {tri:?} faces inwards");
        }
    }

    #[test]
    fn shared_face_is_culled_and_occludes() {
        let mut c = Chunk::default();
        c.set(2, 2, 2, Block::Stone);
        c.set(3, 2, 2, Block::Stone);
        let m = mesh_chunk(&c, air).solid;
        // The sides of both blocks are one rectangle each.
        assert_eq!(m.face_count(), 6);

        // A block on the floor gets darker bottom corners on its side faces.
        let mut c = Chunk::default();
        for x in 0..5 {
            for z in 0..5 {
                c.set(x, 0, z, Block::Stone);
            }
        }
        c.set(2, 1, 2, Block::Stone);
        let m = mesh_chunk(&c, air).solid;
        let full = Block::Stone.linear()[0];
        assert!(m.colors.iter().any(|col| col[0] < full));
    }

    #[test]
    fn water_is_separate_and_shows_only_its_surface() {
        let mut c = Chunk::default();
        for y in 0..3 {
            c.set(4, y, 4, Block::Water);
        }
        c.set(5, 0, 4, Block::Stone);
        let m = mesh_chunk(&c, |_, y, _| if y < 0 { Block::Sand } else { Block::Air });
        // Three blocks high, open on four sides except for the stone, plus the top.
        assert_eq!(m.water.face_count(), 3 * 4 - 1 + 1);
        // The stone is visible through the water; its bottom touches sand.
        assert_eq!(m.solid.face_count(), 5);
    }

    #[test]
    fn models_are_not_meshed_and_hide_nothing() {
        let mut c = Chunk::default();
        c.set(4, 4, 4, Block::Stone);
        c.set(4, 5, 4, Block::Workbench);
        assert_eq!(mesh_chunk(&c, air).solid.face_count(), 6);
    }

    #[test]
    fn border_uses_outside_lookup() {
        let mut c = Chunk::default();
        c.set(0, 0, 0, Block::Stone);
        let open = mesh_chunk(&c, air).solid;
        let closed = mesh_chunk(&c, |_, _, _| Block::Stone).solid;
        assert_eq!(open.face_count(), 6);
        // Only the three faces towards the chunk interior stay.
        assert_eq!(closed.face_count(), 3);
    }

    #[test]
    fn full_chunk_shows_only_its_hull() {
        let mut c = Chunk::default();
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    c.set(x, y, z, Block::Stone);
                }
            }
        }
        let m = mesh_chunk(&c, air).solid;
        assert_eq!(m.face_count(), 6);
    }
}
