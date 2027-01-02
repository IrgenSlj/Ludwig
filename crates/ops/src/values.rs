//! The values of a stroke: one row for each number that is set of the tool that draws (V626 to V628). A key, a drag, a typed word, a
//! window and an agent all read the row, so a value has its name, its words and its range in one place. Which of them a tool reads, and
//! where each is kept, is the pad's to say.

/// What a value is counted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// Millimetres on the paper.
    Mm,
    Percent,
}

impl Unit {
    pub const fn sign(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Percent => "%",
        }
    }
}

/// One value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    /// What is typed, and what an agent names.
    pub id: &'static str,
    pub name: &'static str,
    /// Other words it is typed by.
    pub words: &'static [&'static str],
    pub unit: Unit,
    /// From the first to the second; none where the tool in hand says how far it goes.
    pub range: Option<[f64; 2]>,
    /// What it does, in one line.
    pub about: &'static str,
}

/// From nothing, or as little as can be seen, to all.
const fn percent(
    id: &'static str,
    name: &'static str,
    words: &'static [&'static str],
    low: f64,
    about: &'static str,
) -> Value {
    Value { id, name, words, unit: Unit::Percent, range: Some([low, 100.0]), about }
}

pub static SIZE: Value = Value {
    id: "size",
    name: "Size",
    words: &["diameter"],
    unit: Unit::Mm,
    range: None,
    about: "How wide it draws, on the paper",
};
pub static OPACITY: Value =
    percent("opacity", "Opacity", &["strength"], 10.0, "How much of what lies below a whole stroke covers");
pub static SMOOTHING: Value =
    percent("smoothing", "Smoothing", &["steadiness", "stabilization"], 0.0, "How much the hand is steadied");

/// Every value, in the order a window shows them.
pub static VALUES: &[&Value] = &[&SIZE, &OPACITY, &SMOOTHING];

/// The value that a word names, in small letters.
pub fn find(word: &str) -> Option<&'static Value> {
    VALUES.iter().find(|v| v.id == word || v.words.contains(&word)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_names_one_value() {
        let mut words: Vec<&str> = VALUES.iter().flat_map(|v| v.words.iter().copied().chain([v.id])).collect();
        let all = words.len();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), all);
        for v in VALUES {
            assert!(v.range.is_none_or(|[low, high]| low < high), "{}", v.id);
            assert!(!v.about.is_empty() && !v.about.ends_with('.'), "{}", v.id);
        }
    }
}
