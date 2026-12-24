//! The view at a scale: home, steps through the standard scales (zoom steps where the sheet is not to scale), the
//! screen's calibration, and the scale bar. Everything here reads the screen's px per mm, so a calibrated screen
//! shows 1:50 as 1:50 on a ruler held to the glass.

use super::Pad;
use super::command::PadError;
use super::prefs::PX_PER_MM;
use crate::gesture::ViewMove;
use crate::{Point2, Vec2};
use ludwig_book::cache::Cache;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Anchor, Book, SheetId};
use ludwig_book::placed::{is_figure, middle};
use ludwig_book::scale::{self, Bar, STOPS, ZOOMS};
use ludwig_book::view::Viewport;

/// The longest a scale bar is drawn, screen px.
const BAR_PX: f64 = 150.0;

static PAGE: Anchor = Anchor::PAGE;

/// All that is on a sheet, a page with its paper.
pub(super) fn extent(book: &Book, id: &SheetId, cache: &mut Cache) -> Option<Bounds> {
    let sheet = book.sheet(id)?;
    let drawn = sheet.live().filter_map(|item| cache.get(book, id, item).extent());
    let paper = sheet.head.rect.map(|r| Bounds { min: r.min, max: r.max });
    Bounds::of(drawn.chain(paper).flat_map(|b| [b.min, b.max]))
}

/// The view with `b` in the middle four fifths of a `room` of this many px.
pub(super) fn fitted(view: &Viewport, room: Vec2, b: Bounds) -> Viewport {
    let extent = b.max - b.min;
    let (c, s) = (view.turn.x.abs(), view.turn.y.abs());
    let width = (extent.x * c + extent.y * s).max(1e-9);
    let height = (extent.x * s + extent.y * c).max(1e-9);
    let px_per_unit = (0.8 * room.x / width).min(0.8 * room.y / height);
    Viewport { centre: b.min.lerp(b.max, 0.5), px_per_unit, ..*view }
}

impl Pad {
    /// What the active sheet's units are.
    pub(super) fn anchor(&self) -> &Anchor {
        self.book.sheet(&self.sheet).map_or(&PAGE, |s| &s.head.anchor)
    }

    /// The sheet's stored framing; else its paper at actual size, centred on the sheet, or a figure at its usual scale
    /// about the middle of what is drawn.
    pub(super) fn go_home(&mut self) {
        self.view = self.home_of(&self.sheet, self.view.at);
        self.changed.view = true;
        self.changed.chrome = true;
    }

    /// Keeps how the active sheet stands now as its home; the same again lets it go.
    pub(super) fn set_home(&mut self) {
        let now = Viewport { centre: self.view.to_sheet(self.view.at), ..self.view }.home(self.px_per_mm);
        let was = self.book.sheet(&self.sheet).and_then(|s| s.head.home);
        let same = was.is_some_and(|h| {
            h.centre.distance(now.centre) * now.mm_per_unit < 0.1
                && (h.mm_per_unit / now.mm_per_unit - 1.0).abs() < 1e-6
                && h.turn == now.turn
        });
        let home = (!same).then_some(now);
        self.commit(vec![Edit::SetHome { sheet: self.sheet.clone(), home }]);
    }

    /// The framing a sheet opens with: the one it keeps, else all that is on it, a page with its paper; home where nothing is.
    pub(super) fn open_view(&mut self) {
        self.go_home();
        if self.book.sheet(&self.sheet).is_some_and(|s| s.head.home.is_none())
            && let Some(b) = extent(&self.book, &self.sheet, &mut self.cache)
        {
            self.fit(b);
        }
    }

    /// Where a sheet is at home on this screen, its middle at `at`.
    pub(super) fn home_of(&self, sheet: &SheetId, at: Point2) -> Viewport {
        let sheet = self.book.sheet(sheet);
        let head = sheet.map(|s| &s.head);
        match head.and_then(|h| h.home) {
            Some(h) => Viewport::from_home(&h, at, self.px_per_mm),
            None if let Some(figure) = sheet.filter(|s| is_figure(s)) => {
                let life = Viewport::new(middle(&self.book, figure, None), at, self.px_per_mm);
                life.at_scale(&figure.head.anchor, self.px_per_mm, scale::USUAL)
            }
            None => {
                let centre = head.and_then(|h| h.rect).map_or(Point2::default(), |r| r.min.lerp(r.max, 0.5));
                let paper = head.and_then(|h| h.anchor.paper_per_unit()).unwrap_or(1.0);
                Viewport::new(centre, at, self.px_per_mm * paper)
            }
        }
    }

    /// Fits what is selected on the active sheet in the window, or with nothing selected all that is on it, a page with
    /// its paper. The view keeps its rotation.
    #[inline(never)]
    pub(super) fn show_all(&mut self) {
        if self.zoom_selection() {
            return;
        }
        if let Some(b) = extent(&self.book, &self.sheet, &mut self.cache) {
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
            .filter_map(|item| self.cache.get(&self.book, &self.sheet, item).extent())
            .flat_map(|b| [b.min, b.max]);
        let Some(b) = Bounds::of(corners) else { return false };
        self.fit(b);
        true
    }

    /// Shows this part of the sheet in the middle four fifths of the window.
    fn fit(&mut self, b: Bounds) {
        let to = fitted(&self.view, self.room, b);
        self.view.centre = to.centre;
        self.move_view(ViewMove::Zoom { about: self.view.at, k: to.px_per_unit / self.view.px_per_unit });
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
