//! Two-point motions on the active selection.

use crate::mark;
use crate::refs::{Fault, TOL};
use crate::tool::{picked, target};
use crate::transform::{carried_item, carry};
use crate::{call, fields};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool, polar};
use ludwig_sketchbook::{Point2, Vec2};

/// The command as it is offered.
pub(crate) const MOVE_ENTRY: Entry = Entry::tool(
    &ludwig::MOVE,
    move_tool,
    Call::new(call::move_items, r#"{"items":["wall"],"base":[0,0],"target":[1000,0]}"#),
);

/// What a program writes to call `move`.
pub(crate) const MOVE_TAKES: Takes = Takes { id: "move", fields: &[fields::ITEMS, fields::BASE, fields::TARGET] };

/// The command as it is offered.
pub(crate) const COPY_ENTRY: Entry = Entry::tool(
    &ludwig::COPY,
    copy_tool,
    Call::new(call::copy_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
);

/// What a program writes to call `copy`.
pub(crate) const COPY_TAKES: Takes = Takes { id: "copy", fields: &[fields::ITEMS, fields::BASE, fields::TARGET] };

/// The command as it is offered.
pub(crate) const ROTATE_ENTRY: Entry = Entry::tool(
    &ludwig::ROTATE,
    rotate_tool,
    Call::new(call::rotate_items, r#"{"items":["wall"],"base":[0,0],"degrees":90}"#),
);

/// What a program writes to call `rotate`.
pub(crate) const ROTATE_TAKES: Takes = Takes { id: "rotate", fields: &[fields::ITEMS, fields::BASE, fields::DEGREES] };

/// The command as it is offered.
pub(crate) const MIRROR_ENTRY: Entry = Entry::tool(
    &ludwig::MIRROR,
    mirror_tool,
    Call::new(call::mirror_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#),
);

/// What a program writes to call `mirror`.
pub(crate) const MIRROR_TAKES: Takes = Takes {
    id: "mirror",
    fields: &[
        fields::ITEMS,
        fields::BASE,
        fields::TARGET,
        ("copy", r#"{"type":"boolean","description":"Keep the originals."}"#),
    ],
};

/// The command as it is offered.
pub(crate) const SCALE_ENTRY: Entry = Entry::tool(
    &ludwig::SCALE,
    scale_tool,
    Call::new(call::scale_items, r#"{"items":["wall"],"base":[0,0],"factor":2}"#),
);

/// What a program writes to call `scale`.
pub(crate) const SCALE_TAKES: Takes =
    Takes { id: "scale", fields: &[fields::ITEMS, fields::BASE, ("factor", r#"{"type":"number"}"#)] };

/// The command as it is offered.
pub(crate) const ALIGN_ENTRY: Entry = Entry::tool(
    &ludwig::ALIGN,
    align_tool,
    Call::new(call::align_items, r#"{"items":["wall"],"points":[[0,0],[100,0]],"onto":[[0,50],[0,150]]}"#),
);

/// What a program writes to call `align`.
pub(crate) const ALIGN_TAKES: Takes = Takes {
    id: "align",
    fields: &[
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
};

pub(crate) fn carry_selection(cx: &mut Cx, items: &[ItemId], motion: &Motion, copy: bool) -> Result<Vec<Edit>, Fault> {
    let sheet = cx.book.sheet(cx.sheet).ok_or(Fault::Missing(0))?;
    carry(cx.book, sheet, items, motion, copy, || cx.ids.item(Some(sheet)), TOL)
}

/// Build the same rigid rotation from a numeric argument or a picked bearing.
pub(crate) fn rotation(base: Point2, degrees: f64) -> Option<Motion> {
    let dir = angle::direction(degrees)?;
    (dir != ludwig_sketchbook::Dir2::X).then(|| Motion::turned(base, dir))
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
    base: Option<Point2>,
    length: Option<f64>,
    /// Align: where the base goes, and then the point that sets the turn.
    more: Vec<Point2>,
    /// Mirror keeps the originals; Align scales as well.
    other: bool,
    preview: Option<Motion>,
}

impl Transform {
    fn boxed(op: Operation) -> Box<dyn Tool> {
        Box::new(Self {
            op,
            items: Vec::new(),
            base: None,
            length: None,
            more: Vec::new(),
            other: false,
            preview: None,
        })
    }

    fn motion(&self, base: Point2, at: Point2) -> Option<Motion> {
        let by = at - base;
        if by == Vec2::ZERO {
            return None;
        }
        match self.op {
            Operation::Rotate => {
                if by.length() <= TOL.mm() {
                    return None;
                }
                rotation(base, polar(by).map_or_else(|| angle::degrees(by), f64::from))
            }
            Operation::Move | Operation::Copy => Some(Motion::moved(by)),
            Operation::Align => match self.more[..] {
                [onto, from] => Motion::aligned([base, from], [onto, at], self.other, TOL).ok(),
                [onto] => Some(Motion::moved(onto - base)),
                _ => Some(Motion::moved(by)),
            },
            Operation::Mirror => Motion::mirrored(base, at, TOL).ok(),
            Operation::Scale => scale(base, reference_length(by)? / self.length?),
        }
    }

    /// The motion a number typed for its last step makes: an angle from the sheet's x, how many times the size, or the
    /// length that the one picked becomes.
    fn measured(&self, n: f64) -> Option<Motion> {
        let base = self.base?;
        match (self.op, self.length) {
            (Operation::Rotate, _) => rotation(base, n),
            (Operation::Scale, None) => scale(base, n),
            (Operation::Scale, Some(length)) => scale(base, n / length),
            _ => None,
        }
    }

    fn keep(&self, motion: &Motion, cx: &mut Cx) -> Outcome {
        match carry_selection(cx, &self.items, motion, self.copies()) {
            Ok(edits) => Outcome::done(edits),
            Err(_) => Outcome::clear(),
        }
    }

    fn copies(&self) -> bool {
        self.op == Operation::Copy || self.op == Operation::Mirror && self.other
    }

    fn draft(&self, cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        if let (Some(motion), Some(sheet)) = (self.preview, cx.active()) {
            for (index, id) in self.items.iter().enumerate() {
                let Some(item) = sheet.item(id).filter(|i| !i.meta.deleted) else { return Draft::default() };
                let Ok(placed) = carried_item(item, &motion, index, TOL) else { return Draft::default() };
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

impl Tool for Transform {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            _ => return Outcome::default(),
        };
        let (curves, hit) = target(p, cx, self.base, &[]);
        let (at, _) = picked(p, &curves, hit.as_ref());
        if let Some(base) = self.base {
            self.preview = self.motion(base, at);
            if pick && self.op == Operation::Scale && self.length.is_none() {
                self.length = reference_length(at - base);
            } else if pick && self.op == Operation::Align && self.more.len() < 2 {
                self.more.push(at);
            } else if pick && let Some(motion) = self.preview {
                return self.keep(&motion, cx);
            }
        } else if pick {
            self.base = Some(at);
        }
        let mut draft = self.draft(cx);
        if let Some(s) = hit {
            draft.parts.push(mark::mark(&s, cx.units_per_px));
        }
        Outcome::draft(draft)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Cycle if matches!(self.op, Operation::Mirror | Operation::Align) => {
                self.other = !self.other;
                Outcome::draft(self.draft(cx))
            }
            Act::Measure(n) => match self.measured(*n) {
                Some(motion) => self.keep(&motion, cx),
                None => Outcome::refusal("that changes nothing"),
            },
            _ => Outcome::default(),
        }
    }

    fn hand(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        Outcome::clear()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status {
            selected: self.items.len(),
            choice: matches!(self.op, Operation::Mirror | Operation::Align).then_some([usize::from(self.other), 2]),
            ..Status::default()
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let step = match (self.op, self.base, self.length) {
            (Operation::Rotate, Some(_), _) => Step::Own("Angle"),
            (Operation::Scale, Some(_), None) => Step::Own("Factor"),
            (Operation::Scale, Some(_), Some(_)) => Step::Own("New length"),
            _ => Step::default(),
        };
        match self.op {
            Operation::Move | Operation::Copy => Talk::new("Pick a base point, then a destination · Esc cancels"),
            Operation::Rotate => Talk::new("Pick a pivot, then an angle from sheet +X · Esc cancels").step(step),
            Operation::Scale => Talk::new("Pick a pivot, then points at the original and desired distances").step(step),
            Operation::Mirror => {
                Talk::new("Pick two points on the mirror axis").is(&["copy"], "Keep originals", self.other)
            }
            Operation::Align => Talk::new("Pick a point, where it goes, a second point, then the way it turns").is(
                &["fit"],
                "To size",
                self.other,
            ),
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
