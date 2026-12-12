//! The hand: drag the sheet. The sheet point under the pointer at the press stays under it.

use super::{Cx, Event, Outcome, Tool};
use crate::Point2;

#[derive(Clone, Debug, Default)]
pub struct Hand {
    grab: Option<Point2>,
}

impl Hand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Tool for Hand {
    fn on(&mut self, ev: &Event, _cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.grab = Some(p.at);
                Outcome::default()
            }
            // Each point is read through the view as last moved, so the shift is what is left to close.
            Event::Move { p } => Outcome { shift: self.grab.map(|g| g - p.at), ..Outcome::default() },
            Event::End { .. } | Event::Cancel => {
                self.grab = None;
                Outcome::default()
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
