//! Closed regions on a sheet: what a tap with the hatch tool hatches, and what a circle or a window hatch takes.
//!
//! A region is bounded by an item that closes on itself: a closed line, a hatch's outer ring, or a stroke whose ends
//! meet. A tap picks the smallest such ring around it, or with Tab a larger one; closed rings inside the chosen one,
//! and not around the tap, become its holes. A sweep takes from every ring's region, the outermost rings inside it
//! as its holes, so nested regions tile without overlap. Rings come from the derived cache, so they are placed and
//! traced once per item state.

use super::Cx;
use crate::Point2;
use ludwig_book::cache::Cache;
use ludwig_book::cut::{self, Rect};
use ludwig_book::hit::{Bounds, Shape, Take, Window, segment_segment, winding};
use ludwig_book::model::{Book, Sheet, SheetId};
use ludwig_math::area::polygon_area;

/// How near a stroke's ends must be, in screen px, for it to close a region.
const CLOSE_PX: f64 = 12.0;

/// A closed region: an outer ring and the rings cut out of it, in sheet units.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub boundary: Vec<Point2>,
    pub holes: Vec<Vec<Point2>>,
}

/// The ring a derived shape closes, if it does.
fn ring(shape: &Shape, tol: f64) -> Option<Vec<Point2>> {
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
    (ring.len() >= 3 && polygon_area(&ring).abs() > 0.0).then_some(ring)
}

fn inside(ring: &[Point2], p: Point2) -> bool {
    winding(p, ring) != 0
}

/// Every closed ring on the sheet with its box.
fn rings(book: &Book, sheet: &Sheet, id: &SheetId, cache: &mut Cache, tol: f64) -> Vec<(Bounds, Vec<Point2>)> {
    sheet
        .live()
        .filter_map(|item| {
            let d = cache.get(book, id, item);
            let r = ring(&d.shape, tol)?;
            Some((Bounds::of(r.iter().copied())?, r))
        })
        .collect()
}

impl Region {
    /// The region a tap at `p` hatches, if any: the smallest around it.
    pub fn at(cx: &mut Cx, p: Point2) -> Option<Region> {
        Self::around(cx, p).into_iter().next()
    }

    /// Every region around `p`, smallest first: the candidates when closed shapes overlap or nest.
    pub fn around(cx: &mut Cx, p: Point2) -> Vec<Region> {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
        let all = rings(cx.book, sheet, cx.sheet, cx.cache, CLOSE_PX * cx.units_per_px);
        let point = Bounds { min: p, max: p };
        let mut outers: Vec<&(Bounds, Vec<Point2>)> =
            all.iter().filter(|(b, r)| b.contains(&point) && inside(r, p)).collect();
        ludwig_math::sorted::sort_by(&mut outers, |a, b| polygon_area(&a.1).abs().total_cmp(&polygon_area(&b.1).abs()));
        outers.dedup_by(|a, b| a.1 == b.1);
        outers.into_iter().map(|outer| Self::with_holes(&all, outer, Some(p))).collect()
    }

    /// Every region on the sheet, one per distinct closed ring: what a circle or a window hatch takes from.
    pub fn all(cx: &mut Cx) -> Vec<Region> {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
        let mut all: Vec<(Bounds, Vec<Point2>)> = Vec::new();
        for r in rings(cx.book, sheet, cx.sheet, cx.cache, CLOSE_PX * cx.units_per_px) {
            if !all.iter().any(|a| a.1 == r.1) {
                all.push(r);
            }
        }
        all.iter().map(|outer| Self::with_holes(&all, outer, None)).collect()
    }

    /// The region inside `outer`: rings within it that are not around `p` are its holes; of nested ones only the
    /// outermost.
    fn with_holes(
        all: &[(Bounds, Vec<Point2>)],
        (outer_box, outer): &(Bounds, Vec<Point2>),
        p: Option<Point2>,
    ) -> Region {
        let around =
            |b: &Bounds, r: &[Point2]| p.is_some_and(|p| b.contains(&Bounds { min: p, max: p }) && inside(r, p));
        let within: Vec<&(Bounds, Vec<Point2>)> = all
            .iter()
            .filter(|(b, r)| r != outer && outer_box.contains(b) && r.iter().all(|q| inside(outer, *q)))
            .filter(|(b, r)| !around(b, r))
            .collect();
        let holes = within
            .iter()
            .filter(|(b, r)| {
                !within.iter().any(|(ob, or)| or != r && ob.contains(b) && r.iter().all(|q| inside(or, *q)))
            })
            .map(|(_, r)| r.clone())
            .collect();
        Region { boundary: outer.clone(), holes }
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
