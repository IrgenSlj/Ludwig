//! What an engine cut, written into the sections of the book ([`crate::section`]). It is no edit a person or a program can
//! ask for: it follows from the parts, as a dimension's number follows from its curves.

use super::{Change, EditError, History, Stamp, State, bump, change, follow, fresh, index::Index, put};
use crate::hit::{Bounds, path_bounds};
use crate::layer::{LayerDef, LayerId, Layered, Own};
use crate::model::{Body, Book, Item, Path, Pen, Place, Sheet, SheetId};
use crate::pen::{Dash, Medium};
use crate::placed::PAPER;
use crate::scale::STOPS;
use crate::section::{self, Cut};
use ludwig_plane::path;
use std::collections::{HashMap, HashSet};

/// How wide the lines are until someone says otherwise, in hundredths of a mm: what is cut is drawn heavy, what is seen
/// behind it fine, and what is hidden there finest and dashed.
const CUT: u32 = 50;
const SEEN: u32 = 25;
const HIDDEN: u32 = 13;
/// How wide on paper a drawing is that its lines are made for, in mm: they are as wide as at the finest standard scale at
/// which it is no larger. A page draws them at their own width whatever this is.
const ACROSS: f64 = 150.0;

/// Brings the lines of each section up to what the engine cut, and what is measured on them with them. A line that is there
/// keeps its look, its layer and its spans' names. It is part of the step that led to it, so one undo takes both back.
/// Whether anything changed.
pub fn recut(book: &mut Book, history: &mut History, cuts: &[Cut], stamp: Stamp) -> bool {
    let (mut done, mut index) = (Vec::new(), Index::default());
    for cut in cuts {
        let sheet = book.sheet(&cut.sheet).filter(|s| !s.head.meta.deleted && section::follows(s));
        for c in sheet.map(|s| changes(book, s, cut, stamp)).unwrap_or_default() {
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
    /// A view that is empty since this change, or shows its cut alone, and why, for the person.
    pub notice: Option<String>,
}

/// The follower that has the sections cut by `cut`, which gives nothing while it cannot answer; it is asked only when the
/// book has a section.
pub fn follower(mut cut: impl FnMut(&Book) -> Option<Vec<Cut>> + 'static) -> Follower {
    let mut uncut: Vec<(SheetId, String)> = Vec::new();
    Box::new(move |book, history, stamp| {
        if section::views(book).next().is_none() {
            return Followed::default();
        }
        let Some(cuts) = cut(book) else { return Followed::default() };
        let changed = recut(book, history, &cuts, stamp);
        let was = std::mem::take(&mut uncut);
        uncut.extend(cuts.into_iter().filter_map(|c| {
            let left = if c.loops.is_empty() { "is empty" } else { "shows only its cut" };
            Some((c.sheet, format!("{left}: {}", c.why?)))
        }));
        let new = uncut.iter().find(|now| !was.contains(now));
        let name = |id: &SheetId| book.sheet(id).map_or("", |s| &s.head.name).to_owned();
        Followed { changed, notice: new.map(|(id, why)| format!("{} {why}", name(id))) }
    })
}

/// How a line is drawn at first.
struct Look {
    def: LayerDef,
    on: Option<LayerId>,
}

fn changes(book: &Book, sheet: &Sheet, cut: &Cut, stamp: Stamp) -> Vec<Change> {
    let look = |weight| Look { def: LayerDef { weight, ..LayerDef::new(String::new()) }, on: None };
    let hidden = match book.layer_named(section::HIDDEN_LAYER, None) {
        Some(layer) => Look { def: layer.def.clone(), on: Some(layer.id()) },
        None => Look { def: LayerDef { dash: Dash::Dashed, ..look(HIDDEN).def }, on: None },
    };
    let (heavy, seen) = (look(CUT), look(SEEN));
    let scale = scale(cut);
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut nth = |of: String| {
        let n = count.entry(of.clone()).or_default();
        *n += 1;
        format!("{of}/{}", *n - 1)
    };
    let loops = cut.loops.iter().map(|l| (section::loop_id(l), &l.path, &heavy));
    let lines = cut.lines.iter().map(|l| (section::line_id(l), &l.path, if l.hidden { &hidden } else { &seen }));
    let mut out = Vec::new();
    let mut now = HashSet::new();
    let there: HashMap<&str, &Item> = sheet.items.iter().map(|i| (i.meta.id.as_str(), i)).collect();
    for (of, path, look) in loops.chain(lines) {
        let id = nth(of);
        let was = there.get(id.as_str()).copied();
        if let Some(item) = was.and_then(|was| next(was, path, scale, stamp)) {
            out.push(change(sheet, was, item));
        } else if was.is_none() {
            out.push(change(sheet, None, made(&id, path, scale, look, stamp)));
        }
        now.insert(id);
    }
    for item in sheet.live().filter(|i| section::is_cut(sheet, i) && !now.contains(&i.meta.id)) {
        let mut gone = item.clone();
        gone.meta.deleted = true;
        bump(&mut gone.meta, stamp);
        out.push(change(sheet, Some(item), gone));
    }
    out
}

/// Model mm to a px of the lines' width, by the size of the whole.
fn scale(cut: &Cut) -> f64 {
    let paths = cut.loops.iter().map(|l| &l.path).chain(cut.lines.iter().map(|l| &l.path));
    let all = Bounds::of(paths.filter_map(|p| path_bounds(p, Place::IDENTITY)).flat_map(|b| [b.min, b.max]));
    let across = all.map_or(0.0, |b| (b.max.x - b.min.x).max(b.max.y - b.min.y));
    let [.., most] = STOPS;
    PAPER * STOPS.into_iter().find(|n| across <= n * ACROSS).unwrap_or(most)
}

fn change(sheet: &Sheet, before: Option<&Item>, after: Item) -> Change {
    let state = |item| State::Item(sheet.id(), item);
    Change { before: before.cloned().map(state), after: state(after) }
}

/// The line as it now is; `None` when it already is so.
fn next(was: &Item, path: &path::Path, scale: f64, stamp: Stamp) -> Option<Item> {
    let body = match &was.body {
        Body::Path(p) if p.path == *path => Path { scale, ..p.clone() },
        Body::Path(p) => {
            // The same spans on other curves keep their names; a cut of another shape has new ones.
            let new = Path::new(path.clone(), scale);
            let kept: Vec<_> = (0..new.count()).map(|i| (new.count() == p.count()).then_some(i)).collect();
            p.rebuilt(path.clone(), &kept).map_or(new, |p| Path { scale, ..p })
        }
        _ => Path::new(path.clone(), scale),
    };
    let mut item = Item { body: Body::Path(body), place: Place::IDENTITY, ..was.clone() };
    item.meta.deleted = false;
    (item != *was).then(|| {
        bump(&mut item.meta, stamp);
        item
    })
}

fn made(id: &str, path: &path::Path, scale: f64, look: &Look, stamp: Stamp) -> Item {
    let Look { def, on } = look;
    let Pen { medium, opacity, outline, .. } = Pen { medium: Medium::TechnicalPen, ..Pen::default() };
    Item {
        meta: fresh(id, crate::order::OrderKey::first(), stamp),
        medium,
        size: def.size(medium),
        dash: def.dash,
        colour: def.colour,
        opacity,
        outline,
        light: None,
        burn: None,
        on: on.clone().map(|layer| Layered { layer, own: Own::default() }),
        tied: None,
        place: Place::IDENTITY,
        body: Body::Path(Path::new(path.clone(), scale)),
    }
}

/// Refuses a change to where a cut line lies, or that takes it off: it would be back at the next cut. Its look, its layer and
/// its group are the person's.
pub(super) fn hold(book: &Book, c: Change) -> Result<Change, EditError> {
    if let (Some(State::Item(_, was)), State::Item(sheet, now)) = (&c.before, &c.after)
        && (was.body != now.body || was.place != now.place || was.meta.deleted != now.meta.deleted)
        && book.sheet(sheet).is_some_and(|s| section::is_cut(s, was))
    {
        return Err(EditError::Invalid(
            "a section follows its parts, as an elevation does: change the drawing they are made from",
        ));
    }
    Ok(c)
}
