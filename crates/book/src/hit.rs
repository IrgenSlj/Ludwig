//! Eraser and lasso tests, against centrelines (each node a disc, each pair a tapered capsule) rather than outlines:
//! exact for round-capped strokes and cheaper than polygons.
//!
//! Tolerances are the caller's: pass them in sheet units (screen pixels × sheet units per pixel), so a hit feels the
//! same at every zoom.

use crate::cut;
use crate::model::{Body, Book, Item, Path, Place, Sheet};
use crate::outline::{Kept, Node, edgewise, line_nodes, line_radius, stretches, trace};
use crate::pen::Outline;
use crate::within::Within;
use crate::{Point2, Vec2};
use crate::{dimension, hatch, placed};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::hit::{arc_near_segment, free_near_segment};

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
    /// The stretches of a stroke that crossed papers.
    Stretches(Vec<Kept>),
    /// An authored analytic path with a uniform nib in its local units.
    Path { path: Path, place: Place, radius: f64 },
    /// A fill's rings, the outer one first (even-odd).
    Area(Vec<Vec<Point2>>),
    /// The rings of a hatch without a fill, each back where it began: what lies inside is under the pointer, not the hatch.
    Edge(Vec<Vec<Point2>>),
    /// A note's or a dimension's box, as four corners in order.
    Quad([Point2; 4]),
    /// What a placed view shows, each at its place on the page with its box: a press looks closely only at what it
    /// can reach.
    Seen(Vec<(Bounds, Shape)>),
    /// The same through a frame, its corners counter-clockwise: only what lies inside can be reached.
    Framed([Point2; 4], Vec<(Bounds, Shape)>),
}

impl Shape {
    /// The shape of `item`, a view's read from its figure in `book`.
    pub fn of(book: &Book, item: &Item) -> Shape {
        let place = item.place;
        let k = place.scale();
        let placed = |nodes: Vec<Node>| -> Vec<Node> {
            nodes.into_iter().map(|n| Node { at: place.apply(n.at), r: n.r * k }).collect()
        };
        match &item.body {
            Body::Stroke(s) if !s.kept.is_empty() || !s.turns.is_empty() => {
                let nodes = placed(trace(item.medium, item.size, s));
                Shape::Stretches(stretches(&nodes, &edgewise(&s.kept, &s.turns, nodes.len())))
            }
            Body::Stroke(s) => Shape::Line(placed(trace(item.medium, item.size, s))),
            Body::Line(l) => Shape::Line(placed(line_nodes(item.medium, item.size, l))),
            // As far as model space goes, and without a width.
            Body::Construction(c) => {
                let ends = c.placed(&place).path().map(|p| [p.start(), p.end()]);
                Shape::Line(ends.into_iter().flatten().map(|at| Node { at, r: 0.0 }).collect())
            }
            Body::Path(p) => {
                Shape::Path { path: p.clone(), place, radius: line_radius(item.medium, item.size, p.scale) }
            }
            Body::Hatch(f) => {
                let rings = hatch::drawn(f, f.scale);
                let rings = rings.into_iter().map(|r| r.into_iter().map(|p| place.apply(p)).collect::<Vec<_>>());
                if !matches!(item.outline, Outline::Alone(_)) {
                    return Shape::Area(rings.collect());
                }
                Shape::Edge(rings.map(|r| [&r[..], r.get(..1).unwrap_or_default()].concat()).collect())
            }
            Body::Note(n) => Shape::Quad(n.corners().map(|c| place.apply(c))),
            Body::Dimension(d) => Shape::Quad(dimension::quad(&d.placed(&place))),
            Body::Image(i) => Shape::Quad(i.corners().map(|c| place.apply(c))),
            Body::View(v) => placed::shape(book, v, place),
        }
    }

    pub fn bounds(&self) -> Option<Bounds> {
        match self {
            Shape::Line(nodes) => line_bounds(nodes.iter()),
            Shape::Stretches(all) => line_bounds(all.iter().flat_map(|s| &s.nodes)),
            Shape::Path { path, place, radius } => {
                path_bounds(&path.path, *place).map(|b| b.grow(radius * place.scale()))
            }
            Shape::Quad(c) => Bounds::of(c.iter().copied()),
            Shape::Area(rings) | Shape::Edge(rings) => Bounds::of(rings.first().into_iter().flatten().copied()),
            Shape::Seen(all) => Bounds::of(all.iter().flat_map(|(b, _)| [b.min, b.max])),
            Shape::Framed(ring, all) => {
                let (seen, frame) = (Bounds::of(all.iter().flat_map(|(b, _)| [b.min, b.max]))?, Bounds::of(*ring)?);
                Some(seen.within(&frame))
            }
        }
    }

    /// Whether the eraser's latest move `a`–`b` touches the shape, within `tol` beyond its ink.
    pub fn erased_by(&self, a: Point2, b: Point2, tol: f64) -> bool {
        match self {
            Shape::Line(nodes) => line_near(nodes, a, b, tol),
            Shape::Stretches(all) => all.iter().any(|s| line_near(&s.nodes, a, b, tol)),
            Shape::Path { path, place, radius } => {
                let scale = place.scale();
                if scale == 0.0 {
                    return point_segment(Point2::ORIGIN + place.t, a, b) <= tol;
                }
                let local = |p: Point2| {
                    let p = (p.to_vec() - place.t) * (1.0 / scale);
                    Point2::new(
                        (place.a / scale) * p.x + (place.b / scale) * p.y,
                        (place.a / scale) * p.y - (place.b / scale) * p.x,
                    )
                };
                let (a, b) = (local(a), local(b));
                let aperture = radius + tol / scale;
                path.path.curves().iter().any(|c| match c {
                    Curve::Seg(s) => segment_segment(s.a(), s.b(), a, b) <= aperture,
                    Curve::Arc(arc) => arc_near_segment(arc, a, b, aperture, Tol::RESOLUTION),
                    Curve::Free(free) => free_near_segment(free, a, b, aperture, Tol::RESOLUTION),
                    Curve::Circle(_) => unreachable!("a path has a circle as two arcs"),
                })
            }
            Shape::Seen(all) => {
                let reach = Bounds::of([a, b]).map(|r| r.grow(tol));
                all.iter().any(|(bx, s)| reach.is_some_and(|r| r.overlaps(bx)) && s.erased_by(a, b, tol))
            }
            Shape::Framed(ring, all) => cut::inside(&cut::Ring(ring), [a, b])
                .is_some_and(|[a, b]| all.iter().any(|(_, s)| s.erased_by(a, b, tol))),
            Shape::Edge(rings) => {
                rings.iter().flat_map(|r| r.windows(2)).any(|w| segment_segment(w[0], w[1], a, b) <= tol)
            }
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
            Shape::Stretches(all) => all.iter().flat_map(|s| &s.nodes).map(|n| n.at).collect(),
            Shape::Path { path, place, .. } => std::iter::once(place.apply(path.path.start()))
                .chain(path.path.spans().map(|s| place.apply(s.to())))
                .collect(),
            Shape::Quad(c) => c.to_vec(),
            Shape::Area(rings) | Shape::Edge(rings) => rings.first().cloned().unwrap_or_default(),
            Shape::Seen(all) => all.iter().flat_map(|(_, s)| s.points()).collect(),
            // The box of each, brought inside: what is drawn reaches no farther.
            Shape::Framed(ring, all) => {
                let boxes = all.iter().flat_map(|(b, _)| b.ring());
                boxes.map(|p| cut::nearest(ring, p)).collect()
            }
        }
    }
}

fn line_bounds<'a>(nodes: impl Iterator<Item = &'a Node> + Clone) -> Option<Bounds> {
    let r = nodes.clone().map(|n| n.r).fold(0.0, f64::max);
    Bounds::of(nodes.map(|n| n.at)).map(|b| b.grow(r))
}

/// Whether the segment `a`–`b` comes within `tol` of a centreline's ink.
fn line_near(nodes: &[Node], a: Point2, b: Point2, tol: f64) -> bool {
    match nodes {
        [] => false,
        [n] => point_segment(n.at, a, b) <= n.r + tol,
        _ => nodes.windows(2).any(|w| segment_segment(w[0].at, w[1].at, a, b) <= w[0].r.max(w[1].r) + tol),
    }
}

pub(crate) fn path_bounds(path: &ludwig_plane::path::Path, place: Place) -> Option<Bounds> {
    Bounds::of(path.curves().iter().flat_map(|c| {
        let b = c.bbox();
        [b.min, b.max, Point2::new(b.min.x, b.max.y), Point2::new(b.max.x, b.min.y)].map(|p| place.apply(p))
    }))
}

/// The innermost of these closed paths round `p`: a place inside an outline says it as well as one on its line.
pub fn innermost<'a>(items: impl Iterator<Item = &'a Item>, p: Point2) -> Option<&'a Item> {
    let mut best: Option<(f64, &Item)> = None;
    for item in items {
        let Body::Path(Path { path, .. }) = &item.body else { continue };
        let Some(b) = path_bounds(path, item.place) else { continue };
        let size = (b.max.x - b.min.x) * (b.max.y - b.min.y);
        if best.is_none_or(|(least, _)| size < least)
            && b.overlaps(&Bounds { min: p, max: p })
            && item.place.unapply(p).is_some_and(|p| path.holds(p))
        {
            best = Some((size, item));
        }
    }
    best.map(|(_, item)| item)
}

/// What a loop or a window takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    /// What lies wholly inside.
    Inside,
    /// What lies inside or is crossed by the edge.
    Touch,
}

/// A window dragged on the paper from one corner to the other. Dragged to the right it takes what lies wholly
/// inside; dragged to the left, whatever it touches. The pad's view never turns, so the screen's right is the
/// sheet's +x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub from: Point2,
    pub to: Point2,
}

impl Window {
    pub fn take(&self) -> Take {
        if self.to.x >= self.from.x { Take::Inside } else { Take::Touch }
    }

    pub fn bounds(&self) -> Bounds {
        Bounds {
            min: Point2::new(self.from.x.min(self.to.x), self.from.y.min(self.to.y)),
            max: Point2::new(self.from.x.max(self.to.x), self.from.y.max(self.to.y)),
        }
    }

    /// The corners, counter-clockwise from the lowest.
    pub fn ring(&self) -> Vec<Point2> {
        self.bounds().ring()
    }

    /// The live items of `sheet` it takes, in paint order.
    pub fn items<'a>(&self, book: &Book, sheet: &'a Sheet) -> Vec<&'a Item> {
        lasso(book, sheet, &self.ring(), self.take())
    }

    /// Whether it takes the closed `ring`: wholly inside, or inside or crossing.
    pub fn takes(&self, ring: &[Point2]) -> bool {
        let b = self.bounds();
        match self.take() {
            Take::Inside => ring.iter().all(|p| b.contains(&Bounds { min: *p, max: *p })),
            Take::Touch => {
                let edge = self.ring();
                Bounds::of(ring.iter().copied()).is_some_and(|rb| rb.overlaps(&b))
                    && (ring.iter().any(|p| b.contains(&Bounds { min: *p, max: *p }))
                        || edge.iter().any(|c| winding(*c, ring) != 0)
                        || crossing(ring, &edge))
            }
        }
    }
}

/// Whether two closed loops' edges cross.
fn crossing(a: &[Point2], b: &[Point2]) -> bool {
    let edges = |r: &[Point2]| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).collect::<Vec<_>>();
    let eb = edges(b);
    edges(a).iter().any(|&(p, q)| eb.iter().any(|&(u, v)| segments_meet(p, q, u, v)))
}

/// The live items of `sheet` the closed loop `path` takes, in paint order.
pub fn lasso<'a>(book: &Book, sheet: &'a Sheet, path: &[Point2], mode: Take) -> Vec<&'a Item> {
    let Some(loop_box) = Bounds::of(path.iter().copied()) else { return Vec::new() };
    if path.len() < 3 {
        return Vec::new();
    }
    let crosses = |pts: &[Point2]| {
        pts.windows(2).any(|w| (0..path.len()).any(|i| segments_meet(w[0], w[1], path[i], path[(i + 1) % path.len()])))
    };
    sheet
        .live()
        .filter(|item| !book.passes(item))
        .filter(|item| {
            let shape = Shape::of(book, &book.dressed(item, None));
            let Some(b) = shape.bounds() else { return false };
            let mut pts = shape.points();
            match &shape {
                Shape::Quad(c) => pts.push(c[0]),
                Shape::Area(r) if !r[0].is_empty() => pts.push(r[0][0]),
                _ => {}
            }
            let crosses = || {
                // Not across the gaps between stretches or the lines of a view.
                if matches!(
                    shape,
                    Shape::Path { .. } | Shape::Stretches(_) | Shape::Edge(_) | Shape::Seen(_) | Shape::Framed(..)
                ) {
                    (0..path.len()).any(|i| shape.erased_by(path[i], path[(i + 1) % path.len()], 0.0))
                } else {
                    crosses(&pts)
                }
            };
            match mode {
                Take::Inside => {
                    (matches!(shape, Shape::Path { .. }) || loop_box.contains(&b))
                        && pts.iter().all(|p| winding(*p, path) != 0)
                        && !crosses()
                }
                Take::Touch => loop_box.overlaps(&b) && (pts.iter().any(|p| winding(*p, path) != 0) || crosses()),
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

    /// Dragged right a window takes what lies wholly inside; dragged left, what it touches as well.
    #[test]
    fn a_window_takes_by_the_way_it_was_dragged() {
        let p = Point2::new;
        let right = Window { from: p(0.0, 0.0), to: p(10.0, 10.0) };
        let left = Window { from: p(10.0, 10.0), to: p(0.0, 0.0) };
        assert_eq!((right.take(), left.take()), (Take::Inside, Take::Touch));
        assert_eq!(right.bounds(), left.bounds());
        let inside = [p(2.0, 2.0), p(4.0, 2.0), p(4.0, 4.0)];
        let across = [p(8.0, 8.0), p(14.0, 8.0), p(14.0, 14.0)];
        let around = [p(-5.0, -5.0), p(20.0, -5.0), p(20.0, 20.0), p(-5.0, 20.0)];
        let away = [p(20.0, 20.0), p(24.0, 20.0), p(24.0, 24.0)];
        assert!(right.takes(&inside) && !right.takes(&across) && !right.takes(&around));
        assert!(left.takes(&inside) && left.takes(&across) && left.takes(&around) && !left.takes(&away));
    }
}
