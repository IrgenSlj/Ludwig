//! What is open in a project: facts that ask for a next step, so that an agent offers the person choices that make sense now (3.22, V529).
//! They come with a look, the first time and when they change. What the person changed and holds stands beside them already
//! ([`crate::since`], [`crate::person`]).

use ludwig_book::cache::Cache;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Body, Book, PartId, SheetKind, View};
use serde_json::{Map, Value, json};

/// How many of each are named; of more the number is told.
const NAMED: usize = 8;

#[derive(Default)]
pub(crate) struct Open {
    told: Map<String, Value>,
    /// The solids that did not pass, as the window says: only it has them built.
    faults: Value,
    /// What the views on the pages draw, made anew only where it changed.
    drawn: Cache,
}

impl Open {
    pub(crate) fn hold(&mut self, faults: Value) {
        self.faults = faults;
    }

    /// What is open now, where the agent does not know it yet; an empty record where nothing is any more.
    pub(crate) fn news(&mut self, book: &Book) -> Option<Value> {
        let now = self.of(book);
        (self.told != now).then(|| {
            self.told.clone_from(&now);
            now.into()
        })
    }

    /// Another agent begins: it knows nothing of this.
    pub(crate) fn forget(&mut self) {
        self.told.clear();
    }

    fn of(&mut self, book: &Book) -> Map<String, Value> {
        let failed = self.faults.as_array().into_iter().flatten().filter_map(|f| {
            let part = book.part(&PartId(f["part"].as_str()?.to_owned()))?;
            Some(json!({"id": part.meta.id, "name": part.def.name, "why": f["why"]}))
        });
        let mut all = Map::new();
        for (what, rows) in [
            ("solids_that_did_not_pass", failed.collect()),
            ("sketches_newer_than_the_solids", newer(book)),
            ("views_over_one_another", crowded(book, &mut self.drawn)),
        ] {
            named(&mut all, what, rows);
        }
        all
    }
}

fn named(all: &mut Map<String, Value>, what: &str, mut rows: Vec<Value>) {
    let count = rows.len();
    rows.truncate(NAMED);
    if count > NAMED {
        all.insert(format!("{what}_in_all"), count.into());
    }
    if count > 0 {
        all.insert(what.into(), rows.into());
    }
}

/// The sketches that were drawn on after the last solid was made or changed: nobody built them yet.
fn newer(book: &Book) -> Vec<Value> {
    let Some(last) = book.parts.iter().map(|p| p.meta.at_ms).max() else { return Vec::new() };
    let sketches = book.sheets.iter().filter(|s| !s.head.meta.deleted && s.head.kind == SheetKind::Trace);
    let drawn = sketches.filter(|s| s.live().any(|item| item.meta.at_ms > last));
    drawn.map(|s| json!({"sheet": s.id().0, "name": s.head.name})).collect()
}

/// The pages whose views lie over one another, as they do once what they show has grown.
fn crowded(book: &Book, drawn: &mut Cache) -> Vec<Value> {
    let pages = book.sheets.iter().filter(|s| !s.head.meta.deleted && s.head.kind == SheetKind::Paper);
    let crowded = pages.filter_map(|page| {
        let id = page.id();
        let mut views: Vec<(&View, Bounds, bool)> = Vec::new();
        for item in page.live() {
            let Body::View(view) = &item.body else { continue };
            let Some(own) = drawn.get(book, &id, item).extent().filter(|_| !view.copy) else { continue };
            let mut over = false;
            for (.., met) in views.iter_mut().filter(|(_, other, _)| covers(&own, other)) {
                (over, *met) = (true, true);
            }
            views.push((view, own, over));
        }
        let met = views.iter().filter(|(.., met)| *met).filter_map(|(view, ..)| book.sheet(&view.of));
        let met: Vec<&str> = met.map(|s| &*s.head.name).collect();
        (!met.is_empty()).then(|| json!({"sheet": id.0, "name": page.head.name, "views": met}))
    });
    crowded.collect()
}

/// Whether the two share more than a tenth of the smaller one: names and dimensions at their edges may touch.
fn covers(a: &Bounds, b: &Bounds) -> bool {
    let area = |b: &Bounds| (b.max.x - b.min.x) * (b.max.y - b.min.y);
    a.overlaps(b) && area(&a.within(b)) > 0.1 * area(a).min(area(b))
}
