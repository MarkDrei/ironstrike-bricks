//! Computes the models of the creatures and writes them as files for the game.
//!
//!     cargo run --release -p bricks_world --example creatures [-- name]

mod animals;
mod ferrymen;
mod forms;
mod hands;
mod highland;
mod houses;
mod mesh;
mod people;
mod sdf;

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../bricks_game/creatures");
    std::fs::create_dir_all(dir).unwrap();
    let creatures = forms::all().into_iter().map(|p| vec![(p, 18_000)]);
    // Residents and animals also have a coarse form for the distance.
    let coarse = |mut parts: Vec<(mesh::Part, usize)>| {
        parts.iter_mut().for_each(|(_, triangles)| *triangles /= 9);
        parts
    };
    let far = people::all()
        .into_iter()
        .chain(animals::all())
        .chain(highland::all())
        .chain(houses::all())
        .map(coarse)
        .map(|p| (p, "_far"));
    let near = creatures
        .chain(ferrymen::all())
        .chain(people::ferryman())
        .chain(people::all())
        .chain(animals::all())
        .chain(highland::all())
        .chain(houses::all())
        .chain(hands::all())
        .map(|p| (p, ""));
    for (parts, far) in near.chain(far).filter(|(p, _)| p[0].0.name.starts_with(&only)) {
        let name = parts[0].0.name;
        let (before, after, file) = mesh::file(&parts);
        println!("{name}{far}: {before} -> {after} triangles, {} kB", file.len() / 1000);
        std::fs::write(format!("{dir}/{name}{far}.bin"), file).unwrap();
    }
}
