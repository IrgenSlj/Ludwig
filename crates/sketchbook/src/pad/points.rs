//! Where the points of what is picked show ([`crate::tool::Points`]): one key for all views, and a word for the view in hand or for
//! the one thing that is picked. By hand these stand in Assist, in the menu of a view and in Properties.

use super::life::Instant;
use super::line::Told;
use super::{Mode, Pad, PadError};
use crate::tool::talk::plain;
use crate::tool::{PointsOn, is_sketch};
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value, names};
use ludwig_book::model::SheetId;
use ludwig_ops::REST;
use ludwig_ops::table::ludwig as l;

pub(super) static POINTS: &[Instant] = &[(&l::POINTS, Some(|p, _| p.turn_points()))];

const ONE: &str = "Pick one thing first: points show on one alone.";

/// What is said of one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfPicked {
    View,
    Always,
    Never,
}

names!(OfPicked { View: "view", Always: "always", Never: "never" });

impl From<Option<bool>> for OfPicked {
    fn from(on: Option<bool>) -> Self {
        on.map_or(Self::View, |on| if on { Self::Always } else { Self::Never })
    }
}

/// What of it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointsTo {
    /// In every view, but for those of which something else was said.
    All(PointsOn),
    /// In the view in hand.
    Here(bool),
    /// Of the one thing that is picked.
    Picked(OfPicked),
}

impl FromJson for PointsTo {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match (f.opt("all")?, f.opt("here")?) {
            (Some(all), _) => Self::All(all),
            (_, Some(here)) => Self::Here(here),
            _ => Self::Picked(f.req("picked")?),
        })
    }
}

/// As the menu of a view and Properties show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointsView {
    /// Whether the view in hand shows them.
    pub here: bool,
    /// What was said of the one thing that is picked; `None` where none or several are.
    pub picked: Option<OfPicked>,
}

impl ToJson for PointsView {
    fn write(&self, out: &mut Out) {
        out.obj().field("here", &self.here).field_if(self.picked.is_some(), "picked", &self.picked);
    }
}

impl Pad {
    /// Whether the drawing is a sketch, where points wait to be asked for.
    fn sketched(&self, sheet: &SheetId) -> bool {
        self.book.sheet(sheet).is_some_and(|s| is_sketch(s.head.kind, self.mode != Mode::Sketch))
    }

    /// Whether what is picked shows its points on that drawing.
    pub(super) fn points_on(&self, sheet: &SheetId) -> bool {
        let on = || (Some(sheet), self.assist.now.points, self.sketched(sheet));
        self.life.current() == REST && self.points.show(&self.sheet, &self.held_things(), on())
    }

    /// Whether the view in hand has to draw what is picked anew: its points came or went, or it is at another zoom.
    pub(super) fn points_turned(&mut self) -> bool {
        let now = self.points_on(&self.sheet).then(|| 1.0 / self.view.px_per_unit);
        self.points.turned(now)
    }

    /// The view that is meant by the one in hand: a drawing, or 3D.
    fn here(&self) -> Option<SheetId> {
        (!self.in_space).then(|| self.sheet.clone())
    }

    pub(super) fn points_view(&self) -> PointsView {
        let here = self.here();
        let rests = here.as_ref().is_none_or(|sheet| self.sketched(sheet));
        PointsView {
            here: self.points.on_view(here.as_ref(), self.assist.now.points, rests),
            picked: self.points.of_picked(&self.sheet, &self.held_things()).map(OfPicked::from),
        }
    }

    /// The one key: where the view in hand shows them, no view does any more, and else all such views do.
    fn turn_points(&mut self) {
        let here = self.here();
        let rests = here.as_ref().is_none_or(|sheet| self.sketched(sheet));
        let all = match self.points_view().here {
            true => PointsOn::Off,
            false if rests => PointsOn::All,
            false => PointsOn::Flat,
        };
        self.points.forget_view(here.as_ref());
        self.assist.now.points = all;
        self.changed.chrome = true;
    }

    pub(super) fn set_points(&mut self, to: PointsTo) -> Result<(), PadError> {
        match to {
            PointsTo::All(all) => self.assist.now.points = all,
            PointsTo::Here(on) => self.points.set_view(self.here(), on),
            PointsTo::Picked(of) => {
                let on = match of {
                    OfPicked::View => None,
                    OfPicked::Always => Some(true),
                    OfPicked::Never => Some(false),
                };
                if !self.points.set_picked(&self.sheet, &self.held_things(), on) {
                    return Err(PadError::Invalid(ONE));
                }
            }
        }
        self.changed.chrome = true;
        Ok(())
    }

    /// What is typed after the name: `points off`, `points all`, `points here off`, `points always`.
    pub(super) fn points_typed(&mut self, text: &str) -> Option<Told> {
        let (to, said) = Self::points_to(text)?;
        Some(self.set_points(to).map(|()| said.into()).map_err(|e| e.to_string()))
    }

    /// Whether these words say where points show.
    pub(super) fn points_to(text: &str) -> Option<(PointsTo, &'static str)> {
        let (name, to) = text.trim().split_once(' ')?;
        if plain(name) != plain(l::POINTS.name) {
            return None;
        }
        Some(match &*plain(to) {
            "on" | "flat" => (PointsTo::All(PointsOn::Flat), "Points show on drawings"),
            "all" => (PointsTo::All(PointsOn::All), "Points show in every view"),
            "off" => (PointsTo::All(PointsOn::Off), "Points are off"),
            "hereon" => (PointsTo::Here(true), "Points show in this view"),
            "hereoff" => (PointsTo::Here(false), "Points are off in this view"),
            "always" => (PointsTo::Picked(OfPicked::Always), "It always shows its points"),
            "never" => (PointsTo::Picked(OfPicked::Never), "It never shows its points"),
            "asview" | "view" => (PointsTo::Picked(OfPicked::View), "It shows its points as its view does"),
            _ => return None,
        })
    }

    /// How the key left them.
    pub(super) fn points_said(&self) -> &'static str {
        match self.assist.now.points {
            PointsOn::Flat => "Points show on drawings",
            PointsOn::All => "Points show in every view",
            PointsOn::Off => "Points are off",
        }
    }
}
