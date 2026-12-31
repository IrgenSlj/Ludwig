//! The crate's integration tests as one binary, one module a subject: each binary more is one more link.

mod crossings;
mod cubics;
mod determinism;
mod exact_predicates;
mod fitted;
mod flat;
mod free;
mod helix;
mod oval;
mod properties;

use ludwig_math::vec::Point2;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}
