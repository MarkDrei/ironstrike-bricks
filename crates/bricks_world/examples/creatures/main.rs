//! Computes the models of the creatures and writes them as files for the game.
//!
//!     cargo run --release -p bricks_world --example creatures [-- name]

mod forms;
mod mesh;
mod sdf;

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../bricks_game/creatures");
    std::fs::create_dir_all(dir).unwrap();
    for part in forms::all().iter().filter(|p| p.name.starts_with(&only)) {
        let (before, after, file) = mesh::file(part, 18_000);
        println!("{}: {before} -> {after} triangles, {} kB", part.name, file.len() / 1000);
        std::fs::write(format!("{dir}/{}.bin", part.name), file).unwrap();
    }
}
