//! Bird's-eye map as a PPM image: `cargo run --release -p bricks_world --example map -- <seed> <world> <metres per pixel> > map.ppm`
use bricks_world::Generator;
use std::io::Write;

fn main() {
    let a: Vec<i64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let g = Generator::new(a[0] as u64, a[1] as i32);
    let (step, size) = (a[2] as i32, 700);
    let start = g.start();
    let mut out = format!("P6 {size} {size} 255\n").into_bytes();
    for v in 0..size {
        for u in 0..size {
            let (x, z) = (start[0] + (u - size / 2) * step, start[1] + (v - size / 2) * step);
            let c = g.column(x, z);
            let rgb = if (u - size / 2).abs() < 4 && (v - size / 2).abs() < 4 {
                [255, 0, 0]
            } else if c.shore < 0.0 {
                [30, 90, 150]
            } else {
                let light = 0.65 + 0.35 * (c.height as f32 / 60.0).min(1.0);
                g.block(x, c.height, z).srgb().map(|v| (v as f32 * light) as u8)
            };
            out.extend(rgb);
        }
    }
    let river = (-300..300).map(|d| [start[0] + d, start[1]]).find(|p| g.shore(p[0], p[1]) < -9.0);
    eprintln!("start {start:?}, a river at {river:?}, one pixel = {step} m");
    std::io::stdout().write_all(&out).unwrap();
}
