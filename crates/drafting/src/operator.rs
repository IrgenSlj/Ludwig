//! Two-point motions on the active selection.

use crate::mark;
use crate::refs::{Fault, TOL};
use crate::tool::{POLAR_DEG, picked, target};
use crate::transform::{carried_item, carry};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_math::angle;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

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
                let degrees = angle::degrees(by);
                let step = f64::from(POLAR_DEG);
                let polar = (degrees / step).round() as i32 * i32::from(POLAR_DEG);
                // A snapped point on a guide can still differ by a rounding unit.
                let degrees =
                    if angle::degree(polar).vec().cross(by).abs() <= TOL.mm() { f64::from(polar) } else { degrees };
                rotation(base, degrees)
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
                return match carry_selection(cx, &self.items, &motion, self.copies()) {
                    Ok(edits) => Outcome::done(edits),
                    Err(_) => Outcome::clear(),
                };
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
        if matches!(self.op, Operation::Mirror | Operation::Align) && *act == Act::Cycle {
            self.other = !self.other;
            Outcome::draft(self.draft(cx))
        } else {
            Outcome::default()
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
        match self.op {
            Operation::Move | Operation::Copy => Talk::new("Pick a base point, then a destination · Esc cancels"),
            Operation::Rotate => Talk::new("Pick a pivot, then an angle from sheet +X · Esc cancels"),
            Operation::Scale => Talk::new("Pick a pivot, then points at the original and desired distances"),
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
