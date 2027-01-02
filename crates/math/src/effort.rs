//! How much may be done in one go of something long, so that a window goes on between two goes. It is counted in work and not in time: the same
//! goes give the same on every machine.

/// What is left of it, and what was spent. One is about what it takes to hold two boxes against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effort {
    left: u64,
    spent: u64,
}

impl Effort {
    /// Until it is done.
    pub fn all() -> Self {
        Self { left: u64::MAX, spent: 0 }
    }

    /// So much and then no more, but for what was begun.
    pub fn of(work: u32) -> Self {
        Self { left: work.into(), spent: 0 }
    }

    pub fn is_all(self) -> bool {
        self.left == u64::MAX
    }

    pub fn is_spent(self) -> bool {
        self.left == 0
    }

    pub fn spend(&mut self, work: usize) {
        self.spent = self.spent.saturating_add(work as u64);
        if !self.is_all() {
            self.left = self.left.saturating_sub(work as u64);
        }
    }

    pub fn spent(self) -> u64 {
        self.spent
    }

    /// How many things are begun where each takes about so much: one at least.
    pub fn for_each(self, work: u64) -> usize {
        usize::try_from(self.left / work.max(1)).unwrap_or(usize::MAX).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::Effort;

    #[test]
    fn it_is_spent_by_what_is_done_and_all_never_is() {
        let mut some = Effort::of(100);
        some.spend(60);
        assert_eq!((some.is_spent(), some.for_each(10), some.for_each(1_000)), (false, 4, 1));
        some.spend(60);
        assert_eq!((some.is_spent(), some.spent(), some.for_each(0)), (true, 120, 1));
        let mut all = Effort::all();
        all.spend(1_000);
        assert_eq!((all.is_all(), all.is_spent(), all.spent()), (true, false, 1_000));
        assert!(all.for_each(1_000) > 1 << 30);
    }
}
