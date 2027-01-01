//! A view on its way (CAM1): softly to a place, and round a point that stays.

use crate::linked::{Rig, frame, pid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::eye::Stand;
use ludwig_book::frame::Frame;
use ludwig_book::model::Definition;
use ludwig_book::section::Side;
use ludwig_engine::trip::Trip;
use ludwig_engine::view::{From, View};
use ludwig_geometry::DVec3;

fn from(r: &Rig, at: From) -> View {
    let mut view = View::new(800.0, 600.0);
    view.stand(at, r.solids.parts());
    view
}

fn stood(trip: &Trip, gone: f64, even: bool) -> Stand {
    let mut view = View::new(800.0, 600.0);
    trip.at(&mut view, gone, even);
    view.kept()
}

#[test]
fn a_way_begins_and_ends_exactly_and_goes_the_nearer_way_round() {
    let r = Rig::new();
    let (mut a, mut b) = (from(&r, From::Perspective).kept(), from(&r, From::Side(Side::Right)).kept());
    (a.turn, b.turn, b.height) = (350.0, 20.0, a.height / 100.0);
    let trip = Trip::To { from: a, to: b };
    // The view keeps px for each mm, so a height comes back but for its last bits.
    let same = |x: Stand, y: Stand| {
        assert!((x.height / y.height - 1.0).abs() < 1e-12, "{x:?} {y:?}");
        assert_eq!(Stand { height: 0.0, ..x }, Stand { height: 0.0, ..y });
    };
    same(stood(&trip, 0.0, false), a);
    same(stood(&trip, 1.0, false), b);
    same(stood(&trip, 7.0, false), b);
    same(stood(&trip, f64::NAN, false), b);
    let half = stood(&trip, 0.5, false);
    assert!((half.turn - 5.0).abs() < 1e-9 && half.perspective, "over 0 and not back past 180: {half:?}");
    assert!((half.height / a.height - 0.1).abs() < 1e-9, "ten times closer, and then ten times more: {half:?}");
    // It starts and ends softly.
    let went = |t: f64| (stood(&trip, t, false).turn + 10.0).rem_euclid(360.0);
    assert!(went(0.1) < 1.0 && went(0.9) > 29.0, "{} {}", went(0.1), went(0.9));
    assert!((stood(&trip, 0.1, true).turn - 353.0).abs() < 1e-9, "or as fast all along");
}

/// "Orbit the house at eye level": level all the way, about the middle of the solids, which stays where it is.
#[test]
fn a_round_turns_about_one_point_and_ends_where_it_began() {
    let r = Rig::new();
    let parts = r.solids.parts();
    let middle = DVec3::new(1950.0, 1600.0, 45.0);
    let mut view = from(&r, From::EyeLevel);
    // So close that half of the solids are out of sight: a drag would turn about the face in the middle.
    view.zoom([400.0, 300.0], 3.0);
    let (began, at) = (view.kept(), view.screen(middle));
    let trip = view.round(parts, 360.0).unwrap();
    let mut last = began.turn;
    for i in 1..=100 {
        trip.at(&mut view, f64::from(i) / 100.0, false);
        let [x, y] = view.screen(middle);
        assert!((x - at[0]).abs() < 1e-6 && (y - at[1]).abs() < 1e-6, "{i}: {at:?} {x} {y}");
        let now = view.kept();
        let step = (last - now.turn).rem_euclid(360.0);
        assert!(step > 0.0 && step < 4.01 && now.tilt == 0.0, "{i}: {step}");
        last = now.turn;
    }
    assert_eq!(view.kept(), began, "a whole turn ends where it began, to the bit");
    // A turn that goes on into the next is as fast at the seam.
    trip.at(&mut view, 0.01, true);
    assert!(((began.turn - view.kept().turn).rem_euclid(360.0) - 3.6).abs() < 1e-9);
    // Round one of two.
    let mut r = Rig::new();
    let def = Definition { places: vec![Frame::plan(Point3::new(9000.0, 0.0, 0.0))].into(), ..frame() };
    r.edit(vec![Edit::AddPart { id: pid("far"), def }]);
    let parts = r.solids.parts();
    let one = parts.iter().position(|(id, _)| *id == pid("far")).unwrap();
    let Some(Trip::Round { about, .. }) = view.round(&parts[one..=one], 90.0) else { panic!("no way round") };
    assert_eq!(about, DVec3::new(9600.0, 725.0, 45.0));
    assert!(view.round(&[], 90.0).is_none() && view.round(parts, f64::NAN).is_none());
}
