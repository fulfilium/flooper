//! The numbers of the strings of all keys as the bytes that the module takes at a tick of the clock `Tuning`: a row for each of
//! their arrays, where the compiler puts it.

use strings::written::Numbers;

pub type All = Numbers<10_344, 236, 88>;

/// How many rows the numbers are.
pub const ROWS: usize = 15;

/// Writes the numbers into `record`, each row from its byte in `rows`.
pub fn lay(numbers: &All, rows: &[usize; ROWS], record: &mut [u8]) {
    let ((cos, sin, cos_slope, sin_slope, moving, piece, worked), touch, bridge, felt, open) =
        numbers;
    let mut rows = rows.iter();
    let mut words = |words: &mut dyn Iterator<Item = [u8; 4]>| {
        let from = *rows.next().expect("a row for each array");
        for (to, word) in record[from..].as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *to = word;
        }
    };
    for floats in [cos, sin, cos_slope, sin_slope] {
        words(&mut floats.iter().map(|x| x.to_le_bytes()));
    }
    for truths in [moving, piece, worked] {
        words(&mut truths.iter().map(|&x| u32::from(x).to_le_bytes()));
    }
    words(&mut touch.iter().map(|x| x.to_le_bytes()));
    words(&mut bridge.iter().map(|x| x.to_le_bytes()));
    let (mass, root, half, give, second) = felt;
    for wide in [mass, root, half, give, second] {
        // Two words are one number of 64 bits.
        words(&mut wide.iter().flat_map(|x| {
            let bytes = x.to_le_bytes();
            let (low, high) = bytes.split_at(4);
            [low, high].map(|half| half.try_into().expect("four bytes"))
        }));
    }
    words(&mut open.iter().map(|&x| u32::from(x).to_le_bytes()));
}
