//! Time to generate and mesh the surroundings of the start: `cargo run --release -p bricks_world --example bench`
use bricks_world::{Block, Generator, World, mesh_chunk};
use std::time::Instant;

fn main() {
    const R: i32 = 8;
    let generator = Generator::new(1234, 0);
    let t = Instant::now();
    let [sx, sz] = generator.start();
    println!("start {sx} {sz}, found in {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    let (cx, cz) = (sx.div_euclid(32), sz.div_euclid(32));
    let mut w = World::new(generator);
    let all = |r: i32| (-r..=r).flat_map(move |z| (-r..=r).map(move |x| [cx + x, cz + z]));
    let t = Instant::now();
    let mut worst = 0.0f64;
    for c in all(R + 1) {
        let t = Instant::now();
        w.load(c);
        worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
    }
    let n = all(R + 1).count() as f64;
    println!("load: {:.2} ms/column, worst {worst:.2} ms", t.elapsed().as_secs_f64() * 1e3 / n);
    let (mut faces, mut chunks, mut worst) = (0, 0, 0.0f64);
    let t = Instant::now();
    for c in all(R) {
        let t = Instant::now();
        for p in w.column_chunks(c) {
            let [ox, oy, oz] = p.origin();
            let m = mesh_chunk(w.chunk(p).unwrap(), |x, y, z| {
                w.block(ox + x, oy + y, oz + z).unwrap_or(Block::Stone)
            });
            faces += m.solid.face_count() + m.water.face_count();
            chunks += 1;
        }
        worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
    }
    let n = all(R).count() as f64;
    println!(
        "mesh: {:.2} ms/column, worst {worst:.2} ms, {chunks} chunks, {faces} faces",
        t.elapsed().as_secs_f64() * 1e3 / n
    );
}
