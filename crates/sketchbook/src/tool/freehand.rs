//! Freehand: the raw pen path becomes a stroke.
//!
//! A stroke held to an instrument's edge arrives with its points already on the edge; it records what held it
//! ([`Cx::guide`]).
//!
//! A drag is a stroke when it ends, never dropped. A latched contact (double tap) draws until the press that
//! lifts the pen. A single tap is a dot, but only once its series settles: if the tap turns out to be the first
//! half of a double tap, the dot is thrown away and the latch takes over.

use super::{Cx, Draft, Event, Outcome, Style, Tool};
use crate::edit::Edit;
use crate::gesture::Point;
use crate::model::{Body, EdgeInk, Guide, ItemId, Pressure, Sample, Stroke};
use crate::outline::{Tracer, align_edge};
use crate::paint;
use crate::taps::Pointer;

/// A stroke in progress (the compass builds its arcs with one too).
#[derive(Clone, Debug)]
pub(super) struct Live {
    style: Style,
    pressure: Pressure,
    scale: f64,
    t0: f64,
    samples: Vec<Sample>,
    tracer: Tracer,
    aligned: Option<(Guide, EdgeInk)>,
    stabilization: Option<u32>,
}

impl Live {
    pub(super) fn start(p: &Point, cx: &Cx, stabilization: Option<u32>) -> Self {
        let pressure = if p.pointer == Pointer::Pen { Pressure::Device } else { Pressure::Simulated };
        let style = cx.style;
        let mut live = Self {
            style,
            pressure,
            scale: cx.units_per_px,
            t0: p.t_ms,
            samples: Vec::new(),
            tracer: Tracer::new(style.pen.medium, style.pen.size, pressure, cx.units_per_px)
                .on_edge(cx.edge_ink.is_some())
                .stabilized(stabilization),
            aligned: cx.edge_ink.map(|ink| (cx.guide, ink)),
            stabilization,
        };
        live.push(p);
        live
    }

    pub(super) fn push(&mut self, p: &Point) {
        let s = Sample { at: p.at, pressure: p.pressure, tilt_deg: p.tilt_deg, t_ms: (p.t_ms - self.t0).max(0.0) };
        if self.stabilization.is_none() && self.samples.last().is_some_and(|l| l.at == s.at) {
            return;
        }
        self.samples.push(s);
        self.tracer.push(s);
    }

    pub(super) fn draft(&self) -> Draft {
        let mut nodes = self.tracer.live();
        if let Some((guide, ink)) = self.aligned {
            align_edge(&mut nodes, guide, Some(ink));
        }
        Draft { parts: paint::line(&nodes, self.style.pen), hidden: Vec::new() }
    }

    /// The stroke as an edit, recording what guided it.
    pub(super) fn into_edit(self, cx: &mut Cx, guide: Guide) -> Edit {
        let id: ItemId = cx.ids.item(cx.book.sheet(cx.sheet));
        let (guide, edge_ink) = self.aligned.map_or((guide, None), |(g, ink)| (g, Some(ink)));
        let body = Body::Stroke(Stroke {
            pressure: self.pressure,
            scale: self.scale,
            samples: self.samples,
            guide,
            edge_ink,
            stabilization: self.stabilization,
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
                    Some(dot) if count == 1 => vec![dot.into_edit(cx, Guide::Hand)],
                    _ => Vec::new(),
                };
                let live = Live::start(&p, cx, cx.stabilization);
                let draft = live.draft();
                self.live = Some(live);
                Outcome { edits: kept, draft: Some(draft), ..Outcome::default() }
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
                let guide = cx.guide;
                Outcome::commit(vec![live.into_edit(cx, guide)])
            }
            Event::Cancel => {
                self.live = None;
                Outcome::clear()
            }
            Event::Settled { count, .. } => match self.dot.take() {
                Some(dot) if count == 1 => Outcome::commit(vec![dot.into_edit(cx, Guide::Hand)]),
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

    fn busy(&self) -> bool {
        self.live.is_some() || self.dot.is_some()
    }

    fn guided(&self) -> bool {
        true
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.live = None;
        match self.dot.take() {
            Some(dot) => Outcome::commit(vec![dot.into_edit(cx, Guide::Hand)]),
            None => Outcome::clear(),
        }
    }
}
