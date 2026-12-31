//! Lists all voice recordings, so that the exe contains them (`src/voice.rs`).

use std::path::Path;
use std::{env, fs};

fn main() {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets/voice");
    println!("cargo::rerun-if-changed={}", folder.display());
    let files = fs::read_dir(folder).unwrap().map(|file| file.unwrap().path());
    let list: String = files
        .filter(|p| p.extension().is_some_and(|e| e == "ogg"))
        .map(|p| format!("({:?}, include_bytes!({p:?}) as &[u8]),\n", p.file_stem().unwrap()))
        .collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("voices.rs"), format!("&[{list}]")).unwrap();
}
