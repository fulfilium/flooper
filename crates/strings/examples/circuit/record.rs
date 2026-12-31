//! The numbers of the strings of all keys as the bytes that the module takes at a tick of the clock `Tuning`: a row for each of
//! their arrays, where the compiler puts it.

use strings::written::Numbers;

pub type All = Numbers<10_344, 236, 88>;

/// How many rows the numbers are.
pub const ROWS: usize = 14;

/// Writes the numbers into `record`, each row from its byte in `rows`.
pub fn lay(numbers: &All, rows: &[usize; ROWS], record: &mut [u8]) {
    let ((cos, sin, cos_slope, sin_slope, moving, piece), touch, bridge, felt, open) = numbers;
    let mut rows = rows.iter();
    let mut row = |bytes: &mut dyn Iterator<Item = u8>| {
        let from = *rows.next().expect("a row for each array");
        for (to, byte) in record[from..].iter_mut().zip(bytes) {
            *to = byte;
        }
    };
    for floats in [cos, sin, cos_slope, sin_slope] {
        row(&mut floats.iter().flat_map(|x| x.to_le_bytes()));
    }
    for truths in [moving, piece] {
        row(&mut truths.iter().flat_map(|&x| u32::from(x).to_le_bytes()));
    }
    row(&mut touch.iter().flat_map(|x| x.to_le_bytes()));
    row(&mut bridge.iter().flat_map(|x| x.to_le_bytes()));
    let (mass, root, half, give, second) = felt;
    for wide in [mass, root, half, give, second] {
        row(&mut wide.iter().flat_map(|x| x.to_le_bytes()));
    }
    row(&mut open.iter().flat_map(|&x| u32::from(x).to_le_bytes()));
}
