//! The views one comes back to (V238, V595): those before this one, and those one came back from. One way for a drawing, its views and 3D.

/// So many are kept.
const MOST: usize = 30;

#[derive(Clone, Debug)]
pub struct Trail<V> {
    /// The nearest last, as in `after`.
    before: Vec<V>,
    after: Vec<V>,
}

impl<V> Default for Trail<V> {
    fn default() -> Self {
        Self { before: Vec::new(), after: Vec::new() }
    }
}

impl<V: PartialEq> Trail<V> {
    /// The hand goes on from this one: it is the one before, and there is none after.
    pub fn leave(&mut self, was: V) {
        self.goes_on();
        if self.before.last() == Some(&was) {
            return;
        }
        self.before.push(was);
        if self.before.len() > MOST {
            self.before.remove(0);
        }
    }

    /// The hand goes on from one that did not stand long enough to come back to.
    pub fn goes_on(&mut self) {
        self.after.clear();
    }

    /// The one before, when it stands as `now`.
    pub fn back(&mut self, now: V) -> Option<V> {
        let to = self.before.pop()?;
        self.after.push(now);
        Some(to)
    }

    /// The one that [`Trail::back`] left.
    pub fn forward(&mut self, now: V) -> Option<V> {
        let to = self.after.pop()?;
        self.before.push(now);
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_until_the_hand_goes_on() {
        let mut t = Trail::default();
        t.leave(1);
        t.leave(2);
        t.leave(2);
        assert_eq!((t.back(3), t.back(2), t.back(1)), (Some(2), Some(1), None));
        assert_eq!((t.forward(1), t.forward(2), t.forward(3)), (Some(2), Some(3), None));
        assert_eq!(t.back(3), Some(2));
        t.leave(2);
        assert_eq!((t.forward(9), t.back(9)), (None, Some(2)), "from there it went on");
    }

    #[test]
    fn so_many_are_kept() {
        let mut t = Trail::default();
        (0..100).for_each(|i| t.leave(i));
        let mut now = 100;
        let mut back = 0;
        while let Some(to) = t.back(now) {
            (now, back) = (to, back + 1);
        }
        assert_eq!((now, back), (70, MOST));
    }
}
