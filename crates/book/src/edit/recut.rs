//! What an engine cut, written into the sections of the book ([`crate::section`]). It is no edit a person or a program can
//! ask for: it follows from the parts, as a dimension's number follows from its curves.

use super::{Change, EditError, History, Stamp, State, bump, change, follow, fresh, index::Index, put};
use crate::layer::LayerDef;
use crate::model::{Body, Book, Item, Path, Pen, Place, Sheet, SheetId};
use crate::pen::Medium;
use crate::section::{self, Cut};
use ludwig_plane::path;

/// How wide a cut's lines are until someone says otherwise, in hundredths of a mm: what is cut is drawn heavy.
const WEIGHT: u32 = 50;

/// Brings the lines of each section up to what the engine cut, and what is measured on them with them. A line that is there
/// keeps its look, its layer and its spans' names. It is part of the step that led to it, so one undo takes both back.
/// Whether anything changed.
pub fn recut(book: &mut Book, history: &mut History, cuts: &[Cut], stamp: Stamp) -> bool {
    let (mut done, mut index) = (Vec::new(), Index::default());
    for cut in cuts {
        let sheet = book.sheet(&cut.sheet).filter(|s| !s.head.meta.deleted && section::is_section(s));
        for c in sheet.map(|s| changes(s, cut, stamp)).unwrap_or_default() {
            // Each new line goes over the one before it.
            let c = match c {
                Change { before: None, after: State::Item(id, mut item) } => {
                    let top = book.sheet(&id).map(change::top);
                    let Some(Ok(order)) = top else { continue };
                    item.meta.order = order;
                    Change { before: None, after: State::Item(id, item) }
                }
                c => c,
            };
            put(book, &mut index, c.after.clone());
            done.push(c);
        }
    }
    if done.is_empty() {
        return false;
    }
    for c in follow::follow(book, &done, &[], stamp) {
        put(book, &mut index, c.after.clone());
        done.push(c);
    }
    if let Some(step) = history.undo.last_mut() {
        step.extend(done);
    }
    true
}

/// Brings a book's sections up to its parts after a change. A host with an engine gives a session one, so the change and
/// what follows from it are one step and one revision.
pub type Follower = Box<dyn FnMut(&mut Book, &mut History, Stamp) -> Followed>;

/// What a [`Follower`] did.
#[derive(Default)]
pub struct Followed {
    pub changed: bool,
    /// A section that has no cut since this change, and why, for the person.
    pub notice: Option<String>,
}

/// The follower that has the sections cut by `cut`, which gives nothing while it cannot answer; it is asked only when the
/// book has a section.
pub fn follower(mut cut: impl FnMut(&Book) -> Option<Vec<Cut>> + 'static) -> Follower {
    let mut uncut: Vec<(SheetId, String)> = Vec::new();
    Box::new(move |book, history, stamp| {
        if section::sections(book).next().is_none() {
            return Followed::default();
        }
        let Some(cuts) = cut(book) else { return Followed::default() };
        let changed = recut(book, history, &cuts, stamp);
        let was = std::mem::take(&mut uncut);
        uncut.extend(cuts.into_iter().filter_map(|c| Some((c.sheet, c.why?))));
        let new = uncut.iter().find(|now| !was.contains(now));
        let name = |id: &SheetId| book.sheet(id).map_or("", |s| &s.head.name).to_owned();
        Followed { changed, notice: new.map(|(id, why)| format!("{} is empty: {why}", name(id))) }
    })
}

fn changes(sheet: &Sheet, cut: &Cut, stamp: Stamp) -> Vec<Change> {
    let mut out = Vec::new();
    let mut now = Vec::new();
    for (i, l) in cut.loops.iter().enumerate() {
        let n = cut.loops[..i].iter().filter(|m| (&m.part, m.place) == (&l.part, l.place)).count();
        let id = section::id(l, n);
        let was = sheet.item(&id);
        if let Some(item) = was.and_then(|was| next(was, &l.path, stamp)) {
            out.push(change(sheet, was, item));
        } else if was.is_none() {
            out.push(change(sheet, None, made(&id.0, &l.path, stamp)));
        }
        now.push(id.0);
    }
    for item in sheet.live().filter(|i| section::is_cut(sheet, i) && !now.contains(&i.meta.id)) {
        let mut gone = item.clone();
        gone.meta.deleted = true;
        bump(&mut gone.meta, stamp);
        out.push(change(sheet, Some(item), gone));
    }
    out
}

fn change(sheet: &Sheet, before: Option<&Item>, after: Item) -> Change {
    let state = |item| State::Item(sheet.id(), item);
    Change { before: before.cloned().map(state), after: state(after) }
}

/// The line as it now is; `None` when it already is so.
fn next(was: &Item, path: &path::Path, stamp: Stamp) -> Option<Item> {
    let body = match &was.body {
        Body::Path(p) if p.path == *path => p.clone(),
        Body::Path(p) => {
            // The same spans on other curves keep their names; a cut of another shape has new ones.
            let new = Path::new(path.clone(), p.scale);
            let kept: Vec<_> = (0..new.count()).map(|i| (new.count() == p.count()).then_some(i)).collect();
            p.rebuilt(path.clone(), &kept).unwrap_or(new)
        }
        _ => Path::new(path.clone(), 1.0),
    };
    let mut item = Item { body: Body::Path(body), place: Place::IDENTITY, ..was.clone() };
    item.meta.deleted = false;
    (item != *was).then(|| {
        bump(&mut item.meta, stamp);
        item
    })
}

fn made(id: &str, path: &path::Path, stamp: Stamp) -> Item {
    let look = LayerDef { weight: WEIGHT, ..LayerDef::new(String::new()) };
    let Pen { medium, dash, colour, opacity, outline, .. } = Pen { medium: Medium::TechnicalPen, ..Pen::default() };
    Item {
        meta: fresh(id, crate::order::OrderKey::first(), stamp),
        medium,
        size: look.size(medium),
        dash,
        colour,
        opacity,
        outline,
        on: None,
        tied: None,
        place: Place::IDENTITY,
        body: Body::Path(Path::new(path.clone(), 1.0)),
    }
}

/// Refuses a change to where a cut line lies, or that takes it off: it would be back at the next cut. Its look, its layer and
/// its group are the person's.
pub(super) fn hold(book: &Book, c: Change) -> Result<Change, EditError> {
    if let (Some(State::Item(_, was)), State::Item(sheet, now)) = (&c.before, &c.after)
        && (was.body != now.body || was.place != now.place || was.meta.deleted != now.meta.deleted)
        && book.sheet(sheet).is_some_and(|s| section::is_cut(s, was))
    {
        return Err(EditError::Invalid("a section follows its parts: change the drawing they are made from"));
    }
    Ok(c)
}
