//! A value that one thread at a time borrows, without a lock and without allocating.

use crossbeam_utils::atomic::AtomicCell;

/// A place that holds a `T`, or nothing while somebody has borrowed it.
pub struct Lent<T>(AtomicCell<Option<Box<T>>>);

impl<T> Lent<T> {
    const NO_LOCK: () = assert!(AtomicCell::<Option<Box<T>>>::is_lock_free());

    pub fn new(value: T) -> Self {
        let () = Self::NO_LOCK;
        Self(AtomicCell::new(Some(Box::new(value))))
    }

    /// Does `with` to the value. `None` when another thread has it, and then nothing is done.
    pub fn borrow<R>(&self, with: impl FnOnce(&mut T) -> R) -> Option<R> {
        let mut value = self.0.take()?;
        let done = with(&mut value);
        self.0.store(Some(value));
        Some(done)
    }
}
