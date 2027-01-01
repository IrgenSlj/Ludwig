//! Whether a step made for the drawing as it was may still be drawn, now that the person has gone on with it (3.21).
//!
//! It may when what they changed and what the step touches have nothing in common: no thing that the step names, changes or is
//! made of, and no mark of theirs where the step makes or changes one. What holds for the whole project, as a layer or the grid,
//! a step may rest on without a word: a change there stands against every step.

use ludwig_book::cache::Cache;
use ludwig_book::edit::{self, History, Stamp};
use ludwig_book::hit::Bounds;
use ludwig_book::json;
use ludwig_book::model::{Book, Item, Meta, Sheet, SheetHead, SheetId, SheetKind};
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::pad::{Command, Pad, Steps};
use serde_json::Value;
use std::collections::HashMap;

/// Whether `step`, made for `sheet` when the book was `before`, may be drawn in the book that `now` holds. It is tried there, dry.
pub(crate) fn still_holds(before: &Book, now: &mut Pad, sheet: &str, step: &Value) -> bool {
    let theirs = Touched::between(before, now.book());
    if theirs.wide {
        return false;
    }
    let text = step.to_string();
    if theirs.ids.iter().any(|id| names(&text, id)) {
        return false;
    }
    let Some(edits) = tried(now, sheet, &text) else { return false };
    let made_of = format!("{edits:?}");
    let mut after = now.book().clone();
    let stamp = Stamp { nonce: 0, at_ms: 0 };
    !theirs.ids.iter().any(|id| names(&made_of, id))
        && edit::commit(&mut after, &mut History::default(), edits, stamp).is_ok()
        && theirs.apart(&Touched::between(now.book(), &after))
}

/// What the step does on a sheet of the pad. `None` when it cannot be told: it is refused, or takes steps back.
fn tried(pad: &mut Pad, sheet: &str, step: &str) -> Option<Vec<edit::Edit>> {
    let steps: Steps = json::from_str(step).ok()?;
    let on = SheetId(sheet.to_owned());
    let mode = if pad.book().sheet(&on)?.head.kind == SheetKind::Trace { Mode::Sketch } else { Mode::Design };
    pad.command(Command::Select { sheet: on.0 }).ok()?;
    pad.command(Command::Mode { mode: mode.id().to_owned() }).ok()?;
    pad.propose_steps(&steps).ok().filter(|p| !p.back && !p.edits.is_empty()).map(|p| p.edits.clone())
}

/// Whether a text names this id, and not one that only begins or ends as it does.
fn names(text: &str, id: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '-';
    text.match_indices(id).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(part) && !text[at + id.len()..].chars().next().is_some_and(part)
    })
}

/// What differs between two states of a book.
#[derive(Default)]
struct Touched {
    /// Marks, solids and kept views, and the sheets whose own settings differ.
    ids: Vec<String>,
    /// Where marks were and are, each with its sheet; `None` for one without a box.
    marks: Vec<(SheetId, Option<Bounds>)>,
    /// A thing of the whole project.
    wide: bool,
}

impl Touched {
    fn between(before: &Book, after: &Book) -> Self {
        let mut out = Self { wide: wide(before, after), ..Self::default() };
        for sheet in &after.sheets {
            let id = sheet.id();
            let was = before.sheet(&id);
            if was.is_none_or(|was| !alike(&was.head, &sheet.head)) {
                out.ids.push(id.0.clone());
            }
            out.marks_of(sheet, was, [before, after]);
        }
        out.ids.extend(differ(after.parts.iter().map(|p| &p.meta), before.parts.iter().map(|p| &p.meta)));
        let views = after.eyes.iter().filter(|e| before.eye(&e.id()).is_none_or(|b| !same(&b.meta, &e.meta)));
        out.ids.extend(views.map(|e| e.def.name.clone()));
        out
    }

    /// The marks of a sheet that are new, other or gone: where they were, and where they are.
    fn marks_of(&mut self, sheet: &Sheet, was: Option<&Sheet>, [before, after]: [&Book; 2]) {
        let was: HashMap<&str, &Item> =
            was.into_iter().flat_map(|s| &s.items).map(|i| (i.meta.id.as_str(), i)).collect();
        let on = sheet.id();
        for item in &sheet.items {
            let was = was.get(item.meta.id.as_str()).copied();
            if was.is_some_and(|was| same(&was.meta, &item.meta)) {
                continue;
            }
            self.ids.push(item.meta.id.clone());
            for (book, item) in [(before, was), (after, Some(item))] {
                if let Some(item) = item.filter(|i| !i.meta.deleted) {
                    self.marks.push((on.clone(), Cache::default().get(book, &on, item).extent()));
                }
            }
        }
    }

    /// Whether nothing of the one is the other's or meets it.
    fn apart(&self, other: &Self) -> bool {
        let clear = |a: &Option<Bounds>, b: &Option<Bounds>| matches!((a, b), (Some(a), Some(b)) if !a.overlaps(b));
        let free = |(on, a): &(SheetId, _)| other.marks.iter().all(|(there, b)| on != there || clear(a, b));
        !self.ids.iter().any(|id| other.ids.contains(id)) && self.marks.iter().all(free)
    }
}

/// Whether this is the same state of a thing: each change makes a new version or nonce.
fn same(a: &Meta, b: &Meta) -> bool {
    (a.version, a.nonce) == (b.version, b.nonce)
}

/// The same sheet but for how it is framed on the screen, which changes as the person looks round.
fn alike(a: &SheetHead, b: &SheetHead) -> bool {
    same(&a.meta, &b.meta) || SheetHead { meta: b.meta.clone(), home: b.home, ..a.clone() } == *b
}

/// The things that are new, other or gone, by id. A thing that is deleted stays, marked as such.
fn differ<'a>(now: impl Iterator<Item = &'a Meta>, was: impl Iterator<Item = &'a Meta>) -> Vec<String> {
    let was: HashMap<&str, &Meta> = was.map(|m| (m.id.as_str(), m)).collect();
    now.filter(|m| !was.get(m.id.as_str()).is_some_and(|w| same(w, m))).map(|m| m.id.clone()).collect()
}

/// Whether anything that holds for the whole project is another than it was. What is new there, no step rests on yet.
fn wide(before: &Book, after: &Book) -> bool {
    macro_rules! other {
        ($($list:ident),*) => {
            [$(before.$list.iter().any(|was| {
                after.$list.iter().find(|now| now.meta.id == was.meta.id).is_none_or(|now| !same(&was.meta, &now.meta))
            })),*]
        };
    }
    other!(layers, grids, levels, materials, part_types, line_types, prints, recipes, uses).contains(&true)
}
