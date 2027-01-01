//! Line, polyline and smooth curve over exact curves: each pick a snap on the sheet's paths, kept as its construction.
//!
//! The cursor snaps to the sheet's paths (read through their places), to the line's own segments and to polar
//! guides every 15° from the last point; the draft marks the target's kind. A pick is kept as a [`Ref`] and
//! resolved again on the curves, so the tool builds through the same functions a typed batch does ([`refs`]).
//! Line keeps a path per segment as it goes and a pick on the chain's start ends it; polyline keeps one path, and
//! a pick on its start closes it. A double tap ends either, a triple tap closes a polyline, C closes any, Enter ends, Escape
//! drops. A zero-length segment is refused: the pick is not taken. A smooth curve is picked as a polyline is, and goes
//! smoothly through its points.
//!
//! [`refs`]: crate::refs

use crate::Command;
use crate::mark;
use crate::refs::{self, Curves, Reach, Ref, TOL};
use crate::touch::{Touch, then};
use crate::{CONTROLS, call, fields, there};
use ludwig_book::edit::Edit;
use ludwig_book::layer::Ink;
use ludwig_book::light;
use ludwig_book::made;
use ludwig_book::model::{self, Body, Item, ItemId};
use ludwig_book::pen::Pen;
use ludwig_ops::table::{ludwig, shared};
use ludwig_plane::curve::Curve;
use ludwig_plane::path::{Path, Span};
use ludwig_plane::smooth::smooth;
use ludwig_plane::snap::{self, Ask, Kinds, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::taps::Pairs;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Assist, Cx, Draft, Event, FEW_TO_CLOSE, Outcome, Status, Tool};

pub(crate) const LINE_COMMAND: Command = Command::new(
    "One straight line between two points.",
    Entry::tool(
        &shared::LINE,
        || Box::new(Drafter::new(Shape::Line)),
        Call::new(call::line, r#"{"refs":[[0,0],[3000,0]]}"#),
    )
    .controls(CONTROLS),
    &[fields::REFS],
);

pub(crate) const POLYLINE_COMMAND: Command = Command::new(
    "One path of lines and arcs through points.",
    Entry::tool(
        &ludwig::POLYLINE,
        || Box::new(Drafter::new(Shape::Polyline)),
        Call::new(
            |args, cx| there::redrawn(args, cx, call::polyline),
            r#"{"refs":[[0,0],[4000,0],[4000,3000],[0,3000]],"closed":true}"#,
        ),
    )
    .controls(CONTROLS),
    &[
        fields::REFS,
        fields::CLOSED,
        fields::ITEM,
        (
            "tangent_ends",
            r#"{"type":"array","items":{"type":"integer","minimum":2},"description":"Ascending indices of the points reached by an arc tangent to the segment before; the closing point is refs' length."}"#,
        ),
        (
            "arc_ends",
            r##"{"type":"array","items":{"type":"object","properties":{"end":{"type":"integer","minimum":1},"through":{"$ref":"#/$defs/point"}},"required":["end","through"],"additionalProperties":false},"description":"Edges that are arcs through a point on the way: end is the index of the point where the edge ends, from 1; the closing edge's is refs' length. With one, two points can be closed."}"##,
        ),
    ],
);

pub(crate) const SMOOTH_CURVE_COMMAND: Command = Command::new(
    "One smooth curve through points.",
    Entry::tool(
        &ludwig::SMOOTH_CURVE,
        || Box::new(Drafter::new(Shape::Smooth)),
        Call::new(call::smooth_curve, r#"{"refs":[[0,0],[1000,600],[2500,0],[4000,800]]}"#),
    )
    .controls(CONTROLS),
    &[fields::REFS, fields::CLOSED],
);

/// Why a typed place makes nothing. A hand sees that there is no line to it.
pub(crate) const SAME: &str = "that is the place it is at";

/// What the tool keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A path per segment.
    Line,
    /// One path.
    Polyline,
    /// One path, a smooth curve through the points.
    Smooth,
}

/// A chain in progress: its points as resolved, and the references they came from.
#[derive(Clone, Debug)]
struct Live {
    scale: f64,
    start: Point2,
    last: Point2,
    refs: Vec<Ref>,
    points: Vec<Point2>,
    curves: Vec<Curve>,
    /// Line: the pieces kept so far, one for each point but the first.
    made: Vec<ItemId>,
    tangent_ends: Vec<u32>,
}

/// The place that a tool takes.
pub(crate) struct Placed {
    pub at: Point2,
    /// That place by what it was drawn to, or itself where it was held somewhere else.
    pub of: Ref,
    pub hit: Option<Snap<usize>>,
    /// The sheet's curves, on which it was found.
    pub curves: Curves,
}

/// The place for `at`: drawn to the sheet's curves, the optional construction origin, the building's grid and a tool's `own`
/// temporary curves, then held to a line through `last` by the lock or by ortho. `start` is taken as it is, for a chain closes
/// there; so is a typed place.
pub(crate) fn place(at: Point2, cx: &Cx, last: Option<Point2>, own: &[Curve], start: Option<Point2>) -> Placed {
    let curves = crate::refs::curves(cx);
    let lines = cx.active().map_or_else(Vec::new, |s| refs::grid(cx, s, None, at, cx.aperture()));
    let own = [own, &lines].concat();
    let near = Reach::own(cx, &curves);
    let look = || snapped(&near, at, cx.aperture(), last, &own, (&cx.assist, cx.assist.snaps()));
    let hit = if cx.aim.exact { None } else { look() };
    let (near, of) = picked(at, &curves, hit.as_ref());
    let held = if start == Some(near) { near } else { cx.hold(last, at, near) };
    cx.aim.saw(last, held);
    cx.aim.draws(hit.is_some());
    Placed { at: held, of: if held == near { of } else { Ref::At(held) }, hit, curves }
}

/// Snap a point to what is of these kinds on `curves` and `own`, no farther from it than `aperture`, or to an angle step from
/// the last.
pub(crate) fn snapped(
    curves: &Reach,
    at: Point2,
    aperture: f64,
    last: Option<Point2>,
    own: &[Curve],
    (assist, kinds): (&Assist, Kinds),
) -> Option<Snap<usize>> {
    let guides = last.map(|p| assist.guides(p)).unwrap_or_default();
    let ask = Ask { cursor: at, aperture, kinds, last, grid: None, guides: &guides, tol: TOL };
    let n = curves.all.len();
    let all = curves.iter().chain(own.iter().enumerate().map(|(i, c)| (n + i, c)));
    snap::snap(&ask, all)
}

/// Resolve the same construction used by an authored call.
pub(crate) fn picked(at: Point2, curves: &Curves, hit: Option<&Snap<usize>>) -> (Point2, Ref) {
    let Some(s) = hit else { return (at, Ref::At(at)) };
    if s.on.curves().iter().any(|&&i| i >= curves.len()) {
        return (s.at, Ref::At(s.at));
    }
    let r = Ref::On(s.on.map(|&i| curves.key(i).expect("a snapped curve is the sheet's").clone()));
    match curves.resolve(&r, TOL) {
        Some(p) => (p, r),
        None => (s.at, Ref::At(s.at)),
    }
}

/// The line, polyline and smooth curve tool.
#[derive(Clone, Debug)]
pub struct Drafter {
    shape: Shape,
    live: Option<Live>,
    tangent: bool,
    touch: Touch,
}

impl Drafter {
    pub fn new(shape: Shape) -> Self {
        Self { shape, live: None, tangent: false, touch: Touch::default() }
    }

    /// The chain's own curves not yet on the sheet, as snap targets.
    fn own(&self) -> &[Curve] {
        self.live.as_ref().map_or(&[], |l| &l.curves)
    }

    /// The polyline whose next edge may be an arc that runs on from the one before.
    fn bends(&self) -> Option<&Live> {
        self.live.as_ref().filter(|l| self.shape == Shape::Polyline && !l.curves.is_empty())
    }

    /// The pick at the cursor: the target's construction when it names only the sheet's curves, else its point.
    fn pick(&self, at: Point2, cx: &Cx) -> Placed {
        let live = self.live.as_ref();
        let start = live.filter(|l| l.points.len() >= 3).map(|l| l.start);
        place(at, cx, live.map(|l| l.last), self.own(), start)
    }

    fn place(&mut self, at: Point2, cx: &mut Cx) -> Outcome {
        let Placed { at: p, of: r, .. } = self.pick(at, cx);
        let Some(live) = &mut self.live else {
            self.live = Some(Live {
                scale: cx.nib(),
                start: p,
                last: p,
                refs: vec![r],
                points: vec![p],
                curves: Vec::new(),
                made: Vec::new(),
                tangent_ends: Vec::new(),
            });
            return self.hover(at, cx);
        };
        let (start, last, n) = (live.start, live.last, live.refs.len());
        let Some(curve) = extension(live, p, self.tangent) else {
            return if cx.aim.exact { Outcome::refusal(SAME) } else { Outcome::default() };
        };
        let closing = p == start && n >= 3;
        if self.shape != Shape::Line {
            if self.tangent {
                let Ok(index) = u32::try_from(n) else { return Outcome::clear() };
                live.tangent_ends.push(index);
            }
            if closing {
                return self.end(true, cx);
            }
            if self.shape == Shape::Polyline {
                live.curves.push(curve);
            } else if let Some(path) = through(live, p, false) {
                live.curves = path.curves().to_vec();
            }
        }
        live.last = p;
        live.refs.push(r);
        live.points.push(p);
        let edits = match self.shape {
            Shape::Polyline | Shape::Smooth => Vec::new(),
            Shape::Line => {
                let Ok(path) = Path::new(last, &[Span::of(&curve)], TOL) else { return Outcome::clear() };
                let piece = add(cx, cx.style.pen, live.scale, path);
                if let Edit::Add { id, .. } = &piece {
                    live.made.push(id.clone());
                }
                vec![piece]
            }
        };
        if closing {
            self.live = None;
        }
        Outcome { edits, ..self.hover(at, cx) }
    }

    /// Ends the chain: a polyline keeps its path, built from its references (closed back to its start when asked).
    fn end(&mut self, closed: bool, cx: &mut Cx) -> Outcome {
        self.tangent = false;
        let Some(live) = self.live.take() else { return Outcome::clear() };
        if self.shape == Shape::Line {
            return Outcome::clear();
        }
        let curves = cx.active().map(|s| Curves::shown(cx.book, s, TOL)).unwrap_or_default();
        let closed = closed && live.refs.len() >= 3;
        let made = match self.shape {
            Shape::Smooth => refs::smooth(&curves, &live.refs, closed, TOL),
            _ => refs::polyline_with_arcs(&curves, &live.refs, closed, &live.tangent_ends, &[], TOL),
        };
        match made {
            Ok(path) => Outcome::commit(vec![add(cx, cx.style.pen, live.scale, path)]),
            Err(_) => Outcome::clear(),
        }
    }

    /// The last point goes, and the first with all of it.
    fn back(&mut self, cx: &mut Cx) -> Outcome {
        let Some(live) = self.live.as_mut().filter(|live| live.points.len() > 1) else { return self.abort() };
        live.back();
        if self.shape == Shape::Polyline {
            live.curves.pop();
        } else {
            live.curves = through(live, live.last, false).map(|path| path.curves().to_vec()).unwrap_or_default();
        }
        let last = live.last;
        self.hover(last, cx)
    }

    /// C: a last segment back to the chain's start, which ends it.
    fn close(&mut self, cx: &mut Cx) -> Outcome {
        let Some(live) = &mut self.live else { return Outcome::default() };
        let (start, last, n) = (live.start, live.last, live.refs.len());
        if n < 3 {
            return Outcome { refusal: Some(FEW_TO_CLOSE.into()), ..self.hover(last, cx) };
        }
        if self.shape != Shape::Line {
            if self.tangent {
                let Ok(index) = u32::try_from(n) else { return Outcome::clear() };
                live.tangent_ends.push(index);
            }
            return self.end(true, cx);
        }
        let scale = live.scale;
        self.live = None;
        let path = refs::link(last, start, None, TOL).ok().and_then(|c| Path::new(last, &[Span::of(&c)], TOL).ok());
        path.map_or_else(Outcome::clear, |path| Outcome::commit(vec![add(cx, cx.style.pen, scale, path)]))
    }

    /// The draft: the chain so far, the rubber band to the target and the target's mark.
    fn hover(&self, at: Point2, cx: &Cx) -> Outcome {
        let Placed { at: to, hit, .. } = self.pick(at, cx);
        let mut parts = Vec::new();
        if let Some(l) = &self.live {
            let path = if self.shape == Shape::Smooth {
                through(l, to, to == l.start && l.points.len() >= 3)
            } else {
                let from = if self.shape == Shape::Polyline { l.start } else { l.last };
                let spans: Vec<_> =
                    l.curves.iter().chain(extension(l, to, self.tangent).iter()).map(Span::of).collect();
                Path::new(from, &spans, TOL).ok()
            };
            if let Some(path) = path {
                let body = model::Path::new(path, l.scale);
                parts.extend(light::path(&body, cx.style.pen, model::Place::IDENTITY));
            }
        }
        if let Some(s) = &hit {
            parts.push(mark::mark(s, cx.units_per_px));
        }
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Live {
    /// Lets the last point go, with the piece that led to it.
    fn back(&mut self) {
        self.refs.pop();
        self.points.pop();
        self.made.pop();
        self.last = self.points.last().copied().unwrap_or(self.start);
        self.tangent_ends.retain(|&end| (end as usize) < self.refs.len());
    }
}

fn extension(live: &Live, to: Point2, tangent: bool) -> Option<Curve> {
    let previous = live.curves.last().filter(|_| tangent);
    refs::link(live.last, to, previous, TOL).ok()
}

/// The smooth curve through the points taken and on to `to`, or back to the start; what there is without `to` when it
/// lies on the last point.
fn through(live: &Live, to: Point2, closed: bool) -> Option<Path> {
    let mut points = live.points.clone();
    if !closed && to.distance(live.last) > TOL.mm() {
        points.push(to);
    }
    smooth(&points, closed, TOL).ok()
}

/// The edit that keeps a path as a new item on the active sheet, on the layer in hand.
pub(crate) fn add(cx: &mut Cx, pen: Pen, scale: f64, path: Path) -> Edit {
    let layer = cx.layer.clone();
    add_in(cx, Ink { pen, layer }, scale, path)
}

/// The same, in the ink of what it is made from.
pub(crate) fn add_in(cx: &mut Cx, Ink { pen, layer }: Ink, scale: f64, path: Path) -> Edit {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Edit::Add { sheet: cx.sheet.clone(), id, pen, layer, body: Body::Path(model::Path::new(path, scale)) }
}

/// The edits that keep a path as a new item: in the ink of what it is made `of`, and as high; else in the ink in hand.
pub(crate) fn add_of(cx: &mut Cx, of: Option<&Item>, scale: f64, path: Path) -> Vec<Edit> {
    let ink = of.map_or_else(|| cx.ink(), |of| cx.book.ink(of));
    let add = add_in(cx, ink, scale, path);
    let Edit::Add { id, .. } = &add else { return vec![add] };
    let level = of.zip(cx.book.sheet(cx.sheet)).and_then(|(of, sheet)| made::level(sheet, of, id));
    std::iter::once(add).chain(level).collect()
}

impl Tool for Drafter {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Settled { count: 2, .. } => self.end(false, cx),
            Event::Settled { count, .. } if count > 2 => self.end(true, cx),
            // What is drawn stays, without the line to a finger that is gone.
            Event::Cancel => {
                self.touch = Touch::default();
                self.live.as_ref().map(|l| l.last).map_or_else(Outcome::clear, |last| self.hover(last, cx))
            }
            // The second and third taps of a series end the chain; they place nothing.
            _ => self
                .touch
                .points(ev, cx.units_per_px)
                .into_iter()
                .flatten()
                .fold(Outcome::default(), |out, (at, take)| {
                    then(out, if take { self.place(at, cx) } else { self.hover(at, cx) })
                }),
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.end(false, cx)
    }

    fn backs(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.points.len() == 1 || self.shape != Shape::Line)
    }

    /// A line goes on from the last piece that is still there.
    fn follow(&mut self, cx: &mut Cx) -> Option<Draft> {
        let live = self.live.as_mut()?;
        let sheet = cx.active()?;
        let there = |id: &ItemId| sheet.item(id).is_some_and(|i| !i.meta.deleted);
        if live.made.last().is_none_or(there) {
            return None;
        }
        while live.made.last().is_some_and(|id| !there(id)) {
            live.back();
        }
        let last = live.last;
        self.hover(last, cx).draft
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act == Act::Cycle
            && let Some(last) = self.bends().map(|l| l.last)
        {
            self.tangent = !self.tangent;
            return self.hover(last, cx);
        }
        match act {
            Act::Close => self.close(cx),
            Act::Back => self.back(cx),
            _ => Outcome::default(),
        }
    }

    fn keeps(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.points.len() > 1)
    }

    fn closes(&self) -> bool {
        self.live.is_some()
    }

    fn status(&self) -> Status {
        let choice = self.bends().map(|_| [usize::from(self.tangent), 2]);
        Status { choice, ..Status::default() }
    }

    fn abort(&mut self) -> Outcome {
        self.tangent = false;
        self.live = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.live.is_some()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let talk = Talk::new(match (self.shape, self.live.is_some()) {
            (Shape::Line, false) => "Pick two points · right click finishes · C closes",
            (Shape::Line, true) => "Pick the next point, or type a length · right click finishes · C closes",
            (Shape::Smooth, false) => "Pick the points it goes through · Enter ends · the first point closes it",
            (Shape::Smooth, true) => "Pick the next point · Enter ends · the first point closes it",
            (Shape::Polyline, false) => "Pick the start, then the next vertex",
            (Shape::Polyline, true) if self.bends().is_none() => {
                "Pick the next vertex, or type a length · right click finishes"
            }
            (Shape::Polyline, true) => {
                "Pick the next vertex, or type a length · right click finishes · C closes · Tab changes segment type"
            }
        });
        let talk =
            if self.live.is_none() && self.shape != Shape::Smooth { talk.step(Step::First("Length")) } else { talk };
        let talk = if self.bends().is_some() { talk.now(&["tangent_ends"], "Tangent arc", self.tangent) } else { talk };
        if self.closes() { talk.does(&["closed"], "Close") } else { talk }
    }

    fn latching(&self) -> bool {
        false
    }

    fn pairs(&self) -> Pairs {
        Pairs::Same
    }

    fn aims(&self) -> bool {
        true
    }

    /// The tool snaps on its own; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
