//! The agent's bounded measurement summaries use placed centreline geometry.

use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{Path as ExactPath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::inspect::{ItemRow, MeasureError, Measurement};
use ludwig_sketchbook::model::{Body, Book, Item, Line, Path, Place};

fn template() -> Item {
    Book::from_json(include_str!("../golden/book.json"))
        .unwrap()
        .sheets
        .iter()
        .find_map(|s| s.live().next().cloned())
        .unwrap()
}

#[test]
fn placed_line_arc_and_authored_circle_measure_in_sheet_units() {
    let mut item = template();
    item.place = Place::from([0.0, 2.0, 10.0, 20.0]);
    let point = Point2::new;
    item.body = Body::Line(Line {
        vertices: vec![point(0.0, 0.0), point(3.0, 0.0), point(3.0, 4.0)],
        closed: true,
        scale: 1.0,
    });
    assert_eq!(ItemRow(&item).measure().unwrap(), Measurement { length: 24.0, bounds: [2.0, 20.0, 10.0, 26.0] });

    let tol = Tol::RESOLUTION;
    let arc = Span::Arc { center: Point2::ORIGIN, to: point(-3.0, 4.0), ccw: true };
    let path = ExactPath::new(point(3.0, 4.0), &[arc], tol).unwrap();
    item.body = Body::Path(Path { path, scale: 1.0 });
    let measure = ItemRow(&item).measure().unwrap();
    assert!((measure.length - 20.0 * 0.75_f64.atan()).abs() <= 1e-12);
    assert_eq!(measure.bounds, [0.0, 14.0, 2.0, 26.0]);

    let circle = Circle::new(Point2::ORIGIN, 5.0, tol).unwrap();
    item.body = Body::Path(Path { path: ExactPath::from_circle(circle, tol).unwrap(), scale: 1.0 });
    let measure = ItemRow(&item).measure().unwrap();
    assert_eq!(measure.length, 10.0 * std::f64::consts::TAU);
    assert_eq!(measure.bounds, [0.0, 10.0, 20.0, 30.0]);
    item.place = Place::from([0.0, 0.0, 0.0, 0.0]);
    assert_eq!(ItemRow(&item).measure(), Err(MeasureError::InvalidGeometry));
}
