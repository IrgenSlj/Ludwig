//! Join, on a selection and by call (PLAN F2): lines and arcs whose ends meet become one path, the first one's. Two straight
//! pieces of one line, and two arcs of one circle, become one, so a broken wall joined again is the wall it was.

use crate::fields;
use ludwig_book::edit::{Edit, Went};
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, ItemId};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::{Arc, Curve, Free, Seg, Way};
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::{Cx, Event, Outcome, Status, Tool};

use crate::cut::{placed_path, refusal};
use crate::refs::{CurveRef, TOL};

/// The command as it is offered.
pub(crate) const ENTRY: Entry = Entry::tool(&ludwig::JOIN, tool, Call::new(call, r#"{"items":["wall","next"]}"#));

/// What a program writes to call `join`.
pub(crate) const TAKES: Takes = Takes { id: "join", fields: &[fields::ITEMS] };

const FEW: &str = "select two lines or more whose ends meet";
const OPEN: &str = "only open paths are joined";
const APART: &str = "their ends do not meet: Extend or Fillet brings them together";
const FORK: &str = "more than two ends meet at one point: join two of them first";

/// A curve of the path that is made, and the old spans it is made of, each with its parameters at the curve's ends.
struct Link {
    curve: Curve,
    of: Vec<(usize, usize, f64, f64)>,
}

/// A path's curves as links, run backwards when `back`.
fn links(path: &Path, item: usize, back: bool) -> Vec<Link> {
    let mut all: Vec<Link> = (path.curves().iter().enumerate())
        .map(|(i, c)| match back {
            false => Link { curve: *c, of: vec![(item, i, 0.0, 1.0)] },
            true => Link { curve: c.reversed(), of: vec![(item, i, 1.0, 0.0)] },
        })
        .collect();
    if back {
        all.reverse();
    }
    all
}

/// The one curve two make end to end, when they lie on one line or one circle and run on.
fn one(a: &Curve, b: &Curve) -> Option<Curve> {
    let within = |d: f64| d.abs() <= TOL.mm();
    match (a, b) {
        (Curve::Seg(a), Curve::Seg(b)) => {
            let made = Seg::new(a.a(), b.b(), TOL).ok()?;
            let way = made.tangent(0.0).vec();
            let straight = within(way.cross(a.b() - a.a())) && within(way.cross(b.b() - b.a()));
            (straight && a.tangent(0.0).vec().dot(b.tangent(0.0).vec()) > 0.0).then_some(made.into())
        }
        (Curve::Arc(a), Curve::Arc(b)) => {
            let same = a.ccw() == b.ccw() && within(a.center().distance(b.center())) && within(a.radius() - b.radius());
            let made = Arc::new(a.center(), a.start(), b.end(), a.ccw(), TOL).ok()?;
            // Round the circle more than once, or back to the start, is no one arc.
            (same && within(made.length() - a.length() - b.length())).then_some(made.into())
        }
        (Curve::Free(a), Curve::Free(b)) if a.way() == b.way() && matches!(a.way(), Way::Ellipse { .. }) => {
            let made = Free::new(a.start(), a.way(), b.end(), TOL).ok()?;
            let round = made.sweep() - a.sweep() - b.sweep();
            (round.abs() < 1e-6).then_some(made.into())
        }
        _ => None,
    }
}

/// How much of a curve made of two each of them is: an ellipse's parameter runs with its angle.
fn share(c: &Curve) -> f64 {
    if let Curve::Free(f) = c { f.sweep().abs() } else { c.length() }
}

/// Puts `next` after `all`, its first curve made one with the last where they run on.
fn append(all: &mut Vec<Link>, next: Vec<Link>) {
    let mut next = next.into_iter().peekable();
    if let (Some(last), Some(first)) = (all.last_mut(), next.peek())
        && let Some(curve) = one(&last.curve, &first.curve)
    {
        let (a, b) = (share(&last.curve), share(&first.curve));
        // Each old span's parameters at the ends of the longer curve, which reaches past it.
        for (.., from, till) in &mut last.of {
            *till += (*till - *from) * b / a;
        }
        let more = next.next().expect("it was there");
        last.of.extend(
            more.of.into_iter().map(|(item, span, from, till)| (item, span, from - (till - from) * a / b, till)),
        );
        last.curve = curve;
    }
    all.extend(next);
}

fn ends(all: &[Link]) -> (Point2, Point2) {
    let end = |link: &Link| link.curve.ends().expect("a path's curves have ends");
    (end(&all[0]).0, end(&all[all.len() - 1]).1)
}

/// The paths end to end from the first, which keeps its way.
fn chain(paths: &[Path]) -> Result<Vec<Link>, &'static str> {
    let meet = |a: Point2, b: Point2| a.distance(b) <= TOL.mm();
    let mut all = links(&paths[0], 0, false);
    let mut left: Vec<usize> = (1..paths.len()).collect();
    while !left.is_empty() {
        let (start, end) = ends(&all);
        let at = |p: Point2| {
            let mut here =
                (left.iter().enumerate()).filter(|(_, i)| meet(paths[**i].start(), p) || meet(paths[**i].end(), p));
            (here.next().map(|(place, _)| place), here.next().is_some())
        };
        let ((after, fork), (before, split)) = (at(end), at(start));
        if fork || split || meet(start, end) {
            return Err(FORK);
        }
        if let Some(place) = after {
            let i = left.remove(place);
            append(&mut all, links(&paths[i], i, !meet(paths[i].start(), end)));
        } else if let Some(place) = before {
            let i = left.remove(place);
            let mut first = links(&paths[i], i, !meet(paths[i].end(), start));
            append(&mut first, all);
            all = first;
        } else {
            return Err(APART);
        }
    }
    Ok(all)
}

fn join(cx: &Cx, ids: &[ItemId]) -> Result<Vec<Edit>, &'static str> {
    let sheet = cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
    let mut items = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        if !ids[..i].contains(id) {
            let item = sheet.item(id).filter(|i| !i.meta.deleted).ok_or("an item is not on the sheet")?;
            let Body::Path(body) = &item.body else { return Err(OPEN) };
            let path = placed_path(item, &body.path)?;
            if path.closed() {
                return Err(OPEN);
            }
            items.push((id, body, path));
        }
    }
    if items.len() < 2 {
        return Err(FEW);
    }
    let paths: Vec<Path> = items.iter().map(|(.., path)| path.clone()).collect();
    let all = chain(&paths)?;
    let (start, end) = ends(&all);
    let mut spans: Vec<Span> = all.iter().map(|link| Span::of(&link.curve)).collect();
    // Ends within the resolution of each other are one point, so the path is closed.
    if all.len() > 1
        && start.distance(end) <= TOL.mm()
        && let Some(Span::Line { to } | Span::Arc { to, .. } | Span::Free { to, .. }) = spans.last_mut()
    {
        *to = start;
    }
    let path = Path::new(start, &spans, TOL).map_err(|r| refusal(r.why))?;
    let kept: Vec<Option<usize>> =
        all.iter().map(|link| link.of.iter().find(|(item, ..)| *item == 0).map(|(_, span, ..)| *span)).collect();
    let (first, body, _) = &items[0];
    let now = body.names.rebuilt(body.count(), &kept).ok_or("the path does not resolve")?;
    let went = |item: usize| -> Vec<Went> {
        let of = |(i, link): (usize, &Link)| {
            let to = CurveRef { item: (*first).clone(), span: now.name(i) };
            let mine = link.of.iter().filter(|(of, ..)| *of == item).copied().collect::<Vec<_>>();
            mine.into_iter().map(move |(_, span, from, till)| Went { span, to: to.clone(), from, till })
        };
        all.iter().enumerate().flat_map(of).collect()
    };
    let on = cx.sheet;
    let mut edits = vec![Edit::RebuildPath { sheet: on.clone(), id: (*first).clone(), path, kept, moved: went(0) }];
    for (i, (id, body, path)) in items.into_iter().enumerate().skip(1) {
        let kept = (0..body.count()).map(Some).collect();
        edits.push(Edit::RebuildPath { sheet: on.clone(), id: id.clone(), path, kept, moved: went(i) });
        edits.push(Edit::Delete { sheet: on.clone(), id: id.clone() });
    }
    Ok(edits)
}

/// `{"items": [id, ...]}`: the first keeps its id, pen and layer, and the way it runs.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let ids: Vec<String> = Fields::of(args).and_then(|f| f.req("items")).map_err(|e| e.to_string())?;
    Ok(join(cx, &ids.into_iter().map(ItemId).collect::<Vec<_>>())?)
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Join(Vec::new()))
}

/// Joins what is selected as soon as it is in hand.
struct Join(Vec<ItemId>);

impl Tool for Join {
    fn on(&mut self, _ev: &Event, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let made = join(cx, &items);
        self.0 = items;
        match made {
            Ok(edits) => {
                self.0.truncate(1);
                Outcome::done(edits)
            }
            Err(why) => Outcome { done: true, ..Outcome::refusal(why) },
        }
    }

    fn selection(&self) -> Vec<ItemId> {
        self.0.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.0.len(), ..Status::default() }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
