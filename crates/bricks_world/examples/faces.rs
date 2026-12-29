//! Counts the faces of the world around the start: `cargo run --release -p bricks_world --example faces [-- seed world]`.
use bricks_world::{Block, Generator, World, mesh_chunk};
use std::collections::BTreeMap;

fn main() {
    let n: Vec<i64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let generator = Generator::new(*n.first().unwrap_or(&731) as u64, *n.get(1).unwrap_or(&0) as i32);
    let [x, z] = generator.start();
    let mut world = World::new(generator);
    let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
    for z in -9..=9 {
        for x in -9..=9 {
            world.load([cx + x, cz + z]);
        }
    }
    let mut count = BTreeMap::<(String, i32), usize>::new();
    let (mut faces, mut chunks, mut merged) = (0, 0, 0);
    for z in -8..=8i32 {
        for x in -8..=8i32 {
            if x * x + z * z > 64 {
                continue;
            }
            for pos in world.column_chunks([cx + x, cz + z]).collect::<Vec<_>>() {
                let [ox, oy, oz] = pos.origin();
                let mesh = mesh_chunk(world.chunk(pos).unwrap(), |x, y, z| {
                    world.block(ox + x, oy + y, oz + z).unwrap_or(Block::Stone)
                })
                .solid;
                faces += mesh.face_count();
                merged += mesh.merged().1.len() / 6;
                chunks += !mesh.is_empty() as usize;
                for q in mesh.colors.chunks(4) {
                    let b = Block::from_number((q[0][3] * 255.0).round() as u8);
                    *count.entry((format!("{b:?}"), oy)).or_default() += 1;
                }
            }
        }
    }
    println!("{chunks} chunks, {faces} faces, merged for shadows {merged}");
    let mut list: Vec<_> = count.into_iter().collect();
    list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((b, y), n) in list.into_iter().take(25) {
        println!("{n:8} {b} at {y}");
    }
}
