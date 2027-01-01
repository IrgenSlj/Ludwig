//! Brings up what stands in the views for the lines of other drawings ([`crate::across`]) after a change. It follows from the book alone,
//! so no step of the history has it and no file: undone, read or joined with a peer's, a book has the same lines there.

use super::{Change, State, outlines};
use crate::across::{self, Onto};
use crate::model::{Body, Book, Item, Part, Sheet, SheetHead};
use crate::placed;
use crate::section;
use ludwig_math::sorted::sort_by;

/// What of a book may stand otherwise in the views.
#[derive(Default)]
struct Touched<'a> {
    /// Each line by its drawing and its id, in order.
    lines: Vec<(&'a str, &'a str)>,
    /// The drawings all of whose lines may.
    from: Vec<&'a str>,
    /// The views that may show all lines otherwise.
    onto: Vec<&'a str>,
    /// Every placed copy, as what it shows may have changed.
    copies: bool,
}

impl<'a> Touched<'a> {
    fn of(book: &Book, done: &'a [Change]) -> Self {
        let mut all = Self::default();
        let block = |id: &str| book.sheets.iter().any(|s| s.head.meta.id == id && placed::is_block(s));
        for c in done {
            match (&c.before, &c.after) {
                (_, State::Item(sheet, item)) => {
                    all.copies |= block(&sheet.0);
                    all.lines.push((&sheet.0, &item.meta.id));
                }
                (before, State::Head(head)) => {
                    let id = head.meta.id.as_str();
                    let was = before.as_ref().and_then(|was| if let State::Head(was) = was { Some(was) } else { None });
                    all.copies |= block(id);
                    if was.is_none_or(|was| lies(was) != lies(head)) {
                        all.from.push(id);
                    }
                    let stands = head.stands.is_some() || was.is_some_and(|was| was.stands.is_some());
                    if stands && was.is_none_or(|was| looks(was) != looks(head)) {
                        all.onto.push(id);
                    }
                }
                (before, State::Part(part)) => {
                    let was = before.as_ref().and_then(|was| if let State::Part(was) = was { Some(was) } else { None });
                    if was.is_none_or(|was| made(was) != made(part)) {
                        all.lines.extend(was.into_iter().chain([part]).flat_map(made));
                    }
                }
                // A copy leaves out what lies on a layer that is off.
                (_, State::Layer(_)) => all.copies = true,
                _ => {}
            }
        }
        sort_by(&mut all.lines, |a, b| a.cmp(b));
        all
    }

    fn nothing(&self) -> bool {
        self.lines.is_empty() && self.from.is_empty() && self.onto.is_empty() && !self.copies
    }

    fn has(&self, sheet: &str, item: &str) -> bool {
        self.from.contains(&sheet) || self.lines.binary_search(&(sheet, item)).is_ok()
    }
}

/// The lines a solid is made from, each with its drawing; none once it is gone.
fn made(part: &Part) -> Vec<(&str, &str)> {
    let drawn = part.def.drawn().filter(|_| !part.meta.deleted);
    drawn.map(|line| (part.def.of.0.as_str(), line.0.as_str())).collect()
}

/// A sheet that is its head alone.
fn bare(head: &SheetHead) -> Sheet {
    Sheet { head: head.clone(), items: Vec::new() }
}

/// What of a drawing says where its lines are in the model, if they are of it.
fn lies(head: &SheetHead) -> Option<impl PartialEq + use<>> {
    let sheet = bare(head);
    across::of_model(&sheet).then(|| (section::zero(&sheet), head.stands.is_none().then(|| head.anchor.clone())))
}

/// What of a view says how the lines of others stand on it. An elevation that goes with the solids shows them as before.
fn looks(head: &SheetHead) -> impl PartialEq + use<> {
    let sheet = bare(head);
    let cuts = section::cuts(head).map(|shows| (shows, head.anchor.clone()));
    (head.stands, head.meta.deleted, section::zero(&sheet), cuts)
}

/// Brings up what `done` changed; what became of each line that stands for another, one that is gone as deleted.
pub(super) fn follow(book: &mut Book, done: &[Change]) -> Vec<Change> {
    let out = lines(book, done);
    outlines::tell(book);
    out
}

fn lines(book: &mut Book, done: &[Change]) -> Vec<Change> {
    let stood = |c: &Change| matches!(&c.before, Some(State::Head(was)) if was.stands.is_some());
    if !book.sheets.iter().any(|s| s.head.stands.is_some()) && !done.iter().any(stood) {
        return Vec::new();
    }
    let mut touched = Touched::of(book, done);
    let copies: Vec<(String, String)> = if touched.copies { copies(book) } else { Vec::new() };
    touched.lines.extend(copies.iter().map(|(sheet, item)| (sheet.as_str(), item.as_str())));
    sort_by(&mut touched.lines, |a, b| a.cmp(b));
    if touched.nothing() {
        return Vec::new();
    }
    bring(book, &touched.onto, &|sheet, item| touched.has(sheet, item))
}

/// Brings up all there is, whatever a file or a peer says stands there.
pub(crate) fn all(book: &mut Book) {
    bring(book, &[], &|_, _| true);
    outlines::tell(book);
}

fn copies(book: &Book) -> Vec<(String, String)> {
    let views = |s: &Sheet| -> Vec<(String, String)> {
        let views = s.live().filter(|i| matches!(i.body, Body::View(_)) && !across::is_line(s, i));
        views.map(|i| (s.head.meta.id.clone(), i.meta.id.clone())).collect()
    };
    book.sheets.iter().filter(|s| across::of_model(s)).flat_map(views).collect()
}

/// Makes the lines that were `touched` stand in every view as they do now, and every line in the views `onto`.
fn bring(book: &mut Book, onto: &[&str], touched: &dyn Fn(&str, &str) -> bool) -> Vec<Change> {
    let mut out = Vec::new();
    for at in 0..book.sheets.len() {
        let sheet = &book.sheets[at];
        let whole = onto.contains(&&*sheet.head.meta.id);
        if !(whole || sheet.head.stands.is_some()) {
            continue;
        }
        let touched = |sheet: &str, item: &str| whole || touched(sheet, item);
        let mut now: Vec<Item> = Vec::new();
        if let Some(view) = Onto::of(sheet) {
            for from in book.sheets.iter().filter(|s| across::of_model(s)) {
                let lines = across::lines(book, from).filter(|i| touched(&from.head.meta.id, &i.meta.id));
                lines.for_each(|item| now.extend(view.stand(book, from, item)));
            }
        }
        replace(&mut book.sheets[at], now, &touched, &mut out);
    }
    out
}

/// Puts `now` in the place of all that stood for what was `touched`.
fn replace(sheet: &mut Sheet, mut now: Vec<Item>, touched: &dyn Fn(&str, &str) -> bool, out: &mut Vec<Change>) {
    sort_by(&mut now, |a, b| a.meta.id.cmp(&b.meta.id));
    let mut there = vec![false; now.len()];
    let (id, mut sorted) = (sheet.id(), true);
    let mut change = |before: Option<&Item>, after: Item| {
        let state = |item| State::Item(id.clone(), item);
        out.push(Change { before: before.cloned().map(state), after: state(after) });
    };
    sheet.items.retain_mut(|item| {
        let Some((from, line)) = across::named(&item.meta.id) else { return true };
        if !touched(from, line) {
            return true;
        }
        let Ok(at) = now.binary_search_by(|i| i.meta.id.cmp(&item.meta.id)) else {
            let mut gone = item.clone();
            gone.meta.deleted = true;
            change(Some(item), gone);
            return false;
        };
        there[at] = true;
        if now[at] != *item {
            sorted &= now[at].meta.order == item.meta.order;
            change(Some(item), now[at].clone());
            item.clone_from(&now[at]);
        }
        true
    });
    for (item, _) in now.into_iter().zip(there).filter(|(_, there)| !there) {
        change(None, item.clone());
        sheet.items.push(item);
        sorted = false;
    }
    if !sorted {
        sheet.sort();
    }
}
