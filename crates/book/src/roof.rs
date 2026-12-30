//! A roof over a region (6.2): each side of its outline leans in by a slope, one for all but those that have their own, and a side at
//! 90 degrees stands upright as a gable. The outline is the edge of the roof. How high it goes follows from the slopes, so it is never written.

use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::loft::corners;
use crate::model::ItemId;
use crate::refs::CurveRef;
use crate::spans::SpanNames;
use ludwig_math::angle;
use ludwig_plane::path::Path;
use ludwig_plane::roof::{self, Unroofed};
use std::fmt;

/// A side that stands upright, in degrees from the plan.
pub const GABLE: f64 = 90.0;
/// The flattest side, in degrees: below it a roof would be as good as flat.
pub const LEAST_SLOPE: f64 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    /// How steep every side is that has no slope of its own, in degrees from the plan.
    pub slope: f64,
    pub sides: Vec<Side>,
}

/// A side of the outline or of a hole with a slope of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub of: CurveRef,
    pub slope: f64,
}

/// Why there is no roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoof {
    /// A side is an arc or a curve.
    Round,
    Unroofed(Unroofed),
}

impl fmt::Display for NoRoof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoRoof::Round => f.write_str("a roof stands over straight sides: draw its outline of lines alone"),
            NoRoof::Unroofed(why) => why.fmt(f),
        }
    }
}

impl std::error::Error for NoRoof {}

/// A closed path a roof stands over, with what its item and its curves are called.
pub type Ring<'a> = (&'a ItemId, &'a SpanNames, &'a Path);

/// The faces of a roof, and how far each side goes inward for each mm of height, by ring and side.
pub struct Raised {
    pub runs: Vec<Vec<f64>>,
    pub roof: roof::Roof,
}

impl Raised {
    /// How high its highest corner lies.
    pub fn height(&self) -> f64 {
        self.roof.corners.iter().fold(0.0, |most, c| f64::max(most, c.1))
    }
}

fn sound(slope: f64) -> bool {
    (LEAST_SLOPE..=GABLE).contains(&slope)
}

impl Roof {
    /// Why no roof can be so, whatever its outline is.
    pub fn fault(&self) -> Option<&'static str> {
        if !sound(self.slope) || !self.sides.iter().all(|s| sound(s.slope)) {
            return Some("a slope is more than 0 degrees and at most 90, which is a gable");
        }
        let twice = |(i, s): (usize, &Side)| self.sides[..i].iter().any(|t| t.of == s.of);
        self.sides.iter().enumerate().any(twice).then_some("a side of a roof has one slope")
    }

    /// How steep this side is.
    pub fn at(&self, side: &CurveRef) -> f64 {
        self.sides.iter().find(|s| s.of == *side).map_or(self.slope, |s| s.slope)
    }

    /// Gives a side its slope; one as steep as the others needs none of its own.
    pub fn set(&mut self, side: CurveRef, slope: f64) {
        self.sides.retain(|s| s.of != side);
        if slope != self.slope {
            self.sides.push(Side { of: side, slope });
        }
    }

    /// The faces over the region inside the first of `rings` and outside the others.
    pub fn over(&self, rings: &[Ring]) -> Result<Raised, NoRoof> {
        let all = rings.iter().map(|(.., path)| corners(path)).collect::<Option<Vec<_>>>().ok_or(NoRoof::Round)?;
        let run = |slope: f64| angle::direction(slope).map_or(0.0, |to| to.x() / to.y());
        let runs = |((id, names, _), ring): (&Ring, &Vec<_>)| {
            let of = |i| CurveRef { item: (*id).clone(), span: names.name(i) };
            (0..ring.len()).map(|i| run(self.at(&of(i)))).collect()
        };
        let runs: Vec<Vec<f64>> = rings.iter().zip(&all).map(runs).collect();
        let roof = roof::roof(&all, &runs).map_err(NoRoof::Unroofed)?;
        Ok(Raised { runs, roof })
    }
}

impl ToJson for Side {
    fn write(&self, out: &mut Out) {
        let CurveRef { item, span } = &self.of;
        out.obj().field("item", &item.0).field_if(*span != 0, "span", span).field("slope", &self.slope);
    }
}

impl FromJson for Side {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(Self { of: CurveRef::read(v)?, slope: Fields::of(v)?.req("slope")? })
    }
}

impl ToJson for Roof {
    fn write(&self, out: &mut Out) {
        out.obj().field("slope", &self.slope).field_if(!self.sides.is_empty(), "sides", &self.sides);
    }
}

impl FromJson for Roof {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let roof = Self { slope: f.req("slope")?, sides: f.or("sides", Vec::new())? };
        roof.fault().map_or(Ok(roof), |why| Err(Error::new(why)))
    }
}
