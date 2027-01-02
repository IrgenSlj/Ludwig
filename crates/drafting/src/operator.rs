//! Two-point motions on the active selection.

use crate::Command;
use crate::away::{self, Go, Gone};
use crate::grid::slide;
use crate::refs::TOL;
use crate::selection::{self, carry_row};
use crate::sizes::{By, Carry, Sizes, Way};
use crate::solids::change::Which;
use crate::solids::scale;
use crate::solids::window::{self, follow};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand};
use crate::transform::{MOST, Operation, rotation};
use crate::{call, fields, solids};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Item, ItemId, Part, PartId, SheetId};
use ludwig_book::places::PlaceId;
use ludwig_book::scale::{length, whole_mm};
use ludwig_book::{Point3, Vec3};
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Away, Cx, Draft, InSpace, Outcome, PlanePick, Status, Tool, by_sheet, polar};
use ludwig_sketchbook::{Dir2, Point2, Vec2};

pub(crate) const MOVE_COMMAND: Command = Command::new(
    "Moves items or solids by a vector.",
    Entry::tool(
        &ludwig::MOVE,
        move_tool,
        Call::new(call::move_items, r#"{"items":["wall"],"base":[0,0],"target":[1000,0]}"#).taking(follow),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::TARGET, fields::RISE],
);

pub(crate) const COPY_COMMAND: Command = Command::new(
    "Copies items or solids by a vector.",
    Entry::tool(
        &ludwig::COPY,
        copy_tool,
        Call::new(call::copy_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::TARGET, fields::RISE, COPIES],
);

/// Of a longer row so many show on their way: they say enough.
const SHOWN: u32 = 100;
/// With more solids than this in hand no dashes show where they stood: they would hide the building.
const DASHED: usize = 60;
const COPIES: Field = (
    "copies",
    r#"{"type":"integer","minimum":1,"maximum":1000,"description":"So many in a row, each as far on from the one before."}"#,
);
const KEEP: Field = ("copy", r#"{"type":"boolean","description":"Keep the originals."}"#);

pub(crate) const ROTATE_COMMAND: Command = Command::new(
    "Turns items or solids about a point, or an axis in space.",
    Entry::tool(
        &ludwig::ROTATE,
        rotate_tool,
        Call::new(call::rotate_items, r#"{"items":["wall"],"base":[0,0],"degrees":90}"#),
    ),
    &[
        fields::ITEMS,
        fields::PARTS,
        fields::PLACE,
        fields::BASE,
        fields::DEGREES,
        KEEP,
        (
            "axis_points",
            r#"{"type":"array","minItems":2,"maxItems":2,"items":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}},"description":"Two world points in mm instead of base. A positive angle turns a solid about this directed axis by the right hand."}"#,
        ),
    ],
);

pub(crate) const MIRROR_COMMAND: Command = Command::new(
    "Mirrors items or solids; a solid's copy stays linked.",
    Entry::tool(
        &ludwig::MIRROR,
        mirror_tool,
        Call::new(call::mirror_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::TARGET, KEEP],
);

pub(crate) const SCALE_COMMAND: Command = Command::new(
    "Scales items or solids, all ways or along an axis.",
    Entry::tool(
        &ludwig::SCALE,
        scale_tool,
        Call::new(call::scale_items, r#"{"items":["wall"],"base":[0,0],"factor":2}"#),
    ),
    &[
        fields::ITEMS,
        fields::PARTS,
        fields::PLACE,
        fields::BASE,
        (
            "factor",
            r#"{"anyOf":[{"type":"number"},{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":3}],"description":"How many times the size: one number, or one for each axis of the figure, [x,y] or for solids [x,y,z], where 1 keeps that size."}"#,
        ),
        fields::ALONE,
        KEEP,
    ],
);

pub(crate) const ALIGN_COMMAND: Command = Command::new(
    "Moves and turns items or solids, points onto points.",
    Entry::tool(
        &ludwig::ALIGN,
        align_tool,
        Call::new(call::align_items, r#"{"items":["wall"],"points":[[0,0],[100,0]],"onto":[[0,50],[0,150]]}"#),
    ),
    &[
        fields::ITEMS,
        fields::PARTS,
        fields::PLACE,
        (
            "points",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Two points of the items: the first goes onto the first of onto, the second sets the turn."}"##,
        ),
        ("onto", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2}"##),
        (
            "fit",
            r#"{"type":"boolean","description":"Scale too, so that the second point lands on the second of onto."}"#,
        ),
    ],
);

const NOTHING: &str = "that changes nothing";

struct Transform {
    op: Operation,
    /// The lines that go, and no line that one of the solids is drawn by.
    items: Vec<ItemId>,
    /// Those on other drawings that go with them.
    away: Vec<Away>,
    /// The solids that go with them. Of one that stands in several places, one that was picked goes alone.
    parts: Vec<(PartId, Option<PlaceId>)>,
    /// The lines of those solids that were picked too: Tab has the lines go in place of the solids.
    under: Vec<ItemId>,
    /// What is taken by hand in the model can also turn about a picked line.
    model: bool,
    axis: Option<Vec<Point3>>,
    base: Option<Point2>,
    /// How high over the figure that is, where it was taken in 3D.
    low: Option<f64>,
    /// Rotate and Scale: the reference, whose way from the base is turned, or whose distance grows, and how high over the base
    /// it was taken; and whether it is asked for.
    from: Option<(Point2, f64)>,
    refer: bool,
    /// Scale: which sizes change.
    way: Way,
    /// Align: where the base goes, and then the point that sets the turn.
    more: Vec<Point2>,
    /// Mirror, Rotate and Scale keep the originals; Align scales as well.
    other: bool,
    /// Copy: how many in a row the next pick makes, where that was typed.
    count: Option<u32>,
}

impl Transform {
    fn boxed(op: Operation) -> Box<dyn Tool> {
        hand(Self {
            op,
            items: Vec::new(),
            away: Vec::new(),
            parts: Vec::new(),
            under: Vec::new(),
            model: false,
            axis: None,
            base: None,
            low: None,
            from: None,
            refer: false,
            way: Way::default(),
            more: Vec::new(),
            other: false,
            count: None,
        })
    }

    fn axis_pick(&mut self, p: Point3) -> Heard {
        let points = self.axis.as_mut().expect("picking an axis");
        let out = match points.as_slice() {
            [a] if a.distance(p) < ludwig_math::tol::RESOLUTION => {
                Outcome::refusal("Pick two distinct points of the axis")
            }
            [_, _] => Outcome::refusal("Type the angle"),
            _ => {
                points.push(p);
                Outcome::clear()
            }
        };
        self.show_axis(out)
    }

    fn show_axis(&self, out: Outcome) -> Heard {
        let picks = self.axis.clone().unwrap_or_default();
        let run = picks.as_slice().try_into().ok();
        Heard::Done(out.in_space(InSpace { picks, run, ..InSpace::default() }))
    }

    fn go(&self, base: Point2, at: Point2, cx: &Cx) -> Option<Go> {
        if self.op == Operation::Scale {
            let far = self.way.far(self.off(base, (at, self.over(cx))));
            return self.sizes(reference_length(far)? / self.reference()?);
        }
        let rise = self.rise(cx);
        self.motion(base, at, rise).map(|motion| Go::Carried(Carry { motion, rise }))
    }

    /// How high the pointer is over the base, which lies on the figure where nothing was said of it. On a drawing no height shows, so
    /// there it is as high as the base.
    fn up(&self, cx: &Cx) -> f64 {
        cx.high.map_or(0.0, |high| high - self.low.unwrap_or_default())
    }

    /// The same for what is scaled: lines on the drawing in hand alone are as long as that shows them.
    fn over(&self, cx: &Cx) -> f64 {
        if self.stands() { self.up(cx) } else { 0.0 }
    }

    /// Whether something in hand goes up from the drawing in hand.
    fn stands(&self) -> bool {
        !self.parts.is_empty() || !self.away.is_empty()
    }

    fn off(&self, base: Point2, (at, over): (Point2, f64)) -> Vec3 {
        Vec3::new(at.x - base.x, at.y - base.y, over)
    }

    /// How far off the reference of a scale is, along what it changes.
    fn reference(&self) -> Option<f64> {
        reference_length(self.way.far(self.off(self.base?, self.from?)))
    }

    /// So many times the size, along what it changes.
    fn sizes(&self, times: f64) -> Option<Go> {
        Sizes::new(self.base?, self.low.unwrap_or(0.0), self.way.by(times)).map(Go::Scaled)
    }

    fn motion(&self, base: Point2, at: Point2, rise: f64) -> Option<Motion> {
        let by = at - base;
        if by == Vec2::ZERO && rise == 0.0 && (self.op != Operation::Align || self.parts.is_empty()) {
            return None;
        }
        match self.op {
            Operation::Rotate => {
                // Without a reference it is the things' own x that turns.
                let was = if self.refer { self.from?.0 - base } else { Vec2::new(1.0, 0.0) };
                reference_length(by.length())?;
                match (polar(was), polar(by)) {
                    (Some(was), Some(by)) => rotation(base, f64::from(by) - f64::from(was)),
                    _ => {
                        let turn = Dir2::new(Vec2::new(was.dot(by), was.cross(by)))?;
                        (turn != Dir2::X).then(|| Motion::turned(base, turn))
                    }
                }
            }
            Operation::Move | Operation::Copy => Some(Motion::moved(by)),
            Operation::Align => match self.more[..] {
                [onto, from] => {
                    Motion::aligned([base, from], [onto, at], self.other && self.parts.is_empty(), TOL).ok()
                }
                [onto] => Some(Motion::moved(onto - base)),
                _ => Some(Motion::moved(by)),
            },
            Operation::Mirror => Motion::mirrored(base, at, TOL).ok(),
            Operation::Scale => None,
        }
    }

    /// How far Move and Copy take things off their planes, towards who looks at the drawing.
    fn rise(&self, cx: &Cx) -> f64 {
        if matches!(self.op, Operation::Move | Operation::Copy) { self.up(cx) } else { 0.0 }
    }

    /// The motion a number typed for its last step makes: how far it turns or how many times the size, and with a reference the
    /// angle or the length that this one becomes.
    fn measured(&self, n: f64) -> Option<Go> {
        let base = self.base?;
        let motion = match (self.op, self.from) {
            (Operation::Scale, None) => return self.sizes(n),
            (Operation::Scale, Some(_)) => return self.sizes(n / self.reference()?),
            (Operation::Rotate, None) => rotation(base, n),
            (Operation::Rotate, Some((from, _))) => {
                let was = polar(from - base).map_or_else(|| angle::degrees(from - base), f64::from);
                rotation(base, n - was)
            }
            _ => None,
        };
        motion.map(|motion| Go::Carried(motion.into()))
    }

    /// Whether it turns or scales, which takes a reference.
    fn spins(&self) -> bool {
        matches!(self.op, Operation::Rotate | Operation::Scale)
    }

    /// Whether the next place is the reference.
    fn wants_reference(&self) -> bool {
        self.refer && self.from.is_none()
    }

    /// The reference typed: its angle, or how far it is from the base.
    fn referred(&mut self, n: f64) -> Heard {
        let by = match self.op {
            Operation::Rotate => angle::direction(n).map(|way| Vec3::new(way.x(), way.y(), 0.0)),
            _ => Some(self.way.step(n)).filter(|_| n > 0.0),
        };
        let by = by.filter(|by| reference_length(by.length()).is_some());
        self.from = self.base.zip(by).map(|(base, by)| (base + Vec2::new(by.x, by.y), by.z));
        if self.from.is_some() {
            Heard::Again
        } else {
            Heard::Done(Outcome::refusal("a reference is longer than zero"))
        }
    }

    /// Which of the solids a scale changes: C keeps the originals, or of a solid with more places the others.
    fn which(&self) -> Which {
        match self.other {
            false => Which::Linked,
            true if self.one() => Which::Alone,
            true => Which::Copy,
        }
    }

    /// Whether a scale has a place in hand of a solid that stands in others too.
    fn one(&self) -> bool {
        self.op == Operation::Scale && self.parts.iter().any(|(_, place)| place.is_some())
    }

    /// The solids of the lines that are selected in place of those lines, or the lines again. A line of no solid goes either way.
    fn other_way(&mut self, cx: &Cx) {
        if self.parts.is_empty() {
            let solids: Vec<_> =
                solids::of(cx.book, cx.sheet, &self.items).into_iter().map(|p| (p.id(), None)).collect();
            self.under = solids::join(&mut self.parts, &solids, &mut self.items, cx);
            return;
        }
        let mut lines = std::mem::take(&mut self.under);
        for (part, _) in solids::picked(&self.parts, cx.book) {
            if part.def.of == *cx.sheet && !lines.contains(&part.def.outline) {
                lines.push(part.def.outline.clone());
            }
        }
        if !lines.is_empty() {
            self.items.extend(lines);
            self.parts.clear();
        }
    }

    fn keep(&mut self, go: &Go, cx: &mut Cx) -> Outcome {
        let said = self.told(go, cx);
        match self.edits(go, cx) {
            Ok(gone) => self.went(said, gone, cx),
            Err(why) => Outcome::refusal(why),
        }
    }

    /// The step that is made, with the same lines in hand, wherever they lie now.
    fn went(&mut self, said: Option<String>, gone: Gone, cx: &Cx) -> Outcome {
        let now = if self.copies() { Vec::new() } else { gone.now };
        for ((on, was), (sheet, id)) in now {
            self.items.retain(|item| on != *cx.sheet || *item != was);
            self.away.retain(|line| *line != (on.clone(), was.clone()));
            if sheet == *cx.sheet { self.items.push(id) } else { self.away.push((sheet, id)) }
        }
        Outcome { said: said.or(gone.said), ..self.made(gone.edits) }
    }

    /// The solids, then the lines of the drawing in hand, then those of the others: all of them go, or nothing does.
    fn edits(&self, go: &Go, cx: &mut Cx) -> Result<Gone, String> {
        let (count, copy) = (self.count.unwrap_or(1), self.copies());
        let (parts, far) = (solids::picked(&self.parts, cx.book), self.afar(cx));
        let made = match go {
            _ if parts.is_empty() => Ok(Vec::new()),
            Go::Carried(by) => solids::carry(cx, &parts, &solids::row(*by, count), self.op, copy),
            Go::Scaled(sizes) => scale::scaled(cx, &parts, sizes, self.which()),
        };
        let mut made = made.map_err(|fault| fault.short())?;
        if let Some(by) = go.lines().filter(|by| !self.items.is_empty() && !by.rests()) {
            let lines = carry_row(cx, &self.items, by, copy, count).map_err(|fault| go.refused(&fault))?;
            made = solids::beside(made, lines);
        }
        if far.is_empty() {
            return Ok(Gone { edits: made, ..Gone::default() });
        }
        let figure = away::figure(cx)?;
        let gone = away::carry(cx, &far, go, &figure, copy, count)?;
        Ok(Gone { edits: solids::beside(made, gone.edits), ..gone })
    }

    /// Turned about an axis in space.
    fn about(&mut self, axis: [Point3; 2], degrees: f64, cx: &mut Cx) -> Result<Outcome, String> {
        let (figure, by) = solids::turn(axis, degrees).map_err(|fault| fault.short())?;
        let (parts, go, copy) = (solids::picked(&self.parts, cx.book), Go::Carried(by), self.copies());
        let edits = match &parts[..] {
            [] => Vec::new(),
            parts => solids::around(cx, parts, axis, degrees, copy).map_err(|fault| fault.short())?,
        };
        let mut lines = self.afar(cx);
        if !self.items.is_empty() {
            lines.push((cx.sheet.clone(), self.items.clone()));
        }
        let gone = away::carry(cx, &lines, &go, &figure, copy, 1)?;
        Ok(self.went(None, Gone { edits: solids::beside(edits, gone.edits), ..gone }, cx))
    }

    /// The lines on other drawings, by drawing, without those that one of the solids is drawn by: they go as it does.
    fn afar(&self, cx: &Cx) -> Vec<(SheetId, Vec<ItemId>)> {
        let parts: Vec<&Part> = solids::picked(&self.parts, cx.book).into_iter().map(|(part, _)| part).collect();
        let mut all = by_sheet(&self.away);
        for (sheet, ids) in &mut all {
            solids::own_lines(&parts, ids, sheet);
        }
        all.retain(|(_, ids)| !ids.is_empty());
        all
    }

    /// How far things went, for who moves them in a 3D view, and along which axis where it is one.
    fn told(&self, go: &Go, cx: &Cx) -> Option<String> {
        let (did, by) = match (self.op, go) {
            (Operation::Move, Go::Carried(by)) => ("Moved", by),
            (Operation::Copy, Go::Carried(by)) => ("Copied", by),
            _ => return None,
        };
        // A line that goes along its drawing says no more than on that.
        if by.rise == 0.0 && self.parts.is_empty() && self.afar(cx).is_empty() {
            return None;
        }
        let by = cx.high.and_then(|_| solids::gone(cx, by))?;
        let along = |n: f64| (n.abs() - by.length()).abs() < TOL.mm();
        let ways = [(by.x, " along X"), (by.y, " along Y"), (by.z, if by.z > 0.0 { " up" } else { " down" })];
        let way = ways.into_iter().find(|(n, _)| along(*n)).map_or("", |(_, way)| way);
        let far = by.length();
        let far = if far < 10_000.0 { length(far) } else { format!("{} mm", whole_mm(far)) };
        Some(format!("{did} {far}{way}"))
    }

    /// Copy goes on from the same point until Enter; the others are done.
    fn made(&mut self, edits: Vec<Edit>) -> Outcome {
        self.count = None;
        if self.op == Operation::Copy { Outcome::commit(edits) } else { Outcome::done(edits) }
    }

    /// What it shows in the model: the solids where they go, or the edges of those that turn or change, and where they stand.
    fn space(&self, go: Option<&Go>, cx: &Cx) -> InSpace {
        let mut space = InSpace { copies: self.copies(), ..InSpace::default() };
        let (Some(go), parts) = (go, solids::picked(&self.parts, cx.book)) else { return space };
        let (row, far) = (self.row(Some(go)), self.afar(cx));
        if let Some(sheet) = cx.active().filter(|_| cx.high.is_some() || !parts.is_empty() || !far.is_empty()) {
            space.edges = selection::edges(cx, sheet, &self.lines_gone(&along(&row), cx));
        }
        space.edges.extend(away::edges(cx, &far, &row));
        let edges = |by| parts.iter().flat_map(|p| solids::edges(cx, *p, by)).collect::<Vec<_>>();
        match go {
            Go::Scaled(sizes) => space.edges.extend(scale::edges(cx, &parts, sizes, self.which())),
            Go::Carried(_) if matches!(self.op, Operation::Move | Operation::Copy) => {
                let steps =
                    row.iter().filter_map(|go| if let Go::Carried(by) = go { solids::gone(cx, by) } else { None });
                for by in steps {
                    let stand = parts.iter().flat_map(|p| solids::places(*p).map(|place| (p.0.id(), place.id)));
                    space.went.extend(stand.map(|(part, place)| (part, place, [by.x, by.y, by.z])));
                }
            }
            Go::Carried(by) => space.edges.extend(edges(Some(by))),
        }
        let few = || parts.iter().map(|p| solids::places(*p).count()).sum::<usize>() <= DASHED;
        if !space.copies && (matches!(go, Go::Scaled(_)) || few()) {
            space.was = edges(None);
        }
        space
    }

    fn copies(&self) -> bool {
        self.op == Operation::Copy || (self.spins() || self.op == Operation::Mirror) && self.other && !self.one()
    }

    /// The same, once for each copy in a row.
    fn row(&self, go: Option<&Go>) -> Vec<Go> {
        match go {
            Some(Go::Carried(by)) => {
                let count = self.count.unwrap_or(1).min(SHOWN);
                solids::row(*by, count).into_iter().map(Go::Carried).collect()
            }
            _ => go.copied().into_iter().collect(),
        }
    }

    fn draft(&self, by: Option<&Go>, cx: &Cx) -> Draft {
        let all = along(&self.row(by));
        let mut draft = self.lines_go(&all, cx);
        // Where each solid stands, and where it goes.
        for path in solids::picked(&self.parts, cx.book).into_iter().flat_map(|p| solids::outlines(cx, p)) {
            let moved = all.iter().filter_map(|by| by.path(&path, TOL).ok());
            draft.parts.extend(moved.map(|moved| drawn(cx, moved)));
            draft.parts.push(drawn(cx, path));
        }
        draft
    }

    /// The lines as they are once they went, and those that go along with them; none where one of them cannot go.
    fn lines_gone(&self, all: &[By], cx: &Cx) -> Vec<Item> {
        let along = if self.copies() || !all.iter().all(|by| by.rigid().is_some()) {
            Vec::new()
        } else {
            window::along(cx, &self.items).lines
        };
        let ids: Vec<ItemId> = self.items.iter().chain(&along).cloned().collect();
        cx.active().map(|sheet| selection::gone(sheet, &ids, all)).unwrap_or_default()
    }

    /// The lines where they go, on their drawing.
    fn lines_go(&self, all: &[By], cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        for item in self.lines_gone(all, cx) {
            draft.parts.extend(Derived::on(cx.book, cx.drawn_on(), &item).parts);
            if !self.copies() {
                draft.hidden.push(ItemId(item.meta.id));
            }
        }
        draft
    }
}

/// What the lines of the drawing in hand go by.
fn along(row: &[Go]) -> Vec<By> {
    row.iter().filter_map(Go::lines).collect()
}

fn reference_length(length: f64) -> Option<f64> {
    (length.is_finite() && length > TOL.mm()).then_some(length)
}

pub(crate) fn move_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Move)
}

pub(crate) fn copy_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Copy)
}

pub(crate) fn rotate_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Rotate)
}

pub(crate) fn mirror_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Mirror)
}

pub(crate) fn align_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Align)
}

pub(crate) fn scale_tool() -> Box<dyn Tool> {
    Transform::boxed(Operation::Scale)
}

impl Steps for Transform {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.base)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let go = self.base.and_then(|base| self.go(base, at, cx));
        if let Some(base) = self.base {
            // A point picked to scale by is the reference: the next one says where it goes.
            self.refer |= take && self.op == Operation::Scale;
            if take && self.wants_reference() {
                self.from = Some((at, self.over(cx)));
                let far =
                    if self.op == Operation::Scale { self.reference() } else { reference_length((at - base).length()) };
                self.from = self.from.filter(|_| far.is_some());
            } else if take && self.op == Operation::Align && self.more.len() < 2 {
                self.more.push(at);
            } else if take && let Some(go) = &go {
                return self.keep(go, cx);
            }
        } else if take {
            (self.base, self.low) = (Some(at), cx.high);
        }
        let mut draft = self.draft(go.as_ref(), cx);
        draft.parts.extend(mark);
        let mut space = self.space(go.as_ref(), cx);
        // From where it is held to where that goes.
        let ends = self.base.zip(self.low).zip(cx.high).map(|((base, low), high)| [(base, low), (at, high)]);
        space.run = ends.and_then(|ends| solids::line(cx, ends));
        space.measured = matches!(self.op, Operation::Move | Operation::Copy);
        Outcome::draft(draft).in_space(space)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle if self.op == Operation::Rotate && (self.model || cx.in_space) => {
                self.forget();
                self.axis = if self.axis.is_none() { Some(Vec::new()) } else { None };
                Heard::Done(Outcome::clear())
            }
            Act::Position(p) if self.axis.is_some() => self.axis_pick(*p),
            Act::Measure(n) if self.axis.is_some() => {
                let Some(&[a, b]) = self.axis.as_deref() else {
                    return self.show_axis(Outcome::refusal("Pick the axis first"));
                };
                match self.about([a, b], *n, cx) {
                    Ok(out) => Heard::Done(out),
                    Err(why) => self.show_axis(Outcome::refusal(why)),
                }
            }
            Act::Cycle if self.op == Operation::Align && !self.parts.is_empty() => Heard::Not,
            Act::Cycle if matches!(self.op, Operation::Mirror | Operation::Align) => {
                self.other = !self.other;
                Heard::Again
            }
            Act::Cycle if self.op == Operation::Scale => {
                self.way = self.way.next(self.stands());
                self.from = self.from.filter(|_| self.reference().is_some());
                Heard::Again
            }
            Act::Cycle => {
                self.other_way(cx);
                Heard::Again
            }
            Act::Part(id, place) => match cx.book.part(id).filter(|p| !p.meta.deleted) {
                Some(part) => {
                    self.model = true;
                    solids::pick(&mut self.parts, part, *place, cx.book);
                    Heard::Done(Outcome::draft(self.draft(None, cx)).in_space(self.space(None, cx)))
                }
                None => Heard::Not,
            },
            Act::Away(away) => {
                for line in away {
                    if !self.away.contains(line) {
                        self.away.push(line.clone());
                    }
                }
                Heard::Done(Outcome::draft(self.draft(None, cx)).in_space(self.space(None, cx)))
            }
            Act::Parts(parts) => {
                self.model = true;
                let own = solids::join(&mut self.parts, parts, &mut self.items, cx);
                self.under.extend(own);
                Heard::Done(Outcome::draft(self.draft(None, cx)).in_space(self.space(None, cx)))
            }
            Act::Grid(grid, keys) if self.op == Operation::Move && !keys.is_empty() => slide::lines(grid, keys, cx),
            Act::Close if self.spins() => {
                self.other = !self.other;
                if self.axis.is_some() { self.show_axis(Outcome::clear()) } else { Heard::Again }
            }
            Act::Text { text, .. } if self.op == Operation::Copy => {
                let typed = text.parse().ok().filter(|n| (1..=MOST).contains(n));
                self.count = typed.or(self.count);
                Heard::Again
            }
            Act::Reference if self.refers() => {
                self.refer = true;
                Heard::Again
            }
            Act::Measure(n) if self.wants_reference() => self.referred(*n),
            Act::Measure(n) => Heard::Done(match self.measured(*n) {
                Some(by) => self.keep(&by, cx),
                None => Outcome::refusal(NOTHING),
            }),
            _ => Heard::Not,
        }
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        (self.away, self.parts, self.under) = (Vec::new(), Vec::new(), Vec::new());
        Outcome::clear()
    }

    fn back(&mut self) {
        if let Some(axis) = &mut self.axis {
            axis.pop();
            return;
        }
        if self.more.pop().is_none() && self.from.take().is_none() && !std::mem::take(&mut self.refer) {
            (self.base, self.low) = (None, None);
        }
    }

    fn forget(&mut self) {
        (self.base, self.low, self.from, self.refer) = (None, None, None, false);
        self.more.clear();
        if let Some(axis) = &mut self.axis {
            axis.clear();
        }
    }

    fn begun(&self) -> bool {
        self.base.is_some() || self.axis.as_ref().is_some_and(|p| !p.is_empty())
    }

    fn plane_pick(&self) -> Option<PlanePick> {
        self.axis.as_ref().map(|_| PlanePick::Point)
    }

    /// A drag picks at both its ends: a thing is moved from where it is pressed. From the origin of a turn or a scale it is not
    /// known yet whether it is a click.
    fn pressed(&self) -> bool {
        !self.refers()
    }

    /// After the origin of a turn or a scale, a drag is the reference and what it has to match in one.
    fn drag(&mut self, from: Point2, to: Point2, take: bool, cx: &mut Cx) -> Option<Outcome> {
        let base = self.base.filter(|_| self.refers())?;
        let from = Found::by(from, &Takes::Place(Some(base)), cx).at;
        reference_length((from - base).length())?;
        (self.refer, self.from) = (true, Some((from, 0.0)));
        let found = Found::by(to, &Takes::Place(Some(base)), cx);
        let made = self.step(found, take, cx);
        // Let go, or not far enough to be anything: the origin stays, without the reference.
        (self.refer, self.from) = (false, None);
        Some(made)
    }

    fn closes(&self) -> bool {
        self.spins() || self.op == Operation::Copy
    }

    fn stays(&self) -> bool {
        self.spins() || self.op == Operation::Copy && self.base.is_some()
    }

    fn one_step(&self) -> bool {
        self.op == Operation::Copy
    }

    fn refers(&self) -> bool {
        self.spins() && self.base.is_some() && !self.refer
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn away(&self) -> Option<Vec<Away>> {
        Some(self.away.clone())
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        Some(self.parts.clone())
    }

    fn locks(&self) -> bool {
        matches!(self.op, Operation::Move | Operation::Copy)
    }

    fn status(&self) -> Status {
        Status {
            selected: self.items.len() + self.away.len(),
            choice: (self.op == Operation::Mirror || self.op == Operation::Align && self.parts.is_empty())
                .then_some([usize::from(self.other), 2]),
            ..Status::default()
        }
    }

    fn talk(&self, at: &Where) -> Talk {
        let mut talk = self.steps_said();
        if self.spins() {
            let says = match (self.one(), self.other) {
                (true, false) => "C changes only this one",
                (true, true) => "C changes all of them",
                (false, false) => "C makes a copy",
                (false, true) => "C makes no copy",
            };
            talk.wants = format!("{} · {says}", talk.wants).into();
            talk = if self.one() { talk.does(&["alone"], "Only this one") } else { talk.does(&["copy"], "Copy") };
        }
        if self.op == Operation::Scale {
            return talk.way(&["factor"], "Sizes", self.way as usize, Way::said(self.stands()));
        }
        if self.op == Operation::Copy {
            let count = self.count.unwrap_or(1);
            talk = talk.number(&["copies"], "Copies", Number::count(Some(f64::from(count)), 1));
        }
        if (self.model || at.solids) && self.op == Operation::Rotate {
            return talk.way(&["axis_points"], "Turn about", usize::from(self.axis.is_some()), &["Point", "Axis"]);
        }
        if matches!(self.op, Operation::Move | Operation::Copy | Operation::Rotate)
            && (!self.parts.is_empty() || !solids::of(at.book, at.sheet, &self.items).is_empty())
        {
            return talk.way(
                &["items", "parts"],
                "What goes",
                usize::from(!self.parts.is_empty()),
                &["Lines", "Solids"],
            );
        }
        talk
    }
}

impl Transform {
    fn steps_said(&self) -> Talk {
        let says = |begun, base: &'static str, from, to| match (self.base, begun) {
            (None, _) => Talk::new(base),
            (_, false) => Talk::new(from),
            (_, true) => Talk::new(to),
        };
        match self.op {
            Operation::Move | Operation::Copy => {
                let to = match self.op {
                    Operation::Copy => "Pick the destination · or type a length · C copies in a row · Enter is done",
                    _ => "Pick the destination · or type a length",
                };
                says(true, "Pick the origin", to, to)
            }
            Operation::Rotate if self.axis.is_some() => match self.axis.as_deref() {
                Some([]) => Talk::new("Pick the start of the axis"),
                Some([_]) => Talk::new("Pick the end of the axis"),
                _ => Talk::new("Type the angle about the axis").step(Step::Bare("Angle")),
            },
            Operation::Rotate => {
                let (wants, step) = match (self.base, self.refer, self.from) {
                    (None, ..) => ("Pick the point it turns about", Step::default()),
                    (_, false, _) => (
                        "Pick where its x goes, or type the angle · R takes a reference · Esc cancels",
                        Step::Bare("Angle"),
                    ),
                    (_, _, None) => (
                        "Pick a point of it as the reference, or type its angle · Esc cancels",
                        Step::Bare("Reference angle"),
                    ),
                    _ => {
                        ("Pick where that point turns to, or type its new angle · Esc cancels", Step::Bare("New angle"))
                    }
                };
                Talk::new(wants).step(step)
            }
            Operation::Scale => {
                let (wants, step) = match (self.base, self.refer, self.from) {
                    (None, ..) => ("Pick the point that stays where it is", Step::default()),
                    (_, false, _) => (
                        "Type how many times the size, or pick a point of it and then where that goes · R takes a reference · Esc cancels",
                        Step::Bare("Factor"),
                    ),
                    (_, _, None) => (
                        "Pick a point of it as the reference, or type its distance · Esc cancels",
                        Step::Own("Reference length"),
                    ),
                    _ => (
                        "Pick how far out that point goes, or type its new distance · Esc cancels",
                        Step::Own("New length"),
                    ),
                };
                Talk::new(wants).step(step)
            }
            Operation::Mirror => {
                let to = "Pick a second point of the line · Esc cancels";
                says(true, "Pick two points of the line it is mirrored over", to, to).is(
                    &["copy"],
                    "Keep originals",
                    self.other,
                )
            }
            Operation::Align => {
                let talk = says(
                    !self.more.is_empty(),
                    "Pick a point of it, where that goes, a second point, then where that goes",
                    "Pick where that point goes · Esc cancels",
                    if self.more.len() < 2 {
                        "Pick a second point of it · Esc cancels"
                    } else {
                        "Pick where the second point goes · Esc cancels"
                    },
                );
                if self.parts.is_empty() { talk.is(&["fit"], "Scale to fit", self.other) } else { talk }
            }
        }
    }
}
