//! The view at a scale: home, steps through the standard scales (zoom steps where the sheet is not to scale), the
//! screen's calibration, and the scale bar. Everything here reads the screen's px per mm, so a calibrated screen
//! shows 1:50 as 1:50 on a ruler held to the glass.

use super::Pad;
use super::command::PadError;
use super::prefs::PX_PER_MM;
use super::sketch::Under;
use crate::gesture::ViewMove;
use crate::tool::picked;
use crate::{Point2, Vec2};
use ludwig_book::beside;
use ludwig_book::cache::Cache;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Anchor, Book, SheetHead, SheetId};
use ludwig_book::placed::{eye_under, is_figure, middle};
use ludwig_book::scale::{self, Bar, STOPS, ZOOMS};
use ludwig_book::section::{self, Side};
use ludwig_book::view::{Home, Viewport};
use ludwig_math::sorted::sort_by;

/// The longest a scale bar is drawn, screen px.
const BAR_PX: f64 = 150.0;

static PAGE: Anchor = Anchor::PAGE;

/// All that is on a sheet, a page with its paper.
pub(super) fn extent(book: &Book, id: &SheetId, cache: &mut Cache) -> Option<Bounds> {
    let paper = book.sheet(id)?.head.rect.map(|r| Bounds { min: r.min, max: r.max });
    Bounds::of(drawn(book, id, cache).into_iter().chain(paper).flat_map(|b| [b.min, b.max]))
}

/// All that is drawn on it, without its paper.
pub(super) fn drawn(book: &Book, id: &SheetId, cache: &mut Cache) -> Option<Bounds> {
    let sheet = book.sheet(id)?;
    let whole = beside::of_figure(book, sheet, None);
    cache.fill(book, id, sheet.live().chain(&whole));
    let each = sheet.live().chain(&whole).filter_map(|item| cache.get(book, id, item).extent());
    Bounds::of(each.flat_map(|b| [b.min, b.max]))
}

/// Whether a sheet is shown whole each time, as a view from the side that goes with the solids is. Top lies still and is drawn on, so it
/// keeps the zoom that a hand gave it.
pub(super) fn shown_whole(head: &SheetHead) -> bool {
    head.stands.is_some_and(|side| side != Side::Top)
}

/// What a sheet opens with where no home was set: all that is on it, a page with its paper; of drawings that lie far apart, the
/// main one, and with none the building's grid.
pub(super) fn opening(book: &Book, id: &SheetId, cache: &mut Cache) -> Option<Bounds> {
    let sheet = book.sheet(id)?;
    if sheet.head.rect.is_some() || shown_whole(&sheet.head) {
        return extent(book, id, cache);
    }
    cache.fill(book, id, sheet.live());
    let drawn = sheet.live().filter_map(|item| cache.get(book, id, item).extent()).collect();
    main_of(drawn).or_else(|| extent(book, id, cache))
}

/// All there is of a view that goes with the solids; `None` for any other sheet.
pub(super) fn standing(book: &Book, id: &SheetId, cache: &mut Cache) -> Option<Bounds> {
    book.sheet(id).filter(|s| shown_whole(&s.head) && section::standing(book, s).is_some())?;
    extent(book, id, cache)
}

/// Across or up.
type Axis = fn(Point2) -> f64;

/// The one with the most in it of the drawings these boxes are. They are parted, across or up, where the widest empty band
/// between them is more than a third of the whole.
fn main_of(mut boxes: Vec<Bounds>) -> Option<Bounds> {
    loop {
        let whole = Bounds::of(boxes.iter().flat_map(|b| [b.min, b.max]))?;
        // The widest band: how wide, on which axis, and the place it begins at.
        let mut widest: Option<(f64, Axis, f64)> = None;
        let axes: [Axis; 2] = [|p| p.x, |p| p.y];
        for axis in axes {
            sort_by(&mut boxes, |a, b| axis(a.min).total_cmp(&axis(b.min)));
            let mut reach = axis(whole.min);
            for b in &boxes {
                let gap = axis(b.min) - reach;
                if gap * 3.0 > axis(whole.max) - axis(whole.min) && widest.is_none_or(|(w, ..)| gap > w) {
                    widest = Some((gap, axis, reach));
                }
                reach = reach.max(axis(b.max));
            }
        }
        let Some((_, axis, at)) = widest else { return Some(whole) };
        let before = boxes.iter().filter(|b| axis(b.min) <= at).count();
        let first = 2 * before >= boxes.len();
        boxes.retain(|b| (axis(b.min) <= at) == first);
    }
}

/// What a view was fitted to, and how it stood then. While it is left so, another size of its part of the window fits it again.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fitted {
    pub to: Bounds,
    pub view: Viewport,
}

impl Fitted {
    pub fn new(to: Bounds, view: &Viewport) -> Self {
        Self { to, view: *view }
    }

    /// What to fit again, where the view still stands so.
    pub fn again(this: Option<Self>, now: &Viewport) -> Option<Bounds> {
        this.filter(|f| f.view == Viewport { at: f.view.at, ..*now }).map(|f| f.to)
    }
}

/// The view with `b` in the middle four fifths of a `room` of this many px; as near as it was where no window has given one yet.
pub(super) fn fitted(view: &Viewport, room: Vec2, b: Bounds) -> Viewport {
    let extent = b.max - b.min;
    let (c, s) = (view.turn.x.abs(), view.turn.y.abs());
    let width = (extent.x * c + extent.y * s).max(1e-9);
    let height = (extent.x * s + extent.y * c).max(1e-9);
    let px_per_unit = (0.8 * room.x / width).min(0.8 * room.y / height);
    let px_per_unit = if px_per_unit > 0.0 { px_per_unit } else { view.px_per_unit };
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

    /// How the active sheet stands now.
    fn framing(&self) -> Home {
        Viewport { centre: self.view.to_sheet(self.view.at), ..self.view }.home(self.px_per_mm)
    }

    /// Keeps that as its home.
    pub(super) fn keep_home(&mut self) {
        self.commit(vec![Edit::SetHome { sheet: self.sheet.clone(), home: Some(self.framing()) }]);
    }

    /// Keeps it; the same again lets it go.
    pub(super) fn set_home(&mut self) {
        let now = self.framing();
        let was = self.book.sheet(&self.sheet).and_then(|s| s.head.home);
        let same = was.is_some_and(|h| {
            h.centre.distance(now.centre) * now.mm_per_unit < 0.1
                && (h.mm_per_unit / now.mm_per_unit - 1.0).abs() < 1e-6
                && h.turn == now.turn
        });
        let home = (!same).then_some(now);
        self.commit(vec![Edit::SetHome { sheet: self.sheet.clone(), home }]);
    }

    /// The framing a sheet opens with: the one it keeps, else all that is on it or its main drawing ([`opening`]); home where
    /// nothing is.
    pub(super) fn open_view(&mut self) {
        self.go_home();
        (self.fitted, self.early) = (None, None);
        if self.book.sheet(&self.sheet).is_some_and(|s| s.head.home.is_none() && eye_under(s).is_none()) {
            let there = opening(&self.book, &self.sheet, &mut self.cache);
            if let Some(b) = there {
                self.fit(b);
            }
            let early = self.changed.more || there.is_none() || self.awaits_lines(&self.sheet);
            self.early = early.then(|| (self.sheet.clone(), self.view));
        }
    }

    /// A view that goes with the solids is in sight whole after a change of them too, while no hand has moved it; and when the
    /// first of them come after it was opened.
    pub(super) fn fit_again(&mut self) {
        let came = std::mem::take(&mut self.came);
        let untouched = |(sheet, was): &mut (SheetId, Viewport)| {
            *sheet == self.sheet
                && (*was == Viewport { at: was.at, ..self.view } || Fitted::again(self.fitted, &self.view).is_some())
        };
        if came && self.early.take_if(untouched).is_some() {
            self.open_view();
        }
        if let Some(opened) = self.led.as_mut().filter(|o| o.empty && o.sheet == self.sheet)
            && let Some(b) = extent(&self.book, &self.sheet, &mut self.cache)
        {
            opened.empty = false;
            self.fit(b);
        }
        let stays = Fitted::again(self.fitted, &self.view).is_some();
        if (self.changed.book && self.fitted.is_none() || (self.changed.book || came) && stays)
            && let Some(b) = standing(&self.book, &self.sheet, &mut self.cache)
        {
            self.fit(b);
        }
    }

    /// Shows all that is on the sheet, a page with its paper.
    pub(super) fn show_sheet(&mut self) {
        if let Some(b) = extent(&self.book, &self.sheet, &mut self.cache) {
            self.fit(b);
        }
    }

    /// Shows all that is drawn; on an empty page its paper.
    pub(super) fn show_extents(&mut self) {
        match drawn(&self.book, &self.sheet, &mut self.cache) {
            Some(b) => self.fit(b),
            None => self.show_sheet(),
        }
    }

    /// Where a sheet is at home on this screen, its middle at `at`.
    pub(super) fn home_of(&self, sheet: &SheetId, at: Point2) -> Viewport {
        let sheet = self.book.sheet(sheet);
        let head = sheet.map(|s| &s.head);
        match head.and_then(|h| h.home) {
            Some(h) => Viewport::from_home(&h, at, self.px_per_mm),
            // All of the model's view that a sketch was laid on, as large as it fits.
            None if let Some(half) = sheet.and_then(Under::of).map(Under::half) => {
                Viewport::new(Point2::ORIGIN, at, (at.x / half.x).min(at.y / half.y))
            }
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

    /// Fits what is selected on the active sheet in the window, or with nothing selected all that is drawn (V423). The view keeps
    /// its rotation.
    #[inline(never)]
    pub(super) fn show_all(&mut self) {
        if !self.zoom_selection() {
            self.show_extents();
        }
    }

    /// Fits the selected visible geometry in the active sheet while keeping the view's rotation.
    #[inline(never)]
    pub(super) fn zoom_selection(&mut self) -> bool {
        let Some(sheet) = self.book.sheet(&self.sheet).filter(|s| !s.head.hidden) else { return false };
        let (on, drawn) = self.drawn_things();
        let mut selection = self.shown_things();
        selection.extend(drawn.into_iter().filter(|_| on == self.sheet));
        let corners = selection
            .iter()
            .filter_map(|id| sheet.item(id))
            .filter(|item| !item.meta.deleted)
            .filter_map(|item| self.cache.get(&self.book, &self.sheet, item).extent())
            .flat_map(|b| [b.min, b.max]);
        let held = Bounds::of(corners);
        // A solid that is picked, where this is a view of it.
        let Some(b) = held.or_else(|| picked::bounds(&self.book, &self.sheet, &self.held_things(), &mut self.cache))
        else {
            return false;
        };
        self.fit(b);
        true
    }

    /// Shows this part of the sheet in the middle four fifths of the window.
    pub(super) fn fit(&mut self, b: Bounds) {
        let to = fitted(&self.view, self.room, b);
        self.view.centre = to.centre;
        self.move_view(ViewMove::Zoom { about: self.view.at, k: to.px_per_unit / self.view.px_per_unit });
        self.fitted = Some(Fitted::new(b, &self.view));
    }

    /// N in the 1:N shown, where the sheet is to scale.
    pub(super) fn shown_scale(&self) -> Option<f64> {
        self.view.shown_scale(self.anchor(), self.px_per_mm)
    }

    /// Paper shown at this fraction of its size (1: actual size).
    pub(super) fn zoom(&self) -> f64 {
        self.view.px_per_unit / self.life()
    }

    /// Px per sheet unit at a zoom of one: as large as life, or over a view of the model as it is at home.
    fn life(&self) -> f64 {
        self.life_of(&self.sheet, self.view.at)
    }

    fn life_of(&self, sheet: &SheetId, at: Point2) -> f64 {
        let on = self.book.sheet(sheet);
        if on.is_some_and(|s| eye_under(s).is_some()) {
            return self.home_of(sheet, at).px_per_unit;
        }
        self.px_per_mm * on.and_then(|s| s.head.anchor.paper_per_unit()).unwrap_or(1.0)
    }

    /// How large a unit of this sheet is one step finer or coarser than `view` has it, px; `None` past either end.
    pub(super) fn stepped(&self, sheet: &SheetId, view: &Viewport, finer: bool) -> Option<f64> {
        let anchor = self.book.sheet(sheet).map_or(&PAGE, |s| &s.head.anchor);
        match view.shown_scale(anchor, self.px_per_mm) {
            Some(n) => scale::next(&STOPS, n, !finer).map(|m| view.at_scale(anchor, self.px_per_mm, m).px_per_unit),
            None => {
                let life = self.life_of(sheet, view.at);
                scale::next(&ZOOMS, view.px_per_unit / life, finer).map(|z| z * life)
            }
        }
    }

    /// One step finer (closer) or coarser through the standard scales, or the zoom steps where the sheet is not to
    /// scale. Past either end nothing moves. Not inlined: the command table runs it too.
    #[inline(never)]
    pub(super) fn step(&mut self, finer: bool) {
        if let Some(px) = self.stepped(&self.sheet, &self.view, finer) {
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
