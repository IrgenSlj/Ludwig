//! L holds the next place to one line from the place before it (V219): upright first, for a thing in a model mostly goes up, then
//! along the figure's x and its y, and free again. H and V say which at once (V243): level, or upright. What is near still says how
//! far along that line it is, and a number typed goes along it, from no place at all where the command holds its things already. With it, whose a letter is while a command
//! asks: P, L, H, V, R and C are the command's own then, whatever they start at rest.

use super::Pad;
use super::life::Instant;
use crate::tool::Act;
use crate::tool::catalogue::LUDWIG;
use crate::tool::talk::{Talk, plain};
use crate::{Point2, Vec2};
use ludwig_ops::table::ludwig as l;
use ludwig_ops::{CommandSpec, REST};

/// L, H, V and R, beside the pad's own instants.
pub(super) static LOCK: &[Instant] = if LUDWIG {
    &[
        (&l::LOCK_AXIS, Some(|p, _| p.lock(Axis::after))),
        (&l::HORIZONTAL, Some(|p, _| p.lock(Axis::level))),
        (&l::VERTICAL, Some(|p, _| p.lock(Axis::upright))),
        (&l::REFERENCE, Some(|p, _| p.refer())),
    ]
} else {
    &[]
};

/// What the next place is held to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    /// In 3D square to the figure, on a drawing up and down the sheet.
    Up,
    X,
    Y,
}

impl Axis {
    /// The way along the sheet; upright in 3D is none.
    pub(super) fn way(self, deep: bool) -> Vec2 {
        match self {
            Axis::Up if deep => Vec2::ZERO,
            Axis::X => Vec2::new(1.0, 0.0),
            Axis::Up | Axis::Y => Vec2::new(0.0, 1.0),
        }
    }

    /// What L holds it to after `now`. On a drawing upright is its y.
    fn after(now: Option<Self>, in_3d: bool) -> Option<Self> {
        match now {
            None => Some(Axis::Up),
            Some(Axis::Up) => Some(Axis::X),
            Some(Axis::X) if in_3d => Some(Axis::Y),
            _ => None,
        }
    }

    /// What H holds it to after `now`.
    fn level(now: Option<Self>, in_3d: bool) -> Option<Self> {
        match now {
            Some(Axis::X) if in_3d => Some(Axis::Y),
            Some(Axis::X | Axis::Y) => None,
            _ => Some(Axis::X),
        }
    }

    /// What V holds it to after `now`.
    fn upright(now: Option<Self>, _in_3d: bool) -> Option<Self> {
        (now != Some(Axis::Up)).then_some(Axis::Up)
    }

    /// Its name, as the mark in the model has it ([`super::sight`]).
    fn said(self, in_3d: bool) -> &'static str {
        match self {
            Axis::Up if in_3d => "Vertical",
            Axis::X => "X",
            Axis::Up | Axis::Y => "Y",
        }
    }
}

impl Pad {
    /// Whether L is the lock's now: the command in hand asks for a place that can be held.
    fn locks(&self) -> bool {
        LUDWIG && !self.gathering && self.works() && self.life.current() != REST && self.tool.locks()
    }

    fn lock(&mut self, next: fn(Option<Axis>, bool) -> Option<Axis>) {
        if !self.locks() {
            return self.refuse("L, H and V hold the next place of Move, Copy or Bar to one line".into());
        }
        self.places.axis = next(self.places.axis, !self.profile().on_drawing());
        self.changed.chrome = true;
    }

    /// Whether R is a reference's now: the command in hand has its origin.
    fn refers(&self) -> bool {
        LUDWIG && !self.gathering && self.works() && self.life.current() != REST && self.tool.refers()
    }

    fn refer(&mut self) {
        if !self.refers() {
            return self.refuse("R takes a reference once Rotate or Scale has its origin".into());
        }
        self.act(&Act::Reference);
        self.changed.chrome = true;
    }

    /// Whether a key that only a command in hand has is its own now.
    pub(super) fn owns(&self, row: &CommandSpec) -> bool {
        match row {
            row if *row == l::PREVIOUS => self.gathering,
            row if [&l::LOCK_AXIS, &l::HORIZONTAL, &l::VERTICAL].contains(&row) => self.locks(),
            row if *row == l::REFERENCE => self.refers(),
            _ => self.tool.closes(),
        }
    }

    /// The row that the command in hand has for what was typed, before any command of that name.
    pub(super) fn own_word(&self, text: &str) -> Option<&'static CommandSpec> {
        let word = plain(text);
        let mut rows = [&l::PREVIOUS, &l::LOCK_AXIS, &l::REFERENCE, &l::HORIZONTAL, &l::VERTICAL].into_iter();
        rows.find(|row| LUDWIG && !word.is_empty() && self.owns(row) && plain(row.name).starts_with(&word))
    }

    /// The words of a command that asks for a place name H and V, and what the place is held to.
    pub(super) fn offers_lock(&self, talk: Talk) -> Talk {
        if !self.locks() {
            return talk;
        }
        let axis = self.places.axis.map(|axis| axis.said(!self.profile().on_drawing()));
        talk.begins_with(|wants| match axis {
            None => format!("{wants} · H level · V upright"),
            Some(axis) if self.base().is_some() => format!("Locked on {axis} · L the next way"),
            Some(axis) => format!("{wants} · locked on {axis} · L the next way"),
        })
    }

    /// The place `n` along the lock from `base`, to the side where the pointer is.
    pub(super) fn along_lock(&self, base: Point2, n: f64) -> Option<Point2> {
        let way = self.places.axis?.way(false);
        let back = self.places.sight().is_some_and(|s| (s.at - base).dot(way) < 0.0);
        Some(base + way * if back { -n } else { n })
    }

    /// Whether a number typed now goes along the lock in a way that is no length on the sheet: up in 3D, or from no place.
    pub(super) fn lifts(&self) -> bool {
        self.locks()
            && self.places.axis.is_some_and(|axis| {
                let from_none = self.base().is_none() && !self.tool.selection().is_empty();
                from_none || axis == Axis::Up && !self.profile().on_drawing() && self.base().is_some()
            })
    }

    /// What is in hand goes `n` along the lock.
    pub(super) fn lift(&mut self, n: f64) -> String {
        let Some(axis) = self.places.axis else { return String::new() };
        let up = axis == Axis::Up && !self.profile().on_drawing();
        let (base, level, down) = match self.base() {
            Some(base) => {
                let level = self.places.level();
                (base, level, self.places.high().is_some_and(|high| high < level))
            }
            None => {
                let zero = Point2::new(0.0, 0.0);
                self.tap_at(zero, up.then_some(0.0));
                (zero, 0.0, false)
            }
        };
        if up {
            return self.tap_at(base, Some(if down { level - n } else { level + n }));
        }
        self.tap_at(base + axis.way(false) * n, None)
    }

    /// The line that the next place is held to in 3D, through the one before: a point of it so high over the figure, and its way as
    /// the figure's x, y and up.
    pub(super) fn held_line(&self) -> Option<(Point2, [f64; 3])> {
        let axis = self.places.axis.filter(|_| self.locks())?;
        let way = match axis {
            Axis::Up => [0.0, 0.0, 1.0],
            Axis::X => [1.0, 0.0, 0.0],
            Axis::Y => [0.0, 1.0, 0.0],
        };
        Some((self.base()?, way))
    }
}
