//! Recorded audio as blobs named by their hash. Hashing a loop takes milliseconds, so it happens on the writer's
//! thread, never the audio thread's.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

/// The Prodrome's name of an object: the SHA-256 of its bytes.
pub type Name = prodrome::event::Hash;

/// The name of `samples`, taken as little-endian `f32`s.
#[must_use]
pub fn name_of(samples: &[f32]) -> Name {
    let mut sha = Sha256::new();
    for chunk in samples.chunks(1024) {
        let mut bytes = [0_u8; 4096];
        for (sample, out) in chunk.iter().zip(bytes.as_chunks_mut::<4>().0) {
            *out = sample.to_le_bytes();
        }
        sha.update(&bytes[..4 * chunk.len()]);
    }
    Name::of_digest(sha.finalize().into())
}

/// The samples of every loop the log names, by name.
#[derive(Default)]
pub struct Blobs(HashMap<Name, Box<[f32]>>);

impl Blobs {
    /// Keeps `samples` and answers their name. The same samples are kept once.
    pub fn put(&mut self, samples: &[f32]) -> Name {
        let name = name_of(samples);
        self.0.entry(name).or_insert_with(|| samples.into());
        name
    }

    #[must_use]
    pub fn get(&self, name: Name) -> Option<&[f32]> {
        self.0.get(&name).map(|samples| &**samples)
    }
}
