//! Freehand: the raw pen path becomes a stroke.
//!
//! A drag is a stroke when it ends, never dropped. A latched contact (double tap) draws until the press that
//! lifts the pen. A single tap is a dot, but only once its series settles: if the tap turns out to be the first
//! half of a double tap, the dot is thrown away and the latch takes over.

use super::{Cx, Draft, Event, Outcome, Style, Tool};
use crate::edit::Edit;
use crate::gesture::Point;
use crate::model::{Body, Guide, ItemId, Pressure, Sample, Stroke};
use crate::outline::Tracer;
use crate::paint;
use crate::taps::Pointer;

/// A stroke in progress.
#[derive(Clone, Debug)]
struct Live {
    style: Style,
    pressure: Pressure,
    scale: f64,
    t0: f64,
    samples: Vec<Sample>,
    tracer: Tracer,
}

impl Live {
    fn start(p: &Point, cx: &Cx) -> Self {
        let pressure = if p.pointer == Pointer::Pen { Pressure::Device } else { Pressure::Simulated };
        let style = cx.style;
        let mut live = Self {
            style,
            pressure,
            scale: cx.units_per_px,
            t0: p.t_ms,
            samples: Vec::new(),
            tracer: Tracer::new(style.pen.medium, style.pen.size, pressure, cx.units_per_px),
        };
        live.push(p);
        live
    }

    fn push(&mut self, p: &Point) {
        let s = Sample { at: p.at, pressure: p.pressure, tilt_deg: p.tilt_deg, t_ms: (p.t_ms - self.t0).max(0.0) };
        if self.samples.last().is_some_and(|l| l.at == s.at) {
            return;
        }
        self.samples.push(s);
        self.tracer.push(s);
    }

    fn draft(&self) -> Draft {
        Draft { parts: paint::line(&self.tracer.live(), self.style.pen), hidden: Vec::new() }
    }

    fn into_edit(self, cx: &mut Cx) -> Edit {
        let id: ItemId = cx.ids.item(cx.book.sheet(cx.sheet));
        let body = Body::Stroke(Stroke {
            pressure: self.pressure,
            scale: self.scale,
            samples: self.samples,
            guide: Guide::Hand,
        });
        Edit::Add { sheet: cx.sheet.clone(), id, pen: self.style.pen, body }
    }
}

/// The freehand tool.
#[derive(Clone, Debug, Default)]
pub struct Freehand {
    live: Option<Live>,
    /// A tap waiting for its series to settle before it becomes a dot.
    dot: Option<Live>,
}

impl Freehand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Tool for Freehand {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, count, .. } => {
                // A second press in a series voids the pending dot; a press outside it keeps the dot.
                let kept = match self.dot.take() {
                    Some(dot) if count == 1 => vec![dot.into_edit(cx)],
                    _ => Vec::new(),
                };
                let live = Live::start(&p, cx);
                let draft = live.draft();
                self.live = Some(live);
                Outcome { edits: kept, draft: Some(draft), shift: None }
            }
            Event::Move { p } => match &mut self.live {
                Some(live) => {
                    live.push(&p);
                    Outcome::draft(live.draft())
                }
                None => Outcome::default(),
            },
            Event::End { p, tap } => {
                let Some(mut live) = self.live.take() else { return Outcome::default() };
                live.push(&p);
                if tap.is_some() {
                    let draft = live.draft();
                    self.dot = Some(live);
                    return Outcome::draft(draft);
                }
                Outcome::commit(vec![live.into_edit(cx)])
            }
            Event::Cancel => {
                self.live = None;
                Outcome::clear()
            }
            Event::Settled { count, .. } => match self.dot.take() {
                Some(dot) if count == 1 => Outcome::commit(vec![dot.into_edit(cx)]),
                Some(_) => Outcome::clear(),
                None => Outcome::default(),
            },
            Event::Hover { .. } => Outcome::default(),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.live = None;
        self.dot = None;
        Outcome::clear()
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.live = None;
        match self.dot.take() {
            Some(dot) => Outcome::commit(vec![dot.into_edit(cx)]),
            None => Outcome::clear(),
        }
    }
}
