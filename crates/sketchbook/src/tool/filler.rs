//! Fill: lays a section liner, wash or screen tone.
//!
//! A drag draws the boundary freehand (a lasso) and fills it when the contact ends. A tap fills the closed region
//! around it ([`Region::at`]); hovering previews that region. The pattern comes from the style, the colour and
//! density from the pen.

use super::{Cx, Draft, Event, Outcome, Region, Tool};
use crate::V2;
use crate::edit::Edit;
use crate::fill::{self, Pattern};
use crate::model::{Body, Fill};
use crate::paint::{self, Geom, Part};

/// The fewest lasso points that make a boundary.
const MIN_LASSO: usize = 3;

/// The fill tool.
#[derive(Clone, Debug, Default)]
pub struct Filler {
    lasso: Vec<V2>,
    /// A tap waiting for its series to settle, so a double tap can latch instead.
    tap: Option<V2>,
}

impl Filler {
    pub fn new() -> Self {
        Self::default()
    }

    fn body(pattern: Pattern, region: Region, cx: &Cx) -> Option<Body> {
        let f = Fill { pattern, boundary: region.boundary, holes: region.holes, scale: cx.units_per_px };
        (fill::area(&f) > 0.0).then_some(Body::Fill(f))
    }

    fn commit(body: Option<Body>, cx: &mut Cx) -> Outcome {
        let Some(body) = body else { return Outcome::clear() };
        let id = cx.ids.item(cx.book.sheet(cx.sheet));
        Outcome::commit(vec![Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, body }])
    }

    /// The region previewed as it would be filled, with its outline on top.
    fn preview(region: &Region, cx: &Cx) -> Draft {
        let f = Fill {
            pattern: cx.style.pattern,
            boundary: region.boundary.clone(),
            holes: region.holes.clone(),
            scale: cx.units_per_px,
        };
        let mut parts = paint::fill(&f, cx.style.pen, &|p| p, 1.0);
        let c = paint::colour(cx.style.pen);
        parts.extend(fill::rings(&f).map(|r| Part { geom: Geom::Frame(r.to_vec()), colour: c }));
        Draft { parts, hidden: Vec::new() }
    }

    fn lasso_draft(&self, cx: &Cx) -> Draft {
        let c = paint::colour(cx.style.pen);
        Draft { parts: vec![Part { geom: Geom::Frame(self.lasso.clone()), colour: c }], hidden: Vec::new() }
    }
}

impl Tool for Filler {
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
                if tap.is_some() {
                    self.tap = Some(p.at);
                    return Outcome::default();
                }
                if lasso.len() < MIN_LASSO {
                    return Outcome::clear();
                }
                let body = Self::body(cx.style.pattern, Region { boundary: lasso, holes: Vec::new() }, cx);
                Self::commit(body, cx)
            }
            Event::Cancel => {
                self.lasso.clear();
                Outcome::clear()
            }
            Event::Settled { count, .. } => match self.tap.take() {
                Some(at) if count == 1 => {
                    let body = Region::at(cx, at).and_then(|r| Self::body(cx.style.pattern, r, cx));
                    Self::commit(body, cx)
                }
                _ => Outcome::default(),
            },
            Event::Hover { p } => match Region::at(cx, p.at) {
                Some(r) => Outcome::draft(Self::preview(&r, cx)),
                None => Outcome::clear(),
            },
        }
    }

    fn abort(&mut self) -> Outcome {
        self.lasso.clear();
        self.tap = None;
        Outcome::clear()
    }

    fn aided(&self) -> bool {
        false
    }
}
