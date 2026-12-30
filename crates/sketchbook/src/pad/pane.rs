//! A pane: another 2D view of the pad's book beside the one worked on (W3). It has a sheet, a view and a scene of its own,
//! and nothing that writes: no tool, no draft, no desk. It reads the book when it is painted, so the pad knows nothing of
//! it, and an input on the worked view costs no more with four panes than with none.

use super::zoom::{Fitted, extent, fitted, opening, standing};
use super::{Effects, Pad};
use crate::gesture::{Mods, ViewMove};
use crate::scene::{Delta, Scene};
use crate::{Point2, Vec2};
use ludwig_book::cache::Cache;
use ludwig_book::hit::Bounds;
use ludwig_book::model::SheetId;
use ludwig_book::view::{CSS_PX_PER_MM, Viewport};

pub struct Pane {
    sheet: SheetId,
    view: Viewport,
    room: Vec2,
    fitted: Option<Fitted>,
    scene: Scene,
    cache: Cache,
    /// The revision of the book its scene was made from; none after a change of its sheet.
    seen: Option<u64>,
}

impl Default for Pane {
    fn default() -> Self {
        Self {
            sheet: SheetId(String::new()),
            view: Viewport::new(Point2::default(), Point2::default(), CSS_PX_PER_MM),
            room: Vec2::ZERO,
            fitted: None,
            scene: Scene::new(),
            cache: Cache::default(),
            seen: None,
        }
    }
}

impl Pane {
    /// Has this size in screen px. The sheet point in the middle stays there.
    pub fn resize(&mut self, width: f64, height: f64) {
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            self.room = Vec2::new(width, height);
            self.view.at = Point2::ORIGIN + self.room * 0.5;
            if let Some(b) = Fitted::again(self.fitted, &self.view) {
                self.fit(b);
            }
        }
    }

    fn fit(&mut self, b: Bounds) {
        self.view = fitted(&self.view, self.room, b);
        self.fitted = Some(Fitted::new(b, &self.view));
    }

    /// Shows a sheet of the book, all that is on it in sight; the one it shows already stays as it is. False for a sheet the
    /// book does not have.
    pub fn show(&mut self, pad: &Pad, sheet: &str) -> bool {
        let Ok(id) = pad.live_sheet(sheet).map(|s| s.id()) else { return false };
        if id != self.sheet {
            self.view = pad.home_of(&id, self.view.at);
            if let Some(b) = opening(&pad.book, &id, &mut self.cache) {
                self.fit(b);
            }
            self.sheet = id;
            self.seen = None;
        }
        true
    }

    /// Shows this part of its sheet, or all that is on it, to the edges: for a picture, which has no keys to leave room for.
    pub fn frame(&mut self, pad: &Pad, part: Option<Bounds>) {
        if let Some(b) = part.or_else(|| extent(&pad.book, &self.sheet, &mut self.cache)) {
            self.fit(b);
            self.view.px_per_unit *= 1.2;
        }
    }

    pub fn sheet(&self) -> &SheetId {
        &self.sheet
    }

    /// The view transform for its painter, see [`Viewport::matrix`].
    pub fn view(&self) -> [f64; 6] {
        self.view.matrix()
    }

    /// What changed on it since the last take.
    pub fn take_scene(&mut self, pad: &Pad) -> Delta {
        let suggested = pad.scene.suggested();
        let other = self.scene.suggested().map(|s| &s.proposal) != suggested.map(|s| &s.proposal);
        if other {
            self.scene.suggest(suggested.cloned());
        }
        if other || self.seen != Some(pad.revision) {
            self.seen = Some(pad.revision);
            self.scene.sync(&pad.book, &self.sheet, &mut self.cache);
            if (self.fitted.is_none() || Fitted::again(self.fitted, &self.view).is_some())
                && let Some(b) = standing(&pad.book, &self.sheet, &mut self.cache)
            {
                self.fit(b);
            }
        }
        self.scene.thin(&pad.book, &self.sheet, pad.shows_thin());
        self.scene.take()
    }

    /// A wheel or trackpad scroll over it: it moves on its own.
    pub fn wheel(&mut self, at: Point2, delta: Point2, mods: Mods) {
        self.view = ViewMove::wheel(at, delta, mods).of(self.view);
    }

    /// A mouse's wheel turned over it.
    pub fn notch(&mut self, at: Point2, delta: Point2, mods: Mods) {
        self.view = ViewMove::notch(at, delta, mods).of(self.view);
    }
}

impl Pad {
    /// Works on what the pane shows, from where it shows it; the pane shows what was worked on. The page then says how
    /// large each is now. It is the person's hand, but where the window went along with a program to the sheet the pane shows.
    /// In another view of the same drawing what is begun goes on.
    pub fn work_in(&mut self, pane: &mut Pane) -> Effects {
        if self.live_sheet(&pane.sheet.0).is_ok() {
            let same = pane.sheet == self.sheet && self.along.before.is_none();
            if same {
                self.release()
            } else {
                self.put_down()
            }
            let before = self.along.before.take().filter(|_| pane.sheet == self.sheet);
            if pane.sheet != self.sheet {
                self.hand_on();
            }
            let was = before.unwrap_or_else(|| (self.sheet.clone(), self.view));
            if !same {
                self.turn_to(pane.sheet.clone());
            }
            self.view = Viewport { at: self.view.at, ..pane.view };
            self.changed.view = true;
            (pane.sheet, pane.view) = (was.0, Viewport { at: pane.view.at, ..was.1 });
            std::mem::swap(&mut pane.fitted, &mut self.fitted);
            pane.seen = None;
        }
        self.finish_call()
    }
}
