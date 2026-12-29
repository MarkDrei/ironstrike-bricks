//! Computes the models of the creatures and writes them as files for the game.
//!
//!     cargo run --release -p bricks_world --example creatures [-- name]

mod ferrymen;
mod forms;
mod mesh;
mod sdf;

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../bricks_game/creatures");
    std::fs::create_dir_all(dir).unwrap();
    let creatures = forms::all().into_iter().map(|p| (p, 18_000));
    // Seen from close by, and only one at a time.
    let figures = ferrymen::all().into_iter().map(|p| (p, 40_000));
    for (part, most) in creatures.chain(figures).filter(|(p, _)| p.name.starts_with(&only)) {
        let (before, after, file) = mesh::file(&part, most);
        println!("{}: {before} -> {after} triangles, {} kB", part.name, file.len() / 1000);
        std::fs::write(format!("{dir}/{}.bin", part.name), file).unwrap();
    }
}
