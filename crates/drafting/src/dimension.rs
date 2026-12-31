//! Dimension: Ludwig's dimensions over the sheet's exact curves.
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
//! circle measures its radius; Tab makes it the diameter, then an arc's length; the next pick places it. A pick on
//! the body of a line and one on open ground measure all of the line, a second on a curve is a second point. At
//! points it takes two and a third for the line: linear, horizontal or vertical as its line lies off the two
//! points; aligned after Tab; an angle after another, its vertex, a point on each arm and then its place, the
//! angle the one its place lies in. Where a length cannot be measured, the pad's number field opens on it.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::look::{self, Look};
use crate::refs::{CurveRef, Curves, Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand};
use crate::there;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Dimension, DimensionKind, ItemId, MEASURES, Measure, Number, Place};
use ludwig_book::paint;
use ludwig_math::{angle, num};
use ludwig_ops::table::shared;
use ludwig_plane::curve::Curve;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Dimensioner, Draft, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const COMMAND: Command = Command::new("A dimension: length, radius, diameter, angle or chain.", Entry::tool(&shared::DIMENSION, tool, Call::new(
                call,
                r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"b":{"on":"end","curve":{"item":"wall"},"t":1},"line":{"on":"end","curve":{"item":"beam"},"t":0},"along":0,"text":"3000"}"#,
            )).controls(CONTROLS).makes(layer::Kind::Dimension), &[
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
        fields::ITEM,
    ]);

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

/// What only a new dimension is given.
const NEW: [&str; 7] = ["view", "measures", "a", "b", "c", "line", "along"];

/// `{"item": id, "text": "..."}`: that dimension says something else. A new
/// dimension: `{"view": id, "measures": kind, "a": ref, "b": ref, "c": ref, "line": ref, "along": deg, "text": "..."}`.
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
        let (a, b, c, at) = (f.req("a")?, f.req("b")?, f.opt("c")?, f.opt("line")?);
        let at = at.ok_or_else(|| Error::new("a point that the dimension's line passes through").in_field("line"))?;
        let view = f.opt::<String>("view")?.map(ItemId);
        Ok::<_, Error>((view, Args { measures, a, b, c, at, along: f.opt("along")?, text }))
    };
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    if let Some(item) = there::item(&fields, &NEW, cx)? {
        let text: Option<String> = fields.opt("text").map_err(|e| e.to_string())?;
        let text = text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()).ok_or("say its new `text`")?;
        let (Body::Dimension(_), id) = (&item.body, ItemId(item.meta.id.clone())) else {
            return Err(format!("`{}` is no dimension", item.meta.id));
        };
        return Ok(vec![Edit::Retext { sheet: cx.sheet.clone(), id, text, extent: Vec2::ZERO }]);
    }
    let (view, args) = read(fields).map_err(|e| e.to_string())?;
    let look = Look::at(cx, view.as_ref())?;
    let d = dimension(&args, &look, cx)?;
    cx.aim.saw(None, d.a);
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

/// The circle or arc that a pick is on at a place with a name, a quarter of the one or the middle of the other: a hand that
/// means the curve clicks there too.
fn around(curves: &Curves, hit: Option<&Snap<usize>>) -> Option<(CurveRef, bool)> {
    let (On::Quadrant { curve, .. } | On::Middle { curve }) = hit?.on else { return None };
    let key = curves.key(curve)?;
    match curves.curve(key)? {
        Curve::Arc(_) => Some((key.clone(), true)),
        Curve::Circle(_) => Some((key.clone(), false)),
        Curve::Seg(_) | Curve::Free(_) => None,
    }
}

/// The straight line whose body a pick is on, its middle too: a hand that means the line clicks there.
fn straight(curves: &Curves, hit: Option<&Snap<usize>>) -> Option<CurveRef> {
    let (On::Nearest { curve, .. } | On::Middle { curve }) = hit?.on else { return None };
    let key = curves.key(curve)?;
    matches!(curves.curve(key)?, Curve::Seg(_)).then(|| key.clone())
}

/// What Tab steps through on an arc or a circle; a circle has no arc length.
const ROUND: [DimensionKind; 3] = [DimensionKind::Radius, DimensionKind::Diameter, DimensionKind::ArcLength];
/// At points: linear, aligned, an angle.
const ANGLE: usize = 2;

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Dimensioning::default())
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
    /// The line whose body the first point is on: a next pick on open ground places the dimension of all of it.
    line: Option<CurveRef>,
    /// The same for the circle or arc that the first point is a named place of.
    around: Option<(CurveRef, bool)>,
    /// Tab's choices, kept for the next dimension: at points linear, aligned or an angle (0 to 2); on a curve its
    /// radius, its diameter or an arc's length.
    points: usize,
    curve: usize,
    /// The pad's number field, open on a dimension laid where its length cannot be measured.
    typing: Dimensioner,
}

impl Dimensioning {
    /// The points picked before the pick that places it.
    fn needs(&self) -> usize {
        if self.points == ANGLE { 3 } else { 2 }
    }

    /// The circle or arc that the next pick on open ground dimensions.
    fn curved(&self) -> Option<&(CurveRef, bool)> {
        let around = || self.around.as_ref().filter(|_| self.picks.len() == 1 && self.points != ANGLE);
        self.round.as_ref().or_else(around)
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
        if let Some((curve, _)) = self.curved() {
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
        let straight = |(pa, a): (Point2, &Ref), (pb, b): (Point2, &Ref)| {
            let along = (self.points == 0).then(|| level(pa, pb, at.0));
            Args { along, ..base(None, a, b, None) }
        };
        if let (Some(curve), [_]) = (&self.line, self.picks.as_slice()) {
            let [a, b] = [0.0, 1.0].map(|t| Ref::On(On::End { curve: curve.clone(), t }));
            return Some(straight((look.point(&a, "a").ok()?, &a), (look.point(&b, "b").ok()?, &b)));
        }
        match self.picks.as_slice() {
            [(pa, a), (pb, b), (pc, c)] => {
                // The angle the place lies in: from `b`'s arm to `c`'s, or the other way round.
                let (b, c) = if turn(*pa, *pb, at.0) <= turn(*pa, *pb, *pc) { (b, c) } else { (c, b) };
                Some(base(Some(DimensionKind::Angular), a, b, Some(c)))
            }
            [(pa, a), (pb, b)] if self.points != ANGLE => Some(straight((*pa, a), (*pb, b))),
            _ => None,
        }
    }

    /// Whether the next pick places the dimension: its line then, on the page itself.
    fn placing(&self) -> bool {
        self.round.is_some() || self.picks.len() == self.needs()
    }

    /// The curves a pick at `p` is made on and its target there, and whether it places the dimension: any curves at
    /// first, then those of the first pick's view, and the sheet's own for the line. An error where the pointer is on
    /// other curves than the first pick's.
    fn aim(&self, p: Point2, cx: &mut Cx) -> Result<(Look, Option<Snap<usize>>, bool), &'static str> {
        let last = self.picks.last().map(|x| x.0);
        if !self.placing() {
            if self.picks.is_empty() {
                let (look, hit) = look::find(p, cx, last);
                return Ok((look, hit, false));
            }
            let second = look::again(p, self.view.as_ref(), cx, last);
            // After a line's body or a quarter of a circle, a pick on nothing of its curves is the place; a typed one is a point.
            let on = |hit: &Option<Snap<usize>>| hit.as_ref().is_some_and(|s| !s.on.curves().is_empty());
            let whole = self.line.is_some() || self.around.is_some();
            let point = !whole || self.points == ANGLE || self.picks.len() > 1 || cx.aim.exact;
            if point || second.as_ref().is_ok_and(|(_, hit)| on(hit)) {
                return second.map(|(look, hit)| (look, hit, false));
            }
        }
        let own = Look::own(cx);
        // Nothing leads on from the place where a line's body was picked.
        let hit = own.target(p, cx, last.filter(|_| self.placing()));
        Ok((own, hit, true))
    }

    fn pick(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        let (look, hit, placing) = match self.aim(p, cx) {
            Ok(aim) => aim,
            Err(message) => return Outcome::refusal(message),
        };
        let next = look.taken(p, hit.as_ref());
        if self.picks.is_empty() && self.round.is_none() {
            self.view = look.seen.as_ref().map(|s| s.id.clone());
            self.round = round(&look.curves, hit.as_ref());
            if let Some((_, arc)) = self.round {
                self.curve = if arc { self.curve } else { self.curve.min(1) };
                return self.show(p, cx);
            }
            self.line = straight(&look.curves, hit.as_ref());
            self.around = around(&look.curves, hit.as_ref());
            if let Some((_, false)) = self.around {
                self.curve = self.curve.min(1);
            }
        }
        if !placing {
            if self.picks.iter().any(|(q, _)| q.distance(next.0) <= TOL.mm()) {
                return Outcome::refusal(APART);
            }
            self.picks.push(next);
            return self.show(p, cx);
        }
        let look = match Look::at(cx, self.view.as_ref()) {
            Ok(look) => look,
            Err(message) => return Outcome::refusal(message),
        };
        let Some(Ok(d)) = self.args(next, &look).map(|args| dimension(&args, &look, cx)) else {
            return Outcome::refusal(APART);
        };
        self.forget();
        let pen = cx.style.pen;
        let (id, edit) = add(cx, d.clone());
        let shown = if d.text.is_empty() { self.typing.open(id, d, pen) } else { Outcome::clear() };
        Outcome { edits: vec![edit], ..shown }
    }

    /// The draft: the dimension as the next pick would lay it, and the target's mark.
    fn show(&self, p: Point2, cx: &mut Cx) -> Outcome {
        let Ok((aimed, hit, placing)) = self.aim(p, cx) else { return Outcome::clear() };
        let next = aimed.taken(p, hit.as_ref());
        let pen = cx.style.pen;
        let laid = match self.picks.as_slice() {
            _ if placing => Look::at(cx, self.view.as_ref())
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

    /// Tab: the next kind, on the curve picked or at points.
    fn cycle(&mut self) {
        match self.curved() {
            Some((_, arc)) => self.curve = (self.curve + 1) % if *arc { 3 } else { 2 },
            None => {
                self.points = (self.points + 1) % 3;
                self.picks.truncate(self.needs());
            }
        }
    }
}

impl Steps for Dimensioning {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take { self.pick(at, cx) } else { self.show(at, cx) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Cycle = act else { return Heard::Not };
        self.cycle();
        Heard::Again
    }

    fn field(&mut self) -> Option<&mut Dimensioner> {
        Some(&mut self.typing)
    }

    fn written(&self) -> Option<&Dimensioner> {
        Some(&self.typing)
    }

    fn back(&mut self) {
        self.round = None;
        self.picks.pop();
        self.line = self.line.take().filter(|_| !self.picks.is_empty());
        self.around = self.around.take().filter(|_| !self.picks.is_empty());
    }

    fn forget(&mut self) {
        self.picks.clear();
        self.round = None;
        self.line = None;
        self.around = None;
        self.view = None;
    }

    fn begun(&self) -> bool {
        !self.picks.is_empty() || self.round.is_some()
    }

    fn status(&self) -> Status {
        let choice = match self.curved() {
            Some((_, arc)) => Some([self.curve, if *arc { 3 } else { 2 }]),
            None => (!self.picks.is_empty()).then_some([self.points, 3]),
        };
        Status { choice, ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let fields = &["measures"];
        let ways: &[&str] = &["Radius", "Diameter", "Arc length"];
        match self.curved() {
            Some((_, arc)) => {
                let ways = if *arc { ways } else { &ways[..2] };
                let or = if self.round.is_none() { ", or a second point" } else { "" };
                Talk::new(format!("Pick where the number stands{or}")).way(fields, "Kind", self.curve, ways)
            }
            None => {
                let wants = match (self.points, self.picks.len()) {
                    (_, n) if n > 0 && n == self.needs() => "Pick where the number stands · Esc cancels",
                    (ANGLE, n) if n > 0 => "Pick a point on each side, then where the number stands · Esc cancels",
                    (_, 1) if self.line.is_some() => {
                        "Pick the second point, or beside the line where its number stands · Esc cancels"
                    }
                    (_, 1) => "Pick the second point · Esc cancels",
                    (ANGLE, _) => "Pick the corner, a point on each side, then where the number stands",
                    _ => "Pick two points, or a line, a circle or an arc, then where the number stands",
                };
                Talk::new(wants).way(fields, "Kind", self.points, &["Level or upright", "Along the points", "Angle"])
            }
        }
    }
}
