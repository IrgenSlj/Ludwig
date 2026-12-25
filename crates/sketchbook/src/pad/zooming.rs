//! Zoom as a command (V190): Z waits for a letter, A for all of the sheet, S for what is selected, H for home, P for the view
//! before (V238), or for a window drawn by hand, from corner to corner or by two clicks. Only the view moves: the tool in
//! hand rests meanwhile, and a line in progress goes on after it.

use super::Pad;
use super::life::Instant;
use crate::Point2;
use crate::gesture::{Button, Gesture, Phase, PointerInput, ViewMove};
use crate::tool::catalogue::LUDWIG;
use crate::tool::talk::plain;
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_ops::table::shared as s;

/// What it can be told, each by its first letter. The pad's zoom key has them in one.
pub(super) static WAYS: &[(&str, Instant)] = if LUDWIG {
    &[
        ("all", (&s::ZOOM_ALL, Some(|p, _| p.show_sheet()))),
        ("selection", (&s::ZOOM_SELECTION, Some(|p, _| p.show_all()))),
        ("window", (&s::ZOOM_WINDOW, Some(|p, _| p.zoom_waits()))),
        ("home", (&s::ZOOM_HOME, Some(|p, _| p.open_view()))),
        ("previous", (&s::ZOOM_PREVIOUS, Some(|p, _| p.view_before()))),
    ]
} else {
    &[]
};

/// What it says while it waits.
pub(super) const WANTS: &str = "Draw a window, or A all · S selection · H home · P previous";

/// It waits: the first corner of the window, on the sheet, once there is one.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Zooming {
    from: Option<Point2>,
}

impl Pad {
    /// Z: waits for what to show; in the pad, or again, the selection or all.
    pub(super) fn zoom_key(&mut self) {
        if LUDWIG { self.zoom_waits() } else { self.show_all() }
    }

    fn zoom_waits(&mut self) {
        if !LUDWIG {
            return;
        }
        // A pen that stays down would go on drawing under the window.
        if self.recognizer.latched() {
            self.release();
        }
        self.zooming = Some(Zooming::default());
        self.changed.chrome = true;
    }

    pub(super) fn zoom_waiting(&self) -> bool {
        LUDWIG && self.zooming.is_some()
    }

    /// It waits no more; whether it did.
    pub(super) fn zoom_ends(&mut self) -> bool {
        let waited = self.zoom_waiting();
        if waited {
            self.zooming = None;
            self.scene.window(&self.sheet, None);
            self.changed.chrome = true;
        }
        waited
    }

    /// Runs what was typed after it, and says it by name; `None` where that is no way of its own.
    pub(super) fn zoom_typed(&mut self, text: &str) -> Option<String> {
        if !self.zoom_waiting() {
            return None;
        }
        let word = plain(text);
        let (row, _) = if word.is_empty() { &WAYS[1].1 } else { &WAYS.iter().find(|(n, _)| n.starts_with(&word))?.1 };
        self.run_id(row.id, "").ok()?;
        Some(row.name.into())
    }

    /// Takes the pointer for the window while it waits for one.
    pub(super) fn zoom_input(&mut self, e: &PointerInput) -> bool {
        if !self.zoom_waiting() {
            return false;
        }
        let from = self.zooming.and_then(|z| z.from);
        let begins = e.phase == Phase::Down && e.button == Button::Primary && self.recognizer.idle();
        let Some(from) = from else {
            if begins {
                self.zooming = Some(Zooming { from: Some(self.view.to_sheet(e.at)) });
            }
            return begins;
        };
        let (a, b) = (self.view.to_screen(from), e.at);
        let (across, down) = ((b.x - a.x).abs(), (b.y - a.y).abs());
        match e.phase {
            Phase::Move => {
                let ring = [a, Point2::new(b.x, a.y), b, Point2::new(a.x, b.y)].map(|p| self.view.to_sheet(p));
                let segs = (0..4).map(|i| [ring[i], ring[(i + 1) % 4]]).collect();
                let geom = Geom::Lines { segs, width: 1.0 / self.view.px_per_unit };
                self.scene.window(&self.sheet, Some(Part { geom, colour: SELECT }));
            }
            // A click is the first corner: the next one is the other.
            Phase::Up if across.max(down) > e.pointer.slop_px() => {
                self.zoom_ends();
                self.view.centre = self.view.to_sheet(a.lerp(b, 0.5));
                let k = (self.room.x / across.max(1.0)).min(self.room.y / down.max(1.0));
                self.move_view(ViewMove::Zoom { about: self.view.at, k });
                // What the tool in hand shows is of the view as it is now.
                if let Some(p) = self.places.pointer {
                    self.dispatch(&mut vec![Gesture::Hover { p }]);
                }
            }
            Phase::Cancel => {
                self.zoom_ends();
            }
            _ => {}
        }
        true
    }
}
