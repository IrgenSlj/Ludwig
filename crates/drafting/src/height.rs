//! How high a solid goes, as the pointer says it: the one way of every command that asks for a height (V419). On a drawing it is how
//! far away the pointer is. In a 3D view the pad takes the pointer along the upright that [`Steps::upright`] names, so there it
//! goes up and down with the solid.
//!
//! [`Steps::upright`]: crate::steps::Steps::upright

use crate::extrude::{figure, stood};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{Cx, InSpace, steady};

/// From where a height goes up: a place of the figure, and how high over it.
pub(crate) type Upright = (Point2, f64);

/// How far away the pointer is, to a step it can hold still on; none where that is nothing.
pub(crate) fn pulled(by: f64, units_per_px: f64) -> Option<f64> {
    Some(steady(by, units_per_px)).filter(|n| *n > 0.0)
}

/// How high the pointer at `at` says. A 3D view seen from straight above has no up, and is as a drawing.
pub(crate) fn risen((from, level): Upright, at: Point2, cx: &Cx) -> Option<f64> {
    match cx.high.filter(|_| at == from) {
        Some(high) => Some(high - level).filter(|n| *n > 0.0),
        None => pulled(at.distance(from), cx.units_per_px),
    }
}

/// From where the pointer says how high: from the place that was picked, else in 3D along the upright on the solid's own corner.
pub(crate) fn foot(picked: Option<Upright>, corner: Option<Upright>, at: Point2, cx: &Cx) -> Option<Upright> {
    picked.or(corner.filter(|corner| cx.high.is_some() && corner.0 == at))
}

/// The line up from there, with how long it is beside it.
pub(crate) fn up(from: Option<Upright>, high: Option<f64>, cx: &Cx) -> InSpace {
    let run = || {
        let (((at, level), high), (_, frame)) = (from.zip(high)?, figure(cx).ok()?);
        Some([level, level + high].map(|high| stood(frame, at, high)))
    };
    InSpace { rises: true, ..InSpace::along(run()) }
}
