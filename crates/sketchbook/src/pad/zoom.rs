//! The view at a scale: home, steps through the standard scales (zoom steps where the sheet is not to scale), the
//! screen's calibration, and the scale bar. Everything here reads the screen's px per mm, so a calibrated screen
//! shows 1:50 as 1:50 on a ruler held to the glass.

use super::Pad;
use super::command::PadError;
use super::prefs::PX_PER_MM;
use crate::Point2;
use crate::gesture::ViewMove;
use ludwig_book::model::Anchor;
use ludwig_book::placed::{is_figure, middle};
use ludwig_book::scale::{self, Bar, STOPS, ZOOMS};
use ludwig_book::view::Viewport;

/// The longest a scale bar is drawn, screen px.
const BAR_PX: f64 = 150.0;

static PAGE: Anchor = Anchor::PAGE;

impl Pad {
    /// What the active sheet's units are.
    pub(super) fn anchor(&self) -> &Anchor {
        self.book.sheet(&self.sheet).map_or(&PAGE, |s| &s.head.anchor)
    }

    /// The sheet's stored framing; else its paper at actual size, centred on the sheet, or a figure at its usual scale
    /// about the middle of what is drawn.
    pub(super) fn go_home(&mut self) {
        let sheet = self.book.sheet(&self.sheet);
        let head = sheet.map(|s| &s.head);
        self.view = match head.and_then(|h| h.home) {
            Some(h) => Viewport::from_home(&h, self.view.at, self.px_per_mm),
            None if let Some(figure) = sheet.filter(|s| is_figure(s)) => {
                let life = Viewport::new(middle(&self.book, figure, None), self.view.at, self.px_per_mm);
                life.at_scale(&figure.head.anchor, self.px_per_mm, scale::USUAL)
            }
            None => {
                let centre = head.and_then(|h| h.rect).map_or(Point2::default(), |r| r.min.lerp(r.max, 0.5));
                let paper = self.anchor().paper_per_unit().unwrap_or(1.0);
                Viewport::new(centre, self.view.at, self.px_per_mm * paper)
            }
        };
        self.changed.view = true;
        self.changed.chrome = true;
    }

    /// Fits what is selected on the active sheet in the window, or with nothing selected all that is on it, a page with
    /// its paper. The view keeps its rotation.
    #[inline(never)]
    pub(super) fn show_all(&mut self) {
        if self.zoom_selection() {
            return;
        }
        let Some(sheet) = self.book.sheet(&self.sheet) else { return };
        let items = sheet.items.iter().filter(|item| !item.meta.deleted);
        let drawn = items.filter_map(|item| self.cache.get(&self.book, &self.sheet, item).bounds);
        let paper = sheet.head.rect.map(|r| ludwig_book::hit::Bounds { min: r.min, max: r.max });
        if let Some(b) = ludwig_book::hit::Bounds::of(drawn.chain(paper).flat_map(|b| [b.min, b.max])) {
            self.fit(b);
        }
    }

    /// Fits the selected visible geometry in the active sheet while keeping the view's rotation.
    #[inline(never)]
    pub(super) fn zoom_selection(&mut self) -> bool {
        let Some(sheet) = self.book.sheet(&self.sheet).filter(|s| !s.head.hidden) else { return false };
        let selection = self.tool.selection();
        let corners = selection
            .iter()
            .filter_map(|id| sheet.item(id))
            .filter(|item| !item.meta.deleted)
            .filter_map(|item| self.cache.get(&self.book, &self.sheet, item).bounds)
            .flat_map(|b| [b.min, b.max]);
        let Some(b) = ludwig_book::hit::Bounds::of(corners) else { return false };
        self.fit(b);
        true
    }

    /// Shows this part of the sheet in the middle four fifths of the window.
    fn fit(&mut self, b: ludwig_book::hit::Bounds) {
        let extent = b.max - b.min;
        let (c, s) = (self.view.turn.x.abs(), self.view.turn.y.abs());
        let width = (extent.x * c + extent.y * s).max(1e-9);
        let height = (extent.x * s + extent.y * c).max(1e-9);
        let desired = (1.6 * self.view.at.x / width).min(1.6 * self.view.at.y / height);
        self.view.centre = b.min.lerp(b.max, 0.5);
        self.move_view(ViewMove::Zoom { about: self.view.at, k: desired / self.view.px_per_unit });
    }

    /// N in the 1:N shown, where the sheet is to scale.
    pub(super) fn shown_scale(&self) -> Option<f64> {
        self.view.shown_scale(self.anchor(), self.px_per_mm)
    }

    /// Paper shown at this fraction of its size (1: actual size).
    pub(super) fn zoom(&self) -> f64 {
        self.view.px_per_unit / (self.px_per_mm * self.anchor().paper_per_unit().unwrap_or(1.0))
    }

    /// One step finer (closer) or coarser through the standard scales, or the zoom steps where the sheet is not to
    /// scale. Past either end nothing moves. Not inlined: the command table runs it too.
    #[inline(never)]
    pub(super) fn step(&mut self, finer: bool) {
        let anchor = self.anchor();
        let to = match self.shown_scale() {
            Some(n) => {
                scale::next(&STOPS, n, !finer).map(|m| self.view.at_scale(anchor, self.px_per_mm, m).px_per_unit)
            }
            None => {
                let paper = self.px_per_mm * anchor.paper_per_unit().unwrap_or(1.0);
                scale::next(&ZOOMS, self.zoom(), finer).map(|z| z * paper)
            }
        };
        if let Some(px) = to {
            self.move_view(ViewMove::Zoom { about: self.view.at, k: px / self.view.px_per_unit });
        }
    }

    /// The screen has this many px per mm. The scale shown stays; the view zooms to make it true.
    pub(super) fn calibrate(&mut self, px_per_mm: f64) -> Result<(), PadError> {
        if !PX_PER_MM.contains(&px_per_mm) {
            return Err(PadError::Invalid("a screen has 1 to 40 px per mm"));
        }
        let k = px_per_mm / self.px_per_mm;
        self.px_per_mm = px_per_mm;
        self.move_view(ViewMove::Zoom { about: self.view.at, k });
        Ok(())
    }

    /// A round real length as a bar on screen, where the sheet is to scale.
    pub(super) fn bar(&self) -> Option<Bar> {
        let world = self.anchor().world_per_unit()?;
        scale::bar(self.view.px_per_unit / world, BAR_PX)
    }
}
