//! Two-point motions on the active selection.

use crate::Command;
use crate::grid::slide;
use crate::refs::{Fault, TOL};
use crate::solids::{Carry, Taken};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand};
use crate::transform::{carried_item, carry};
use crate::{call, fields, solids};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Book, ItemId, Part, PartId};
use ludwig_book::places::PlaceId;
use ludwig_book::scale::{length, whole_mm};
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, InSpace, Outcome, Status, Tool, polar};
use ludwig_sketchbook::{Dir2, Point2, Vec2};

pub(crate) const MOVE_COMMAND: Command = Command::new(
    "Moves items or solids by a vector.",
    Entry::tool(
        &ludwig::MOVE,
        move_tool,
        Call::new(call::move_items, r#"{"items":["wall"],"base":[0,0],"target":[1000,0]}"#),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::TARGET],
);

pub(crate) const COPY_COMMAND: Command = Command::new(
    "Copies items or solids by a vector.",
    Entry::tool(
        &ludwig::COPY,
        copy_tool,
        Call::new(call::copy_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::TARGET, COPIES],
);

/// The most copies of a row.
pub(crate) const MOST: u32 = 1000;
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
    "Turns items or solids about a point.",
    Entry::tool(
        &ludwig::ROTATE,
        rotate_tool,
        Call::new(call::rotate_items, r#"{"items":["wall"],"base":[0,0],"degrees":90}"#),
    ),
    &[fields::ITEMS, fields::PARTS, fields::PLACE, fields::BASE, fields::DEGREES, KEEP],
);

pub(crate) const MIRROR_COMMAND: Command = Command::new(
    "Mirrors items over a line, or a copy of them.",
    Entry::tool(
        &ludwig::MIRROR,
        mirror_tool,
        Call::new(call::mirror_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
    ),
    &[fields::ITEMS, fields::BASE, fields::TARGET, KEEP],
);

pub(crate) const SCALE_COMMAND: Command = Command::new(
    "Makes items larger or smaller from a point.",
    Entry::tool(
        &ludwig::SCALE,
        scale_tool,
        Call::new(call::scale_items, r#"{"items":["wall"],"base":[0,0],"factor":2}"#),
    ),
    &[fields::ITEMS, fields::BASE, ("factor", r#"{"type":"number"}"#), KEEP],
);

pub(crate) const ALIGN_COMMAND: Command = Command::new(
    "Moves and turns items so that their points lie on others.",
    Entry::tool(
        &ludwig::ALIGN,
        align_tool,
        Call::new(call::align_items, r#"{"items":["wall"],"points":[[0,0],[100,0]],"onto":[[0,50],[0,150]]}"#),
    ),
    &[
        fields::ITEMS,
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

pub(crate) fn carry_selection(cx: &mut Cx, items: &[ItemId], motion: &Motion, copy: bool) -> Result<Vec<Edit>, Fault> {
    let sheet = cx.book.sheet(cx.sheet).ok_or(Fault::Missing(0))?;
    let mut fresh = Vec::new();
    let next = || {
        fresh.push(cx.ids.item(Some(sheet)));
        fresh[fresh.len() - 1].clone()
    };
    let mut edits = carry(cx.book, sheet, items, motion, copy, next, TOL)?;
    // The copies are named in the sheet's order.
    let was = sheet.live().map(|item| ItemId(item.meta.id.clone())).filter(|id| items.contains(id));
    let copied: Vec<_> = was.zip(fresh).collect();
    edits.extend(solids::along(cx, &copied, motion));
    if !copy {
        edits.extend(solids::upright(cx, items, motion));
    }
    Ok(edits)
}

/// The same for a row of `count` copies, each one step on from the one before.
pub(crate) fn carry_row(
    cx: &mut Cx,
    items: &[ItemId],
    motion: &Motion,
    copy: bool,
    count: u32,
) -> Result<Vec<Edit>, Fault> {
    let mut edits = Vec::new();
    for by in solids::row(*motion, 0.0, count) {
        edits.extend(carry_selection(cx, items, &by.motion, copy)?);
    }
    Ok(edits)
}

/// Build the same rigid rotation from a numeric argument or a picked bearing.
pub(crate) fn rotation(base: Point2, degrees: f64) -> Option<Motion> {
    let dir = angle::direction(degrees)?;
    (dir != Dir2::X).then(|| Motion::turned(base, dir))
}

pub(crate) fn scale(base: Point2, factor: f64) -> Option<Motion> {
    if factor == 1.0 {
        return None;
    }
    Motion::scaled(base, factor).ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Move,
    Copy,
    Rotate,
    Mirror,
    Scale,
    Align,
}

struct Transform {
    op: Operation,
    items: Vec<ItemId>,
    /// Move, Copy and Rotate: the solids that go in place of the items, which are then their outlines. None are the items.
    /// Of a solid that stands in several places, one that was picked goes alone.
    parts: Vec<(PartId, Option<PlaceId>)>,
    base: Option<Point2>,
    /// How high over the figure that is, where it was taken in 3D.
    low: Option<f64>,
    /// Rotate and Scale: the reference, whose way from the base is turned, or whose distance grows; and whether it is asked for.
    from: Option<Point2>,
    refer: bool,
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
            parts: Vec::new(),
            base: None,
            low: None,
            from: None,
            refer: false,
            more: Vec::new(),
            other: false,
            count: None,
        })
    }

    fn motion(&self, base: Point2, at: Point2, rise: f64) -> Option<Motion> {
        let by = at - base;
        if by == Vec2::ZERO && rise == 0.0 {
            return None;
        }
        match self.op {
            Operation::Rotate => {
                // Without a reference it is the things' own x that turns.
                let was = if self.refer { self.from? - base } else { Vec2::new(1.0, 0.0) };
                reference_length(by)?;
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
                [onto, from] => Motion::aligned([base, from], [onto, at], self.other, TOL).ok(),
                [onto] => Some(Motion::moved(onto - base)),
                _ => Some(Motion::moved(by)),
            },
            Operation::Mirror => Motion::mirrored(base, at, TOL).ok(),
            Operation::Scale => scale(base, reference_length(by)? / (self.from? - base).length()),
        }
    }

    /// How far Move and Copy lift the solids, square to the figure: a line stays on its figure. Between two places taken in
    /// 3D; a drawing says nothing of it.
    fn rise(&self, cx: &Cx) -> f64 {
        let lifts = matches!(self.op, Operation::Move | Operation::Copy) && !self.parts.is_empty();
        self.low.zip(cx.high).filter(|_| lifts).map_or(0.0, |(low, high)| high - low)
    }

    /// The motion a number typed for its last step makes: how far it turns or how many times the size, and with a reference the
    /// angle or the length that this one becomes.
    fn measured(&self, n: f64) -> Option<Motion> {
        let base = self.base?;
        match (self.op, self.from) {
            (Operation::Rotate, None) => rotation(base, n),
            (Operation::Rotate, Some(from)) => {
                let was = polar(from - base).map_or_else(|| angle::degrees(from - base), f64::from);
                rotation(base, n - was)
            }
            (Operation::Scale, None) => scale(base, n),
            (Operation::Scale, Some(from)) => scale(base, n / (from - base).length()),
            _ => None,
        }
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
            Operation::Rotate => angle::direction(n).map(Dir2::vec),
            _ => Some(Vec2::new(n, 0.0)).filter(|_| n > 0.0),
        };
        self.from = self.base.zip(by.filter(|by| reference_length(*by).is_some())).map(|(base, by)| base + by);
        if self.from.is_some() {
            Heard::Again
        } else {
            Heard::Done(Outcome::refusal("a reference is longer than zero"))
        }
    }

    /// Whether it takes solids too.
    fn solid(&self) -> bool {
        matches!(self.op, Operation::Move | Operation::Copy | Operation::Rotate)
    }

    /// The solids in hand that are still there.
    fn picked<'a>(&self, book: &'a Book) -> Vec<Taken<'a>> {
        let there = |(id, place): &(PartId, Option<PlaceId>)| {
            let part = book.part(id).filter(|p| !p.meta.deleted)?;
            place.is_none_or(|id| part.def.places.find(id).is_some()).then_some((part, *place))
        };
        self.parts.iter().filter_map(there).collect()
    }

    /// The solids of the lines that are selected in place of those lines, or the lines again.
    fn other_way(&mut self, cx: &Cx) {
        let solids = if self.parts.is_empty() { solids::of(cx.book, cx.sheet, &self.items) } else { Vec::new() };
        self.parts = solids.into_iter().map(|p| (p.id(), None)).collect();
    }

    /// A solid picked in 3D goes too, and stays when it is picked again. The last one is let go by Esc. One that was in hand
    /// whole narrows to the place that is picked.
    fn pick(&mut self, part: &Part, place: Option<PlaceId>, cx: &Cx) {
        let id = (part.id(), solids::one_of(part, place));
        if id.1.is_some() {
            self.parts.retain(|p| *p != (part.id(), None));
        }
        match self.parts.iter().position(|p| *p == id) {
            Some(at) if self.parts.len() > 1 => drop(self.parts.remove(at)),
            Some(_) => {}
            None => self.parts.push(id),
        }
        self.items = self.picked(cx.book).into_iter().map(|(p, _)| p.def.outline.clone()).collect();
        self.items.dedup();
    }

    fn keep(&mut self, motion: &Motion, rise: f64, cx: &mut Cx) -> Outcome {
        let count = self.count.unwrap_or(1);
        if !self.parts.is_empty() {
            let parts = self.picked(cx.book);
            let made = solids::carry(cx, &parts, &solids::row(*motion, rise, count), self.op, self.copies());
            let said = self.told(&Carry { motion: *motion, rise }, cx);
            let made = made.map(|edits| Outcome { said, ..self.made(edits) });
            return made.unwrap_or_else(|fault| Outcome::refusal(fault.short()));
        }
        match carry_row(cx, &self.items, motion, self.copies(), count) {
            Ok(edits) => self.made(edits),
            Err(_) => Outcome::clear(),
        }
    }

    /// How far the solids went, for who moves them in a 3D view, and along which axis where it is one.
    fn told(&self, by: &Carry, cx: &Cx) -> Option<String> {
        let did = match self.op {
            Operation::Move => "Moved",
            Operation::Copy => "Copied",
            _ => return None,
        };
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
    fn space(&self, by: Option<Carry>, cx: &Cx) -> InSpace {
        let mut space = InSpace { copies: self.copies(), ..InSpace::default() };
        let (Some(by), parts) = (by, self.picked(cx.book)) else { return space };
        let edges = |by| parts.iter().flat_map(|p| solids::edges(cx, *p, by)).collect();
        if matches!(self.op, Operation::Move | Operation::Copy) {
            for by in solids::row(by.motion, by.rise, self.count.unwrap_or(1).min(SHOWN)) {
                let Some(by) = solids::gone(cx, &by) else { continue };
                let stand = parts.iter().flat_map(|p| solids::places(*p).map(|place| (p.0.id(), place.id)));
                space.went.extend(stand.map(|(part, place)| (part, place, [by.x, by.y, by.z])));
            }
        } else {
            space.edges = edges(Some(&by));
        }
        let solids = parts.iter().map(|p| solids::places(*p).count()).sum::<usize>();
        if !space.copies && solids <= DASHED {
            space.was = edges(None);
        }
        space
    }

    fn copies(&self) -> bool {
        self.op == Operation::Copy || (self.spins() || self.op == Operation::Mirror) && self.other
    }

    fn draft(&self, motion: Option<Motion>, cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        let count = self.count.unwrap_or(1).min(SHOWN);
        let motions: Vec<Motion> =
            motion.into_iter().flat_map(|m| solids::row(m, 0.0, count)).map(|by| by.motion).collect();
        if !self.parts.is_empty() {
            // Where each stands, and where it goes.
            for path in self.picked(cx.book).into_iter().flat_map(|p| solids::outlines(cx, p)) {
                let moved = motions.iter().filter_map(|m| m.path(&path, TOL).ok());
                draft.parts.extend(moved.map(|moved| drawn(cx, moved)));
                draft.parts.push(drawn(cx, path));
            }
            return draft;
        }
        let Some(sheet) = cx.active() else { return draft };
        for motion in &motions {
            for (index, id) in self.items.iter().enumerate() {
                let Some(item) = sheet.item(id).filter(|i| !i.meta.deleted) else { return Draft::default() };
                let Ok(placed) = carried_item(item, motion, index, TOL) else { return Draft::default() };
                draft.parts.extend(Derived::on(cx.book, cx.print(), &placed).parts);
                if !self.copies() {
                    draft.hidden.push(id.clone());
                }
            }
        }
        draft
    }
}

fn reference_length(by: Vec2) -> Option<f64> {
    let length = by.length();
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
        let rise = self.rise(cx);
        let motion = self.base.and_then(|base| self.motion(base, at, rise));
        if let Some(base) = self.base {
            // A point picked to scale by is the reference: the next one says where it goes.
            self.refer |= take && self.op == Operation::Scale;
            if take && self.wants_reference() {
                self.from = reference_length(at - base).map(|_| at);
            } else if take && self.op == Operation::Align && self.more.len() < 2 {
                self.more.push(at);
            } else if take && let Some(motion) = motion {
                return self.keep(&motion, rise, cx);
            }
        } else if take {
            (self.base, self.low) = (Some(at), cx.high);
        }
        let mut draft = self.draft(motion, cx);
        draft.parts.extend(mark);
        let mut space = self.space(motion.map(|motion| Carry { motion, rise }), cx);
        // From where it is held to where that goes.
        let ends = self.base.zip(self.low).zip(cx.high).map(|((base, low), high)| [(base, low), (at, high)]);
        space.run = ends.and_then(|ends| solids::line(cx, ends));
        space.measured = matches!(self.op, Operation::Move | Operation::Copy);
        Outcome::draft(draft).in_space(space)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle if matches!(self.op, Operation::Mirror | Operation::Align) => {
                self.other = !self.other;
                Heard::Again
            }
            Act::Cycle if self.solid() => {
                self.other_way(cx);
                Heard::Again
            }
            Act::Part(id, place) if self.solid() => match cx.book.part(id).filter(|p| !p.meta.deleted) {
                Some(part) => {
                    self.pick(part, *place, cx);
                    Heard::Done(Outcome::draft(self.draft(None, cx)).in_space(self.space(None, cx)))
                }
                None => Heard::Not,
            },
            Act::Grid(grid, keys) if self.op == Operation::Move && !keys.is_empty() => slide::lines(grid, keys, cx),
            Act::Close if self.spins() => {
                self.other = !self.other;
                Heard::Again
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
                Some(motion) => self.keep(&motion, 0.0, cx),
                None => Outcome::refusal("that changes nothing"),
            }),
            _ => Heard::Not,
        }
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        Outcome::clear()
    }

    fn back(&mut self) {
        if self.more.pop().is_none() && self.from.take().is_none() && !std::mem::take(&mut self.refer) {
            (self.base, self.low) = (None, None);
        }
    }

    fn forget(&mut self) {
        (self.base, self.low, self.from, self.refer) = (None, None, None, false);
        self.more.clear();
    }

    fn begun(&self) -> bool {
        self.base.is_some()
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
        reference_length(from - base)?;
        (self.refer, self.from) = (true, Some(from));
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

    fn refers(&self) -> bool {
        self.spins() && self.base.is_some() && !self.refer
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        self.solid().then(|| self.parts.clone())
    }

    fn locks(&self) -> bool {
        matches!(self.op, Operation::Move | Operation::Copy)
    }

    /// The motions that solids go through, once one is picked in 3D: with only lines picked on the drawing a click there still
    /// says which of their solids is meant.
    fn aims(&self) -> bool {
        self.solid() && !self.parts.is_empty()
    }

    fn status(&self) -> Status {
        Status {
            selected: self.items.len().max(self.parts.len()),
            choice: matches!(self.op, Operation::Mirror | Operation::Align).then_some([usize::from(self.other), 2]),
            ..Status::default()
        }
    }

    fn talk(&self, at: &Where) -> Talk {
        let mut talk = self.steps_said();
        if self.spins() {
            let says = if self.other { "C makes no copy" } else { "C makes a copy" };
            talk.wants = format!("{} · {says}", talk.wants).into();
            talk = talk.does(&["copy"], "Copy");
        }
        if self.op == Operation::Copy {
            let count = self.count.unwrap_or(1);
            talk = talk.number(&["copies"], "Copies", Number::count(Some(f64::from(count)), 1));
        }
        if self.solid() && (!self.parts.is_empty() || !solids::of(at.book, at.sheet, &self.items).is_empty()) {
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
                    Operation::Copy => {
                        "Pick where that point of a copy goes, or type how far, then the next · C copies in a row · Enter is done"
                    }
                    _ => "Pick where that point goes · Esc cancels",
                };
                says(true, "Pick a point to hold it by, or drag it from there", to, to)
            }
            Operation::Rotate => {
                let (wants, step) = match (self.base, self.refer, self.from) {
                    (None, ..) => ("Pick the point it turns about", Step::default()),
                    (_, false, _) => (
                        "Pick where its x goes, or type the angle · R takes a reference · Esc cancels",
                        Step::Own("Angle"),
                    ),
                    (_, _, None) => (
                        "Pick a point of it as the reference, or type its angle · Esc cancels",
                        Step::Own("Reference angle"),
                    ),
                    _ => {
                        ("Pick where that point turns to, or type its new angle · Esc cancels", Step::Own("New angle"))
                    }
                };
                Talk::new(wants).step(step)
            }
            Operation::Scale => {
                let (wants, step) = match (self.base, self.refer, self.from) {
                    (None, ..) => ("Pick the point that stays where it is", Step::default()),
                    (_, false, _) => (
                        "Type how many times the size, or pick a point of it and then where that goes · R takes a reference · Esc cancels",
                        Step::Own("Factor"),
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
            Operation::Align => says(
                !self.more.is_empty(),
                "Pick a point of it, where that goes, a second point, then where that goes",
                "Pick where that point goes · Esc cancels",
                if self.more.len() < 2 {
                    "Pick a second point of it · Esc cancels"
                } else {
                    "Pick where the second point goes · Esc cancels"
                },
            )
            .is(&["fit"], "Scale to fit", self.other),
        }
    }
}
