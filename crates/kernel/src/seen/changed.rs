//! Where in a view a body that changed can show or hide anything else than it did.
//!
//! A face covers what its loops go round. Two loops of the same surface that differ in some edges go round the same points
//! save within what lies between those edges: for each edge the loop of its old course and its new one. So a wide floor with
//! one edge moved a little changes the view along that edge, and nowhere else. A flat face that came nearer still covers what
//! it covered, save what lies between its two places and along the edges that are seen elsewhere than they were.

use super::scene::REACH;
use super::{Placed, Strand};
use crate::draft::Surface;
use crate::surface::Flat;
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::free::Free;
use ludwig_math::interval::{Box2, Box3};
use ludwig_math::vec::{Point2, Point3};

/// A flat face seen steeper than this, by the cosine, is so near to edge on that a place near it may count as on it.
const STEEP: f64 = 0.01;

/// Boxes round all of the view that the body's faces and its cut cover in the one state and not in the other, each from the
/// nearest place where that can matter to the farthest. `None` when it stands elsewhere, is clear in one of them or lies
/// before the plane of the view in one.
pub(super) fn covers(old: &Placed, new: &Placed) -> Option<Vec<Box3>> {
    if old.own != new.own || old.clear != new.clear || old.boxes.is_empty() || new.boxes.is_empty() {
        return None;
    }
    let to = new.own.inverse();
    let mut near = vec![];
    for pair in pairs(old.flats.len(), new.flats.len(), |i, j| old.surfaces[i] == new.surfaces[j]) {
        let (Some(i), Some(j)) = pair else {
            let alone = pair.0.map(|i| old.boxes[i]).or(pair.1.map(|j| new.boxes[j]));
            near.extend(alone.map(behind));
            continue;
        };
        let lay = |plane: Plane| move |q| to.apply_point(plane.at_uv(q));
        match (old.surfaces[i], new.surfaces[j]) {
            (Surface::Plane(a), Surface::Plane(b)) => {
                let both = old.boxes[i].union(new.boxes[j]);
                let rate = |p: Plane| p.normal().vec().dot(new.eye).abs();
                if a != b && (rate(a).min(rate(b)) < STEEP || both.max.z > -2.0 * REACH) {
                    near.push(behind(both));
                    continue;
                }
                if a != b {
                    // A line between its two places lies before the one and behind the other.
                    near.push(both.expand(REACH));
                }
                loops([&old.flats[i], &new.flats[j]], [&lay(a), &lay(b)], a == b, |b| near.push(behind(b)));
            }
            (a, b) if a == b && old.flats[i] == new.flats[j] => {}
            _ => near.extend([old.boxes[i], new.boxes[j]].map(behind)),
        }
    }
    let lay = |q: Point2| Point3::new(q.x, q.y, 0.0);
    loops([&old.cut, &new.cut], [&lay, &lay], true, |b| near.push(any(b)));
    Some(near)
}

/// Which of the strands of the new state are none of the old one's, and boxes round those that only one of them has. The
/// others keep their order, and `same` is told of each by its places in both.
pub(super) fn strands(
    [old, new]: [(&[Strand], &[Box3]); 2],
    near: &mut Vec<Box3>,
    mut same: impl FnMut(usize, usize),
) -> Vec<bool> {
    let mut again = vec![true; new.0.len()];
    for pair in pairs(old.0.len(), new.0.len(), |i, j| old.0[i] == new.0[j]) {
        match pair {
            (Some(i), Some(j)) if old.0[i] == new.0[j] => {
                again[j] = false;
                same(i, j);
            }
            (i, j) => near.extend(i.map(|i| any(old.1[i])).into_iter().chain(j.map(|j| any(new.1[j])))),
        }
    }
    again
}

/// All that a change in a box of the view can reach, however near or far.
pub(super) fn any(b: Box3) -> Box3 {
    deep(b, [f64::NEG_INFINITY, f64::INFINITY]).expand(REACH)
}

/// The same for what covers nothing before it.
fn behind(b: Box3) -> Box3 {
    deep(b, [f64::NEG_INFINITY, b.max.z]).expand(REACH)
}

/// A box of the view from one depth to another.
pub(super) fn deep(b: Box3, [far, near]: [f64; 2]) -> Box3 {
    Box3 { min: Point3::new(b.min.x, b.min.y, far), max: Point3::new(b.max.x, b.max.y, near) }
}

/// Goes along two lists at once and pairs what is alike. Where they differ the longer rest goes on alone, so that one piece
/// put in or taken out leaves what follows in step; of two rests as long both go on, as a pair that is not alike.
fn pairs(old: usize, new: usize, alike: impl Fn(usize, usize) -> bool) -> Vec<(Option<usize>, Option<usize>)> {
    let (mut i, mut j, mut all) = (0, 0, vec![]);
    while i < old || j < new {
        let (left, right) = (old - i, new - j);
        let both = left == right || left > 0 && right > 0 && alike(i, j);
        let (a, b) = (both || left > right, both || right > left);
        all.push((a.then_some(i), b.then_some(j)));
        i += usize::from(a);
        j += usize::from(b);
    }
    all
}

/// Boxes round what the loops of two faces do not both go round in the view, each loop's points laid by its own `lay`, which
/// keeps lines straight. `one`: both lie on one surface.
fn loops(all: [&[Flat]; 2], lay: [&dyn Fn(Point2) -> Point3; 2], one: bool, mut found: impl FnMut(Box3)) {
    let laid = |k: usize, l: &Flat, n: usize| {
        let b = edge(l, n);
        let corners = [b.min, b.max, Point2::new(b.min.x, b.max.y), Point2::new(b.max.x, b.min.y)];
        Box3::around(corners.map(lay[k])).expect("four points")
    };
    let same = |[a, b]: [&Flat; 2], n: usize| {
        let ((from, way), (other, by)) = (course(a, n), course(b, n));
        let seen = |k: usize, ends: [Point2; 2]| ends.map(lay[k]).map(|p| (p.x, p.y));
        way == by && if one { from == other } else { way == Span::Line && seen(0, from) == seen(1, other) }
    };
    let [old, new] = all;
    for pair in pairs(old.len(), new.len(), |i, j| old[i] == new[j]) {
        match pair {
            (Some(i), Some(j)) if old[i].points.len() == new[j].points.len() => {
                let (a, b) = (&old[i], &new[j]);
                let differ = (0..a.points.len()).filter(|n| !same([a, b], *n));
                differ.for_each(|n| found(laid(0, a, n).union(laid(1, b, n))));
            }
            (i, j) => {
                for (k, l) in i.map(|i| (0, &old[i])).into_iter().chain(j.map(|j| (1, &new[j]))) {
                    (0..l.points.len()).map(|n| laid(k, l, n)).reduce(Box3::union).into_iter().for_each(&mut found);
                }
            }
        }
    }
}

/// An edge of a loop: its ends and how it goes from the one to the other.
fn course(l: &Flat, n: usize) -> ([Point2; 2], Span) {
    ([l.points[n], l.points[(n + 1) % l.points.len()]], l.spans[n])
}

fn edge(l: &Flat, n: usize) -> Box2 {
    let (ends, span) = course(l, n);
    let chord = Box2::around(ends).expect("two points");
    match span {
        Span::Line => chord,
        // All of its circle: no less than the arc.
        Span::Arc { center, .. } => {
            let r = center.distance(ends[0]).max(center.distance(ends[1]));
            chord.with(Point2::new(center.x - r, center.y - r)).with(Point2::new(center.x + r, center.y + r))
        }
        Span::Free { way } => union(chord, Free::through(ends[0], way, ends[1]).bbox()),
    }
}

fn union(a: Box2, b: Box2) -> Box2 {
    a.with(b.min).with(b.max)
}
