//! Closed regions on a sheet: what a tap with the hatch tool hatches, and what a circle or a window hatch takes.
//!
//! A region is bounded by an item that closes on itself: a closed line, a hatch's outer ring, or a stroke whose ends
//! meet. A tap picks the smallest such ring around it, or with Tab a larger one; closed rings inside the chosen one,
//! and not around the tap, become its holes. A sweep takes from every ring's region, the outermost rings inside it
//! as its holes, so nested regions tile without overlap. Rings come from the derived cache, so they are placed and
//! traced once per item state.

use super::Cx;
use crate::Point2;
use ludwig_book::cut::{self, Rect};
use ludwig_book::hit::{Shape, Take, Window, segment_segment, winding};
use ludwig_book::model::{Path, Place};
use ludwig_math::area::polygon_area;
use ludwig_math::tol::Tol;
use ludwig_plane::nest::{Lies, Outline, outermost};
use ludwig_plane::place::Motion;

const TOL: Tol = Tol::RESOLUTION;

/// How near a stroke's ends must be, in screen px, for it to close a region.
const CLOSE_PX: f64 = 12.0;

/// A closed region: an outer ring and the rings cut out of it, in sheet units.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub boundary: Vec<Point2>,
    pub holes: Vec<Vec<Point2>>,
}

/// A closed ring of the sheet: its corners, a bow in short chords, and the exact outline they stand for.
struct Ring {
    points: Vec<Point2>,
    outline: Outline,
}

/// The exact outline of a placed path.
fn laid(path: &Path, place: Place) -> Option<Outline> {
    let path = Motion::similar(place.a, place.b, place.t).ok()?.path(&path.path, TOL).ok()?;
    Outline::of(path.curves(), TOL)
}

/// The ring a derived shape closes, if it does.
fn ring(shape: &Shape, tol: f64) -> Option<Ring> {
    let mut exact = None;
    let mut ring: Vec<Point2> = match shape {
        Shape::Line(nodes) => {
            let (first, last) = (nodes.first()?.at, nodes.last()?.at);
            if first.distance(last) > tol {
                return None;
            }
            nodes.iter().map(|n| n.at).collect()
        }
        Shape::Path { path, place, .. } => {
            if path.path.start().distance(path.path.end()) * place.scale() > tol {
                return None;
            }
            exact = laid(path, *place);
            ludwig_book::outline::path_points(path).into_iter().map(|at| place.apply(at)).collect()
        }
        Shape::Area(rings) => rings.first()?.clone(),
        // A stroke that went on over another paper closes nothing on this one, and what a view shows is hatched on its
        // figure's sheet.
        Shape::Quad(_) | Shape::Stretches(_) | Shape::Seen(_) | Shape::Framed(..) => return None,
    };
    if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
        ring.pop();
    }
    if ring.len() < 3 || polygon_area(&ring) == 0.0 {
        return None;
    }
    let outline = exact.or_else(|| Outline::through(&ring, TOL))?;
    Some(Ring { points: ring, outline })
}

fn inside(ring: &[Point2], p: Point2) -> bool {
    winding(p, ring) != 0
}

/// Every closed ring on the sheet.
fn rings(cx: &mut Cx) -> Vec<Ring> {
    let tol = CLOSE_PX * cx.units_per_px;
    let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
    sheet.live().filter_map(|item| ring(&cx.cache.get(cx.book, cx.sheet, item).shape, tol)).collect()
}

impl Region {
    /// The region a tap at `p` hatches, if any: the smallest around it.
    pub fn at(cx: &mut Cx, p: Point2) -> Option<Region> {
        Self::around(cx, p).into_iter().next()
    }

    /// Every region around `p`, smallest first: the candidates when closed shapes overlap or nest.
    pub fn around(cx: &mut Cx, p: Point2) -> Vec<Region> {
        let all = rings(cx);
        let mut outers: Vec<&Ring> = all.iter().filter(|r| r.outline.holds(p)).collect();
        ludwig_math::sorted::sort_by(&mut outers, |a, b| {
            polygon_area(&a.points).abs().total_cmp(&polygon_area(&b.points).abs())
        });
        outers.dedup_by(|a, b| a.points == b.points);
        outers.into_iter().map(|outer| Self::with_holes(&all, outer, Some(p))).collect()
    }

    /// Every region on the sheet, one per distinct closed ring: what a circle or a window hatch takes from.
    pub fn all(cx: &mut Cx) -> Vec<Region> {
        let mut all: Vec<Ring> = Vec::new();
        for r in rings(cx) {
            if !all.iter().any(|a| a.points == r.points) {
                all.push(r);
            }
        }
        all.iter().map(|outer| Self::with_holes(&all, outer, None)).collect()
    }

    /// The region inside `outer`: of the rings that lie in it, and not around `p`, the outermost are its holes, also
    /// those that share its edge or each other's.
    fn with_holes(all: &[Ring], outer: &Ring, p: Option<Point2>) -> Region {
        let (mut within, mut outlines) = (Vec::new(), Vec::new());
        for r in all {
            if matches!(r.outline.lies(&outer.outline, TOL), Lies::In { .. }) && !p.is_some_and(|p| r.outline.holds(p))
            {
                within.push(&r.points);
                outlines.push(&r.outline);
            }
        }
        let holes = (0..within.len()).filter(|&i| outermost(&outlines, i, TOL)).map(|i| within[i].clone()).collect();
        Region { boundary: outer.points.clone(), holes }
    }

    fn rings(&self) -> impl Iterator<Item = &Vec<Point2>> {
        std::iter::once(&self.boundary).chain(&self.holes)
    }

    fn edges(&self) -> impl Iterator<Item = (Point2, Point2)> {
        self.rings().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])))
    }

    /// Whether `p` lies in the region: inside its boundary and in none of its holes.
    pub fn holds(&self, p: Point2) -> bool {
        self.rings().filter(|r| inside(r, p)).count() % 2 == 1
    }

    /// Whether the circle of radius `r` swept from `a` to `b` reaches into the region: its centre is in it, or its
    /// edge comes within `r` of the path.
    pub fn swept(&self, a: Point2, b: Point2, r: f64) -> bool {
        self.holds(a) || self.edges().any(|(p, q)| segment_segment(p, q, a, b) <= r)
    }

    /// Whether the window takes the region: dragged right, when its boundary lies wholly inside; dragged left, when
    /// a corner of the window lies in the region or an edge of the region crosses the window.
    pub fn taken_by(&self, w: &Window) -> bool {
        let b = w.bounds();
        match w.take() {
            Take::Inside => w.takes(&self.boundary),
            Take::Touch => self.holds(b.min) || self.edges().any(|(p, q)| cut::span(&Rect(b), p, q).is_some()),
        }
    }
}
