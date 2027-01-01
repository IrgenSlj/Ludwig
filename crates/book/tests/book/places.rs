//! A solid's places set all at once (3.15): who is where it was keeps its number, and what is said of a place stays with it.

use ludwig_book::frame::Frame;
use ludwig_book::places::{PlaceId, Places};
use ludwig_book::{Point3, Vec3};

fn at(x: f64) -> Point3 {
    Point3::new(x, 0.0, 0.0)
}

fn upright(x: f64) -> Frame {
    Frame::Plane { origin: at(x), u: Vec3::new(0.0, 1.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) }
}

/// The number of each place and its x.
fn told(places: &Places) -> Vec<(u32, f64)> {
    places.iter().map(|p| (p.id.0, p.frame.to_world(ludwig_book::Point2::new(0.0, 0.0)).unwrap().x)).collect()
}

fn three() -> Places {
    [0.0, 10.0, 20.0].map(upright).into_iter().collect()
}

#[test]
fn a_place_that_is_where_it_was_keeps_its_number_in_any_order() {
    let was = three();
    assert_eq!(
        was.stood(&[at(20.0), at(0.0), at(10.0)]).unwrap().iter().map(|p| p.id.0).collect::<Vec<_>>(),
        [2, 0, 1]
    );
    assert_eq!(told(&was.stood(&[at(0.0), at(5.0), at(20.0)]).unwrap()), [(0, 0.0), (1, 5.0), (2, 20.0)]);
}

#[test]
fn more_places_get_new_numbers_and_a_number_is_never_given_twice() {
    let fewer = three().stood(&[at(0.0)]).unwrap();
    assert_eq!(told(&fewer), [(0, 0.0)]);
    let more = fewer.stood(&[at(0.0), at(7.0)]).unwrap();
    assert_eq!(told(&more), [(0, 0.0), (3, 7.0)], "1 and 2 were of others");
    assert_eq!(more[1].pose.frame, upright(7.0), "turned as the first one is");
}

#[test]
fn what_is_said_of_a_place_goes_with_it() {
    let mut was = three();
    was.about(PlaceId(1)).unwrap().number = Some("B2".into());
    let now = was.stood(&[at(0.0), at(99.0), at(20.0), at(30.0)]).unwrap();
    let numbers: Vec<_> = now.iter().map(|p| p.about.number.as_deref()).collect();
    assert_eq!(numbers, [None, Some("B2"), None, None]);
}
