//! What a batch changes beyond its edits, in the same undo step (M12, DECISIONS "A dimension is one body: points
//! with their constructions, followed in the writer"):
//!
//! - a dimension's point kept with its construction is located again when a path it names changed, or the
//!   construction follows a unique successor through a topology edit. When the writer loses the target it
//!   keeps the last point and marks the dimension unresolved. Moving the dimension alone detaches it;
//! - a measured number is measured again where its points, its place or its sheet's scale changed.

use super::change::check_body;
use super::{Change, Stamp, State, bump};
use crate::model::{Body, Book, Dimension, Item, Sheet};
use crate::refs::{CurveRef, Curves};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::snap::On;

const TOL: Tol = Tol::RESOLUTION;

/// A path the batch changed. Ordered reshapes and placements keep their span names.
struct Moved<'a> {
    sheet: &'a str,
    item: &'a str,
    /// Which of the batch's edits changed it.
    at: usize,
    same_spans: bool,
    successors: Option<&'a [Option<CurveRef>]>,
}

/// The paths a batch changed, by sheet, item and then edit, so a dimension finds its own without reading the rest.
struct Moves<'a>(Vec<Moved<'a>>);

impl<'a> Moves<'a> {
    fn new(mut all: Vec<Moved<'a>>) -> Self {
        sort_by(&mut all, |a, b| (a.sheet, a.item, a.at).cmp(&(b.sheet, b.item, b.at)));
        Self(all)
    }

    /// The first change of `item` from the batch's edit `from` on.
    fn next(&self, sheet: &str, item: &str, from: usize) -> Option<&Moved<'a>> {
        let i = self.0.partition_point(|m| (m.sheet, m.item, m.at) < (sheet, item, from));
        self.0.get(i).filter(|m| (m.sheet, m.item) == (sheet, item))
    }

    /// Whether a construction names a path that changed.
    fn reach(&self, sheet: &str, on: &On<CurveRef>) -> bool {
        on.curves().iter().any(|key| self.next(sheet, &key.item.0, 0).is_some())
    }

    /// The curve `key` names after the batch, and whether it is another or lies elsewhere; `None` when it has no
    /// unique successor.
    fn carry(&self, sheet: &str, key: &CurveRef) -> (Option<CurveRef>, bool) {
        let (mut key, mut changed, mut from) = (key.clone(), false, 0);
        while let Some(m) = self.next(sheet, &key.item.0, from) {
            (changed, from) = (true, m.at + 1);
            match m.successors {
                Some(successors) => match successors.get(key.span) {
                    Some(Some(next)) => key = next.clone(),
                    _ => return (None, true),
                },
                None if m.same_spans => {}
                None => return (None, true),
            }
        }
        (Some(key), changed)
    }
}

/// The changes that follow from `done`, against the book as `done` left it.
pub(super) fn follow(
    book: &Book,
    done: &[Change],
    successors: &[(usize, Vec<Option<CurveRef>>)],
    stamp: Stamp,
) -> Vec<Change> {
    // The sheets whose scale the batch changed, the dimensions it changed itself and the paths it changed.
    let (mut rescaled, mut laid, mut moved) = (Vec::new(), Vec::new(), Vec::new());
    let mut declarations = successors.iter().peekable();
    for (at, c) in done.iter().enumerate() {
        let declared = declarations.next_if(|(i, _)| *i == at).map(|(_, spans)| spans.as_slice());
        match (&c.before, &c.after) {
            (before, State::Item(sheet, item)) => {
                if matches!(item.body, Body::Dimension(_)) {
                    laid.push((sheet.0.as_str(), item.meta.id.as_str()));
                }
                if let Some(State::Item(_, b)) = before
                    && let Some(was) = spans(b)
                    && (b.body != item.body || b.place != item.place || item.meta.deleted || declared.is_some())
                {
                    moved.push(Moved {
                        sheet: &sheet.0,
                        item: &item.meta.id,
                        at,
                        same_spans: !item.meta.deleted && Some(was) == spans(item),
                        successors: declared,
                    });
                }
            }
            (Some(State::Head(was)), State::Head(head)) if was.anchor != head.anchor => {
                rescaled.push(head.meta.id.as_str());
            }
            _ => {}
        }
    }
    let moves = Moves::new(moved);
    sort_by(&mut laid, |a, b| a.cmp(b));

    let mut out = Vec::new();
    for sheet in &book.sheets {
        let id = sheet.head.meta.id.as_str();
        let all = rescaled.contains(&id);
        let touched = |item: &Item, d: &Dimension| {
            all || laid.binary_search(&(id, item.meta.id.as_str())).is_ok()
                || d.on.iter().flatten().any(|on| moves.reach(id, on))
        };
        let dimensions: Vec<(&Item, &Dimension, Carried)> = (sheet.live())
            .filter_map(|item| match &item.body {
                Body::Dimension(d) if touched(item, d) => Some((item, d, carried(d, |key| moves.carry(id, key)))),
                _ => None,
            })
            .collect();
        // Only the curves these name are read, once a batch.
        let names = dimensions.iter().flat_map(|(_, _, on)| on.iter().flatten().filter_map(|(on, _)| on.as_ref()));
        let curves = Curves::named(sheet, names.flat_map(On::curves).map(|key| key.item.0.as_str()).collect(), TOL);
        for (item, d, on) in dimensions {
            if let Some(mut after) = followed(sheet, item, d, on, &curves) {
                bump(&mut after.meta, stamp);
                let state = |item| State::Item(sheet.id(), item);
                out.push(Change { before: Some(state(item.clone())), after: state(after) });
            }
        }
    }
    out
}

/// A path item's span count, as [`Curves`] names its spans; `None` for any other body.
fn spans(item: &Item) -> Option<usize> {
    let Body::Path(p) = &item.body else { return None };
    Some(if p.path.circle().is_some() { 1 } else { p.path.curves().len() })
}

/// The constructions of a dimension's points after the batch: each, unless a curve it names is gone, and whether any
/// of its curves changed.
type Carried = [Option<(Option<On<CurveRef>>, bool)>; 3];

fn carried(d: &Dimension, carry: impl Fn(&CurveRef) -> (Option<CurveRef>, bool)) -> Carried {
    [0, 1, 2].map(|i| {
        let on = d.on[i].as_ref()?;
        let mut changed = false;
        let next = on.map(|key| {
            let (next, moved) = carry(key);
            changed |= moved;
            next
        });
        let whole = next.curves().iter().all(|key| key.is_some());
        Some((whole.then(|| next.map(|key| key.clone().expect("each key has a successor"))), changed))
    })
}

/// The dimension `item` with its points followed and its number measured again, if that changes it.
fn followed(sheet: &Sheet, item: &Item, d: &Dimension, on: Carried, curves: &Curves) -> Option<Item> {
    let mut next = d.clone();
    for (i, slot) in on.into_iter().enumerate() {
        let Some((on, changed)) = slot else { continue };
        let Some(on) = on else {
            next.on[i] = None;
            next.unresolved = true;
            continue;
        };
        let point = match i {
            0 => &mut next.a,
            1 => &mut next.b,
            _ => match next.c.as_mut() {
                Some(c) => c,
                None => continue,
            },
        };
        match curves.locate(&on, TOL).and_then(|p| item.place.unapply(p)) {
            Some(p) if changed => {
                *point = p;
                next.on[i] = Some(on);
            }
            Some(p) if (*point - p).length() <= TOL.mm() => {}
            p => {
                next.unresolved |= p.is_none();
                next.on[i] = None;
            }
        }
    }
    if check_body(&Body::Dimension(next.clone()), item.size).is_err() {
        // Followed onto each other or off to nowhere: it stays where it was, let go of its curves.
        next = d.clone();
        *next.on = [None, None, None];
        next.unresolved = true;
    }
    if let Some(text) = next.placed(&item.place).measured(&sheet.head.anchor) {
        next.text = text;
    }
    (next != *d).then(|| Item { body: Body::Dimension(next), ..item.clone() })
}
