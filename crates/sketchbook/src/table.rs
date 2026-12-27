//! A value for some values of a named enum, held by position: a map whose keys are a closed set, without a tree.

use std::marker::PhantomData;

use ludwig_book::json::Named;

/// At most one `V` for each `K`, iterated in the order `K::ALL` lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Table<K, V> {
    slots: Vec<Option<V>>,
    key: PhantomData<K>,
}

impl<K: Named, V> Default for Table<K, V> {
    fn default() -> Self {
        Self { slots: K::ALL.iter().map(|_| None).collect(), key: PhantomData }
    }
}

impl<K: Named, V> Table<K, V> {
    /// Takes a key's value out.
    pub fn take(&mut self, k: K) -> Option<V> {
        self.slots[k.index()].take()
    }

    pub fn contains(&self, k: K) -> bool {
        self.slots[k.index()].is_some()
    }

    pub fn insert(&mut self, k: K, v: V) {
        self.slots[k.index()] = Some(v);
    }

    /// The keys that have a value, with it, in `K::ALL` order.
    pub fn iter(&self) -> impl Iterator<Item = (K, &V)> {
        K::ALL.iter().zip(&self.slots).filter_map(|(k, v)| Some((*k, v.as_ref()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::Table;
    use ludwig_book::json::names;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Hue {
        Red,
        Green,
        Blue,
    }
    names!(Hue { Blue: "blue", Red: "red", Green: "green" });

    #[test]
    fn a_table_keeps_one_value_per_key_in_the_listed_order() {
        let mut t = Table::<Hue, u32>::default();
        assert_eq!(t.take(Hue::Red), None);
        t.insert(Hue::Red, 1);
        t.insert(Hue::Blue, 2);
        t.insert(Hue::Red, 3);
        assert!(t.contains(Hue::Blue) && !t.contains(Hue::Green));
        assert_eq!(t.iter().collect::<Vec<_>>(), [(Hue::Blue, &2), (Hue::Red, &3)]);
        assert_eq!((t.take(Hue::Red), t.take(Hue::Red), t.iter().count()), (Some(3), None, 1));
    }
}
