//! Each face by itself: its vertices on its plane, its loops the right way round and its holes in its outline.

use crate::body::{Body, Face};
use crate::fault::Fault;
use ludwig_math::area::{polygon_area, winding};
use ludwig_math::vec::Point2;

pub(super) fn planes(body: &Body) -> Vec<Fault> {
    let mut faults = vec![];
    for (face, f) in body.faces.iter().enumerate() {
        for vertex in f.loops.iter().flat_map(|l| body.ring(l)) {
            let v = &body.vertices[vertex];
            let by = f.plane.signed_distance(v.at).abs();
            // A plane that is not a number holds no vertex.
            if by.is_nan() || by > v.tol.mm() {
                faults.push(Fault::OffPlane { vertex, face, by });
            }
        }
    }
    faults
}

/// Needs loops that neither cross nor touch.
pub(super) fn loops(body: &Body) -> Vec<Fault> {
    let mut faults = vec![];
    for (face, f) in body.faces.iter().enumerate() {
        let flat = body.flat(f);
        for (ring, l) in flat.iter().enumerate() {
            let area = polygon_area(l);
            if if ring == 0 { area <= 0.0 } else { area >= 0.0 } {
                faults.push(Fault::Turned { face, ring });
            }
            // One point speaks for the whole hole, since no loop meets another.
            let within = |o: &[Point2]| winding(o, l[0]).is_some_and(|w| w != 0);
            let astray = |(k, o): (usize, &Vec<Point2>)| k != ring && within(o) != (k == 0);
            if ring > 0 && flat.iter().enumerate().any(astray) {
                faults.push(Fault::Astray { face, ring });
            }
        }
    }
    faults
}

/// Whether a point of a face's plane lies within its outline and in no hole, by its flat loops.
pub(super) fn covers(flat: &[Vec<Point2>], p: Point2) -> bool {
    let mut w = 0;
    for l in flat {
        match winding(l, p) {
            Some(k) => w += k,
            None => return false,
        }
    }
    w != 0
}

/// A face's vertices in ascending order.
pub(super) fn members(body: &Body, f: &Face) -> Vec<usize> {
    let mut m: Vec<usize> = f.loops.iter().flat_map(|l| body.ring(l)).collect();
    ludwig_math::sorted::sort_by(&mut m, |a, b| a.cmp(b));
    m
}
