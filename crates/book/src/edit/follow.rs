//! What a batch changes beyond its edits, in the same undo step (M12, DECISIONS "A dimension is one body: points
//! with their constructions, followed in the writer"):
//!
//! - a dimension's point kept with its construction is located again when a path it names changed, or the
//!   construction follows a unique successor through a topology edit. When the writer loses the target it
//!   keeps the last point and marks the dimension unresolved. Moving the dimension alone detaches it;
//! - a dimension read through a placed view does the same against the view's figure, on any sheet, and is carried
//!   along when the view moves. When the view or the figure is gone it is unresolved;
//! - a measured number is measured again where its points, its place or its sheet's scale changed;
//! - a level mark's zero is the figure's origin, found again each time, unless it is kept on a curve.

use super::checks::check_body;
use super::{Change, Stamp, State, Went, bump};
use crate::Point2;
use crate::model::{Body, Book, Dimension, DimensionKind, Item, Place};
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
    /// The stretches of its spans that went on elsewhere.
    handed: &'a [Went],
}

/// Where the span called `name` lies in what has curves to keep a point on. A construction line's are never cut or renamed.
fn index(body: &Body, name: usize) -> Option<usize> {
    match body {
        Body::Path(p) => p.index(name),
        Body::Construction(c) => (name <= usize::from(c.both)).then_some(name),
        _ => None,
    }
}

/// Where on a curve a construction is.
#[derive(Clone, Copy)]
enum Spot {
    /// At this parameter.
    At(f64),
    /// On the circle's quarter, wherever on an arc that is.
    Quarter(u8),
    /// It is the whole curve's, such as a centre.
    Any,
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

    /// The curve `key` names after the batch and the place on it, and whether it is another or lies elsewhere; `None` when
    /// it has no unique successor or the place was cut away.
    fn carry(&self, sheet: &str, key: &CurveRef, mut spot: Spot) -> (Option<(CurveRef, f64)>, bool) {
        let (mut key, mut changed, mut from) = (key.clone(), false, 0);
        while let Some(m) = self.next(sheet, &key.item.0, from) {
            (changed, from) = (true, m.at + 1);
            let was = index(m.was, key.span);
            let mut went = m.handed.iter().filter(|w| Some(w.span) == was).peekable();
            if went.peek().is_some() {
                let circle = matches!(m.was, Body::Path(p) if p.path.circle().is_some());
                if let (true, Spot::Quarter(q)) = (circle, spot) {
                    spot = Spot::At(f64::from(q) / 4.0);
                }
                let there = went.find_map(|w| match spot {
                    // A piece of a circle may run on past its east, where a turn begins again.
                    Spot::At(t) => {
                        w.at(t).or_else(|| w.at(t + 1.0).filter(|_| circle)).map(|t| (w.to.clone(), Spot::At(t)))
                    }
                    other => Some((w.to.clone(), other)),
                });
                match there {
                    Some(there) => (key, spot) = there,
                    None => return (None, true),
                }
            } else if m.now.and_then(|now| index(now, key.span)).is_none() {
                return (None, true);
            }
        }
        (Some((key, if let Spot::At(t) = spot { t } else { 0.0 })), changed)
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

/// What a batch changed that dimensions follow.
struct Batch<'a> {
    /// The sheets whose scale it changed.
    rescaled: Vec<&'a str>,
    /// The dimensions it changed itself, each with its sheet, in order.
    laid: Vec<(&'a str, &'a str)>,
    /// The views it changed, each with its sheet, as they lay before.
    views: Vec<(&'a str, &'a Item)>,
    /// The blocks whose copies may show other edges in other places: their values changed, or what they are measured on.
    refitted: Vec<&'a str>,
    moves: Moves<'a>,
}

impl<'a> Batch<'a> {
    fn of(done: &'a [Change], handed: &'a [(usize, Vec<Went>)]) -> Self {
        let (mut rescaled, mut laid, mut views, mut moved) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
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
                        && (b.body != item.body || b.place != item.place || item.meta.deleted || !handed.is_empty())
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
        sort_by(&mut laid, |a, b| a.cmp(b));
        Self { rescaled, laid, views, refitted, moves: Moves::new(moved) }
    }
}

/// The changes that follow from `done`, against the book as `done` left it.
pub(super) fn follow(book: &Book, done: &[Change], handed: &[(usize, Vec<Went>)], stamp: Stamp) -> Vec<Change> {
    let Batch { rescaled, laid, views, refitted, moves } = Batch::of(done, handed);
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
                let mut on = carried(d, |key, spot| moves.carry(made, key, spot));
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

fn carried(d: &Dimension, carry: impl Fn(&CurveRef, Spot) -> (Option<(CurveRef, f64)>, bool)) -> Carried {
    [0, 1, 2].map(|i| {
        let on = d.on[i].as_ref()?;
        let mut changed = false;
        let next = went(on, |key, spot| {
            let (next, moved) = carry(key, spot);
            changed |= moved;
            next
        });
        Some((next, changed))
    })
}

/// The same point made on the curves `f` gives, each with the place on it. An end or a middle that is no longer one is kept as
/// the place on the curve where it was.
fn went(on: &On<CurveRef>, mut f: impl FnMut(&CurveRef, Spot) -> Option<(CurveRef, f64)>) -> Option<On<CurveRef>> {
    Some(match on {
        On::End { curve, t } => match f(curve, Spot::At(*t))? {
            (curve, t) if t == 0.0 || t == 1.0 => On::End { curve, t },
            (curve, t) => On::Nearest { curve, t },
        },
        On::Middle { curve } => match f(curve, Spot::At(0.5))? {
            (curve, 0.5) => On::Middle { curve },
            (curve, t) if t == 0.0 || t == 1.0 => On::End { curve, t },
            (curve, t) => On::Nearest { curve, t },
        },
        On::Intersection { a, b, t1, t2 } => {
            let ((a, t1), (b, t2)) = (f(a, Spot::At(*t1))?, f(b, Spot::At(*t2))?);
            On::Intersection { a, b, t1, t2 }
        }
        On::Centre { curve } => On::Centre { curve: f(curve, Spot::Any)?.0 },
        On::Quadrant { curve, quarter } => {
            On::Quadrant { curve: f(curve, Spot::Quarter(*quarter))?.0, quarter: *quarter }
        }
        On::Perpendicular { curve, from, t } => {
            let (curve, t) = f(curve, Spot::At(*t))?;
            On::Perpendicular { curve, from: *from, t }
        }
        On::Tangent { curve, from, t } => {
            let (curve, t) = f(curve, Spot::At(*t))?;
            On::Tangent { curve, from: *from, t }
        }
        On::GuideCurve { guide, curve, t } => {
            let (curve, t) = f(curve, Spot::At(*t))?;
            On::GuideCurve { guide: *guide, curve, t }
        }
        On::Nearest { curve, t } => {
            let (curve, t) = f(curve, Spot::At(*t))?;
            On::Nearest { curve, t }
        }
        On::Guides { .. } | On::Along { .. } | On::Grid { .. } => on.clone(),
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
        // The zero of a level mark stays its line's, though the mark is moved by itself.
        let zero = i == 1 && matches!(d.kind, DimensionKind::Level(_));
        match find(on).and_then(|p| place.unapply(p)) {
            Some(p) if *changed || zero && (*point - p).length() > TOL.mm() => {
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
    // The height of a level mark is the figure's own, wherever the mark and the view it is read through have gone.
    if let (DimensionKind::Level(was), Some(from)) = (d.kind, r.from) {
        let there = |x, y| place.unapply(from.place(Point2::new(x, y)));
        if let (Some(zero), Some(one)) = (there(0.0, 0.0), there(0.0, 1.0)) {
            // What only rounding would change stays as it is.
            let up = (one - zero) * (1.0 / (one - zero).length());
            if (up - was).length() > 1e-9 {
                next.kind = DimensionKind::Level(up);
            }
            if next.on[1].is_none() && !next.unresolved && zero.distance(next.b) > TOL.mm() {
                next.b = zero;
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
