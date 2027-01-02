//! A pane: another 2D view of the pad's book beside the one worked on (W3). It has a sheet, a view and a scene of its own,
//! and nothing that writes: no tool, no desk. It reads the book and what is picked when it is painted, so the pad knows nothing of
//! it, and an input on the worked view costs no more with four panes than with none.

use super::zoom::{Fitted, drawn, extent, fitted, opening, standing};
use super::{Effects, Pad};
use crate::gesture::{Mods, ViewMove};
use crate::scene::{Delta, Scene};
use crate::tool::{Draft, Things, picked};
use crate::{Point2, Vec2};
use ludwig_book::cache::Cache;
use ludwig_book::hit::Bounds;
use ludwig_book::model::SheetId;
use ludwig_book::trail::Trail;
use ludwig_book::view::{CSS_PX_PER_MM, Viewport};
use ludwig_ops::table::shared as s;

pub struct Pane {
    sheet: SheetId,
    view: Viewport,
    room: Vec2,
    fitted: Option<Fitted>,
    /// Its sheet was opened before its lines of the solids were there.
    early: bool,
    scene: Scene,
    cache: Cache,
    /// The revision of the book its scene was made from; none after a change of its sheet.
    seen: Option<u64>,
    /// What it shows as picked: the solids, and the lines where it is another view of the sheet in hand (V437).
    lit: Things,
    /// How many sheet units a px was as the points of that were drawn; none where they do not show.
    points: Option<f64>,
    /// How it stood before each zoom that all views made together.
    before: Trail<Viewport>,
}

impl Default for Pane {
    fn default() -> Self {
        Self {
            sheet: SheetId(String::new()),
            view: Viewport::new(Point2::default(), Point2::default(), CSS_PX_PER_MM),
            room: Vec2::ZERO,
            fitted: None,
            early: false,
            scene: Scene::new(),
            cache: Cache::default(),
            seen: None,
            lit: Things::default(),
            points: None,
            before: Trail::default(),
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
            self.early = pad.awaits_lines(&id);
            self.sheet = id;
            self.seen = None;
            self.before = Trail::default();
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

    /// Whether its scene is of this sheet, as it is in this revision of the book.
    pub(crate) fn shows(&self, sheet: &SheetId, revision: u64) -> bool {
        self.sheet == *sheet && self.seen == Some(revision)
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
        let fresh = other || self.seen != Some(pad.revision);
        if fresh {
            self.seen = Some(pad.revision);
            self.scene.sync(&pad.book, &self.sheet, &mut self.cache);
            let came = self.early && !pad.awaits_lines(&self.sheet);
            self.early &= !came;
            if self.fitted.is_none() || Fitted::again(self.fitted, &self.view).is_some() {
                let whole = if came { opening } else { standing };
                if let Some(b) = whole(&pad.book, &self.sheet, &mut self.cache) {
                    self.fit(b);
                }
            }
        }
        let lit = pad.held_things().seen_on(&pad.book, &pad.sheet, &self.sheet);
        // The points are as large at any zoom.
        let points = (!lit.is_empty() && pad.points_on(&self.sheet)).then(|| 1.0 / self.view.px_per_unit);
        if lit != self.lit || fresh && !lit.is_empty() || points != self.points {
            let parts = picked::parts(&pad.book, &self.sheet, &lit, Vec2::ZERO, points, &mut self.cache);
            self.scene.draft(&self.sheet, &Draft { parts, ..Draft::default() }, &[]);
            (self.lit, self.points) = (lit, points);
        }
        self.scene.thin(&pad.book, &self.sheet, pad.shows_thin());
        self.scene.take()
    }

    /// Goes a way of Zoom, as all views do together (V437). Home, where none is kept, is all that is there.
    pub fn zoom(&mut self, pad: &Pad, id: &str) {
        let was = self.view;
        if id == s::ZOOM_PREVIOUS.id || id == s::ZOOM_NEXT.id {
            let to = if id == s::ZOOM_NEXT.id { self.before.forward(was) } else { self.before.back(was) };
            if let Some(to) = to {
                self.view = Viewport { at: self.view.at, ..to };
            }
            return;
        }
        if id == s::ZOOM_IN.id || id == s::ZOOM_OUT.id {
            if let Some(px) = pad.stepped(&self.sheet, &self.view, id == s::ZOOM_IN.id) {
                self.view = ViewMove::Zoom { about: self.view.at, k: px / self.view.px_per_unit }.of(self.view);
            }
        } else if id == s::ZOOM_HOME.id && pad.has_home(&self.sheet) {
            self.view = pad.home_of(&self.sheet, self.view.at);
        } else {
            let held = [s::ZOOM_SELECTION.id, s::ZOOM_FIT.id].contains(&id);
            let lit = pad.held_things().seen_on(&pad.book, &pad.sheet, &self.sheet);
            let picked = held.then(|| picked::bounds(&pad.book, &self.sheet, &lit, &mut self.cache)).flatten();
            let paper = id == s::ZOOM_HOME.id;
            let marks = picked.or_else(|| drawn(&pad.book, &self.sheet, &mut self.cache).filter(|_| !paper));
            if let Some(b) = marks.or_else(|| extent(&pad.book, &self.sheet, &mut self.cache)) {
                self.fit(b);
            }
        }
        if self.view != was {
            self.before.leave(was);
        }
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
    /// Goes a way of Zoom in the drawing in hand, as the panes do: home, where none is kept, asks for nothing here.
    pub fn zoom_too(&mut self, id: &str) -> Effects {
        if id == s::ZOOM_HOME.id && !self.has_home(&self.sheet) {
            self.show_sheet();
        } else {
            // A word that is no command moves nothing.
            let _ = self.run_id(id, "");
        }
        self.finish_call()
    }

    fn has_home(&self, sheet: &SheetId) -> bool {
        self.book.sheet(sheet).is_some_and(|s| s.head.home.is_some())
    }

    /// Works on what the pane shows, from where it shows it; the pane shows what was worked on. The page then says how
    /// large each is now. It is the person's hand, but where the window went along with a program to the sheet the pane shows.
    /// In another view of the same drawing what is begun goes on.
    pub fn work_in(&mut self, pane: &mut Pane) -> Effects {
        if self.live_sheet(&pane.sheet.0).is_ok() {
            let same = pane.sheet == self.sheet && self.along.before.is_none();
            if same {
                self.release()
            } else {
                self.leaves_drawing()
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
            let early = std::mem::replace(&mut pane.early, self.awaits_lines(&pane.sheet));
            self.early = early.then(|| (self.sheet.clone(), self.view));
            pane.seen = None;
            pane.before = Trail::default();
        }
        self.finish_call()
    }
}
