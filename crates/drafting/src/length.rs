//! The length a tool works with: what was typed, and until then one that is as long on paper at every scale.

use ludwig_book::{json, nib};
use ludwig_math::num;

/// The length a tool has in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Length {
    /// Nothing typed yet: so many mm on the drawing's paper.
    Paper(f64),
    /// What was typed, or none where that was no length the tool takes.
    Typed(Option<f64>),
}

impl Length {
    /// The length in sheet units on a drawing whose pen is this large ([`ludwig_sketchbook::tool::Cx::nib`]).
    pub(crate) fn at(self, nib: f64) -> Option<f64> {
        match self {
            Self::Paper(mm) => Some(nib::start(mm, nib)),
            Self::Typed(length) => length,
        }
    }
}

/// Why a size is refused: where `why` says that it is `too_far`, with the most that `works` instead of `size`.
pub(crate) fn up_to(why: &str, too_far: &str, size: f64, works: impl FnMut(f64) -> bool) -> String {
    match (why == too_far).then(|| num::most(size, works)).flatten() {
        Some(most) => format!("{why}; up to {} works", json::to_string(&most)),
        None => why.into(),
    }
}
