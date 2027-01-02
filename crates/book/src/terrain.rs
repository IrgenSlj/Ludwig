//! Ground over an outline (4.16): it lies as high as one says at some places and slopes evenly between them, and is solid down to a
//! level bottom so far under its lowest point. What surface that makes is worked out, and never written.

use crate::Point2;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::loft::corners;
use ludwig_plane::path::Path;
use ludwig_plane::terrain::{self, MOST_HEIGHTS, Ungrounded};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    /// Places on the figure, each with how high the ground lies over its plane there, mm.
    pub heights: Vec<(Point2, f64)>,
    /// How far down it goes under its lowest point, mm.
    pub depth: f64,
}

/// Why there is no ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoGround {
    /// A side is an arc or a curve.
    Round,
    Ungrounded(Ungrounded),
}

impl fmt::Display for NoGround {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoGround::Round => f.write_str("ground has straight sides: draw its outline of lines alone"),
            NoGround::Ungrounded(why) => why.fmt(f),
        }
    }
}

impl std::error::Error for NoGround {}

/// The surface, and how high the level bottom under it lies.
pub struct Laid {
    pub top: terrain::Terrain,
    pub bottom: f64,
}

impl Terrain {
    /// Why no ground can be so, whatever its outline is.
    pub fn fault(&self) -> Option<&'static str> {
        if !(self.depth.is_finite() && self.depth > 0.0) {
            return Some("ground goes down by more than 0");
        }
        let sound = |(at, high): &(Point2, f64)| at.is_finite() && high.is_finite();
        let all = (1..=MOST_HEIGHTS).contains(&self.heights.len()) && self.heights.iter().all(sound);
        (!all).then_some("ground needs 1 to 500 heights, each a place and how high it lies there")
    }

    /// The ground over this outline where it lies.
    pub fn over(&self, outline: &Path) -> Result<Laid, NoGround> {
        let outline = corners(outline).ok_or(NoGround::Round)?;
        let top = terrain::terrain(&outline, &self.heights).map_err(NoGround::Ungrounded)?;
        let lowest = top.corners.iter().fold(f64::INFINITY, |least, c| least.min(c.1));
        Ok(Laid { top, bottom: lowest - self.depth })
    }

    /// Carries the places of its heights with what carries its outline.
    pub fn carried(&mut self, by: impl Fn(Point2) -> Point2) {
        self.heights.iter_mut().for_each(|h| h.0 = by(h.0));
    }
}

impl ToJson for Terrain {
    fn write(&self, out: &mut Out) {
        let all: Vec<[f64; 3]> = self.heights.iter().map(|(p, z)| [p.x, p.y, *z]).collect();
        out.obj().field("heights", &all).field("depth", &self.depth);
    }
}

impl FromJson for Terrain {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let all: Vec<[f64; 3]> = f.req("heights")?;
        let heights = all.into_iter().map(|[x, y, z]| (Point2::new(x, y), z)).collect();
        let ground = Self { heights, depth: f.req("depth")? };
        ground.fault().map_or(Ok(ground), |why| Err(Error::new(why)))
    }
}
