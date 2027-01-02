//! Zoom as a command (V190): typed, Z waits for a letter, A or E for all that is drawn (V625), S for what is selected, the word
//! page for a page with its paper, H for home, P for the view before (V238), or for a window drawn by hand, from corner to corner or by two clicks. With
//! the line closed the key Z waits for nothing: it is S (V423). Only the view moves: the tool in
//! hand rests meanwhile, and a line in progress goes on after it. Home, where none is kept, waits in the same way for what is to
//! be home (V238): a window, all, what is selected, a share of all, a sheet's size, or the view as it stands.

use super::life::Instant;
use super::line::Told;
use super::places;
use super::zoom::extent;
use super::{Pad, PadError};
use crate::Point2;
use crate::Vec2;
use crate::gesture::{Button, Phase, PointerInput, ViewMove};
use crate::tool::talk::{Talk, plain};
use ludwig_book::hit::Bounds;
use ludwig_book::measure::number;
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_book::paper::Format;
use ludwig_book::scale::{STOPS, ratio};
use ludwig_ops::table::shared as s;

/// What it can be told, each by its first letter.
pub(super) static WAYS: &[(&str, Instant)] = &[
    ("all", (&s::ZOOM_ALL, Some(|p, _| if p.home_waits() { p.show_sheet() } else { p.show_extents() }))),
    ("extents", (&s::ZOOM_EXTENTS, Some(|p, _| p.show_extents()))),
    ("selection", (&s::ZOOM_SELECTION, Some(|p, _| p.show_all()))),
    ("window", (&s::ZOOM_WINDOW, Some(|p, _| p.zoom_waits()))),
    ("home", (&s::ZOOM_HOME, Some(|p, _| p.zoom_home()))),
    ("previous", (&s::ZOOM_PREVIOUS, Some(|p, _| p.view_before()))),
    ("next", (&s::ZOOM_NEXT, Some(|p, _| p.view_after()))),
];

/// What it says while it waits.
const WANTS: &str = "Draw a window, or A all · page · S selection · H home · P previous · N next";
const HOME_WANTS: &str =
    "No home yet: draw its window · A all · Enter as it is · 80 for 80 % of all · A3 or 600x400 a sheet";
/// A number and a sheet are typed, so with the line closed or by finger there are these.
const HOME_TAPS: &str = "No home yet: draw its window · A all · Enter as it is";
const TAPS: &str = "Draw a window · A all · S selection · H home · P previous · N next";

/// It waits: the first corner of the window, on the sheet, once there is one.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Zooming {
    from: Option<Point2>,
    /// What is shown next is kept as home.
    home: bool,
}

impl Pad {
    /// Zoom: waits for what to show.
    pub(super) fn zoom_waits(&mut self) {
        // A pen that stays down would go on drawing under the window.
        if self.recognizer.latched() {
            self.release();
        }
        self.zooming = Some(Zooming::default());
        self.changed.chrome = true;
    }

    /// Home; where none is kept and something is drawn, it asks what is to be home.
    fn zoom_home(&mut self) {
        let kept = self.book.sheet(&self.sheet).is_some_and(|s| s.head.home.is_some());
        if kept || self.in_space || self.all().is_none() {
            return self.go_home();
        }
        self.zoom_waits();
        self.zooming = Some(Zooming { from: None, home: true });
    }

    fn all(&mut self) -> Option<Bounds> {
        extent(&self.book, &self.sheet, &mut self.cache)
    }

    /// Whether it waits for what is to be home.
    pub(super) fn home_waits(&self) -> bool {
        self.zooming.is_some_and(|z| z.home)
    }

    /// Runs what was chosen while it waited for home, and keeps the view that gives. A window is still to be drawn, and H and P are
    /// none.
    pub(super) fn home_chosen(&mut self, id: &str) {
        if id == s::ZOOM_WINDOW.id {
            self.zooming = Some(Zooming { from: None, home: true });
        } else if [s::ZOOM_ALL.id, s::ZOOM_EXTENTS.id, s::ZOOM_SELECTION.id].contains(&id) {
            self.keep_home();
        }
    }

    /// Enter while it waits for home: the view as it stands.
    pub(super) fn home_here(&mut self) -> bool {
        let waits = self.home_waits();
        if waits {
            self.zoom_ends();
            self.keep_home();
        }
        waits
    }

    /// What was typed for home and is no letter: a share of all, or a sheet, at the finest standard scale all fits it at.
    fn home_typed(&mut self, word: &str) -> Option<Told> {
        let all = self.all()?;
        let share = word.strip_suffix('%').unwrap_or(word).trim_end();
        if let Some(n) = number(share) {
            if !(1.0..=1000.0).contains(&n) {
                return Some(Err("A share of all is from 1 to 1000 %".into()));
            }
            self.zoom_ends();
            self.fit(all);
            self.move_view(ViewMove::Zoom { about: self.view.at, k: n / 100.0 });
            self.keep_home();
            return Some(Ok(format!("Home is {share} % of all")));
        }
        let paper = match word.split_once('x') {
            Some((w, h)) => Vec2::new(number(w)?, number(h)?),
            None => Format::find(&word.to_ascii_uppercase())?.size((all.max - all.min).x >= (all.max - all.min).y),
        };
        if !(paper.x >= 10.0 && paper.y >= 10.0) {
            return Some(Err("A sheet is at least 10 mm wide and high".into()));
        }
        let per_mm = 1.0 / self.anchor().paper_per_unit().unwrap_or(1.0);
        let size = all.max - all.min;
        let least = (size.x / paper.x).max(size.y / paper.y) / per_mm;
        let scale = STOPS.into_iter().find(|&n| n >= least).unwrap_or(least);
        let middle = all.min.lerp(all.max, 0.5);
        let half = paper * (0.5 * scale * per_mm);
        self.zoom_ends();
        self.fit(Bounds { min: middle - half, max: middle + half });
        self.keep_home();
        Some(Ok(format!("Home is {word} at {}", ratio(scale))))
    }

    /// What it says while it waits.
    pub(super) fn zoom_talk(&self, touch: bool) -> Talk {
        if self.zooming.is_some_and(|z| z.from.is_some()) {
            return Talk::new("Pick the window’s other corner");
        }
        match (self.home_waits(), touch) {
            (false, false) => Talk::new(WANTS),
            (false, true) => Talk::new(TAPS).by_finger(false),
            (true, false) => Talk::new(if self.line_open() { HOME_WANTS } else { HOME_TAPS }),
            (true, true) => Talk::new(HOME_TAPS).by_finger(false),
        }
    }

    pub(super) fn zoom_waiting(&self) -> bool {
        self.zooming.is_some()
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
    pub(super) fn zoom_typed(&mut self, text: &str) -> Option<Told> {
        if !self.zoom_waiting() {
            return None;
        }
        if let Some(at) = places::absolute(text) {
            match self.zooming.and_then(|z| z.from) {
                None => self.zooming = Some(Zooming { from: Some(at), home: self.home_waits() }),
                Some(from) => self.zoom_to(from, at),
            }
            return Some(Ok(String::new()));
        }
        let word = plain(text);
        if self.home_waits() {
            if word.is_empty() {
                self.home_here();
                return Some(Ok("Home is the view as it stands".into()));
            }
            if let Some(said) = self.home_typed(&text.trim().to_ascii_lowercase()) {
                return Some(said);
            }
        }
        if ["page", "paper"].contains(&word.as_str()) && !self.in_space {
            self.zoom_ends();
            self.show_sheet();
            return Some(Ok("The page with its paper".into()));
        }
        let row = match word.as_str() {
            "" => s::ZOOM_SELECTION,
            "fit" => s::ZOOM_FIT,
            "extends" => s::ZOOM_EXTENTS, // as it is often written
            _ => *WAYS.iter().find(|(n, _)| n.starts_with(&word))?.1.0,
        };
        self.zoom_by(row.id).ok()?;
        Some(Ok(row.name.into()))
    }

    /// Goes one of its ways, in the view in hand: a view of 3D is the page's to move.
    fn zoom_by(&mut self, id: &'static str) -> Result<(), PadError> {
        if !self.in_space || id == s::ZOOM_WINDOW.id {
            return self.run_id(id, "");
        }
        self.zoom_ends();
        self.line.ask_page(id, Vec::new());
        self.changed.chrome = true;
        Ok(())
    }

    /// Enter while it waits: the selection, or the extents. Whether it waited.
    pub(super) fn zoom_entered(&mut self) -> bool {
        self.home_here() || self.zoom_waiting() && self.zoom_by(s::ZOOM_SELECTION.id).is_ok()
    }

    /// Shows the window between two places of the sheet.
    fn zoom_to(&mut self, from: Point2, to: Point2) {
        let [a, b] = [from, to].map(|p| self.view.to_screen(p));
        let home = self.home_waits();
        self.zoom_ends();
        self.view.centre = from.lerp(to, 0.5);
        let k = (self.room.x / (b.x - a.x).abs().max(1.0)).min(self.room.y / (b.y - a.y).abs().max(1.0));
        self.move_view(ViewMove::Zoom { about: self.view.at, k });
        if home {
            self.keep_home();
        }
        // What the tool in hand shows is of the view as it is now.
        self.see_again();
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
                let home = self.home_waits();
                self.zooming = Some(Zooming { from: Some(self.view.to_sheet(e.at)), home });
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
                self.zoom_to(from, self.view.to_sheet(b));
            }
            Phase::Cancel => {
                self.zoom_ends();
            }
            _ => {}
        }
        true
    }
}
