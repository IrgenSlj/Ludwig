//! Dimension (docs/PLANE.md 12.3, 12.4b): Ludwig's dimensions over the sheet's exact curves.
//!
//! A call names its points and a point its line passes through, `{"a": ref, "b": ref, "line": ref}`, each a point
//! reference as a line's are ([`crate::call`]). Without `"measures"` it is straight: `"along": deg` makes it
//! linear, measured along that direction in whole degrees; without it, it is aligned with its points. With it, `a`
//! is the centre: `"radius"` and `"diameter"` measure to `b` on the curve, `"angle"` from the arm through `b`
//! counter-clockwise to the arm through `"c"`, and `"arc_length"` the arc from `b` counter-clockwise to `c`; the
//! number stands at `line`. A point made by a snap on a curve keeps that construction, so the writer moves the
//! point with its curve. A length is measured in whole millimetres where the sheet is to scale, as a drawing gives
//! it, and an angle in degrees on any sheet; `"text"` types it instead, and a length on a sheet not to scale
//! needs it.
//!
//! With `"view": id` it is read through a placed view: `a`, `b` and `c` are points of the figure the view shows, in
//! model mm, its number too, and `line` stays on the page. The hand reads through the view its first pick is in.
//!
//! The hand picks the same references with the line's snaps and builds the same arguments. A pick on an arc or a
//! circle measures its radius; Tab makes it the diameter, then an arc's length; the next pick places it. At
//! points it takes two and a third for the line: linear, horizontal or vertical as its line lies off the two
//! points; aligned after Tab; an angle after another, its vertex, a point on each arm and then its place, the
//! angle the one its place lies in. Where a length cannot be measured, the pad's number field opens on it.

use crate::CONTROLS;
use crate::fields;
use crate::look::{self, Look};
use crate::refs::{CurveRef, Curves, Ref, TOL};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Dimension, DimensionKind, ItemId, MEASURES, Measure, Number, Place};
use ludwig_book::paint;
use ludwig_math::{angle, num};
use ludwig_ops::table::shared;
use ludwig_plane::curve::Curve;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Dimensioner, Draft, Event, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

/// The command as it is offered.
pub(crate) const ENTRY: Entry = Entry::tool(&shared::DIMENSION, tool, Call::new(
                call,
                r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"b":{"on":"end","curve":{"item":"wall"},"t":1},"line":{"on":"end","curve":{"item":"beam"},"t":0},"along":0,"text":"3000"}"#,
            )).controls(CONTROLS).makes(layer::Kind::Dimension);

/// What a program writes to call `dimension`.
pub(crate) const TAKES: Takes = Takes {
    id: "dimension",
    fields: &[
        fields::VIEW,
        (
            "measures",
            r#"{"enum":["angle","radius","diameter","arc_length"],"description":"A round dimension, a its centre. Left out, it is straight."}"#,
        ),
        fields::A,
        ("b", r##"{"$ref":"#/$defs/ref","description":"The second point measured; on the curve of a round one."}"##),
        (
            "c",
            r##"{"$ref":"#/$defs/ref","description":"An angle's second arm, counter-clockwise from b's; an arc length's end, counter-clockwise from b."}"##,
        ),
        (
            "line",
            r##"{"$ref":"#/$defs/ref","description":"A point the dimension line passes through, off the points; where a round one's number stands."}"##,
        ),
        (
            "along",
            r#"{"type":"integer","description":"Measure along this direction, in whole degrees counter-clockwise from +x: a linear dimension. Left out, it is aligned with its points."}"#,
        ),
        fields::TEXT,
    ],
};

/// What a call reads and the hand's picks build.
struct Args {
    /// A round kind, its `a` the centre; `None`: straight.
    measures: Option<DimensionKind>,
    a: Ref,
    b: Ref,
    /// An angle's second arm, an arc length's end.
    c: Option<Ref>,
    at: Ref,
    /// Linear along this direction, in degrees; `None`: aligned.
    along: Option<i32>,
    /// A typed number; `None`: measured.
    text: Option<String>,
}

const APART: &str = "its points are not apart along it";

/// Dimension: `{"view": id, "measures": kind, "a": ref, "b": ref, "c": ref, "line": ref, "along": deg, "text": "..."}`.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let text = f.opt::<String>("text")?.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
        let measures = match f.opt::<String>("measures")? {
            Some(name) => Some(
                MEASURES
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, k)| *k)
                    .ok_or_else(|| Error::new("one of angle, radius, diameter, arc_length").in_field("measures"))?,
            ),
            None => None,
        };
        let (a, b, c, at) = (f.req("a")?, f.req("b")?, f.opt("c")?, f.req("line")?);
        let view = f.opt::<String>("view")?.map(ItemId);
        Ok::<_, Error>((view, Args { measures, a, b, c, at, along: f.opt("along")?, text }))
    };
    let (view, args) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let look = Look::at(cx, view.as_ref())?;
    let d = dimension(&args, &look, cx)?;
    if d.text.is_empty() {
        return Err("the sheet is not to scale, so the number cannot be measured: give it as text".into());
    }
    Ok(vec![add(cx, d).1])
}

/// The dimension `args` name on the curves of `look`, in the pen at this zoom, each point kept on the curve its snap
/// named. Its line lies on the page, whatever view it is read through.
fn dimension(args: &Args, look: &Look, cx: &Cx) -> Result<Dimension, String> {
    let (a, b) = (look.point(&args.a, "a")?, look.point(&args.b, "b")?);
    let at = look.stands(&args.at, "line", cx)?;
    let c = args.c.as_ref().map(|r| look.point(r, "c")).transpose()?;
    let kind = match (args.measures, args.along) {
        (Some(_), Some(_)) => return Err("along is for a straight dimension only".into()),
        (Some(kind), None) => kind,
        (None, along) => along.map_or(DimensionKind::Aligned, |deg| DimensionKind::Linear(unsigned(deg))),
    };
    if kind.three() != c.is_some() {
        let why = if kind.three() { "an angle and an arc length need c" } else { "c is for an angle or an arc length" };
        return Err(why.into());
    }
    let mut d = Dimensioner::laid(kind, a, b, c, Number::Plain, cx);
    let apart = match d.measure() {
        Measure::Length(l) | Measure::Height(l) => l > TOL.mm(),
        Measure::Angle(t) => t > 0.0,
    };
    if !apart {
        return Err(APART.into());
    }
    look.read(&mut d);
    d.at = Some(at);
    *d.on = [kept(&args.a), kept(&args.b), args.c.as_ref().and_then(kept)];
    if let Some(text) = &args.text {
        d.text.clone_from(text);
        d.number = Number::Typed;
    }
    Ok(d)
}

/// The construction a point keeps: a snap's on the sheet's curves; a value or a guide keeps none.
pub(crate) fn kept(r: &Ref) -> Option<On<CurveRef>> {
    match r {
        Ref::On(on) if !on.curves().is_empty() => Some(on.clone()),
        _ => None,
    }
}

/// The edit that keeps a dimension as a new item on the active sheet, in the pen, and its id.
pub(crate) fn add(cx: &mut Cx, d: Dimension) -> (ItemId, Edit) {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let edit = Edit::Add {
        sheet: cx.sheet.clone(),
        id: id.clone(),
        pen: cx.style.pen,
        layer: cx.layer.clone(),
        body: Body::Dimension(d),
    };
    (id, edit)
}

/// A linear dimension's direction by where its line lies: horizontal (0°) when `at` lies further above or below
/// the points than beside them, vertical (90°) when further beside; between them, as the points lie widest.
/// The direction `deg` degrees from +x, a zero in it unsigned: a quarter turn leaves a −0 that the file would keep.
fn unsigned(deg: i32) -> Vec2 {
    let v = angle::degree(deg).vec();
    Vec2::new(v.x + 0.0, v.y + 0.0)
}

fn level(a: Point2, b: Point2, at: Point2) -> i32 {
    let off = |v: f64, p: f64, q: f64| (v - p.max(q)).max(p.min(q) - v).max(0.0);
    let (dx, dy) = (off(at.x, a.x, b.x), off(at.y, a.y, b.y));
    let wide = (b.x - a.x).abs() >= (b.y - a.y).abs();
    if (dx.max(dy) <= 0.0 && wide) || dy > dx { 0 } else { 90 }
}

/// The counter-clockwise turn about `o` from `p` to `q`, in `[0, 2π)`.
fn turn(o: Point2, p: Point2, q: Point2) -> f64 {
    let (u, v) = (p - o, q - o);
    num::normalize_angle(num::atan2(u.cross(v), u.dot(v)))
}

/// The arc or circle a pick on its body names, and whether it is an arc.
fn round(curves: &Curves, hit: Option<&Snap<usize>>) -> Option<(CurveRef, bool)> {
    let On::Nearest { curve, .. } = hit?.on else { return None };
    let key = curves.key(curve)?;
    match curves.curve(key)? {
        Curve::Arc(_) => Some((key.clone(), true)),
        Curve::Circle(_) => Some((key.clone(), false)),
        Curve::Seg(_) | Curve::Free(_) => None,
    }
}

/// What Tab steps through on an arc or a circle; a circle has no arc length.
const ROUND: [DimensionKind; 3] = [DimensionKind::Radius, DimensionKind::Diameter, DimensionKind::ArcLength];
/// At points: linear, aligned, an angle.
const ANGLE: usize = 2;

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Dimensioning::default())
}

/// The picks: an arc or a circle and its place; or points and the line's.
#[derive(Clone, Debug, Default)]
struct Dimensioning {
    /// The view the first pick was made in; `None` on the sheet's own curves.
    view: Option<ItemId>,
    /// The points picked, on the page, each with the reference it came from on the curves of that view.
    picks: Vec<(Point2, Ref)>,
    /// The arc or circle picked first, and whether it is an arc.
    round: Option<(CurveRef, bool)>,
    /// Tab's choices, kept for the next dimension: at points linear, aligned or an angle (0 to 2); on a curve its
    /// radius, its diameter or an arc's length.
    points: usize,
    curve: usize,
    cursor: Option<Point2>,
    /// The pad's number field, open on a dimension laid where its length cannot be measured.
    typing: Dimensioner,
}

impl Dimensioning {
    /// The points picked before the pick that places it.
    fn needs(&self) -> usize {
        if self.points == ANGLE { 3 } else { 2 }
    }

    /// The arguments the picks and one more build.
    fn args(&self, at: (Point2, Ref), look: &Look) -> Option<Args> {
        let curves = &look.curves;
        let base = |measures, a: &Ref, b: &Ref, c: Option<&Ref>| Args {
            measures,
            a: a.clone(),
            b: b.clone(),
            c: c.cloned(),
            at: at.1.clone(),
            along: None,
            text: None,
        };
        if let Some((curve, _)) = &self.round {
            let kind = ROUND[self.curve];
            let on = |on: On<CurveRef>| Ref::On(on);
            let centre = on(On::Centre { curve: curve.clone() });
            if kind == DimensionKind::ArcLength {
                let Curve::Arc(arc) = curves.curve(curve)? else { return None };
                let ends = [0.0, 1.0].map(|t| on(On::End { curve: curve.clone(), t }));
                // Counter-clockwise from `b` to `c`.
                let [b, c] = if arc.ccw() { ends } else { [ends[1].clone(), ends[0].clone()] };
                return Some(base(Some(kind), &centre, &b, Some(&c)));
            }
            let (t, _) = curves.curve(curve)?.nearest(look.there(at.0))?;
            return Some(base(Some(kind), &centre, &on(On::Nearest { curve: curve.clone(), t }), None));
        }
        match self.picks.as_slice() {
            [(pa, a), (pb, b), (pc, c)] => {
                // The angle the place lies in: from `b`'s arm to `c`'s, or the other way round.
                let (b, c) = if turn(*pa, *pb, at.0) <= turn(*pa, *pb, *pc) { (b, c) } else { (c, b) };
                Some(base(Some(DimensionKind::Angular), a, b, Some(c)))
            }
            [(pa, a), (pb, b)] if self.points != ANGLE => {
                let along = (self.points == 0).then(|| level(*pa, *pb, at.0));
                Some(Args { along, ..base(None, a, b, None) })
            }
            _ => None,
        }
    }

    /// Whether the next pick places the dimension: its line then, on the page itself.
    fn placing(&self) -> bool {
        self.round.is_some() || self.picks.len() == self.needs()
    }

    /// The curves a pick at `p` is made on and its target there: any at first, then those of the first pick's view,
    /// and the sheet's own for the line. An error where the pointer is on other curves than the first pick's.
    fn aim(&self, p: Point2, cx: &mut Cx) -> Result<(Look, Option<Snap<usize>>), &'static str> {
        let last = self.picks.last().map(|x| x.0);
        if self.placing() {
            let own = Look::own(cx);
            let hit = own.target(p, cx, last);
            return Ok((own, hit));
        }
        if self.picks.is_empty() {
            return Ok(look::find(p, cx, last));
        }
        look::again(p, self.view.as_ref(), cx, last)
    }

    fn pick(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        let (look, hit) = match self.aim(p, cx) {
            Ok(aim) => aim,
            Err(message) => return Outcome::refusal(message),
        };
        let next = look.taken(p, hit.as_ref());
        if self.picks.is_empty() && self.round.is_none() {
            self.view = look.seen.as_ref().map(|s| s.id.clone());
            self.round = round(&look.curves, hit.as_ref());
            if let Some((_, arc)) = self.round {
                self.curve = if arc { self.curve } else { self.curve.min(1) };
                return self.hover(p, cx);
            }
        }
        if self.round.is_none() && self.picks.len() < self.needs() {
            if self.picks.iter().any(|(q, _)| q.distance(next.0) <= TOL.mm()) {
                return Outcome::refusal(APART);
            }
            self.picks.push(next);
            return self.hover(p, cx);
        }
        let look = match Look::at(cx, self.view.as_ref()) {
            Ok(look) => look,
            Err(message) => return Outcome::refusal(message),
        };
        let Some(Ok(d)) = self.args(next, &look).map(|args| dimension(&args, &look, cx)) else {
            return Outcome::refusal(APART);
        };
        self.reset();
        let pen = cx.style.pen;
        let (id, edit) = add(cx, d.clone());
        let shown = if d.text.is_empty() { self.typing.open(id, d, pen) } else { Outcome::clear() };
        Outcome { edits: vec![edit], ..shown }
    }

    /// The draft: the dimension as the next pick would lay it, and the target's mark.
    fn hover(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        self.cursor = Some(p);
        let Ok((aimed, hit)) = self.aim(p, cx) else { return Outcome::clear() };
        let next = aimed.taken(p, hit.as_ref());
        let pen = cx.style.pen;
        let laid = match self.picks.as_slice() {
            _ if self.placing() => Look::at(cx, self.view.as_ref())
                .ok()
                .and_then(|look| self.args(next, &look).and_then(|args| dimension(&args, &look, cx).ok())),
            // An angle's second arm, to the cursor, on the side its arms are nearer.
            [(a, _), (b, _)] if turn(*a, *b, next.0) > 0.0 => {
                let (b, c) = if turn(*a, *b, next.0) <= std::f64::consts::PI { (*b, next.0) } else { (next.0, *b) };
                Some(Dimensioner::laid(DimensionKind::Angular, *a, b, Some(c), Number::Plain, cx))
            }
            [(a, _)] if self.points != ANGLE && a.distance(next.0) > TOL.mm() => {
                let mut d = Dimensioner::laid(DimensionKind::Aligned, *a, next.0, None, Number::Plain, cx);
                aimed.read(&mut d);
                Some(d)
            }
            _ => None,
        };
        let mut parts = laid.map(|d| paint::dimension(&d, pen, &Place::IDENTITY)).unwrap_or_default();
        parts.extend(hit.as_ref().map(|s| aimed.mark(s, cx)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }

    fn reset(&mut self) {
        self.picks.clear();
        self.round = None;
        self.view = None;
    }

    /// Tab: the next kind, on the curve picked or at points.
    fn cycle(&mut self) {
        match self.round {
            Some((_, arc)) => self.curve = (self.curve + 1) % if arc { 3 } else { 2 },
            None => {
                self.points = (self.points + 1) % 3;
                self.picks.truncate(self.needs());
            }
        }
    }
}

impl Tool for Dimensioning {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        if self.typing.busy() {
            // A press elsewhere keeps the number typed; its release picks.
            return match ev {
                Event::Begin { .. } => self.typing.finish(cx),
                _ => Outcome::default(),
            };
        }
        match *ev {
            Event::End { p, .. } => self.pick(p.at, cx),
            Event::Move { p } | Event::Hover { p } => self.hover(p.at, cx),
            Event::Cancel => self.abort(),
            _ => Outcome::default(),
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.reset();
        self.typing.finish(cx)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if self.typing.busy() {
            return self.typing.act(act, cx);
        }
        if !matches!(act, Act::Cycle) {
            return Outcome::default();
        }
        self.cycle();
        self.cursor.map_or_else(Outcome::default, |p| self.hover(p, cx))
    }

    fn status(&self) -> Status {
        if self.typing.busy() {
            return self.typing.status();
        }
        let choice = match self.round {
            Some((_, arc)) => Some([self.curve, if arc { 3 } else { 2 }]),
            None => (!self.picks.is_empty()).then_some([self.points, 3]),
        };
        Status { choice, ..Status::default() }
    }

    fn abort(&mut self) -> Outcome {
        self.reset();
        self.typing.abort()
    }

    fn busy(&self) -> bool {
        !self.picks.is_empty() || self.round.is_some() || self.typing.busy()
    }

    fn talk(&self, at: &Where) -> Talk {
        if self.typing.busy() {
            return self.typing.talk(at);
        }
        let fields = &["measures"];
        let ways: &[&str] = &["Radius", "Diameter", "Arc length"];
        match self.round {
            Some((_, arc)) => {
                let ways = if arc { ways } else { &ways[..2] };
                Talk::new("Pick where the number stands").way(fields, "Kind", self.curve, ways)
            }
            None => {
                let wants = match self.points {
                    ANGLE => "Pick the corner, a point on each side, then where the number stands",
                    _ => "Pick two points, or a circle or an arc, then where the number stands",
                };
                Talk::new(wants).way(fields, "Kind", self.points, &["Level or upright", "Along the points", "Angle"])
            }
        }
    }

    fn latching(&self) -> bool {
        false
    }

    /// The tool snaps on its own; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
