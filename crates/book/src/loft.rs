//! A region that goes straight up to another shape than its own: to another outline of its figure, to a point, or with
//! every side leaning. The drawing shows both ends in plan, one over the other, and the part says how high the top lies.

use crate::Point2;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::ItemId;
use ludwig_plane::path::Path;

/// How far a side may lean, in degrees: beyond that it lies all but flat.
pub const MOST_LEAN: f64 = 89.0;

/// How a region goes up to its top.
#[derive(Clone, Debug, PartialEq)]
pub struct Loft {
    /// How far over the figure's plane the top lies, in model mm.
    pub height: f64,
    pub top: Top,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Top {
    /// Another closed path of the figure. With as many corners as the outline, the outline's first goes to the one this many
    /// after that path's first, and the others follow the same way round. With another number, neither path has an inward
    /// corner, and which goes where follows from the two (`math::between`).
    Path { path: ItemId, shift: u32 },
    /// This point of the figure.
    Point(Point2),
    /// Every side leans in by so many degrees, or out below zero.
    Lean(f64),
}

impl Loft {
    /// Why nothing can go up so, whatever the paths are.
    pub fn fault(&self) -> Option<&'static str> {
        if !(self.height.is_finite() && self.height > 0.0) {
            return Some("a loft's height is a number above zero");
        }
        match self.top {
            Top::Path { .. } => None,
            Top::Point(p) => (!p.to_vec().is_finite()).then_some("a loft goes to a point of finite numbers"),
            Top::Lean(by) => (!(by != 0.0 && by.abs() <= MOST_LEAN))
                .then_some("a side leans by up to 89 degrees, in or out, and not by zero"),
        }
    }

    /// The path of the figure that it goes up to.
    pub fn path(&self) -> Option<&ItemId> {
        if let Top::Path { path, .. } = &self.top { Some(path) } else { None }
    }

    /// The same once the outline is carried on the figure, where `by` says each place goes: a point goes along, a path by itself.
    pub fn carried(&mut self, by: impl Fn(Point2) -> Point2) {
        if let Top::Point(p) = &mut self.top {
            *p = by(*p);
        }
    }
}

/// The corners of a closed path of straight lines, in its order; `None` for any other.
pub fn corners(path: &Path) -> Option<Vec<Point2>> {
    let lines = path.closed() && path.curves().iter().all(|c| matches!(c, ludwig_plane::curve::Curve::Seg(_)));
    lines.then(|| path.curves().iter().filter_map(|c| c.ends()).map(|(a, _)| a).collect())
}

/// Whether a round of corners runs counter-clockwise.
fn ccw(corners: &[Point2]) -> bool {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| (*a - corners[0]).cross(*b - corners[0])).sum::<f64>() > 0.0
}

/// Where each corner of `outline` goes to on `top`, when its first goes to the one `shift` after the first of that: the others
/// follow the same way round, though one of the two is drawn the other way.
pub fn matched(outline: &[Point2], top: &[Point2], shift: u32) -> Vec<Point2> {
    let (n, shift) = (top.len(), shift as usize);
    let back = n > 0 && ccw(outline) != ccw(top);
    let at = |i: usize| if back { (shift % n + n - i) % n } else { (shift % n + i) % n };
    (0..n).map(|i| top[at(i)]).collect()
}

/// The shift that takes each corner the shortest way, all together: what a hand means that says nothing of it.
pub fn nearest(outline: &[Point2], top: &[Point2]) -> u32 {
    let far = |shift: &u32| -> f64 {
        matched(outline, top, *shift).iter().zip(outline).map(|(a, b)| (*a - *b).length_squared()).sum()
    };
    // As good as equal goes to the first, so that nothing hangs on rounding.
    let better = |best: Option<(u32, f64)>, shift: u32| match (best, far(&shift)) {
        (Some((_, least)), sum) if sum >= least * (1.0 - 1e-9) => best,
        (_, sum) => Some((shift, sum)),
    };
    (0..top.len() as u32).fold(None, better).map_or(0, |(shift, _)| shift)
}

impl ToJson for Loft {
    fn write(&self, out: &mut Out) {
        let (path, shift, point, lean) = match &self.top {
            Top::Path { path, shift } => (Some(&path.0), *shift, None, None),
            Top::Point(p) => (None, 0, Some([p.x, p.y]), None),
            Top::Lean(by) => (None, 0, None, Some(by)),
        };
        out.obj()
            .field("height", &self.height)
            .field_if(path.is_some(), "path", &path)
            .field_if(shift != 0, "shift", &shift)
            .field_if(point.is_some(), "point", &point)
            .field_if(lean.is_some(), "lean", &lean);
    }
}

impl FromJson for Loft {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let top = match (f.opt("path")?, f.opt::<[f64; 2]>("point")?, f.opt("lean")?) {
            (Some(path), None, None) => Top::Path { path: ItemId(path), shift: f.or("shift", 0)? },
            (None, Some([x, y]), None) => Top::Point(Point2::new(x, y)),
            (None, None, Some(by)) => Top::Lean(by),
            _ => return Err(Error::new("a loft goes to one of `path`, `point` and `lean`")),
        };
        let loft = Self { height: f.req("height")?, top };
        loft.fault().map_or(Ok(loft), |why| Err(Error::new(why)))
    }
}
