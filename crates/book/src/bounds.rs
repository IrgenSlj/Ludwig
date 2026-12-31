//! An upright box round points or a path.

use crate::place::Place;
use crate::{Point2, Vec2};

/// An axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Point2,
    pub max: Point2,
}

impl Bounds {
    pub fn of(points: impl IntoIterator<Item = Point2>) -> Option<Bounds> {
        let mut it = points.into_iter();
        let first = it.next()?;
        let mut b = Bounds { min: first, max: first };
        it.for_each(|p| b.reach(p));
        Some(b)
    }

    /// Takes a point in. Not inlined: every kind of points shares it.
    #[inline(never)]
    fn reach(&mut self, p: Point2) {
        self.min = Point2::new(self.min.x.min(p.x), self.min.y.min(p.y));
        self.max = Point2::new(self.max.x.max(p.x), self.max.y.max(p.y));
    }

    /// The corners, counter-clockwise from the lowest.
    pub fn ring(self) -> Vec<Point2> {
        vec![self.min, Point2::new(self.max.x, self.min.y), self.max, Point2::new(self.min.x, self.max.y)]
    }

    pub fn grow(self, d: f64) -> Bounds {
        Bounds { min: self.min - Vec2::new(d, d), max: self.max + Vec2::new(d, d) }
    }
    /// What of it lies in `o`, which it overlaps.
    pub fn within(&self, o: &Bounds) -> Bounds {
        Bounds {
            min: Point2::new(self.min.x.max(o.min.x), self.min.y.max(o.min.y)),
            max: Point2::new(self.max.x.min(o.max.x), self.max.y.min(o.max.y)),
        }
    }
    pub fn overlaps(&self, o: &Bounds) -> bool {
        self.min.x <= o.max.x && o.min.x <= self.max.x && self.min.y <= o.max.y && o.min.y <= self.max.y
    }
    pub fn contains(&self, o: &Bounds) -> bool {
        self.min.x <= o.min.x && self.min.y <= o.min.y && o.max.x <= self.max.x && o.max.y <= self.max.y
    }
}

/// Round a path where it is placed.
pub(crate) fn path_bounds(path: &ludwig_plane::path::Path, place: Place) -> Option<Bounds> {
    Bounds::of(path.curves().iter().flat_map(|c| {
        let b = c.bbox();
        [b.min, b.max, Point2::new(b.min.x, b.max.y), Point2::new(b.max.x, b.min.y)].map(|p| place.apply(p))
    }))
}
