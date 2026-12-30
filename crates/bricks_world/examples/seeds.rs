//! Looks for seeds with a gentle start: flat, green, wooded, no snow or mountains around.
//! `cargo run --release -p bricks_world --example seeds -- 20000`

use bricks_world::Generator;
use bricks_world::generate::Biome;

fn main() {
    let count = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5000);
    let mut best: Vec<(f32, u64, String)> = Vec::new();
    for seed in 1..=count {
        let g = Generator::new(seed, 0);
        let [sx, sz] = g.start();
        let (mut land, mut woods, mut water, mut bad, mut steps, mut top) = (0.0, 0.0, 0.0, 0.0, 0.0, 0);
        for dz in (-160..=160).step_by(16) {
            for dx in (-160..=160i32).step_by(16) {
                let (x, z) = (sx + dx, sz + dz);
                let c = g.column(x, z);
                if c.shore < 0.0 {
                    water += 1.0;
                    continue;
                }
                land += 1.0;
                bad += !matches!(c.biome, Biome::Lowland | Biome::Forest | Biome::Steppe | Biome::River)
                    as i32 as f32;
                woods += matches!(c.biome, Biome::Lowland | Biome::Forest) as i32 as f32;
                steps += (g.height(x + 4, z) - g.height(x, z)).abs() as f32;
                top = top.max(g.height(x, z));
            }
            if bad > 0.0 {
                break;
            }
        }
        if bad > 0.0 || land < 100.0 {
            continue;
        }
        let (wood, slope) = (woods / land, steps / land);
        let score = slope * 2.0 + top as f32 / 20.0 + (wood - 0.5).abs() * 2.0;
        let share = water / (water + land);
        best.push((score, seed, format!("slope {slope:.2} top {top} forest {wood:.2} water {share:.2}")));
    }
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (score, seed, about) in best.iter().take(12) {
        println!("{seed}: {score:.2}  {about}");
    }
    println!("{} of {count} fit", best.len());
}
