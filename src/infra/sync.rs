//! Lazy initialization compatible with Rust 1.70 (`OnceLock`, not `LazyLock`).

use std::ops::Deref;
use std::sync::OnceLock;

/// Lazily initialized value backed by [`OnceLock`].
///
/// Initializers must be non-capturing function items (`fn() -> T`) so they are
/// valid in `const` contexts on the project MSRV.
pub struct Lazy<T> {
    cell: OnceLock<T>,
    init: fn() -> T,
}

impl<T> Lazy<T> {
    pub const fn new(init: fn() -> T) -> Self {
        Self {
            cell: OnceLock::new(),
            init,
        }
    }

    pub fn get(&self) -> &T {
        self.cell.get_or_init(self.init)
    }
}

impl<T> Deref for Lazy<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.get()
    }
}

#[cfg(test)]
mod tests {
    use super::Lazy;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static INIT_COUNT: AtomicUsize = AtomicUsize::new(0);

    fn init_counter() -> usize {
        INIT_COUNT.fetch_add(1, Ordering::SeqCst) + 1
    }

    #[test]
    fn initializes_exactly_once() {
        INIT_COUNT.store(0, Ordering::SeqCst);
        static VALUE: Lazy<usize> = Lazy::new(init_counter);
        assert_eq!(*VALUE, 1);
        assert_eq!(*VALUE, 1);
        assert_eq!(INIT_COUNT.load(Ordering::SeqCst), 1);
    }
}
