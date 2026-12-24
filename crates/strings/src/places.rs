//! A set of places in a list, as bits.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places(u128);

impl Places {
    pub const NONE: Self = Self(0);

    pub fn has(self, at: usize) -> bool {
        self.0 >> at & 1 == 1
    }

    pub fn add(&mut self, at: usize) {
        self.0 |= 1 << at;
    }

    pub fn remove(&mut self, at: usize) {
        self.0 &= !(1 << at);
    }

    /// In order.
    pub fn places(self) -> impl Iterator<Item = usize> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            let first = left.trailing_zeros();
            left &= left.wrapping_sub(1);
            (first < u128::BITS).then_some(first as usize)
        })
    }
}
