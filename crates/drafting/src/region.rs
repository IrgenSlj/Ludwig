//! Regions of the sheet's exact curves (docs/PLANE.md M11): the face under a point, cut from the arrangement of
//! every path on the sheet (`ludwig_plane::region`), and its loops as closed paths.
//!
//! Boundary keeps one closed path per loop of the face, its outline counter-clockwise first and then each hole
//! clockwise, every span as the arrangement cut it. A pick and a call find the face from the point alone, so the
//! hand and the call make the same paths to the bit. A point in no face is refused with the open ends nearest it,
//! where the region leaks.
//!
//! A native build finds the face itself. The page's drafting module is built without the feature `analysis`, so it
//! does not link the arrangement: it asks its host, whose analysis module answers in exact bytes (11.4a), and says
//! so until that module has loaded.

use crate::refs::{Curves, Ref, TOL};
use crate::tool::add;
use ludwig_plane::curve::Curve;
use ludwig_plane::graph::Refusal;
use ludwig_plane::path::Path;
use ludwig_plane::region::{self, Miss};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::json::{self, Fields, Value};
use ludwig_sketchbook::model::{self, Place};
use ludwig_sketchbook::paint;
use ludwig_sketchbook::tool::{Cx, Draft, Event, Outcome, Tool};

/// A host's answer to a region question, both in exact bytes (`ludwig_plane::region::serve`), or `None` while it
/// cannot answer.
pub type Analysis = fn(&[u8]) -> Option<Vec<u8>>;

#[cfg(not(feature = "analysis"))]
thread_local! {
    static ANALYSIS: std::cell::Cell<Option<Analysis>> = const { std::cell::Cell::new(None) };
}

/// Sends region questions to `ask` in a build without the feature `analysis`, as the page's drafting module. A
/// native build answers them itself and never asks.
pub fn analysis(ask: Analysis) {
    #[cfg(not(feature = "analysis"))]
    ANALYSIS.set(Some(ask));
    #[cfg(feature = "analysis")]
    let _ = ask;
}

/// Why a point gives no region.
#[cfg_attr(feature = "analysis", allow(dead_code))]
enum Lack {
    Miss(Miss),
    /// The host's analysis module has not loaded.
    Absent,
    /// The host's answer is from another build.
    Foreign,
}

impl Lack {
    /// The hand's short refusal.
    fn hand(&self) -> &'static str {
        match self {
            Lack::Miss(Miss::Arrange(_)) => "the sheet's curves meet too closely to find a region",
            Lack::Miss(Miss::Open(_)) => "pick inside a closed region",
            Lack::Absent => "the region tools have not loaded yet",
            Lack::Foreign => "the region tools are from another version: reload the page",
        }
    }

    /// The call's refusal, naming where it fails. Numbers go through the book's writer, not core's float printer.
    fn call(&self) -> String {
        let at = |p: &Point2| format!("({}, {})", json::to_string(&p.x), json::to_string(&p.y));
        match self {
            Lack::Miss(Miss::Arrange(Refusal::Crowded { at: p, .. })) => {
                format!("two points crowd {} within resolution", at(p))
            }
            Lack::Miss(Miss::Arrange(Refusal::MissedTouch { at: p } | Refusal::SameCarrier { at: p })) => {
                format!("curves leave {} on one tangent", at(p))
            }
            Lack::Miss(Miss::Arrange(Refusal::Faces { at: p })) => format!("the faces do not close at {}", at(p)),
            Lack::Miss(Miss::Open(ends)) => {
                let mut text = String::from("the point is in no closed region");
                for (i, p) in ends.iter().enumerate() {
                    text += if i == 0 { "; it is open at " } else { " and " };
                    text += &at(p);
                }
                text
            }
            lack => lack.hand().into(),
        }
    }
}

/// The loops of the face under `p`.
fn boundary(curves: &Curves, p: Point2) -> Result<Vec<Path>, Lack> {
    let all: Vec<Curve> = curves.iter().map(|(_, c)| *c).collect();
    #[cfg(feature = "analysis")]
    let found = region::find(&all, p, TOL);
    #[cfg(not(feature = "analysis"))]
    let found = {
        let ask = ANALYSIS.get().ok_or(Lack::Absent)?;
        let bytes = ask(&region::ask(&all, p, TOL)).ok_or(Lack::Absent)?;
        region::answer(&bytes, TOL).ok_or(Lack::Foreign)?
    };
    found.map(|r| r.loops).map_err(Lack::Miss)
}

/// Keep the loops of the face under a point: `{"at": ref}`.
pub(crate) fn boundary_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let at: Ref = fields.req("at").map_err(|e| e.to_string())?;
    let curves = crate::call::curves(cx);
    let p = curves.resolve(&at, TOL).ok_or("reference at does not resolve on the sheet's curves")?;
    let paths = boundary(&curves, p).map_err(|m| m.call())?;
    let (pen, scale) = (cx.style.pen, cx.units_per_px);
    Ok(paths.into_iter().map(|path| add(cx, pen, scale, path)).collect())
}

pub(crate) fn boundary_tool() -> Box<dyn Tool> {
    Box::new(Boundary)
}

/// A pick inside a region keeps its loops; the hover shows them.
struct Boundary;

impl Tool for Boundary {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return Outcome::clear(),
            _ => return Outcome::default(),
        };
        let (pen, scale) = (cx.style.pen, cx.units_per_px);
        match boundary(&crate::call::curves(cx), p) {
            Ok(paths) if pick => Outcome::commit(paths.into_iter().map(|path| add(cx, pen, scale, path)).collect()),
            Ok(paths) => Outcome::draft(Draft {
                parts: paths
                    .into_iter()
                    .map(|path| paint::path(&model::Path { path, scale }, pen, Place::IDENTITY))
                    .collect(),
                ..Draft::default()
            }),
            Err(miss) if pick => Outcome::refusal(miss.hand()),
            Err(_) => Outcome::clear(),
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
