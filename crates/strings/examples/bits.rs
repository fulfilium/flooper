//! Writes the hard performance as its samples, 32-bit floats, left and right in turn: what `web/e2e/strings.test.ts` compares.
//!
//! `cargo run --release -p strings --example bits hard.bits`

use strings::{Player, Rate, hard};

fn main() {
    let to = std::env::args().nth(1).expect("the name of a file");
    let rate = Rate::new(48_000).expect("a rate");
    let mut sound = vec![[0.0_f32; 2]; hard::SECONDS * 48_000];
    Player::new(rate, &hard::performance(rate)).block(&mut sound);
    let bits: Vec<u8> = sound
        .iter()
        .flatten()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    std::fs::write(to, bits).expect("the file is written");
}
