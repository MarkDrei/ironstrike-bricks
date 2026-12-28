//! Turns a chunk into triangle meshes: only faces next to air or water, with per-vertex ambient
//! occlusion. Water is a mesh of its own because it is transparent.

use crate::{Block, CHUNK_SIZE, Chunk};

/// Plain mesh buffers, ready to copy into any engine's mesh type.
/// Positions are local to the chunk origin. Triangles are counter-clockwise seen from outside.
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Linear RGBA (block colour darkened by ambient occlusion).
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
    let s = CHUNK_SIZE as i32;
    let at = |[x, y, z]: [i32; 3]| -> Block {
        if (0..s).contains(&x) && (0..s).contains(&y) && (0..s).contains(&z) {
            chunk.get(x as usize, y as usize, z as usize)
        } else {
            outside(x, y, z)
        }
    };
    let solid = |p: [i32; 3]| at(p).is_solid();

    let mut mesh = ChunkMesh::default();
    if chunk.is_empty() {
        return mesh;
    }
    // Equal unshaded faces in a row become one long quad. Per face direction and x: the last such
    // quad as (cell after its end, block, first vertex). Rows run along x, for x faces along z.
    let mut rows = [[([0; 3], Block::Air, 0usize); CHUNK_SIZE]; 6];
    for y in 0..s {
        for z in 0..s {
            for x in 0..s {
                let block = chunk.get(x as usize, y as usize, z as usize);
                if block == Block::Air {
                    continue;
                }
                let water = block == Block::Water;
                let m = if water { &mut mesh.water } else { &mut mesh.solid };
                let p = [x, y, z];
                let base = block.linear();
                for (f, &(n, u, v)) in FACES.iter().enumerate() {
                    let front = add(p, n);
                    let next = at(front);
                    if next.is_solid() || water && next == Block::Water {
                        continue;
                    }
                    let first = m.positions.len() as u32;
                    // The face lies on the cell's far side for positive normals.
                    let plane = if n.iter().sum::<i32>() > 0 { front } else { p };
                    let mut ao = [0usize; 4];
                    for (i, (cu, cv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                        let corner = add(add(plane, scale(u, cu)), scale(v, cv));
                        let du = scale(u, cu * 2 - 1);
                        let dv = scale(v, cv * 2 - 1);
                        let s1 = solid(add(front, du));
                        let s2 = solid(add(front, dv));
                        let c = solid(add(add(front, du), dv));
                        ao[i] = if s1 && s2 { 0 } else { 3 - (s1 as usize + s2 as usize + c as usize) };
                        let l = AO_LIGHT[ao[i]];
                        let mut corner = corner.map(|c| c as f32);
                        if water && corner[1] > y as f32 {
                            corner[1] -= WATER_DROP;
                        }
                        m.positions.push(corner);
                        m.normals.push(n.map(|c| c as f32));
                        m.colors.push([base[0] * l, base[1] * l, base[2] * l, 1.0]);
                    }
                    if ao == [3; 4] {
                        let along = if n[0] == 0 { [1, 0, 0] } else { [0, 0, 1] };
                        let row = &mut rows[f][if n[0] == 0 { 0 } else { x as usize }];
                        if row.0 == p && row.1 == block {
                            let axis = if n[0] == 0 { 0 } else { 2 };
                            for corner in &mut m.positions[row.2..row.2 + 4] {
                                if corner[axis] == p[axis] as f32 {
                                    corner[axis] += 1.0;
                                }
                            }
                            m.positions.truncate(first as usize);
                            m.normals.truncate(first as usize);
                            m.colors.truncate(first as usize);
                            row.0 = add(p, along);
                            continue;
                        }
                        *row = (add(p, along), block, first as usize);
                    }
                    // Split the quad along the brighter diagonal so AO interpolates evenly.
                    if ao[0] + ao[2] >= ao[1] + ao[3] {
                        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
                    } else {
                        m.indices.extend([1, 2, 3, 1, 3, 0].map(|i| first + i));
                    }
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air(_: i32, _: i32, _: i32) -> Block {
        Block::Air
    }

    /// Total area in block faces, however the faces are merged.
    fn area(m: &MeshData) -> f32 {
        let quads = m.positions.chunks(4);
        quads.map(|q| cross(sub(q[1], q[0]), sub(q[3], q[0])).iter().map(|v| v.abs()).sum::<f32>()).sum()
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
        assert_eq!(area(&m), 10.0);
        // The four long sides are one quad each.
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
        assert_eq!(area(&m), (6 * CHUNK_SIZE * CHUNK_SIZE) as f32);
        assert_eq!(m.face_count(), 6 * CHUNK_SIZE);
    }
}
