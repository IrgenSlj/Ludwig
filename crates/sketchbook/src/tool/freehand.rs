//! Freehand: the raw pen path becomes a stroke.
//!
//! A stroke held to an instrument's edge arrives with its points already on the edge; it records what held it
//! ([`Cx::guide`]).
//!
//! A drag is a stroke when it ends, never dropped. A latched contact (double tap) draws until the press that
//! lifts the pen. A single tap is a dot, but only once its series settles: if the tap turns out to be the first
//! half of a double tap, the dot is thrown away and the latch takes over.
//!
//! A stroke that crosses papers is kept as one item a sheet, with the stretches that fall on it ([`ludwig_book::route`]), all in
//! one undo step.

use super::{Cx, Draft, Event, Outcome, Style, Tool};
use crate::gesture::Point;
use crate::taps::Pointer;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Body, EdgeInk, Guide, GuideTurn, Pressure, Sample, SheetId, Stroke};
use ludwig_book::outline::{Tracer, align_edges, edgewise, stretches, trace};
use ludwig_book::paint;
use ludwig_book::route::{Lands, Papers, Reach, Shown};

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
    /// The corners it went round.
    turns: Vec<GuideTurn>,
    stabilization: Option<u32>,
    /// The sheets as the stroke began, if there are others to cross, and where what no longer changes of it falls.
    papers: Option<Shown>,
    reaches: Vec<Reach>,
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
            turns: Vec::new(),
            stabilization,
            papers: Papers::of(cx.book, cx.sheet),
            reaches: Vec::new(),
        };
        live.push(p);
        live
    }

    /// The points come where they belong: nothing is smoothed.
    pub(super) fn held(mut self) -> Self {
        self.tracer = self.tracer.on_edge(true);
        self
    }

    pub(super) fn push(&mut self, p: &Point) {
        let s = Sample { at: p.at, pressure: p.pressure, tilt_deg: p.tilt_deg, t_ms: (p.t_ms - self.t0).max(0.0) };
        if self.stabilization.is_none() && self.samples.last().is_some_and(|l| l.at == s.at) {
            return;
        }
        self.samples.push(s);
        self.tracer.push(s);
    }

    /// The stroke's next point. The first one held to another edge of the instrument is the corner itself.
    fn along(&mut self, p: &Point, guide: Guide) {
        self.push(p);
        let Some((first, _)) = self.aligned else { return };
        if self.turns.last().map_or(first, |t| t.guide) != guide {
            self.turns.push(GuideTurn { from: self.samples.len().saturating_sub(1) as u32, guide });
        }
    }

    /// The stroke so far, each stretch on the sheet it falls on.
    pub(super) fn draft(&mut self) -> Outcome {
        let mut nodes = self.tracer.live();
        if let Some((guide, ink)) = self.aligned {
            align_edges(&mut nodes, guide, &self.turns, Some(ink));
        }
        let pen = self.style.pen;
        let all = |kept: &[[f64; 2]]| stretches(&nodes, &edgewise(kept, &self.turns, nodes.len()));
        let ink = || if self.turns.is_empty() { paint::line(&nodes, pen) } else { paint::stretches(&all(&[]), pen) };
        let Some((papers, ids)) = &self.papers else {
            return Outcome::draft(Draft { parts: ink(), hidden: Vec::new() });
        };
        // What no longer changes is followed once.
        papers.follow(&nodes[..self.tracer.frozen()], &mut self.reaches);
        let mut reaches = self.reaches.clone();
        papers.follow(&nodes, &mut reaches);
        let here = &ids[papers.picked()];
        if let [Reach { on: Lands::On(i), .. }] = reaches[..] {
            return Outcome::laid(here, std::iter::once((ids[i].clone(), ink())));
        }
        let laid = ids.iter().enumerate().filter_map(|(i, id)| {
            let here = kept(&reaches, i);
            if here.is_empty() {
                return None;
            }
            let all = all(&here);
            let ink = paint::stretches(&all, pen);
            Some((id.clone(), if papers.cuts(i, &all) { paint::cut(ink) } else { ink }))
        });
        Outcome::laid(here, laid)
    }

    /// The stroke as edits, recording what guided it: one for each sheet it falls on.
    pub(super) fn into_edits(self, cx: &mut Cx, guide: Guide) -> Vec<Edit> {
        let (guide, edge_ink) = self.aligned.map_or((guide, None), |(g, ink)| (g, Some(ink)));
        let pen = self.style.pen;
        let stroke = Stroke {
            pressure: self.pressure,
            scale: self.scale,
            samples: self.samples,
            guide,
            turns: self.turns,
            edge_ink,
            stabilization: self.stabilization,
            kept: Vec::new(),
        };
        let layer = cx.layer.clone();
        let mut add = |sheet: &SheetId, stroke: Stroke| {
            let id = cx.ids.item(cx.book.sheet(sheet));
            Edit::Add { sheet: sheet.clone(), id, pen, layer: layer.clone(), body: Body::Stroke(stroke) }
        };
        // The sheets as they are now: one may have been hidden or moved while the pen was down.
        let Some((papers, ids)) = Papers::of(cx.book, cx.sheet) else { return vec![add(cx.sheet, stroke)] };
        let mut reaches = Vec::new();
        papers.follow(&trace(pen.medium, pen.size, &stroke), &mut reaches);
        if let [Reach { on: Lands::On(i), .. }] = reaches[..] {
            return vec![add(&ids[i], stroke)];
        }
        let sheets = ids.iter().enumerate().map(|(i, id)| (id, kept(&reaches, i))).filter(|(_, kept)| !kept.is_empty());
        sheets.map(|(id, kept)| add(id, Stroke { kept, ..stroke.clone() })).collect()
    }
}

/// The stretches that fall on the sheet at `i`, as [`Stroke::kept`] has them.
fn kept(reaches: &[Reach], i: usize) -> Vec<[f64; 2]> {
    reaches.iter().filter(|r| r.on == Lands::On(i)).map(|r| [r.from, r.to]).collect()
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
                    Some(dot) if count == 1 => dot.into_edits(cx, Guide::Hand),
                    _ => Vec::new(),
                };
                let mut live = Live::start(&p, cx, cx.stabilization);
                let draft = live.draft();
                self.live = Some(live);
                Outcome { edits: kept, ..draft }
            }
            Event::Move { p } => match &mut self.live {
                Some(live) => {
                    live.along(&p, cx.guide);
                    live.draft()
                }
                None => Outcome::default(),
            },
            Event::End { p, tap } => {
                let Some(mut live) = self.live.take() else { return Outcome::default() };
                live.along(&p, cx.guide);
                if tap.is_some() {
                    let draft = live.draft();
                    self.dot = Some(live);
                    return draft;
                }
                let guide = cx.guide;
                Outcome::commit(live.into_edits(cx, guide))
            }
            Event::Cancel => {
                self.live = None;
                Outcome::clear()
            }
            Event::Settled { count, .. } => match self.dot.take() {
                Some(dot) if count == 1 => Outcome::commit(dot.into_edits(cx, Guide::Hand)),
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

    fn crosses_papers(&self) -> bool {
        self.live.is_some()
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        self.live = None;
        match self.dot.take() {
            Some(dot) => Outcome::commit(dot.into_edits(cx, Guide::Hand)),
            None => Outcome::clear(),
        }
    }
}
