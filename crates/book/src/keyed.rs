//! An ordered map on one sorted vector, for the scene's and the cache's maps.
//!
//! The standard ordered map compiles its node code once per key and value type: five maps cost the pad's module
//! about 55 KB. A sorted vector shares the vector's code across types and keeps the same key order. A lookup is a
//! binary search; an insert or a removal moves the entries after it. Many new entries at once (a sheet opened) go in
//! through [`Keyed::extend`], which sorts once, so filling a map of n entries costs n log n, never n moves of it.

use std::borrow::Borrow;

/// Entries sorted by key, each key once.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyed<K, V> {
    entries: Vec<(K, V)>,
}

impl<K, V> Default for Keyed<K, V> {
    fn default() -> Self {
        Self { entries: Vec::new() }
    }
}

impl<K: Ord, V> Keyed<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    fn find<Q: Ord + ?Sized>(&self, key: &Q) -> Result<usize, usize>
    where
        K: Borrow<Q>,
    {
        self.entries.binary_search_by(|(k, _)| k.borrow().cmp(key))
    }

    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok().map(|i| &self.entries[i].1)
    }

    pub fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok().map(|i| &mut self.entries[i].1)
    }

    /// The value at `key`, for whoever asks for many in turn: `at` starts at 0 and holds where the next one is looked for first. Keys that come in
    /// order, as the lines of a cut do, are found with one comparison each.
    pub fn next_mut<Q: Ord + ?Sized>(&mut self, key: &Q, at: &mut usize) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        if self.entries.get(*at).is_none_or(|(k, _)| k.borrow() != key) {
            *at = self.find(key).ok()?;
        }
        *at += 1;
        Some(&mut self.entries[*at - 1].1)
    }

    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.find(key).is_ok()
    }

    /// Puts `value` at `key` and returns a reference to it; a value already there is replaced.
    pub fn insert(&mut self, key: K, value: V) -> &mut V {
        let i = match self.find(&key) {
            Ok(i) => {
                self.entries[i].1 = value;
                i
            }
            Err(i) => {
                self.entries.insert(i, (key, value));
                i
            }
        };
        &mut self.entries[i].1
    }

    /// The value at `key`, made by `make` first if there is none.
    pub fn get_or_insert_with<Q: Ord + ?Sized>(&mut self, key: &Q, make: impl FnOnce() -> (K, V)) -> &mut V
    where
        K: Borrow<Q>,
    {
        let i = match self.find(key) {
            Ok(i) => i,
            Err(i) => {
                self.entries.insert(i, make());
                i
            }
        };
        &mut self.entries[i].1
    }

    /// Adds many entries with one sort. A later entry replaces an earlier one with the same key.
    pub fn extend(&mut self, more: impl IntoIterator<Item = (K, V)>) {
        let before = self.entries.len();
        self.entries.extend(more);
        if self.entries.len() == before {
            return;
        }
        // Stable, so among equal keys the later stays later; each run then keeps the earlier slot with the later value.
        ludwig_math::sorted::sort_by(&mut self.entries, |a, b| a.0.cmp(&b.0));
        self.entries.dedup_by(|later, kept| {
            let same = later.0 == kept.0;
            if same {
                std::mem::swap(&mut later.1, &mut kept.1);
            }
            same
        });
    }

    pub fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        self.find(key).ok().map(|i| self.entries.remove(i).1)
    }
}

impl<K, V> Keyed<K, V> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Keeps the entries `keep` returns true for, in order.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        self.entries.retain_mut(|(k, v)| keep(k, v));
    }

    /// Entries in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.entries.iter_mut().map(|(k, v)| (&*k, v))
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::Keyed;

    #[test]
    fn keeps_key_order_and_one_entry_per_key() {
        let mut m = Keyed::new();
        for (k, v) in [("b", 2), ("d", 4), ("a", 1), ("c", 3), ("b", 20)] {
            m.insert(k.to_string(), v);
        }
        assert_eq!(
            m.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(),
            [("a", 1), ("b", 20), ("c", 3), ("d", 4)]
        );
        assert_eq!(m.get("c"), Some(&3));
        assert_eq!(m.remove("a"), Some(1));
        assert!(!m.contains_key("a"));
        m.retain(|k, v| {
            *v += 1;
            k != "d"
        });
        assert_eq!(m.values().copied().collect::<Vec<_>>(), [21, 4]);
        assert_eq!(*m.get_or_insert_with("e", || ("e".to_string(), 0)), 0);
        assert_eq!(*m.get_or_insert_with("b", || unreachable!()), 21);
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn many_in_turn_are_found_in_any_order() {
        let mut m = Keyed::new();
        m.extend([1, 3, 5, 7].map(|k| (k, k * 10)));
        let mut at = 0;
        for key in [1, 3, 4, 5, 7, 8, 1, 7, 3, 3, 5, 0] {
            let there = [1, 3, 5, 7].contains(&key).then_some(key * 10);
            assert_eq!(m.next_mut(&key, &mut at).copied(), there, "{key}");
        }
    }

    #[test]
    fn extend_sorts_once_and_the_later_entry_wins() {
        let mut m: Keyed<u32, &str> = Keyed::new();
        m.insert(5, "five");
        m.extend([(9, "nine"), (1, "one"), (5, "FIVE"), (1, "ONE"), (1, "One")]);
        assert_eq!(m.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(), [(1, "One"), (5, "FIVE"), (9, "nine")]);
        m.extend([]);
        assert_eq!(m.len(), 3);
    }
}
