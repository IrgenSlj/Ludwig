//! What is worked out of the book and told again and again, as the window's lists are: once for each revision, however often a view moves.
//! A test build works it out each time as well and compares, so a change of the book that forgot to say so is found by any test.

use std::cell::RefCell;
use std::fmt::Debug;

/// A value and what it was worked out for.
#[derive(Debug)]
pub(super) struct Once<K, T>(RefCell<Option<(K, T)>>);

impl<K, T> Default for Once<K, T> {
    fn default() -> Self {
        Self(RefCell::new(None))
    }
}

impl<K: PartialEq, T: Clone + PartialEq + Debug> Once<K, T> {
    /// The value for `key`, by `make` where the last one was for another.
    pub(super) fn of(&self, key: K, make: impl Fn() -> T) -> T {
        if let Some((of, kept)) = &*self.0.borrow()
            && *of == key
        {
            debug_assert_eq!(*kept, make(), "the book changed and its revision did not");
            return kept.clone();
        }
        let made = make();
        *self.0.borrow_mut() = Some((key, made.clone()));
        made
    }
}

#[cfg(test)]
mod tests {
    use super::Once;

    #[test]
    fn another_key_has_another_value() {
        let once = Once::default();
        assert_eq!([once.of(1, || "a"), once.of(1, || "a"), once.of(2, || "b")], ["a", "a", "b"]);
    }

    #[test]
    #[should_panic(expected = "the book changed and its revision did not")]
    fn a_change_that_says_nothing_is_found() {
        let once = Once::default();
        once.of(1, || "a");
        once.of(1, || "b");
    }
}
