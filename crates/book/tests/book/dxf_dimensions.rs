//! Dimensions read in (D2h) as the lines, arrows and number that the file keeps for each.

use crate::common::p;
use crate::dxf_blocks::{block, drawn};
use crate::dxf_read::{counted, mm};
use ludwig_book::Point2;
use ludwig_book::dxf::read::Drawing;
use ludwig_book::hatch;
use ludwig_book::model::Body;
use ludwig_book::pen::{Colour, Opacity};

const TOLD: &str = "DIMENSION as its lines and number, which no longer follow what it measures";

/// A line, an arrow as a filled triangle, another as a copy of a block, the number, and the points it was taken from.
fn picture() -> String {
    let arrow = block("_Dot", "10 0 20 0", "0 CIRCLE 10 0 20 0 40 1");
    let points = "0 POINT 8 Defpoints 10 0 20 0 0 POINT 8 Defpoints 10 90 20 0";
    let head = "0 SOLID 62 0 10 0 20 40 11 6 21 41 12 6 22 39 13 6 23 39";
    let things = format!(
        "0 LINE 62 0 10 0 20 40 11 90 21 40 {head} 0 INSERT 2 _Dot 10 90 20 40 0 MTEXT 10 45 20 42 40 3 71 8 1 90 {points}"
    );
    arrow + &block("*D1", "70 1 10 0 20 0", &things)
}

/// Its line's ends, a point inside its arrow, its round arrow's centre, and its number's words.
fn found(d: &Drawing) -> (Point2, Point2, Point2, String) {
    let paths: Vec<_> =
        d.items.iter().filter_map(|i| if let Body::Path(q) = &i.body { Some(&q.path) } else { None }).collect();
    let words = d.items.iter().find_map(|i| if let Body::Note(n) = &i.body { Some(n.text.clone()) } else { None });
    assert_eq!((paths.len(), d.items.len()), (2, 4));
    let round = paths[1].start().lerp(paths[1].spans().next().unwrap().to(), 0.5);
    (paths[0].start(), paths[0].end(), round, words.unwrap())
}

#[test]
fn a_dimension_comes_in_as_the_picture_the_file_keeps_of_it() {
    // The points it measures between and the number it found are the file's own business: only the picture is read.
    let own = "2 *d1 10 90 20 40 13 0 23 0 14 90 24 0 42 90 70 32 1 <>";
    for (more, at) in [
        ("", p(0.0, 0.0)),
        // A copied dimension shares the picture and says how far it was moved.
        ("12 1000 22 -500", p(1000.0, -500.0)),
    ] {
        let read = drawn(&picture(), &format!("0 DIMENSION {own} {more}"));
        let to = |x: f64, y: f64| at + p(x, y).to_vec();
        let (a, b, round, words) = found(&read);
        assert!(a.distance(to(0.0, 40.0)) < 1e-9 && b.distance(to(90.0, 40.0)) < 1e-9);
        assert!(round.distance(to(90.0, 40.0)) < 1e-9 && words == "90");
        let head = read.items.iter().find_map(|i| if let Body::Hatch(h) = &i.body { Some(h) } else { None }).unwrap();
        assert!((hatch::area(head) - 6.0).abs() < 1e-9 && hatch::contains(head, to(5.0, 40.0)));
        // No word of the points, which never print.
        assert!(counted(&read.unread).is_empty(), "{:?}", counted(&read.unread));
        assert_eq!(counted(&read.changed), [(TOLD, 1)]);
    }
    // Seen from behind, the whole picture is turned over.
    let read = drawn(&picture(), &format!("0 DIMENSION {own} 210 0 220 0 230 -1"));
    let (a, b, ..) = found(&read);
    assert!(a.distance(p(0.0, 40.0)) < 1e-9 && b.distance(p(-90.0, 40.0)) < 1e-9);
    // In a block, it goes where the copy goes.
    let nested = picture() + &block("plan", "10 0 20 0", &format!("0 DIMENSION {own}"));
    let read = drawn(&nested, "0 INSERT 2 plan 10 7 20 0 41 2 42 2");
    assert!(found(&read).1.distance(p(187.0, 80.0)) < 1e-9);
}

/// A sketch draws lines in the hand's ink, and a red arrow on one would be neither the file's nor ours: each part of a
/// dimension's picture says that it is one.
#[test]
fn a_dimension_s_parts_say_so() {
    let read = drawn(&picture(), "0 DIMENSION 2 *D1 62 1");
    assert!(read.items.iter().all(|i| i.mark));
    assert!(!mm("0 SOLID 10 0 20 0 11 3 21 1 12 3 22 -1").items[0].mark);
    // An arrow kept as a block of its own, too.
    let arrow = block("_Closed", "10 0 20 0", "0 SOLID 62 5 10 0 20 0 11 3 21 1 12 3 22 -1");
    let blocks = arrow + &block("*D1", "10 0 20 0", "0 INSERT 2 _Closed 62 3 10 0 20 0");
    let read = drawn(&blocks, "0 DIMENSION 2 *D1");
    assert!(read.items.len() == 1 && read.items[0].mark);
}

#[test]
fn a_dimension_without_a_picture_is_told() {
    let own = block("*D2", "10 0 20 0", "0 DIMENSION 2 *D2");
    for (blocks, more, why) in [
        ("", "2 *D1", "DIMENSION whose block is missing"),
        ("", "", "DIMENSION with a value missing"),
        (&picture()[..], "2 *D1 60 1", "DIMENSION on a hidden layer"),
        (&picture()[..], "2 *D1 210 1 220 0 230 0", "DIMENSION that does not lie flat"),
        (&own[..], "2 *D2", "DIMENSION of a block in itself"),
    ] {
        let read = drawn(blocks, &format!("0 DIMENSION {more}"));
        assert_eq!(counted(&read.unread), [(why, 1)], "{more}");
        assert!(read.items.is_empty());
    }
}

/// Corners that are filled, outside a dimension too: the last two are given crosswise.
#[test]
fn filled_corners_are_a_solid_area() {
    let area = |d: &Drawing| if let Body::Hatch(h) = &d.items[0].body { hatch::area(h) } else { 0.0 };
    for kind in ["SOLID", "TRACE"] {
        let read = mm(&format!("0 {kind} 62 1 440 33554559 10 0 20 0 11 30 21 0 12 0 22 20 13 30 23 20"));
        assert!((area(&read) - 600.0).abs() < 1e-9);
        assert_eq!(
            (read.items[0].colour, read.items[0].opacity),
            (Some(Colour(0xff_0000)), Opacity::new(127.0 / 255.0).unwrap())
        );
    }
    for last in ["", "13 0 23 20"] {
        let read = mm(&format!("0 SOLID 10 0 20 0 11 30 21 0 12 0 22 20 {last}"));
        assert!((area(&read) - 300.0).abs() < 1e-9);
        assert!(matches!(&read.items[0].body, Body::Hatch(h) if h.boundary.len() == 3));
    }
    for (corners, why) in [
        ("10 0 20 0 11 30 21 0 12 0", "SOLID with a value missing"),
        ("10 0 20 0 11 30 21 0 12 60 22 0", "SOLID too small or too fine to draw"),
        ("10 0 20 0 11 30 21 0 12 0 22 20 210 1 220 0 230 0", "SOLID that does not lie flat"),
    ] {
        assert_eq!(counted(&mm(&format!("0 SOLID {corners}")).unread), [(why, 1)]);
    }
}
