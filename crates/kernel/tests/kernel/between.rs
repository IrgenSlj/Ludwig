//! Round faces that slant to each other are told apart by a plane between them, and never when they run into each other.

use crate::rig::{circle, moved, round_prism, with};
use crate::round_booleans::place;
use ludwig_kernel::Body;
use ludwig_math::transform::Transform;
use ludwig_math::vec::Point3;
use proptest::prelude::*;
use std::f64::consts::PI;

proptest! {
    /// Two pins at any angle: when the check calls them clear, no point of one is in the other.
    #[test]
    fn pins_called_clear_are_clear(r in 3.0..9.0f64, place in place(), near in prop::array::uniform3(-14.0..14.0f64)) {
        let pin = |r: f64| round_prism(&circle(0.0, 0.0, r), &[], -20.0, 40.0);
        let shift = Transform::translation(Point3::new(near[0], near[1], near[2]) - place.apply_point(Point3::ORIGIN));
        let place = place.then(&shift);
        let both = Body::new(with(pin(5.0), moved(pin(r), &place)));
        let mut inside = false;
        for i in 0..40 {
            for (j, k) in (0..=20).flat_map(|j| (0..=4).map(move |k| (j, k))) {
                let (a, out) = (f64::from(i) * PI / 20.0, r * f64::from(k) / 4.0);
                let p = place.apply_point(Point3::new(out * a.cos(), out * a.sin(), f64::from(j) * 2.0 - 20.0));
                inside |= p.x.hypot(p.y) < 5.0 && p.z.abs() < 20.0;
            }
        }
        prop_assert!(!(inside && both.is_ok()));
    }
}
