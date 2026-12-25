//! Our kernel's solids along a path against the independent one's: the same profile on the same way gives the same measures,
//! the same box and the same cuts.
#![cfg(feature = "occt")]

use crate::turns_occt::{arc, both, cut, line, near, p, pin, polygon};
use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::SectionPlane;
use ludwig_geometry::profile::{Curve, Profile, Segment, SegmentId};

fn way(curves: Vec<Curve>) -> Vec<Segment> {
    let segment = |(i, curve): (usize, Curve)| Segment { id: SegmentId::new(i.to_string()), curve };
    curves.into_iter().enumerate().map(segment).collect()
}

fn lines(at: &[DVec2]) -> Vec<Segment> {
    way(at.windows(2).map(|ends| line(ends[0], ends[1])).collect())
}

/// The ways: a corner both ways, a frame, a bend between two lines, a ring.
fn ways() -> [(&'static str, Vec<Segment>, bool); 5] {
    let corners = [p(0.0, 0.0), p(900.0, 0.0), p(1200.0, 700.0), p(2000.0, 300.0)];
    let frame = [p(0.0, 0.0), p(800.0, 0.0), p(800.0, 500.0), p(0.0, 500.0), p(0.0, 0.0)];
    let bend = vec![
        line(p(0.0, 0.0), p(600.0, 0.0)),
        arc(p(600.0, 0.0), p(800.0, 200.0), p(600.0, 200.0), true),
        line(p(800.0, 200.0), p(800.0, 900.0)),
    ];
    let ring = vec![
        arc(p(300.0, 0.0), p(-300.0, 0.0), DVec2::ZERO, true),
        arc(p(-300.0, 0.0), p(300.0, 0.0), DVec2::ZERO, true),
    ];
    let back = frame.iter().rev().copied().collect::<Vec<_>>();
    [
        ("corners", lines(&corners), false),
        ("a frame", lines(&frame), true),
        ("a frame the other way", lines(&back), true),
        ("a bend", way(bend), false),
        ("a ring", way(ring), true),
    ]
}

#[test]
fn solids_along_a_path_are_as_the_independent_kernel_makes_them() {
    let ell = [p(-30.0, 0.0), p(30.0, 0.0), p(30.0, 10.0), p(-20.0, 10.0), p(-20.0, 40.0), p(-30.0, 40.0)];
    let slanting = [p(5.0, 100.0), p(45.0, 110.0), p(20.0, 160.0)];
    let profiles: [(&str, Profile, Vec<Profile>); 4] = [
        ("an L", polygon(&ell), vec![]),
        ("a slanting one beside the path", polygon(&slanting), vec![]),
        ("a rail", pin(0.0, 900.0, 25.0), vec![]),
        ("a pipe", pin(0.0, 0.0, 25.0), vec![pin(0.0, 0.0, 20.0)]),
    ];
    for (which, way, closed) in &ways() {
        for (what, outer, holes) in &profiles {
            let what = format!("{what} along {which}");
            let mut made = both(|k| k.carry(outer, holes, way, *closed).unwrap_or_else(|e| panic!("{what}: {e}")));
            // The other kernel fits its mitred round edges and its bends to a tolerance.
            near(&what, &mut made, 1e-6, 1e-3);
            for (origin, normal) in [([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]), ([400.0, 0.0, 0.0], [1.0, 0.0, 0.0])] {
                let hits = made.each_mut().map(|(k, s)| {
                    let b = k.bounds(*s).unwrap();
                    let at = |i: usize| b.min[i] < origin[i] && origin[i] < b.max[i];
                    if normal[2] == 1.0 { at(2) } else { at(0) }
                });
                if hits == [true, true] {
                    let [ours, theirs] = cut(&mut made, &SectionPlane { origin, normal });
                    assert!((ours - theirs).abs() < 1e-4 * theirs, "{what} {origin:?}: {ours} for {theirs}");
                }
            }
        }
    }
}
