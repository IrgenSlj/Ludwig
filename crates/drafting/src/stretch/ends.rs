//! One end of solids pulled in 3D: a place near the end that goes, then where to. By call `parts` and two `positions`.

use crate::refs::TOL;
use crate::solids::change::Which;
use crate::solids::{self, Taken, pull};
use crate::steps::{Found, Heard, Steps, Takes};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::Fields;
use ludwig_book::model::{ItemId, Part, PartId};
use ludwig_book::places::PlaceId;
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, InSpace, Outcome, Status};
use ludwig_sketchbook::{Dir2, Point2, Point3};

/// `{"parts": ids or names, "place": the number of one place of one solid, "positions": [from, to], "alone": bool}`.
pub(super) fn call(f: &Fields, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if f.get("copy").is_ok_and(|copy| copy.is_some()) {
        return Err("stretch makes no copy: `copy` the solid first, then stretch that".into());
    }
    let why = |e: ludwig_book::json::Error| e.to_string();
    let parts = solids::named(cx, &f.req::<Vec<String>>("parts").map_err(why)?)?;
    let place = solids::placed(f, &parts)?;
    let which = match f.or("alone", false).map_err(why)? {
        true if place.is_none() => return Err("`alone` is of one place: give its number in `place`".into()),
        true => Which::Alone,
        false => Which::Linked,
    };
    let points: Vec<[f64; 3]> = f.req("positions").map_err(why)?;
    let [from, to] = points[..] else { return Err("positions: from where to where, two of them".into()) };
    let ends = [from, to].map(|[x, y, z]| Point3::new(x, y, z));
    let (_, Frame::Plane { u, v, .. }) = crate::extrude::figure(cx)? else { return Err("choose a figure".into()) };
    let by = ends[1] - ends[0];
    let high = by.dot(u.cross(v));
    if high.abs() > TOL.mm() && (by - u.cross(v) * high).length() > TOL.mm() {
        return Err("positions: go along the figure in hand or square to it, one after the other for both".into());
    }
    let taken: Vec<Taken> = parts.into_iter().map(|p| (p, place)).collect();
    pull::pulled(cx, &taken, ends, which).map_err(|fault| fault.words())
}

/// The solids, and the place near one end of them that was picked, with how high over the figure it is.
#[derive(Default)]
pub(super) struct Ends {
    parts: Vec<(PartId, Option<PlaceId>)>,
    items: Vec<ItemId>,
    from: Option<(Point2, f64)>,
    /// Where the pointer is, by which a length that is typed goes.
    over: Option<(Point2, f64)>,
    alone: bool,
}

impl Ends {
    /// These steps, with the solid picked that takes the place of a window on the drawing.
    pub fn with(part: &Part, place: Option<PlaceId>, cx: &Cx) -> Heard {
        let mut steps = Self::default();
        let out = steps.pick(part, place, cx);
        Heard::Instead(Box::new(steps), out)
    }

    /// These steps with all of these in hand, as they were picked before it.
    pub fn all(parts: &[(PartId, Option<PlaceId>)], cx: &Cx) -> Heard {
        let mut steps = Self::default();
        for (id, place) in parts {
            if let Some(part) = cx.book.part(id).filter(|p| !p.meta.deleted) {
                steps.items = solids::pick(&mut steps.parts, part, *place, cx.book);
            }
        }
        let space = steps.space(None, cx);
        Heard::Instead(Box::new(steps), Outcome::clear().in_space(space))
    }

    fn pick(&mut self, part: &Part, place: Option<PlaceId>, cx: &Cx) -> Outcome {
        self.items = solids::pick(&mut self.parts, part, place, cx.book);
        Outcome::clear().in_space(self.space(None, cx))
    }

    fn which(&self) -> Which {
        if self.alone && self.one() { Which::Alone } else { Which::Linked }
    }

    /// Whether a place is in hand of a solid that stands in others too.
    fn one(&self) -> bool {
        self.parts.iter().any(|(_, place)| place.is_some())
    }

    /// The solids as they are then, and where they stand.
    fn space(&self, ends: Option<[Point3; 2]>, cx: &Cx) -> InSpace {
        let taken = solids::picked(&self.parts, cx.book);
        let Some(ends) = ends else { return InSpace::default() };
        InSpace {
            edges: pull::edges(cx, &taken, ends, self.which()).unwrap_or_default(),
            was: taken.iter().flat_map(|p| solids::edges(cx, *p, None)).collect(),
            run: Some(ends),
            measured: true,
            ..InSpace::default()
        }
    }

    fn pulled(&mut self, to: (Point2, f64), cx: &mut Cx) -> Outcome {
        let ends = self.from.and_then(|from| solids::line(cx, [from, to]));
        let Some(ends) = ends else { return Outcome::clear() };
        let which = self.which();
        match pull::pulled(cx, &solids::picked(&self.parts, cx.book), ends, which) {
            Ok(edits) => Outcome::done(edits),
            Err(fault) => Outcome::refusal(fault.short()).in_space(self.space(None, cx)),
        }
    }

    /// So far from the first place, the way the pointer is: along the figure or up, whichever is more.
    fn along(&self, length: f64) -> Option<(Point2, f64)> {
        let ((from, low), (to, high)) = (self.from?, self.over?);
        let (by, up) = (to - from, high - low);
        if up.abs() > by.length() {
            return Some((from, low + length.copysign(length * up)));
        }
        Some((from + Dir2::new(by)? * length, low))
    }
}

impl Steps for Ends {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.from.map(|(at, _)| at))
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let here = (at, cx.high.unwrap_or(0.0));
        let Some(from) = self.from else {
            if take && !self.parts.is_empty() {
                self.from = Some(here);
            }
            return Outcome::clear().in_space(self.space(None, cx));
        };
        self.over = Some(here);
        if take {
            return self.pulled(here, cx);
        }
        Outcome::clear().in_space(self.space(solids::line(cx, [from, here]), cx))
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Part(id, place) => match cx.book.part(id).filter(|p| !p.meta.deleted) {
                Some(part) => Heard::Done(self.pick(part, *place, cx)),
                None => Heard::Not,
            },
            Act::Close if self.one() => {
                self.alone = !self.alone;
                Heard::Again
            }
            Act::Measure(length) => match self.along(*length) {
                Some(to) => Heard::Done(self.pulled(to, cx)),
                None => Heard::Not,
            },
            _ => Heard::Not,
        }
    }

    fn forget(&mut self) {
        (self.from, self.over) = (None, None);
    }

    fn begun(&self) -> bool {
        self.from.is_some()
    }

    fn pressed(&self) -> bool {
        true
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.parts.len(), ..Status::default() }
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        Some(self.parts.clone())
    }

    /// The first place says which end goes, so without it there is nothing to go so far.
    fn locks(&self) -> bool {
        self.begun()
    }

    fn closes(&self) -> bool {
        self.one()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.from {
            None => "Pick a place near the end that goes",
            Some(_) => "Pick where to \u{b7} or type a length",
        };
        let step = if self.from.is_some() { Step::Own("Length") } else { Step::default() };
        if !self.one() {
            return Talk::new(wants).step(step);
        }
        let says = if self.alone { "C changes all of them" } else { "C changes only this one" };
        Talk::new(format!("{wants} \u{b7} {says}")).step(step).does(&["alone"], "Only this one")
    }
}
