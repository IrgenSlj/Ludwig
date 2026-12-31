//! What carries a thing: a motion, which keeps its shape and may take it off its plane, or a scale with a size of its own along each axis of the figure in hand
//! (T11), by which a circle becomes an ellipse; or a pull at one end.

use crate::refs::TOL;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{Construction, Hatch, Place};
use ludwig_math::area::Span as Bend;
use ludwig_math::tol::Tol;
use ludwig_plane::edge::pulled;
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_plane::place::Motion;
use ludwig_plane::scale::Scale;
use ludwig_sketchbook::{Dir2, Point2, Vec2, Vec3};

/// A motion in the plane of the figure in hand, and how far square to it, towards who looks at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carry {
    pub motion: Motion,
    pub rise: f64,
}

impl From<Motion> for Carry {
    fn from(motion: Motion) -> Self {
        Self { motion, rise: 0.0 }
    }
}

/// What carries the lines of a figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Carry(Carry),
    Scale(Scale),
    Pull(Pulled),
}

/// What lies beyond a line goes by a vector, and the lines to the rest follow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulled {
    /// Square to that line, 1 mm long, towards what goes; and how far that way it is from zero.
    pub way: Vec2,
    pub from: f64,
    pub by: Vec2,
}

impl Pulled {
    pub(crate) fn takes(&self, p: Point2) -> bool {
        p.to_vec().dot(self.way) > self.from + TOL.mm()
    }

    pub(crate) fn point(&self, p: Point2) -> Point2 {
        if self.takes(p) { p + self.by } else { p }
    }
}

impl<T: Into<Carry>> From<T> for By {
    fn from(by: T) -> Self {
        Self::Carry(by.into())
    }
}

impl By {
    pub(crate) fn point(&self, p: Point2) -> Point2 {
        match self {
            Self::Carry(c) => c.motion.point(p),
            Self::Scale(s) => s.point(p),
            Self::Pull(pull) => pull.point(p),
        }
    }

    pub(crate) fn path(&self, path: &Path, tol: Tol) -> Result<Path, Refused> {
        match self {
            Self::Carry(c) => c.motion.path(path, tol),
            Self::Scale(s) => s.path(path, tol),
            Self::Pull(pull) => Ok(pulled(path, |p| pull.takes(p), pull.by, tol)?.unwrap_or_else(|| path.clone())),
        }
    }

    pub(crate) fn mirrors(&self) -> bool {
        matches!(self, Self::Carry(c) if c.motion.mirrors())
    }

    /// Whether every size stays what it is.
    pub(crate) fn rigid(&self) -> bool {
        const RIGID: f64 = 1e-12;
        matches!(self, Self::Carry(c) if (c.motion.scale() - 1.0).abs() < RIGID)
    }

    /// How far it takes a thing off its plane, towards who looks at it.
    pub(crate) fn rise(&self) -> f64 {
        if let Self::Carry(c) = self { c.rise } else { 0.0 }
    }

    /// Whether everything stays where it is.
    pub(crate) fn rests(&self) -> bool {
        match self {
            Self::Carry(c) => c.rise == 0.0 && c.motion.as_similar() == Some((1.0, 0.0, Vec2::ZERO)),
            Self::Scale(s) => s.even() == Some(1.0),
            Self::Pull(pull) => pull.by == Vec2::ZERO,
        }
    }

    /// Where a construction line's place puts it. It has no size and no sides, so even a mirror only turns and moves it.
    pub(crate) fn turned(&self, c: &Construction, place: &Place) -> Option<Place> {
        let was = c.placed(place);
        let [at, on] = [was.at, was.at + was.along].map(|p| self.point(p));
        let along = Dir2::new(on - at)?.vec();
        let turn = Place { a: c.along.dot(along), b: c.along.cross(along), t: Vec2::ZERO };
        Some(Place { t: at - turn.apply(c.at), ..turn })
    }
}

/// The scale as an item sees it before it is placed.
pub(crate) fn within(by: &Scale, place: &Place) -> Option<Scale> {
    let along = Vec2::new(place.a, place.b) * (1.0 / place.scale());
    let to = |way: Vec2| {
        let to = by.vector(way);
        Vec2::new(to.dot(along), to.dot(along.perp()))
    };
    Scale::turned(place.unapply(by.stays())?, [to(along), to(along.perp())]).ok()
}

/// A hatch in another outline, as the scale leaves its own; its lines lie as far apart as they did.
pub(crate) fn hatch(was: &Hatch, by: &Scale, tol: Tol) -> Result<Hatch, Refused> {
    let ring = |points: &[Point2], bends: Option<&Vec<Bend>>| {
        let to = |i: usize| {
            let to = points[(i + 1) % points.len()];
            match bends.and_then(|b| b.get(i)) {
                Some(&Bend::Arc { center, ccw }) => Span::Arc { center, to, ccw },
                Some(&Bend::Free { way }) => Span::Free { way, to },
                _ => Span::Line { to },
            }
        };
        let spans: Vec<Span> = (0..points.len()).map(to).collect();
        by.path(&Path::new(points[0], &spans, tol)?, tol)
    };
    let mut made = was.clone();
    made.spans.clear();
    let rings = std::iter::once(&mut made.boundary).chain(&mut made.holes).enumerate();
    for (r, points) in rings.filter(|(_, points)| !points.is_empty()) {
        let path = ring(points, was.spans.get(r))?;
        *points = path.curves().iter().map(|c| c.at(0.0)).collect();
        if !was.spans.is_empty() {
            made.spans.push(path.curves().iter().map(|c| c.way()).collect());
        }
    }
    Ok(made)
}

/// How many times the size along the axes of the figure in hand, x, y and square to it, from a point of it that stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sizes {
    pub base: Point2,
    /// How high that point is over the figure.
    pub high: f64,
    pub by: [f64; 3],
}

/// Which sizes a hand changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Way {
    #[default]
    All,
    X,
    Y,
    Up,
}

impl Way {
    const ALL: [Self; 4] = [Self::All, Self::X, Self::Y, Self::Up];

    /// What they are called: lines on their figure have the first three.
    pub(crate) fn said(solids: bool) -> &'static [&'static str] {
        const SAID: &[&str] = &["All ways", "Along X", "Along Y", "Along Z"];
        if solids { SAID } else { &SAID[..3] }
    }

    pub(crate) fn next(self, solids: bool) -> Self {
        Self::ALL[(self as usize + 1) % Self::said(solids).len()]
    }

    /// So many times the size along x, y and square to the figure.
    pub(crate) fn by(self, times: f64) -> [f64; 3] {
        let one = |way| if self == way { times } else { 1.0 };
        if self == Self::All { [times; 3] } else { [one(Self::X), one(Self::Y), one(Self::Up)] }
    }

    /// How far a point is from the one that stays, of what this changes.
    pub(crate) fn far(self, by: Vec3) -> f64 {
        match self {
            Self::All => by.length(),
            Self::X => by.x.abs(),
            Self::Y => by.y.abs(),
            Self::Up => by.z.abs(),
        }
    }

    /// A step so long along it.
    pub(crate) fn step(self, far: f64) -> Vec3 {
        match self {
            Self::All | Self::X => Vec3::new(far, 0.0, 0.0),
            Self::Y => Vec3::new(0.0, far, 0.0),
            Self::Up => Vec3::new(0.0, 0.0, far),
        }
    }
}

/// What refuses a scale that is none.
pub(crate) const FACTOR: &str = "scale factor must be finite, positive and different from one";

impl Sizes {
    pub(crate) fn new(base: Point2, high: f64, by: [f64; 3]) -> Option<Self> {
        let sound = by.iter().all(|n| n.is_finite() && *n > 0.0) && by.iter().any(|n| *n != 1.0);
        sound.then_some(Self { base, high, by })
    }

    /// The same for what lies on the figure: with one size both ways everything on it can be scaled.
    pub(crate) fn lines(&self) -> Option<By> {
        let [x, y, _] = self.by;
        if x == y {
            return Motion::scaled(self.base, x).ok().map(By::from);
        }
        Scale::new(self.base, x, y).ok().map(By::Scale)
    }

    /// The `factor` of a call: one number, or one for each axis; lines have two.
    pub(crate) fn read(f: &Fields, solids: bool) -> Result<[f64; 3], Error> {
        if !matches!(f.get("factor"), Ok(Some(Value::Arr(_)))) {
            return Ok([f.req("factor")?; 3]);
        }
        match f.req::<Vec<f64>>("factor")?[..] {
            [x, y] => Ok([x, y, 1.0]),
            [x, y, z] if solids => Ok([x, y, z]),
            _ if solids => Err(Error::new("one number, [x, y] or [x, y, z]").in_field("factor")),
            _ => Err(Error::new("one number, or [x, y] for lines").in_field("factor")),
        }
    }
}
