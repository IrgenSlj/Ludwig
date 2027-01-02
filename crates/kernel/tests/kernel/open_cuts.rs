//! Cones cut by flat faces that lean as much as their side or more: the edges are open curves, and no closed form holds them.

use crate::cones::{above, cone};
use crate::rig::{moved, prism, rect};
use crate::round_cuts::closed_but;
use ludwig_kernel::{Body, Fineness, Join, join};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3};
use std::f64::consts::PI;

fn block(from: [f64; 3], to: [f64; 3], by: &Transform) -> Body {
    let flat = prism(&rect(from[0], from[1], to[0], to[1]), &[], from[2], to[2] - from[2]);
    Body::new(moved(flat, by)).unwrap()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

fn drawn(b: &Body, bow: f64) {
    let d = b.draw(Fineness { bow, turn: 0.4 }).expect("drawn");
    let m = b.measures();
    let v = closed_but(&d, bow);
    assert!((v - m.volume).abs() < 2.0 * bow * m.area, "{v} for {}", m.volume);
}

/// The volume of what an upright plane `off` the axis takes from a stump, from the ground up, slice by slice.
fn slices(r: f64, top: f64, high: f64, off: f64) -> f64 {
    let wide = |z: f64| r + (top - r) * z / high;
    let slice = |z: f64| {
        let r = wide(z);
        if r <= off { 0.0 } else { r * r * (off / r).acos() - off * (r * r - off * off).sqrt() }
    };
    let n = 20_000;
    let step = high / f64::from(n);
    (0..n).map(|k| slice((f64::from(k) + 0.5) * step) * step).sum()
}

fn tight(b: &Body) -> f64 {
    (0..).map_while(|v| b.vertex(v)).map(|v| v.tol.mm()).fold(0.0, f64::max)
}

#[test]
fn a_tapered_column_in_a_wall() {
    let (r, top, high) = (300.0, 200.0, 3000.0);
    let column = cone(r, top, high);
    for off in [150.0, 0.5, 60.0] {
        for about in [0.0, 30.0, 90.0, 200.0] {
            let wall = block(
                [off, -2000.0, 0.0],
                [off + 400.0, 2000.0, high],
                &Transform::rotation(Point3::ORIGIN, Dir3::Z, about),
            );
            let within = made(&column, &wall, Join::Common);
            let volume = |b: &Body| b.measures().volume;
            let want = slices(r, top, high, off);
            assert!((volume(&within) / want - 1.0).abs() < 1e-7, "{} for {want}", volume(&within));
            let stands = made(&column, &wall, Join::Cut);
            let niche = made(&wall, &column, Join::Cut);
            let one = made(&column, &wall, Join::Union);
            for (b, want) in [
                (&within, volume(&within)),
                (&stands, volume(&column) - volume(&within)),
                (&niche, volume(&wall) - volume(&within)),
                (&one, volume(&column) + volume(&wall) - volume(&within)),
            ] {
                assert!((volume(b) / want - 1.0).abs() < 1e-9, "{} for {want}", volume(b));
                assert_eq!((b.solids(), b.genus()), (1, 0));
                assert!(tight(b) < 1e-5, "{}", tight(b));
                drawn(b, 0.5);
            }
            let by = Transform::rotation(Point3::ORIGIN, Dir3::Z, about);
            let [inside, outside] = [off + 5.0, off - 5.0].map(|x| by.apply_point(Point3::new(x, 3.0, 1000.0)));
            assert_eq!([within.contains(inside), within.contains(outside)], [Some(true), Some(false)]);
            assert_eq!([niche.contains(inside), stands.contains(outside)], [Some(false), Some(true)]);
        }
    }
}

/// The part of a pointed cone beyond a plane as steep as its side or steeper, by slices level with its foot.
#[test]
fn from_along_the_side_to_upright() {
    let (r, high) = (10.0, 40.0);
    let whole = cone(r, 0.0, high);
    let side = (high / r).atan().to_degrees();
    for lean in [side - 0.02, side - 1e-3, side - 1e-6, side, side + 1e-6, side + 1e-3, side + 3.0, 88.0] {
        let [part, rest] = [Join::Common, Join::Cut].map(|how| made(&whole, &above(35.0, lean, 33.0), how));
        let [v, w] = [&part, &rest].map(|b| b.measures().volume);
        let skin = part.measures().area;
        // At a height the plane is this far from the axis, on the side it falls to.
        let rise = lean.to_radians().tan();
        let n = 40_000;
        let step = high / f64::from(n);
        let slice = |k: i32| {
            let z = (f64::from(k) + 0.5) * step;
            let (wide, off) = (r * (1.0 - z / high), (35.0 - z) / rise);
            let share = (off / wide).clamp(-1.0, 1.0);
            (wide * wide * (share.acos() - share * (1.0 - share * share).sqrt())) * step
        };
        let want: f64 = (0..n).map(slice).sum();
        assert!((v / want - 1.0).abs() < 1e-5, "{lean}: {v} for {want}");
        // The edge lies within a millionth of a millimetre of both its faces.
        assert!((v + w - PI * r * r * high / 3.0).abs() < 1e-6 * skin, "{lean}: {v} and {w}");
        drawn(&part, 0.01);
        drawn(&rest, 0.01);
    }
}
