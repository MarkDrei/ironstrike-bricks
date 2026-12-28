//! Listen to the sounds without the game: `cargo run --release -p bricks_world --example sounds > all.wav`
//! writes every sound once, then a minute of music by day and one from the worlds below.

use std::io::Write;

use bricks_world::sound::{BAR_SECONDS, Composer, RATE, Sound, render, wav};

fn main() -> std::io::Result<()> {
    let mut out: Vec<f32> = Vec::new();
    for sound in Sound::ALL {
        out.extend(render(sound));
        out.extend(vec![0.0; RATE as usize / 3]);
    }
    for dark in [false, true] {
        let mut composer = Composer::new(7);
        let start = out.len();
        for bar in 0..15 {
            for note in composer.bar(dark) {
                let at = start + ((bar as f32 * BAR_SECONDS + note.after) * RATE as f32) as usize;
                let samples = render(note.sound);
                let length = (samples.len() as f32 / note.speed) as usize;
                out.resize(out.len().max(at + length + 1), 0.0);
                for i in 0..length {
                    out[at + i] += samples[(i as f32 * note.speed) as usize] * note.volume;
                }
            }
        }
    }
    std::io::stdout().write_all(&wav(&out))
}
