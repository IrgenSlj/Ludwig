//! The names of a path's spans (L2). A span keeps its name through a trim, a fillet and a split, and no name is given
//! twice on one path, so a construction that names a span finds that span or none, also after a merge with a copy in
//! which the path was cut.

use ludwig_math::sorted::sort_by;
use ludwig_plane::path::Path;

/// How many spans a path has; a full circle is one.
pub fn count(path: &Path) -> usize {
    if path.circle().is_some() { 1 } else { path.curves().len() }
}

/// The names of one path's spans, in the path's order. Spans named 0, 1, 2 and on, as a path is drawn, are kept as
/// nothing and a file writes nothing for them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpanNames {
    names: Vec<u32>,
    /// The next name to give, above every name the path has had; 0 beside no names.
    next: u32,
}

impl SpanNames {
    /// The largest next name a file may hold: it leaves room for every edit to come.
    const MAX: u32 = u32::MAX / 2;

    /// The names a file holds for a path of `count` spans; `None` unless each span has its own, below `next`.
    pub fn read(names: Vec<u32>, next: u32, count: usize) -> Option<Self> {
        let mut sorted = names.clone();
        sort_by(&mut sorted, |a, b| a.cmp(b));
        let own = sorted.is_sorted_by(|a, b| a < b) && sorted.last().is_some_and(|n| *n < next);
        (names.len() == count && next <= Self::MAX && own).then(|| Self::tidy(names, next))
    }

    fn tidy(names: Vec<u32>, next: u32) -> Self {
        let drawn = names.len() == next as usize && names.iter().enumerate().all(|(i, n)| *n as usize == i);
        if drawn { Self::default() } else { Self { names, next } }
    }

    /// The names and the next one, where they are not simply the order.
    pub fn written(&self) -> Option<(&[u32], u32)> {
        (self.next != 0).then_some((&self.names, self.next))
    }

    /// The name of the span at `index`.
    pub fn name(&self, index: usize) -> usize {
        self.names.get(index).map_or(index, |n| *n as usize)
    }

    /// Where the span called `name` lies in a path of `count` spans.
    pub fn index(&self, name: usize, count: usize) -> Option<usize> {
        if self.next == 0 {
            return (name < count).then_some(name);
        }
        self.names.iter().position(|n| *n as usize == name)
    }

    /// The names after a rebuild of a path of `count` spans: each new span with the name of the one it continues, by
    /// its old index, or a new name. `None` when two continue one, or one is not there.
    pub fn rebuilt(&self, count: usize, kept: &[Option<usize>]) -> Option<Self> {
        let mut next = if self.next == 0 { u32::try_from(count).ok()? } else { self.next };
        let mut names = Vec::with_capacity(kept.len());
        let mut free = vec![true; count];
        for from in kept {
            names.push(match *from {
                Some(from) if !std::mem::take(free.get_mut(from)?) => return None,
                Some(from) => self.name(from) as u32,
                None => {
                    next = next.checked_add(1)?;
                    next - 1
                }
            });
        }
        Some(Self::tidy(names, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_keeps_its_name_and_no_name_is_given_twice() {
        let drawn = SpanNames::default();
        // Four spans; the second is cut out, then the last.
        let cut = drawn.rebuilt(4, &[Some(0), Some(2), Some(3)]).unwrap();
        assert_eq!(cut.written(), Some((&[0, 2, 3][..], 4)));
        assert_eq!([0, 1, 2, 3].map(|name| cut.index(name, 3)), [Some(0), None, Some(1), Some(2)]);
        let shorter = cut.rebuilt(3, &[Some(0), Some(1)]).unwrap();
        assert_eq!(shorter.written(), Some((&[0, 2][..], 4)));
        // A new span takes a name that neither of the lost ones had.
        let grown = shorter.rebuilt(2, &[None, Some(1), Some(0)]).unwrap();
        assert_eq!(grown.written(), Some((&[4, 2, 0][..], 5)));
        // The last span cut off: the rest are in order, and its name still is not free.
        let end = drawn.rebuilt(4, &[Some(0), Some(1), Some(2)]).unwrap();
        assert_eq!((end.written(), end.index(3, 3)), (Some((&[0, 1, 2][..], 4)), None));
        assert_eq!(drawn.rebuilt(4, &[0, 1, 2, 3].map(Some)), Some(SpanNames::default()));
    }

    #[test]
    fn names_that_are_not_each_span_s_own_are_refused() {
        let drawn = SpanNames::default();
        assert_eq!(drawn.rebuilt(2, &[Some(0), Some(0)]), None);
        assert_eq!(drawn.rebuilt(2, &[Some(2)]), None);
        for (names, next, count) in [(vec![0, 0], 2, 2), (vec![0, 2], 2, 2), (vec![0], 3, 2), (vec![0, 1], u32::MAX, 2)]
        {
            assert_eq!(SpanNames::read(names, next, count), None);
        }
        assert_eq!(SpanNames::read(vec![0, 1], 2, 2), Some(SpanNames::default()));
    }
}
