//! A queue whose two ends are in two memories, as a page and the audio thread of a browser are. Between them is a port,
//! which carries bytes, keeps their order and loses none. It has no capacity and tells nobody when it is full, so the
//! writer sends each value on a permission, and has as many as the queue has places. A permission comes back when the
//! value is in the reader's queue. With none left the queue is full, and the writer learns it at its own end.
//!
//! The law: what the reader pops is what the writer sent, in order, and no value arrives that there is no place for.

use std::collections::VecDeque;
use std::marker::PhantomData;

use clocked::{Queue, Tick, Write};

/// A value that crosses between two memories as `LEN` bytes. `arrive` of what `depart` wrote is the value.
pub trait Crosses: Sized {
    const LEN: usize;

    /// Writes the value into the first `LEN` bytes of `out`.
    fn depart(&self, out: &mut [u8]);

    /// The value that the first `LEN` of `bytes` are; nothing when they are none.
    fn arrive(bytes: &[u8]) -> Option<Self>;
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Crosses for $number {
            const LEN: usize = size_of::<$number>();
            fn depart(&self, out: &mut [u8]) {
                out[..Self::LEN].copy_from_slice(&self.to_le_bytes());
            }
            fn arrive(bytes: &[u8]) -> Option<Self> {
                bytes.first_chunk().map(|bytes| Self::from_le_bytes(*bytes))
            }
        }
    )*};
}
numbers!(u8, u32, u64, f32);

/// The one after the other.
impl<A: Crosses, B: Crosses> Crosses for (A, B) {
    const LEN: usize = A::LEN + B::LEN;
    fn depart(&self, out: &mut [u8]) {
        let (a, b) = out.split_at_mut(A::LEN);
        self.0.depart(a);
        self.1.depart(b);
    }
    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (a, b) = bytes.split_at_checked(A::LEN)?;
        Some((A::arrive(a)?, B::arrive(b)?))
    }
}

/// The writer's end: how many of its `N` permissions are away.
#[derive(Clone)]
pub struct Sends<T, const N: usize> {
    away: usize,
    value: PhantomData<fn(T)>,
}

impl<T, const N: usize> Default for Sends<T, N> {
    fn default() -> Self {
        Self {
            away: 0,
            value: PhantomData,
        }
    }
}

impl<T: Crosses, const N: usize> Sends<T, N> {
    /// Room for one value, unless the queue is full. Room dropped unused sends nothing.
    pub fn reserve(&mut self) -> Option<Room<'_, T, N>> {
        (self.away < N).then_some(Room { end: self })
    }

    /// One permission came back.
    pub fn back(&mut self) {
        self.away -= 1;
    }
}

/// Room for one value; see [`Sends::reserve`].
pub struct Room<'a, T, const N: usize> {
    end: &'a mut Sends<T, N>,
}

impl<T: Crosses, const N: usize> Room<'_, T, N> {
    /// The bytes to post.
    #[must_use = "the port carries them"]
    pub fn put(self, value: &T) -> Vec<u8> {
        self.end.away += 1;
        let mut bytes = vec![0; T::LEN];
        value.depart(&mut bytes);
        bytes
    }
}

/// What came out of a port that no writer of this queue sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Astray {
    /// The bytes are no value.
    Unread,
    /// More values than permissions.
    Overrun,
}

/// The reader's end, in the reader's memory: it fills a queue there, on the clock `C` of whoever hears the port. The
/// values it holds while that queue is full are at most `N`, and it allocates nothing after it is made.
pub struct Arrives<C, T: Send, const N: usize> {
    waiting: VecDeque<T>,
    queue: Write<C, Queue<T, N>>,
}

impl<C, T: Crosses + Send, const N: usize> Arrives<C, T, N> {
    #[must_use]
    pub fn new(queue: Write<C, Queue<T, N>>) -> Self {
        Self {
            waiting: VecDeque::with_capacity(N),
            queue,
        }
    }

    /// Takes one message.
    pub fn arrive(&mut self, bytes: &[u8]) -> Result<(), Astray> {
        if self.waiting.len() == N {
            return Err(Astray::Overrun);
        }
        self.waiting
            .push_back(T::arrive(bytes).ok_or(Astray::Unread)?);
        Ok(())
    }

    /// Fills the queue as far as it has room, and answers how many permissions go back.
    pub fn carry(&mut self, t: Tick<C>) -> usize {
        let mut carried = 0;
        while !self.waiting.is_empty()
            && let Some(room) = self.queue.reserve(t)
            && let Some(value) = self.waiting.pop_front()
        {
            room.put(value);
            carried += 1;
        }
        carried
    }
}

#[cfg(test)]
mod tests {
    use clocked::{Clock, Runner, queue};
    use proptest::prelude::*;

    use super::*;

    struct Port;
    impl Clock for Port {}
    struct Reader;
    impl Clock for Reader {}

    /// Whose turn it is.
    #[derive(Clone, Copy, Debug)]
    enum Turn {
        Send,
        Deliver,
        Carry,
        Pop,
        Return,
    }

    const PLACES: usize = 3;

    proptest! {
        /// Whatever the order of the turns, the reader pops what was sent, in order; nothing overruns; and the writer is
        /// refused only while `PLACES` values are on their way.
        #[test]
        fn a_queue_across_a_port_is_a_queue(turns in proptest::collection::vec(
            proptest::sample::select(vec![Turn::Send, Turn::Send, Turn::Deliver, Turn::Carry, Turn::Pop, Turn::Return]),
            0..400,
        )) {
            let mut sends = Sends::<(u64, u8), PLACES>::default();
            let (filled, mut read) = queue::<Port, Reader, (u64, u8), PLACES>();
            let mut arrives = Arrives::new(filled);
            let (mut hears, mut reads) = (Runner::new(Port), Runner::new(Reader));
            let (mut port, mut returns) = (VecDeque::new(), 0);
            let (mut sent, mut popped, mut away) = (Vec::new(), Vec::new(), 0);
            // At the end everyone has turns enough to empty what is on its way.
            let rest = [Turn::Deliver, Turn::Carry, Turn::Pop].into_iter().cycle().take(9 * PLACES);
            for turn in turns.into_iter().chain(rest) {
                match turn {
                    Turn::Send => if let Some(room) = sends.reserve() {
                        let value = (sent.len() as u64, 7);
                        port.push_back(room.put(&value));
                        sent.push(value);
                        away += 1;
                    } else {
                        prop_assert_eq!(away, PLACES);
                    },
                    Turn::Deliver => if let Some(bytes) = port.pop_front() {
                        prop_assert_eq!(arrives.arrive(&bytes), Ok(()));
                    },
                    Turn::Carry => for t in hears.block(1) {
                        returns += arrives.carry(t);
                    },
                    Turn::Pop => for t in reads.block(1) {
                        popped.extend(read.pop(t));
                        prop_assert!(sent.starts_with(&popped));
                    },
                    Turn::Return => if returns > 0 {
                        sends.back();
                        (returns, away) = (returns - 1, away - 1);
                    },
                }
            }
            prop_assert_eq!(popped, sent);
        }
    }
}
