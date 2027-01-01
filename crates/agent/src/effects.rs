//! What a step did beyond what it was asked for (3.21 b): solids that went out of sight, or are seen again, and those that went along.
//! The answer of a step tells of some solids one by one; here none is left out.

use ludwig_book::model::{Book, ItemId, Part};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

/// How many of a kind are told by name.
const TOLD: usize = 40;

/// What is to be told of the way from `before` to `after`, for a call that says `asked`.
pub(crate) fn of(before: &Book, after: &Book, asked: &str) -> Map<String, Value> {
    let (was_used, used) = (used_up(before), used_up(after));
    let live = || after.parts.iter().filter(|p| !p.meta.deleted);
    let was = |p: &Part| before.part(&p.id()).filter(|was| !was.meta.deleted);
    let hidden = live().filter(|p| used.contains(id(p)) && !was_used.contains(id(p)) && was(p).is_some());
    let again = live().filter(|p| !used.contains(id(p)) && was_used.contains(id(p)));
    // Another solid that goes along is told by the step itself: this one shows only in what it cuts.
    let along = live().filter(|p| {
        used.contains(id(p)) && !asked.contains(id(p)) && was(p).is_some_and(|was| moved([before, after], [was, p]))
    });
    let made: Vec<&Part> = live().filter(|p| before.part(&p.id()).is_none()).collect();
    let mut all = Map::new();
    let lists = [("out_of_sight", hidden.collect()), ("seen_again", again.collect()), ("went_along", along.collect())];
    for (name, parts) in lists {
        tell(&mut all, name, parts);
    }
    // The record shows the first eight and a count.
    if made.len() > 8 {
        tell(&mut all, "all_parts", made);
    }
    all
}

fn tell(all: &mut Map<String, Value>, name: &str, parts: Vec<&Part>) {
    if parts.is_empty() {
        return;
    }
    let mut said: Vec<String> = parts.iter().take(TOLD).map(|p| format!("{} ({})", id(p), p.def.name)).collect();
    if parts.len() > TOLD {
        said.push(format!("and {} more: inspect the solids", parts.len() - TOLD));
    }
    all.insert(name.into(), json!(said));
}

/// Whether it stands elsewhere, or a line that it is drawn with is another.
fn moved([before, after]: [&Book; 2], [was, now]: [&Part; 2]) -> bool {
    let line = |book: &'_ Book, id: &ItemId| {
        book.sheet(&now.def.of).and_then(|s| s.item(id)).map(|i| (i.meta.version, i.meta.nonce))
    };
    !was.def.places.lie_as(&now.def.places) || now.def.drawn().any(|id| line(before, id) != line(after, id))
}

fn id(part: &Part) -> &str {
    &part.meta.id
}

/// The solids that are seen only in others.
fn used_up(book: &Book) -> HashSet<&str> {
    book.parts.iter().filter(|p| !p.meta.deleted).flat_map(|p| p.def.used()).map(|id| &*id.0).collect()
}
