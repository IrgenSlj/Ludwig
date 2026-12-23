//! What a batch changes beyond its edits, in the same undo step (M12, DECISIONS "A dimension is one body: points
//! with their constructions, followed in the writer"):
//!
//! - a dimension's point kept with its construction is located again when a path it names changed, or the
//!   construction follows a unique successor through a topology edit. When the writer loses the target it
//!   keeps the last point and marks the dimension unresolved. Moving the dimension alone detaches it;
//! - a dimension read through a placed view does the same against the view's figure, on any sheet, and is carried
//!   along when the view moves. When the view or the figure is gone it is unresolved;
//! - a measured number is measured again where its points, its place or its sheet's scale changed.

use super::change::check_body;
use super::{Change, Stamp, State, bump};
use crate::Point2;
use crate::model::{Body, Book, Dimension, Item, Place};
use crate::placed::{self, Source};
use crate::refs::{CurveRef, Curves};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::snap::On;

const TOL: Tol = Tol::RESOLUTION;

/// A path the batch changed.
struct Moved<'a> {
    sheet: &'a str,
    item: &'a str,
    /// Which of the batch's edits changed it.
    at: usize,
    was: &'a Body,
    /// `None` when it was deleted.
    now: Option<&'a Body>,
    /// The spans that went on in other paths.
    handed: &'a [(usize, CurveRef)],
}

/// Where the span called `name` lies in what has curves to keep a point on. A construction line's are never cut or renamed.
fn index(body: &Body, name: usize) -> Option<usize> {
    match body {
        Body::Path(p) => p.index(name),
        Body::Construction(c) => (name <= usize::from(c.both)).then_some(name),
        _ => None,
    }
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
            let was = index(m.was, key.span);
            if let Some((_, next)) = m.handed.iter().find(|(from, _)| Some(*from) == was) {
                key = next.clone();
            } else if m.now.and_then(|now| index(now, key.span)).is_none() {
                return (None, true);
            }
        }
        (Some(key), changed)
    }
}

/// A dimension the batch reaches, with what it is made from.
struct Reached<'a> {
    item: &'a Item,
    d: &'a Dimension,
    /// `None` when its view or its figure is gone.
    from: Option<Source<'a>>,
    on: Carried,
    /// How its view moved, where the batch did not move the dimension too.
    carry: Option<Place>,
}

/// The changes that follow from `done`, against the book as `done` left it.
pub(super) fn follow(
    book: &Book,
    done: &[Change],
    handed: &[(usize, Vec<(usize, CurveRef)>)],
    stamp: Stamp,
) -> Vec<Change> {
    // The sheets whose scale the batch changed, the dimensions it changed itself, the views it changed with
    // where each lay before, and the paths it changed.
    let (mut rescaled, mut laid, mut views, mut moved) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The blocks whose copies may show other edges in other places: their values changed, or what they are measured on.
    let mut refitted: Vec<&str> = Vec::new();
    let mut declared = handed.iter().peekable();
    for (at, c) in done.iter().enumerate() {
        let handed = declared.next_if(|(i, _)| *i == at).map_or(&[][..], |(_, spans)| spans);
        match (&c.before, &c.after) {
            (before, State::Item(sheet, item)) => {
                if matches!(item.body, Body::Dimension(_)) {
                    laid.push((sheet.0.as_str(), item.meta.id.as_str()));
                }
                let Some(State::Item(_, b)) = before else { continue };
                if matches!(b.body, Body::View(_)) {
                    views.push((sheet.0.as_str(), b));
                }
                if matches!(b.body, Body::Path(_) | Body::Construction(_))
                    && (b.body != item.body || b.place != item.place || item.meta.deleted)
                {
                    refitted.push(&sheet.0);
                    moved.push(Moved {
                        sheet: &sheet.0,
                        item: &item.meta.id,
                        at,
                        was: &b.body,
                        now: (!item.meta.deleted).then_some(&item.body),
                        handed,
                    });
                }
            }
            (Some(State::Head(was)), State::Head(head)) => {
                if was.anchor != head.anchor {
                    rescaled.push(head.meta.id.as_str());
                }
                if was.family != head.family {
                    refitted.push(&head.meta.id);
                }
            }
            _ => {}
        }
    }
    let moves = Moves::new(moved);
    sort_by(&mut laid, |a, b| a.cmp(b));

    let mut out = Vec::new();
    for sheet in &book.sheets {
        let id = sheet.head.meta.id.as_str();
        let here = placed::views(sheet);
        let reached: Vec<Reached> = (sheet.live())
            .filter_map(|item| {
                let Body::Dimension(d) = &item.body else { return None };
                let from = placed::source(book, sheet, &here, d);
                let own = laid.binary_search(&(id, item.meta.id.as_str())).is_ok();
                // The first change of its view in the batch holds where the view lay before all of them.
                let view = d.through.as_ref().and_then(|v| views.iter().find(|(s, b)| *s == id && b.meta.id == v.0));
                let refit = |from: Source| {
                    let fitted = from.view.is_some_and(|v| !v.fit.is_drawn());
                    fitted && refitted.contains(&from.sheet.head.meta.id.as_str())
                };
                let reach = |from: Source| {
                    let made = from.sheet.head.meta.id.as_str();
                    refit(from) || d.on.iter().flatten().any(|on| moves.reach(made, on))
                };
                if !(own || view.is_some() || rescaled.contains(&id) || from.is_none_or(reach)) {
                    return None;
                }
                let made = from.map_or(id, |from| from.sheet.head.meta.id.as_str());
                let mut on = carried(d, |key| moves.carry(made, key));
                let now = here.iter().find(|i| d.through.as_ref().is_some_and(|v| v.0 == i.meta.id));
                // Another size, turned over or fitted otherwise: each point is found again, as a move alone does not take it
                // there.
                let sized = |a: &Item, b: &Item| match (&a.body, &b.body) {
                    (Body::View(a), Body::View(b)) => (a.scale, a.mirrored) != (b.scale, b.mirrored) || a.fit != b.fit,
                    _ => false,
                };
                if view.zip(now).is_some_and(|((_, b), now)| sized(b, now)) || from.is_some_and(refit) {
                    on.iter_mut().flatten().for_each(|(_, changed)| *changed = true);
                }
                let carry = view.zip(now).filter(|((_, b), now)| !own && b.place != now.place);
                let carry = carry.map(|((_, b), now)| Place::between(&b.place, &now.place));
                Some(Reached { item, d, from, on, carry })
            })
            .collect();
        // Only the curves these name are read, once a batch and a sheet they are made on.
        let mut curves: Vec<(Source, Curves)> = Vec::new();
        for from in reached.iter().filter_map(|r| r.from) {
            if curves.iter().any(|(s, _)| s.reads(&from)) {
                continue;
            }
            let there = reached.iter().filter(|r| r.from.is_some_and(|f| f.reads(&from)));
            let names =
                there.flat_map(|r| r.on.iter().flatten().filter_map(|(on, _)| on.as_ref())).flat_map(On::curves);
            curves.push((from, Curves::named(&from, names.map(|key| key.item.0.as_str()).collect(), TOL)));
        }
        for r in reached {
            let item = r.item;
            let find = |on: &On<CurveRef>| {
                let from = r.from?;
                let (_, curves) = curves.iter().find(|(s, _)| s.reads(&from))?;
                curves.locate(on, TOL).map(|p| from.place(p))
            };
            if let Some(mut after) = followed(&r, find) {
                bump(&mut after.meta, stamp);
                let state = |item| State::Item(sheet.id(), item);
                out.push(Change { before: Some(state(item.clone())), after: state(after) });
            }
        }
    }
    out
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

/// The dimension with its points followed and its number measured again, if that changes it. `find` gives the point a
/// construction makes, on the dimension's own sheet.
fn followed(r: &Reached, find: impl Fn(&On<CurveRef>) -> Option<Point2>) -> Option<Item> {
    let (item, d) = (r.item, r.d);
    let place = r.carry.map_or(item.place, |carry| carry.after(&item.place));
    let mut next = d.clone();
    for (i, slot) in r.on.iter().enumerate() {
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
        match find(on).and_then(|p| place.unapply(p)) {
            Some(p) if *changed => {
                *point = p;
                next.on[i] = Some(on.clone());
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
    next.unresolved |= r.from.is_none();
    if let Some(text) = r.from.and_then(|from| next.placed(&place).measured_at(from.world)) {
        next.text = text;
    }
    (next != *d || place != item.place).then(|| Item { place, body: Body::Dimension(next), ..item.clone() })
}
