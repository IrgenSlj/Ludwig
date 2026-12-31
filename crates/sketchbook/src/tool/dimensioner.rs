//! Dimension (G4): a drag between two points lays a plain dimension in the pen. Where the sheet is to scale its
//! number is the length, shown as it is dragged. It is kept at once; where the sheet is not to scale its number is
//! left empty and opens to be typed (the client's text field, as for a note). A tap on a dimension opens its
//! number; Enter, a press elsewhere or another tool keeps what was typed as one more step, but for the words of a new leader,
//! which are one step with its arrow, and Escape drops it.

use super::talk::{Talk, Where};
use super::{Act, Cx, Draft, Editing, Event, Outcome, Status, Tool, under};
use crate::taps::NEAR_PX;
use crate::{Point2, Vec2};
use ludwig_book::dimension;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Body, Dimension, DimensionKind, ItemId, Number, Place};
use ludwig_book::paint::{self, Geom, Part, SELECT};
use ludwig_book::pen::Pen;

/// The shortest drag that lays a dimension, screen px.
const LEAST_PX: f64 = 4.0;

/// A number open for typing.
#[derive(Clone, Debug)]
struct Open {
    id: ItemId,
    /// As it lies on the sheet.
    dim: Dimension,
    pen: Pen,
    /// The number when opened, to keep nothing when it is unchanged.
    was: String,
    /// It was laid just now: what is typed belongs to that step.
    laid: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Dimensioner {
    from: Option<Point2>,
    open: Option<Open>,
}

impl Dimensioner {
    pub fn new() -> Self {
        Self::default()
    }

    /// A dimension of `kind` from `a` to `b`, and to `c` for an angle or an arc length, in the pen at this zoom, for
    /// the pad and Ludwig alike. Where it can be measured, an angle on any sheet and a length where the sheet is to
    /// scale, its number is measured as `number` says and stays measured (the writer measures it again when its
    /// points or the sheet's scale change); elsewhere it is left empty, to be typed.
    pub fn laid(kind: DimensionKind, a: Point2, b: Point2, c: Option<Point2>, number: Number, cx: &Cx) -> Dimension {
        let mut d = Dimension { kind, c, ..Dimension::new(a, b, String::new(), cx.em(), cx.nib()) };
        let measured = Dimension { number, ..d.clone() };
        if let Some(text) = cx.active().and_then(|s| measured.measured(&s.head.anchor)).filter(|t| !t.is_empty()) {
            (d.number, d.text) = (number, text);
        }
        d
    }

    /// Opens the number of the dimension `id`, which is laid with it, for typing.
    pub fn open(&mut self, id: ItemId, dim: Dimension, pen: Pen) -> Outcome {
        self.open = Some(Open { id, was: dim.text.clone(), dim, pen, laid: true });
        self.draft()
    }

    /// Opens the number of the dimension `id` where `p` is on it, for the tool that selects.
    pub(super) fn open_number(&mut self, id: &ItemId, p: Point2, cx: &Cx) -> Option<Outcome> {
        let item = cx.active()?.item(id)?;
        let Body::Dimension(d) = &item.body else { return None };
        let dim = d.placed(&item.place);
        let [top, right, _, base] = dimension::slot(&dim).corners;
        let near = NEAR_PX * cx.units_per_px;
        let on = |to: Point2| {
            let (side, at) = (to - top, p - top);
            let along = at.dot(side) / side.length();
            along >= -near && along <= side.length() + near
        };
        (on(right) && on(base)).then(|| {
            let (was, pen) = (dim.text.clone(), cx.book.pen(item));
            self.open = Some(Open { id: id.clone(), was, dim, pen, laid: false });
            self.draft()
        })
    }

    fn drag(a: Point2, b: Point2, cx: &Cx) -> Outcome {
        let d = Self::laid(DimensionKind::Aligned, a, b, None, Number::Readout, cx);
        Outcome::draft(Draft { parts: paint::dimension(&d, cx.style.pen, &Place::IDENTITY), hidden: Vec::new() })
    }

    /// Keeps the dimension dragged from `a` to `b`; with no length its number opens to be typed.
    fn lay(&mut self, a: Point2, b: Point2, cx: &mut Cx) -> Outcome {
        if a.distance(b) < LEAST_PX * cx.units_per_px {
            return Outcome::clear();
        }
        let dim = Self::laid(DimensionKind::Aligned, a, b, None, Number::Readout, cx);
        let (pen, id, sheet) = (cx.style.pen, cx.ids.item(cx.book.sheet(cx.sheet)), cx.sheet.clone());
        let shown = if dim.text.is_empty() { self.open(id.clone(), dim.clone(), pen) } else { self.draft() };
        Outcome {
            edits: vec![Edit::Add { id, sheet, pen, layer: cx.layer.clone(), body: Body::Dimension(dim) }],
            ..shown
        }
    }

    /// Opens the number of the dimension under `p`, if there is one.
    fn open_at(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        let ids = under(cx, p);
        let Some(sheet) = cx.active() else { return Outcome::default() };
        self.open = ids.iter().filter_map(|id| sheet.item(id)).find_map(|item| match &item.body {
            Body::Dimension(d) => Some(Open {
                id: ItemId(item.meta.id.clone()),
                dim: d.placed(&item.place),
                pen: cx.book.pen(item),
                was: d.text.clone(),
                laid: false,
            }),
            _ => None,
        });
        self.draft()
    }

    /// Keeps what was typed, trimmed.
    fn close(&mut self, cx: &mut Cx) -> Outcome {
        let Some(Open { id, dim, was, laid, .. }) = self.open.take() else { return Outcome::clear() };
        let text = dim.text.trim().to_owned();
        let sheet = cx.sheet.clone();
        let edits = if text == was { Vec::new() } else { vec![Edit::Retext { sheet, id, text, extent: Vec2::ZERO }] };
        // An arrow says nothing without its words; a dimension stands without a number, so that is a step of its own.
        Outcome { ends: laid && dim.kind == DimensionKind::Leader, ..Outcome::commit(edits) }
    }

    /// The open dimension without its number (the client's field shows it) and a frame around the number's place;
    /// the dimension as stored is hidden meanwhile.
    fn draft(&self) -> Outcome {
        let Some(o) = &self.open else { return Outcome::clear() };
        let mut parts = paint::dimension(&Dimension { text: String::new(), ..o.dim.clone() }, o.pen, &Place::IDENTITY);
        let ring = dimension::slot(&o.dim).corners.to_vec();
        parts.push(Part { geom: Geom::Frame(ring), colour: SELECT });
        Outcome::draft(Draft { parts, hidden: vec![o.id.clone()] })
    }
}

impl Tool for Dimensioner {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.from = Some(p.at);
                // A press away from an open number keeps it.
                if self.open.is_some() { self.close(cx) } else { Outcome::default() }
            }
            Event::Move { p } => match self.from {
                Some(a) => Self::drag(a, p.at, cx),
                None => Outcome::default(),
            },
            Event::End { p, tap } => match (self.from.take(), tap) {
                (Some(_), Some(_)) => match self.open_at(p.at, cx) {
                    _ if self.open.is_none() => Outcome::refusal("drag from one point to the other"),
                    shown => shown,
                },
                (Some(a), None) => self.lay(a, p.at, cx),
                (None, _) => Outcome::default(),
            },
            Event::Cancel => {
                self.from = None;
                self.draft()
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.close(cx)
    }

    fn abort(&mut self) -> Outcome {
        *self = Self::default();
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.from.is_some() || self.open.is_some()
    }

    fn latching(&self) -> bool {
        false
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new(match &self.open {
            Some(o) if o.dim.kind == DimensionKind::Leader => "Type the words · Enter keeps them",
            Some(_) => "Type the number · Enter keeps it",
            None => "Drag from one point to the other · click a dimension to write its number",
        })
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        let (Act::Text { text, .. }, Some(open)) = (act, &mut self.open) else { return Outcome::default() };
        open.dim.text = text.clone();
        self.draft()
    }

    fn status(&self) -> Status {
        let editing = self.open.as_ref().map(|o| Editing {
            at: dimension::slot(&o.dim).frame[0],
            em: o.dim.em,
            text: o.dim.text.clone(),
            paper: None,
            line: true,
            cell: None,
            wrap: None,
        });
        Status { editing, ..Status::default() }
    }
}
