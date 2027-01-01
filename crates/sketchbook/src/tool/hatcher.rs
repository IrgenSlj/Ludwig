//! Hatch: lays a line pattern, a solid tone or a screen in a closed region.
//!
//! A drag draws the boundary freehand (a lasso) and hatches it when the contact ends. A tap hatches the closed region
//! around it; hovering previews that region, and where closed shapes overlap or nest, Tab steps the preview through
//! the regions around the pointer, smallest first ([`Region::around`]). The pattern comes from the style, the
//! colour and density from the pen.
//!
//! The stencil (7.2) takes its shape the same way, and lays a card over the sheet with that shape cut out of it. A tap on one that lies there
//! takes it off, as it does with tape ([`Taper`]).

use super::talk::{Talk, Where};
use super::taper::{self, Taper, WIDE_PX};
use super::{Act, Cx, Draft, Event, Outcome, Region, Status, Tool, sliver};
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::hatch::{self, Pattern};
use ludwig_book::model::{Body, Fill, Hatch};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::Pen;
use ludwig_book::tape;

/// The fewest lasso points that make a boundary.
const MIN_LASSO: usize = 3;
/// How far a stencil goes beyond its shape: so many widths of a tape.
const BEYOND: f64 = 2.0;

/// The hatch tool.
#[derive(Clone, Debug, Default)]
pub struct Hatcher {
    /// It cuts stencils.
    cuts: bool,
    lasso: Vec<Point2>,
    /// A tap waiting for its series to settle, so a double tap can latch instead.
    tap: Option<Point2>,
    /// The regions around the pointer, smallest first, and which one the preview shows.
    around: Vec<Region>,
    choice: usize,
}

impl Hatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// The tool that cuts a region out of a card.
    pub fn stencils() -> Self {
        Self { cuts: true, ..Self::default() }
    }

    /// What it lays for a region.
    fn lays(&self, region: Region, cx: &Cx) -> Option<(Pen, Body)> {
        if self.cuts {
            return Self::card(&region, cx).map(|card| (tape::board(), Body::Hatch(card)));
        }
        Self::body(cx.style.pattern, region, cx).map(|body| (cx.style.pen, body))
    }

    fn card(region: &Region, cx: &Cx) -> Option<Hatch> {
        let wide = BEYOND * WIDE_PX * cx.style.radius.factor() * cx.units_per_px;
        tape::card(region.boundary.clone(), wide, cx.units_per_px)
    }

    pub(super) fn body(pattern: Pattern, region: Region, cx: &Cx) -> Option<Body> {
        let (boundary, holes, scale) = (region.boundary, region.holes, cx.nib());
        let f = Hatch { fill: Fill::Pattern(pattern), boundary, holes, spans: Vec::new(), scale };
        (hatch::area(&f) > 0.0).then_some(Body::Hatch(f))
    }

    fn commit(lays: Option<(Pen, Body)>, cx: &mut Cx) -> Outcome {
        let Some((pen, body)) = lays else { return Outcome::clear() };
        let id = cx.ids.item(cx.book.sheet(cx.sheet));
        Outcome::commit(vec![Edit::Add { sheet: cx.sheet.clone(), id, pen, layer: cx.layer.clone(), body }])
    }

    /// The region previewed as it would be filled, with its outline on top.
    pub(super) fn preview(region: &Region, cx: &Cx) -> Draft {
        let f = Hatch {
            fill: Fill::Pattern(cx.style.pattern),
            boundary: region.boundary.clone(),
            holes: region.holes.clone(),
            spans: Vec::new(),
            scale: cx.nib(),
        };
        let mut parts = paint::hatch(&f, cx.style.pen, &|p| p, 1.0);
        let c = paint::colour(cx.style.pen);
        parts.extend(hatch::loops(&f).iter().map(|r| Part { geom: Geom::Frame(r.vertices.to_vec()), colour: c }));
        Draft { parts, hidden: Vec::new() }
    }

    /// The preview of the chosen region around the pointer, if any.
    fn shown(&self, cx: &Cx) -> Outcome {
        match self.around.get(self.choice) {
            Some(r) if self.cuts => {
                let parts = Self::card(r, cx).map(|card| paint::hatch(&card, tape::board(), &|p| p, 1.0));
                Outcome::draft(Draft { parts: parts.unwrap_or_default(), hidden: Vec::new() })
            }
            Some(r) => Outcome::draft(Self::preview(r, cx)),
            None => Outcome::clear(),
        }
    }

    fn lasso_draft(&self, cx: &Cx) -> Draft {
        let c = paint::colour(cx.style.pen);
        Draft { parts: vec![Part { geom: Geom::Frame(self.lasso.clone()), colour: c }], hidden: Vec::new() }
    }
}

impl Tool for Hatcher {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.tap = None;
                self.lasso = vec![p.at];
                Outcome::default()
            }
            Event::Move { p } => {
                if self.lasso.is_empty() {
                    return Outcome::default();
                }
                if self.lasso.last() != Some(&p.at) {
                    self.lasso.push(p.at);
                }
                Outcome::draft(self.lasso_draft(cx))
            }
            Event::End { p, tap } => {
                let lasso = std::mem::take(&mut self.lasso);
                if self.cuts && tap.is_some() && taper::lying(cx, p.at).is_some() {
                    return Taper::take_off(p.at, cx);
                }
                if tap.is_some() {
                    self.tap = Some(p.at);
                    return Outcome::default();
                }
                if lasso.len() < MIN_LASSO || sliver(&lasso, cx.units_per_px) {
                    return Outcome::clear();
                }
                let lays = self.lays(Region { boundary: lasso, holes: Vec::new() }, cx);
                Self::commit(lays, cx)
            }
            Event::Cancel => {
                self.lasso.clear();
                Outcome::clear()
            }
            Event::Settled { count, .. } => match self.tap.take() {
                Some(at) if count == 1 => {
                    // The region the preview showed, if the tap is where the preview was.
                    let mut around = Region::around(cx, at);
                    let i = if around == self.around { self.choice } else { 0 };
                    let region = (i < around.len()).then(|| around.swap_remove(i));
                    self.around.clear();
                    let lays = region.and_then(|r| self.lays(r, cx));
                    Self::commit(lays, cx)
                }
                _ => Outcome::default(),
            },
            Event::Hover { p } if self.cuts && taper::lying(cx, p.at).is_some() => {
                self.around.clear();
                Taper::hovers(p.at, cx)
            }
            Event::Hover { p } => {
                let around = Region::around(cx, p.at);
                if around != self.around {
                    self.around = around;
                    self.choice = 0;
                }
                self.shown(cx)
            }
        }
    }

    fn abort(&mut self) -> Outcome {
        self.lasso.clear();
        self.tap = None;
        self.around.clear();
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.lasso.is_empty() || self.tap.is_some()
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle || self.around.len() < 2 {
            return Outcome::default();
        }
        self.choice = (self.choice + 1) % self.around.len();
        self.shown(cx)
    }

    fn status(&self) -> Status {
        let n = self.around.len();
        Status { choice: (n > 1).then_some([self.choice, n]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::default().of_several(self.status().choice)
    }

    fn aided(&self) -> bool {
        false
    }
}
