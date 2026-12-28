//! Generation and meshing time of the start world: `cargo run --release -p bricks_world --example bench`
use bricks_world::{Chunk, ChunkPos, Generator, World, mesh_chunk};
use std::time::Instant;

fn main() {
    let g = Generator::new(1234);
    let mut w = World::default();
    let all: Vec<_> =
        (0..4).flat_map(|y| (0..6).flat_map(move |z| (0..6).map(move |x| ChunkPos::new(x, y, z)))).collect();
    let t = Instant::now();
    for &p in &all {
        w.insert(p, g.chunk(p));
    }
    println!("generate: {:.2} ms/chunk", t.elapsed().as_secs_f64() * 1e3 / all.len() as f64);
    let uniform = all.iter().filter(|&&p| matches!(w.chunk(p), Some(Chunk::Uniform(_)))).count();
    println!("uniform chunks: {uniform}/{}", all.len());
    let (mut faces, mut worst) = (0, 0.0f64);
    let t = Instant::now();
    for &p in &all {
        let t = Instant::now();
        let [ox, oy, oz] = p.origin();
        let m = mesh_chunk(w.chunk(p).unwrap(), |x, y, z| {
            w.block(ox + x, oy + y, oz + z).unwrap_or_else(|| g.block(ox + x, oy + y, oz + z))
        });
        faces += m.face_count();
        worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
    }
    println!(
        "mesh: {:.2} ms/chunk, worst {worst:.2} ms, {faces} faces",
        t.elapsed().as_secs_f64() * 1e3 / all.len() as f64
    );
}
