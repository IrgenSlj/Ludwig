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
use ludwig_book::bends::{Course, Joined};
use ludwig_book::edit::Edit;
use ludwig_book::media::{self, Lays};
use ludwig_book::model::{Body, EdgeInk, Guide, GuideTurn, LayerId, Pressure, Sample, SheetId, Stroke};
use ludwig_book::outline::{Tracer, align_edges, edgewise, trace};
use ludwig_book::paint::{self, Part};
use ludwig_book::pen::{Medium, Pen};
use ludwig_book::route::{Lands, Papers, Reach, Shown};
use ludwig_book::{dry, tape};

/// A stroke in progress (the compass builds its arcs with one too).
#[derive(Clone, Debug)]
pub(super) struct Live {
    style: Style,
    /// The layer it will lie on.
    layer: Option<LayerId>,
    pressure: Pressure,
    scale: f64,
    t0: f64,
    samples: Vec<Sample>,
    tracer: Tracer,
    aligned: Option<(Guide, EdgeInk)>,
    /// The corners it went round.
    turns: Vec<GuideTurn>,
    stabilization: Option<u32>,
    /// When a wet brush came down, in ms since 1970.
    began: Option<f64>,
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
            layer: cx.layer.clone(),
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
            began: (media::of(style.pen.medium).lays == Lays::Wash).then_some(cx.epoch_ms + p.t_ms),
            papers: Papers::of(cx.book, cx.sheet),
            reaches: Vec::new(),
        };
        live.push(p);
        live
    }

    /// A rubber `px` of the screen wide, which stays on the sheet in hand and is held to no edge. Its width lies in the stroke's scale, as
    /// sizes end before the widest circle; so it rubs as strongly at any width.
    pub(super) fn rubber(p: &Point, cx: &Cx, px: f64) -> Self {
        let pen = Pen { medium: Medium::Chalk, rubs: true, ..Pen::default() };
        let scale = cx.units_per_px * px / media::of(pen.medium).nib_px();
        let pressure = if p.pointer == Pointer::Pen { Pressure::Device } else { Pressure::Simulated };
        let mut live = Self {
            style: Style { pen, ..cx.style },
            layer: None,
            pressure,
            scale,
            t0: p.t_ms,
            samples: Vec::new(),
            tracer: Tracer::new(pen.medium, pen.size, pressure, scale),
            aligned: None,
            turns: Vec::new(),
            stabilization: None,
            began: None,
            papers: None,
            reaches: Vec::new(),
        };
        live.push(p);
        live
    }

    /// The rubber's stroke so far, once for each of these layers.
    pub(super) fn rubs(&self, layers: &[Option<LayerId>], cx: &Cx) -> Vec<Part> {
        let on = |layer: &Option<LayerId>| {
            let mut parts = paint::line(&self.tracer.live(), self.style.pen);
            dry::lie_on(&mut parts, layer.as_ref());
            tape::keep_off(cx.book, cx.sheet, layer.as_ref(), &mut parts);
            parts
        };
        layers.iter().flat_map(on).collect()
    }

    /// The same as items on those layers.
    pub(super) fn rubbed(self, layers: Vec<Option<LayerId>>, cx: &mut Cx) -> Vec<Edit> {
        let (pen, stroke) = (self.style.pen, self.stroke(Guide::Hand));
        let add = |layer| {
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            Edit::Add { sheet: cx.sheet.clone(), id, pen, layer, body: Body::Stroke(stroke.clone()) }
        };
        layers.into_iter().map(add).collect()
    }

    fn stroke(self, guide: Guide) -> Stroke {
        let (guide, edge_ink) = self.aligned.map_or((guide, None), |(g, ink)| (g, Some(ink)));
        Stroke {
            pressure: self.pressure,
            scale: self.scale,
            samples: self.samples,
            guide,
            turns: self.turns,
            edge_ink,
            stabilization: self.stabilization,
            began: self.began,
            kept: Vec::new(),
        }
    }

    /// Whether it leaves more the longer it stays.
    fn stays(&self) -> bool {
        !self.style.pen.rubs && media::of(self.style.pen.medium).stays()
    }

    /// The points come where they belong: nothing is smoothed.
    pub(super) fn held(mut self) -> Self {
        self.tracer = self.tracer.on_edge(true);
        self
    }

    pub(super) fn push(&mut self, p: &Point) {
        // A move may come later than a tick that was ahead of it.
        let last = self.samples.last().map_or(0.0, |l| l.t_ms);
        let t_ms = (p.t_ms - self.t0).max(if self.stays() { last } else { 0.0 });
        // A whole degree is finer than a hand; a sheet counts it the other way round than a screen.
        let shows = self.stays() && p.tilt_deg > 0.0;
        let toward_deg = if shows { (360.0 - p.toward_deg).round().rem_euclid(360.0) } else { 0.0 };
        let s = Sample { at: p.at, pressure: p.pressure, tilt_deg: p.tilt_deg, t_ms, toward_deg };
        // Of a wet brush and of a can it counts how long it stayed.
        let counts = self.stabilization.is_some() || self.began.is_some() || self.stays();
        if !counts && self.samples.last().is_some_and(|l| l.at == s.at) {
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
    pub(super) fn draft(&mut self, cx: &Cx) -> Outcome {
        let mut nodes = self.tracer.live();
        if let Some((guide, ink)) = self.aligned {
            align_edges(&mut nodes, guide, &self.turns, Some(ink));
        }
        if self.stays() && nodes.len() < 2 {
            // No time has gone by: a can has given nothing yet.
            return Outcome::draft(Draft::default());
        }
        let pen = self.style.pen;
        let course = Course::new(&nodes, Joined::of(pen.medium, pen.rubs, !self.turns.is_empty(), self.scale));
        let all = |kept: &[[f64; 2]]| course.stretches(&edgewise(kept, &self.turns, nodes.len()));
        let ink =
            || if self.turns.is_empty() { paint::line(&course.nodes, pen) } else { paint::stretches(&all(&[]), pen) };
        let ink = |sheet: &SheetId| {
            let mut ink = ink();
            dry::begin(&mut ink, self.began);
            dry::lie_on(&mut ink, self.layer.as_ref());
            tape::keep_off(cx.book, sheet, self.layer.as_ref(), &mut ink);
            ink
        };
        let Some((papers, ids)) = &self.papers else {
            return Outcome::draft(Draft { parts: ink(cx.sheet), hidden: Vec::new() });
        };
        // What no longer changes is followed once.
        papers.follow(&nodes[..self.tracer.frozen()], &mut self.reaches);
        let mut reaches = self.reaches.clone();
        papers.follow(&nodes, &mut reaches);
        let here = &ids[papers.picked()];
        if let [Reach { on: Lands::On(i), .. }] = reaches[..] {
            return Outcome::laid(here, std::iter::once((ids[i].clone(), ink(&ids[i]))));
        }
        let laid = ids.iter().enumerate().filter_map(|(i, id)| {
            let here = kept(&reaches, i);
            if here.is_empty() {
                return None;
            }
            let all = all(&here);
            let mut ink = paint::stretches(&all, pen);
            dry::begin(&mut ink, self.began);
            dry::lie_on(&mut ink, self.layer.as_ref());
            tape::keep_off(cx.book, id, self.layer.as_ref(), &mut ink);
            Some((id.clone(), if papers.cuts(i, &all) { paint::cut(ink) } else { ink }))
        });
        Outcome::laid(here, laid)
    }

    /// The stroke as edits, recording what guided it: one for each sheet it falls on.
    pub(super) fn into_edits(self, cx: &mut Cx, guide: Guide) -> Vec<Edit> {
        let (pen, stroke) = (self.style.pen, self.stroke(guide));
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
    /// A can is in hand: each press is a puff of its own, and none latches it.
    can: bool,
}

impl Freehand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Tool for Freehand {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        self.can = media::of(cx.style.pen.medium).stays();
        match *ev {
            Event::Begin { p, count, .. } => {
                // A second press in a series voids the pending dot; a press outside it keeps the dot.
                let kept = match self.dot.take() {
                    Some(dot) if count == 1 => dot.into_edits(cx, Guide::Hand),
                    _ => Vec::new(),
                };
                let mut live = Live::start(&p, cx, cx.stabilization);
                let draft = live.draft(cx);
                self.live = Some(live);
                Outcome { edits: kept, ..draft }
            }
            Event::Move { p } => match &mut self.live {
                Some(live) => {
                    live.along(&p, cx.guide);
                    live.draft(cx)
                }
                None => Outcome::default(),
            },
            Event::End { p, tap } => {
                let Some(mut live) = self.live.take() else { return Outcome::default() };
                live.along(&p, cx.guide);
                if tap.is_some() && !self.can {
                    let draft = live.draft(cx);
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

    fn latching(&self) -> bool {
        !self.can
    }

    fn goes_on(&self) -> bool {
        self.can && self.live.is_some()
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
