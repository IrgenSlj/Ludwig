//! The views before this one, for `P` after Zoom (V238), and those one came back from, for `N` (V595). One that stood a moment is kept
//! when the hand goes on from it, so a turn of the wheel is one view and not twenty; what a command shows is always one of its own.

use super::Pad;
use ludwig_book::model::SheetId;
use ludwig_book::trail::Trail;
use ludwig_book::view::Viewport;

/// How long a view stands before it counts as one, ms.
const STOOD_MS: f64 = 500.0;

#[derive(Debug, Default)]
pub(super) struct Been {
    now: Option<(SheetId, Viewport)>,
    /// When it came to stand so.
    since: f64,
    trail: Trail<Viewport>,
}

impl Pad {
    /// Keeps the view before this one, where it changed. A `whole` step was not one of many that a hand makes in one go.
    pub(super) fn note_view(&mut self, whole: bool) {
        if !self.changed.view {
            return;
        }
        let been = &mut self.been;
        match &been.now {
            // Another size of the window moves only where its middle is on the screen.
            Some((sheet, was)) if *sheet == self.sheet => {
                if (Viewport { at: self.view.at, ..*was }) == self.view {
                    return;
                }
                if whole || self.now_ms - been.since > STOOD_MS {
                    been.trail.leave(*was);
                } else {
                    been.trail.goes_on();
                }
            }
            _ => been.trail = Trail::default(),
        }
        been.now = Some((self.sheet.clone(), self.view));
        been.since = self.now_ms;
    }

    /// The view stands as it does for a reason that is no step of the person's: a window of another size.
    pub(super) fn stands_anew(&mut self) {
        if let Some((_, was)) = &mut self.been.now {
            *was = self.view;
        }
    }

    /// Goes back to the view before.
    pub(super) fn view_before(&mut self) {
        match self.been.trail.back(self.view) {
            Some(was) => self.stand_as(was),
            None => self.refuse("there is no view before this one".into()),
        }
    }

    /// Goes forward to the view that [`Pad::view_before`] left.
    pub(super) fn view_after(&mut self) {
        match self.been.trail.forward(self.view) {
            Some(next) => self.stand_as(next),
            None => self.refuse("there is no view after this one".into()),
        }
    }

    fn stand_as(&mut self, view: Viewport) {
        self.view = Viewport { at: self.view.at, ..view };
        self.stands_anew();
        self.changed.view = true;
        self.changed.chrome = true;
    }
}
