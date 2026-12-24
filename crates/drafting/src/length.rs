//! The length a tool works with: what was typed, and until then one that is as long on paper at every scale.

use ludwig_book::nib;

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
