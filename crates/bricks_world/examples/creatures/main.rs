//! Computes the models of the creatures and writes them as files for the game.
//!
//!     cargo run --release -p bricks_world --example creatures [-- name]

mod ferrymen;
mod forms;
mod mesh;
mod people;
mod sdf;

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../bricks_game/creatures");
    std::fs::create_dir_all(dir).unwrap();
    let creatures = forms::all().into_iter().map(|p| vec![(p, 18_000)]);
    for parts in
        creatures.chain(ferrymen::all()).chain(people::all()).filter(|p| p[0].0.name.starts_with(&only))
    {
        let name = parts[0].0.name;
        let (before, after, file) = mesh::file(&parts);
        println!("{}: {before} -> {after} triangles, {} kB", name, file.len() / 1000);
        std::fs::write(format!("{dir}/{name}.bin"), file).unwrap();
    }
}
