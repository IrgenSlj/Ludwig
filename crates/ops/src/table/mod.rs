//! Every command, one row each, in three sections: [`shared`] (for both programs), [`ludwig`] and
//! [`pad`] (one program only). A row is a named static, so a host binds the rows it runs and links nothing else:
//! the pad's wasm carries no Ludwig-only row.
//!
//! A row hosted by both programs is one command: the host decides whether its result is a hand mark or an exact
//! entity. Rows with the same intent but a different gesture in each program are distinct rows that name each
//! other in `pair`.

mod came;
pub mod ludwig;
pub mod pad;
pub mod shared;

pub use came::CAME;

use crate::spec::CommandSpec;

/// The sections, in display order.
pub const SECTIONS: [&[&CommandSpec]; 3] = [shared::ROWS, ludwig::ROWS, pad::ROWS];

/// Every row.
pub fn all() -> impl Iterator<Item = &'static CommandSpec> {
    SECTIONS.into_iter().flatten().copied()
}

/// The row with this id.
pub fn find(id: &str) -> Option<&'static CommandSpec> {
    all().find(|c| c.id == id)
}

/// Words that drawing hands know a command by, where ours has another name: typed whole, each runs its command.
pub const KNOWN_AS: [(&str, &str); 31] = [
    ("zoomextends", "zoom_extents"),
    ("explode", "take_apart"),
    ("d", "dimension"),
    ("erase", "delete"),
    ("er", "delete"),
    ("edge", "move_edge"),
    ("hide", "hide_layer"),
    ("pline", "polyline"),
    ("pl", "polyline"),
    ("co", "copy"),
    ("del", "delete"),
    ("spline", "smooth_curve"),
    ("xline", "construction_line"),
    ("ray", "construction_line"),
    ("divide", "equal_parts"),
    ("insert", "place_block"),
    ("block", "make_block"),
    ("mtext", "text"),
    ("matchprop", "match"),
    ("props", "properties"),
    ("bhatch", "hatch"),
    ("region", "boundary"),
    ("slice", "split"),
    ("layiso", "layer_alone"),
    ("isolate", "layer_alone"),
    ("layoff", "hide_layer"),
    ("layfrz", "hide_layer"),
    ("laylck", "lock_layer"),
    ("laymcur", "work_on_layer"),
    ("layon", "show_layers"),
    ("unhide", "show_layers"),
];

/// The rows of `among` that `asked` may mean, the likeliest first, at most `most` of them. Words of the row's name, id and
/// everyday words count; a word that few rows have says more than one that many have. A row whose whole name is said comes first.
pub fn search(asked: &str, among: &[&'static CommandSpec], most: usize) -> Vec<&'static CommandSpec> {
    let mut found: Vec<(&'static CommandSpec, u32)> = among.iter().map(|row| (*row, 0)).collect();
    for word in parts(asked) {
        let hits: Vec<u32> = among.iter().map(|row| hit(row, word)).collect();
        let rows = hits.iter().filter(|h| **h > 0).count();
        for ((_, score), hit) in found.iter_mut().zip(hits) {
            // `rows` is 0 only where every hit is.
            *score += (hit * 1000).checked_div(u32::try_from(rows).unwrap_or(u32::MAX)).unwrap_or(0);
        }
    }
    let said = |name: &str| asked.split(|c: char| !c.is_alphanumeric()).any(|word| word.eq_ignore_ascii_case(name));
    for (row, score) in found.iter_mut().filter(|(row, _)| row.id.split('_').all(said)) {
        // Of two named ones, the longer name says more.
        *score += NAMED * u32::try_from(row.id.split('_').count()).unwrap_or(1);
    }
    let mut best = Vec::new();
    while best.len() < most {
        // The first of equals: the table's order.
        let Some(top) = found.iter().map(|(_, score)| *score).max().filter(|score| *score > 0) else { break };
        let at = found.iter().position(|(_, score)| *score == top).expect("the highest is there");
        best.push(found.remove(at).0);
    }
    best
}

/// The rows of `among` that a wrong id is nearest to: a slip of the keys first, then what its words may mean.
pub fn nearest(id: &str, among: &[&'static CommandSpec], most: usize) -> Vec<&'static CommandSpec> {
    let mut found: Vec<&'static CommandSpec> = Vec::new();
    for off in 1..=2 {
        found.extend(among.iter().copied().filter(|row| off * 2 < id.len() && differ(id, row.id) == off));
    }
    for row in search(&id.replace('_', " "), among, most) {
        if !found.iter().any(|f| f.id == row.id) {
            found.push(row);
        }
    }
    found.truncate(most);
    found
}

/// The letters to add, drop, change or swap with the next to make `a` into `b`.
pub fn differ(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let same = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let least = same.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
                let swapped = i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1];
                if swapped { least.min(rows[i - 2][j - 2] + 1) } else { least }
            };
        }
    }
    rows[a.len()][b.len()]
}

/// More than words that are only like a name can add up to.
const NAMED: u32 = 1 << 20;

/// Words that say nothing of which command is meant.
const LITTLE: [&str; 12] = ["the", "and", "for", "with", "from", "into", "make", "this", "that", "how", "all", "one"];

/// The words of a text that say something; "3d" and "a4" are not too short.
fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_ascii() && !c.is_ascii_alphanumeric())
        .filter(|w| w.len() > 2 || w.contains(|c: char| c.is_ascii_digit()))
        .filter(|w| !LITTLE.iter().any(|little| w.eq_ignore_ascii_case(little)))
}

/// How well `word` fits the row: its name best, then its everyday words, then the start of either.
fn hit(row: &CommandSpec, word: &str) -> u32 {
    let starts = |of: &str| {
        let least = of.len().min(word.len());
        least >= 4 && of.as_bytes()[..least].eq_ignore_ascii_case(&word.as_bytes()[..least])
    };
    let name = || parts(row.id).flat_map(|id| id.split('_')).chain(parts(row.name));
    if name().any(|n| n.eq_ignore_ascii_case(word)) {
        4
    } else if parts(row.words).any(|w| w.eq_ignore_ascii_case(word)) {
        3
    } else if name().chain(parts(row.words)).any(starts) {
        1
    } else {
        0
    }
}

/// The row with this alias, typed in any case.
pub fn by_alias(alias: &str) -> Option<&'static CommandSpec> {
    all().find(|c| !c.alias.is_empty() && c.alias.eq_ignore_ascii_case(alias))
}
