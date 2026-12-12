//! Eraser and lasso tests, against centrelines (each node a disc, each pair a tapered capsule) rather than outlines:
//! exact for round-capped strokes and cheaper than polygons.
//!
//! Tolerances are the caller's: pass them in sheet units (screen pixels × sheet units per pixel), so a hit feels the
//! same at every zoom.

use crate::fill;
use crate::model::{Body, Item, Sheet};
use crate::outline::{Node, line_nodes, trace};
use crate::within::Within;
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
        Some(it.fold(Bounds { min: first, max: first }, |b, p| Bounds {
            min: Point2::new(b.min.x.min(p.x), b.min.y.min(p.y)),
            max: Point2::new(b.max.x.max(p.x), b.max.y.max(p.y)),
        }))
    }
    pub fn grow(self, d: f64) -> Bounds {
        Bounds { min: self.min - Vec2::new(d, d), max: self.max + Vec2::new(d, d) }
    }
    pub fn overlaps(&self, o: &Bounds) -> bool {
        self.min.x <= o.max.x && o.min.x <= self.max.x && self.min.y <= o.max.y && o.min.y <= self.max.y
    }
    pub fn contains(&self, o: &Bounds) -> bool {
        self.min.x <= o.min.x && self.min.y <= o.min.y && o.max.x <= self.max.x && o.max.y <= self.max.y
    }
}

/// Distance from `p` to the segment `a`–`b`.
pub fn point_segment(p: Point2, a: Point2, b: Point2) -> f64 {
    let d = b - a;
    let l2 = d.dot(d);
    let t = if l2 > 0.0 { ((p - a).dot(d) / l2).within(0.0, 1.0) } else { 0.0 };
    p.distance(a + d * t)
}

fn side(a: Point2, b: Point2, p: Point2) -> f64 {
    (b - a).cross(p - a)
}

/// Whether two segments cross or touch.
pub fn segments_meet(a0: Point2, a1: Point2, b0: Point2, b1: Point2) -> bool {
    let (d1, d2) = (side(b0, b1, a0), side(b0, b1, a1));
    let (d3, d4) = (side(a0, a1, b0), side(a0, a1, b1));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    // Touching or collinear: an endpoint lies on the other segment.
    point_segment(a0, b0, b1) == 0.0
        || point_segment(a1, b0, b1) == 0.0
        || point_segment(b0, a0, a1) == 0.0
        || point_segment(b1, a0, a1) == 0.0
}

/// Distance between the segments `a0`–`a1` and `b0`–`b1`.
pub fn segment_segment(a0: Point2, a1: Point2, b0: Point2, b1: Point2) -> f64 {
    if segments_meet(a0, a1, b0, b1) {
        return 0.0;
    }
    point_segment(a0, b0, b1)
        .min(point_segment(a1, b0, b1))
        .min(point_segment(b0, a0, a1))
        .min(point_segment(b1, a0, a1))
}

/// Non-zero winding number of `poly` (closed implicitly) around `p`, in floating point: picking works to a
/// tolerance, so the exact winding of the base maths is not needed here and its code stays out of the pad.
pub fn winding(p: Point2, poly: &[Point2]) -> i32 {
    let mut w = 0;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if a.y <= p.y {
            if b.y > p.y && side(*a, b, p) > 0.0 {
                w += 1;
            }
        } else if b.y <= p.y && side(*a, b, p) < 0.0 {
            w -= 1;
        }
    }
    w
}

/// What an item covers on its sheet, after its placement.
#[derive(Clone, Debug)]
pub enum Shape {
    /// A stroke's or straight line's centreline.
    Line(Vec<Node>),
    /// A fill's rings, the outer one first (even-odd).
    Area(Vec<Vec<Point2>>),
    /// A note's box, as four corners in order.
    Quad([Point2; 4]),
}

impl Shape {
    pub fn of(item: &Item) -> Shape {
        let place = item.place;
        let k = place.scale();
        let placed = |nodes: Vec<Node>| nodes.into_iter().map(|n| Node { at: place.apply(n.at), r: n.r * k }).collect();
        match &item.body {
            Body::Stroke(s) => Shape::Line(placed(trace(item.medium, item.size, s))),
            Body::Line(l) => Shape::Line(placed(line_nodes(item.medium, item.size, l))),
            Body::Fill(f) => Shape::Area(fill::rings(f).map(|r| r.iter().map(|p| place.apply(*p)).collect()).collect()),
            Body::Note(n) => Shape::Quad(n.corners().map(|c| place.apply(c))),
        }
    }

    pub fn bounds(&self) -> Option<Bounds> {
        match self {
            Shape::Line(nodes) => {
                let r = nodes.iter().map(|n| n.r).fold(0.0, f64::max);
                Bounds::of(nodes.iter().map(|n| n.at)).map(|b| b.grow(r))
            }
            Shape::Quad(c) => Bounds::of(c.iter().copied()),
            Shape::Area(rings) => Bounds::of(rings.first().into_iter().flatten().copied()),
        }
    }

    /// Whether the eraser's latest move `a`–`b` touches the shape, within `tol` beyond its ink.
    pub fn erased_by(&self, a: Point2, b: Point2, tol: f64) -> bool {
        match self {
            Shape::Line(nodes) => match nodes.as_slice() {
                [] => false,
                [n] => point_segment(n.at, a, b) <= n.r + tol,
                _ => nodes.windows(2).any(|w| segment_segment(w[0].at, w[1].at, a, b) <= w[0].r.max(w[1].r) + tol),
            },
            Shape::Quad(c) => winding(a, c) != 0 || (0..4).any(|i| segment_segment(c[i], c[(i + 1) % 4], a, b) <= tol),
            Shape::Area(rings) => {
                let inside = rings.iter().filter(|r| winding(a, r) != 0).count() % 2 == 1;
                inside
                    || rings
                        .iter()
                        .any(|r| (0..r.len()).any(|i| segment_segment(r[i], r[(i + 1) % r.len()], a, b) <= tol))
            }
        }
    }

    /// Whether the point `p` lies on the shape, within `tol` beyond its ink.
    pub fn touches(&self, p: Point2, tol: f64) -> bool {
        self.erased_by(p, p, tol)
    }

    fn points(&self) -> Vec<Point2> {
        match self {
            Shape::Line(nodes) => nodes.iter().map(|n| n.at).collect(),
            Shape::Quad(c) => c.to_vec(),
            Shape::Area(rings) => rings.first().cloned().unwrap_or_default(),
        }
    }
}

/// How a lasso picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lasso {
    /// Wholly inside the loop.
    Contain,
    /// Inside or crossed by the loop.
    Touch,
}

/// The live items of `sheet` the closed loop `path` picks, in paint order.
pub fn lasso<'a>(sheet: &'a Sheet, path: &[Point2], mode: Lasso) -> Vec<&'a Item> {
    let Some(loop_box) = Bounds::of(path.iter().copied()) else { return Vec::new() };
    if path.len() < 3 {
        return Vec::new();
    }
    let crosses = |pts: &[Point2]| {
        pts.windows(2).any(|w| (0..path.len()).any(|i| segments_meet(w[0], w[1], path[i], path[(i + 1) % path.len()])))
    };
    sheet
        .live()
        .filter(|item| {
            let shape = Shape::of(item);
            let Some(b) = shape.bounds() else { return false };
            let mut pts = shape.points();
            match &shape {
                Shape::Quad(c) => pts.push(c[0]),
                Shape::Area(r) if !r[0].is_empty() => pts.push(r[0][0]),
                _ => {}
            }
            match mode {
                Lasso::Contain => loop_box.contains(&b) && pts.iter().all(|p| winding(*p, path) != 0) && !crosses(&pts),
                Lasso::Touch => loop_box.overlaps(&b) && (pts.iter().any(|p| winding(*p, path) != 0) || crosses(&pts)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distances() {
        let o = Point2::new(0.0, 0.0);
        let x = Point2::new(10.0, 0.0);
        assert_eq!(point_segment(Point2::new(5.0, 3.0), o, x), 3.0);
        assert_eq!(point_segment(Point2::new(13.0, 4.0), o, x), 5.0);
        assert_eq!(segment_segment(o, x, Point2::new(5.0, -1.0), Point2::new(5.0, 1.0)), 0.0);
        assert_eq!(segment_segment(o, x, Point2::new(5.0, 2.0), Point2::new(5.0, 9.0)), 2.0);
        assert!(segments_meet(o, x, x, Point2::new(10.0, 5.0)));
    }

    #[test]
    fn winding_of_a_square() {
        let sq = [Point2::new(0.0, 0.0), Point2::new(4.0, 0.0), Point2::new(4.0, 4.0), Point2::new(0.0, 4.0)];
        assert_eq!(winding(Point2::new(2.0, 2.0), &sq).abs(), 1);
        assert_eq!(winding(Point2::new(5.0, 2.0), &sq), 0);
    }
}
