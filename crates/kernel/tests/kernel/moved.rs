//! Faces moved out and in, and layers, against closed forms and the way a volume grows.

use crate::rig::{Round, circle, facing, moved, prism, rect, round_prism, star};
use crate::round_booleans::place;
use crate::turns::{about_y, half, outline};
use ludwig_kernel::{Body, Unmoved};
use proptest::prelude::*;
use std::f64::consts::PI;

fn grown(b: &Body, by: f64) -> Result<Body, Unmoved> {
    b.with_faces_moved(&vec![by; b.counts().faces])
}

fn volume(b: &Body) -> f64 {
    b.measures().volume
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} for {b}");
}

#[test]
fn boxes_pins_balls_and_rings_grow_and_shrink_by_their_formulas() {
    let slab = Body::new(prism(&rect(0.0, 0.0, 40.0, 30.0), &[rect(10.0, 10.0, 20.0, 20.0)], 0.0, 10.0)).unwrap();
    let pin = Body::new(round_prism(&circle(3.0, 4.0, 5.0), &[], 0.0, 10.0)).unwrap();
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    let ring = about_y(&[circle(9.0, 1.0, 4.0)], None).unwrap().body;
    for by in [-2.0, -0.5, 0.0, 1.0, 3.0] {
        let t = 2.0 * by;
        close(volume(&grown(&slab, by).unwrap()), ((40.0 + t) * (30.0 + t) - (10.0 - t).powi(2)) * (10.0 + t));
        close(volume(&grown(&pin, by).unwrap()), PI * (5.0 + by).powi(2) * (10.0 + t));
        close(volume(&grown(&ball, by).unwrap()), 4.0 / 3.0 * PI * (5.0 + by).powi(3));
        close(volume(&grown(&ring, by).unwrap()), 2.0 * PI * 9.0 * PI * (4.0 + by).powi(2));
    }
    // The tip of a cone goes along its axis: 3 to 4 to 5, so by 5 / 3 of the way out.
    let cone = about_y(&[crate::rig::straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    let high: f64 = 4.0 + 0.5 * 5.0 / 3.0 + 0.5;
    close(volume(&grown(&cone, 0.5).unwrap()), PI / 3.0 * (0.75 * high).powi(2) * high);
}

#[test]
fn what_is_used_up_is_refused_by_name() {
    let slab = Body::new(prism(&rect(0.0, 0.0, 40.0, 30.0), &[], 0.0, 10.0)).unwrap();
    assert!(matches!(grown(&slab, -5.0), Err(Unmoved::Gone(_))));
    let pin = Body::new(round_prism(&circle(3.0, 4.0, 5.0), &[], 0.0, 30.0)).unwrap();
    assert!(matches!(grown(&pin, -5.0), Err(Unmoved::Gone(_))));
    assert_eq!(slab.with_faces_moved(&[1.0]), Err(Unmoved::Distances));
    assert_eq!(slab.with_faces_moved(&[f64::NAN; 6]), Err(Unmoved::Distances));
    // Two legs that grow into each other.
    let fork = vec![
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 20.0),
        (18.0, 20.0),
        (18.0, 10.0),
        (12.0, 10.0),
        (12.0, 20.0),
        (0.0, 20.0),
    ];
    let fork = Body::new(prism(&fork, &[], 0.0, 10.0)).unwrap();
    assert!(grown(&fork, 2.0).is_ok());
    assert!(grown(&fork, 3.0).is_err() && grown(&fork, 4.0).is_err());
}

#[test]
fn a_layer_is_a_shell_open_where_it_is_asked_to_be() {
    let d = prism(&rect(0.0, 0.0, 40.0, 30.0), &[], 0.0, 10.0);
    let (top, bottom) = (facing(&d, 0.0, 0.0, 1.0), facing(&d, 0.0, 0.0, -1.0));
    let b = Body::new(d).unwrap();
    let layer = |inner, outer, open: &[usize]| b.layer(inner, outer, open).unwrap().body;
    let tub = layer(1.0, 0.0, &[top]);
    close(volume(&tub), 12000.0 - 38.0 * 28.0 * 9.0);
    assert_eq!((tub.counts().shells, tub.genus()), (1, 0));
    let closed = layer(1.0, 0.0, &[]);
    close(volume(&closed), 12000.0 - 38.0 * 28.0 * 8.0);
    assert_eq!(closed.counts().shells, 2);
    // A coat round a wall, open above and below, and one that lies on both sides of the face.
    close(volume(&layer(0.0, 2.0, &[top, bottom])), (44.0 * 34.0 - 1200.0) * 10.0);
    close(volume(&layer(1.0, 2.0, &[top, bottom])), (44.0 * 34.0 - 38.0 * 28.0) * 10.0);
    assert_eq!(b.layer(0.0, 0.0, &[]).unwrap_err(), Unmoved::Distances);
    // Beyond its own reach nothing is worked out: that took 14 s of an odd solid.
    assert_eq!(b.layer(60.0, 0.0, &[top]).unwrap_err(), Unmoved::Thick);
    // Every face of the layer tells which face it runs along.
    let made = b.layer(1.0, 0.0, &[top]).unwrap();
    assert_eq!(made.sources.len(), made.body.counts().faces);
    let pin = Body::new(round_prism(&circle(3.0, 4.0, 5.0), &[], 0.0, 10.0)).unwrap();
    close(volume(&pin.layer(1.0, 0.0, &[]).unwrap().body), PI * (250.0 - 16.0 * 8.0));
}

/// Grown a little and shrunk a little, the volume changes by the area; and each face lies where it was asked to.
fn grows(b: &Body, by: f64) -> Result<(), TestCaseError> {
    let (Ok(more), Ok(less)) = (grown(b, by), grown(b, -by)) else { return Err(TestCaseError::reject("used up")) };
    let area = b.measures().area;
    let rate = (volume(&more) - volume(&less)) / (2.0 * by);
    // What is left over is of the third order: a sharp corner reaches far, so the bound takes the change of the area.
    let bend = (more.measures().area + less.measures().area - 2.0 * area).abs();
    prop_assert!((rate - area).abs() <= bend + 1e-6 * area, "{rate} for {area}, {bend}");
    let back = grown(&more, -by);
    prop_assert!(back.is_ok(), "{back:?}");
    prop_assert!((volume(&back.unwrap()) - volume(b)).abs() <= 1e-6 * volume(b));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(40) })]

    #[test]
    fn prisms_grow_by_their_area(radii in proptest::collection::vec(20.0..60.0f64, 3..9), place in place(), by in 0.01..0.5f64) {
        let b = Body::new(moved(prism(&star(&radii), &[], 0.0, 25.0), &place)).unwrap();
        grows(&b, by)?;
    }

    #[test]
    fn turned_shapes_grow_by_their_area(r in outline(), place in place(), by in 0.01..0.2f64) {
        let Ok(made) = about_y(std::slice::from_ref::<Round>(&r), None) else { return Err(TestCaseError::reject("no solid")) };
        grows(&made.body.placed(&place).unwrap(), by)?;
    }
}
