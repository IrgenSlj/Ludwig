//! Parts that go up to another shape, and along a path that climbs (1.5): how they are written, and what a book refuses.

use crate::common::p;
use crate::parts::{add, frame, iid, pid, scene, st};
use ludwig_book::Point2;
use ludwig_book::edit::{Edit, commit};
use ludwig_book::loft::{Loft, Top, matched, nearest};
use ludwig_book::model::{Along, Body, Book, Definition, How, Path};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_plane::place::Motion;

fn square(at: Point2, side: f64) -> Body {
    let corners = [p(at.x + side, at.y), p(at.x + side, at.y + side), p(at.x, at.y + side), at];
    let spans: Vec<Span> = corners.iter().map(|&to| Span::Line { to }).collect();
    Body::Path(Path::new(path::Path::new(at, &spans, Tol::RESOLUTION).unwrap(), 1.0))
}

fn up(height: f64, top: Top) -> Definition {
    Definition { how: How::Loft(Loft { height, top }), holes: vec![], ..frame() }
}

fn to(path: &str, shift: u32) -> Top {
    Top::Path { path: iid(path), shift }
}

#[test]
fn a_loft_and_a_climb_read_back_and_take_their_paths_along() {
    let (mut book, mut h) = scene();
    let climbs = Definition { how: How::Along(Along { climb: -900.0, ..Along::new(iid("open")) }), ..frame() };
    let leans = Definition { holes: vec![iid("opening")], ..up(500.0, Top::Lean(-12.5)) };
    let all =
        [up(3000.0, to("top", 0)), up(3000.0, to("top", 2)), up(1500.0, Top::Point(p(600.0, 725.0))), leans, climbs];
    let ids = ["a", "b", "c", "d", "e"];
    let edits = all.iter().zip(ids).map(|(def, id)| Edit::AddPart { id: pid(id), def: def.clone() });
    let edits = std::iter::once(add("top", square(p(300.0, 400.0), 600.0))).chain(edits).collect();
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let text = book.to_json();
    for written in [
        r#""loft":{"height":3000.0,"path":"top"}"#,
        r#""loft":{"height":3000.0,"path":"top","shift":2}"#,
        r#""loft":{"height":1500.0,"point":[600.0,725.0]}"#,
        r#""loft":{"height":500.0,"lean":-12.5}"#,
        r#""along":{"path":"open","climb":-900.0}"#,
    ] {
        assert!(text.contains(written), "{written} in {text}");
    }
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back.parts.iter().map(|p| p.def.clone()).collect::<Vec<_>>(), all);
    let least = book.of_parts();
    let plan = least.sheet(&frame().of).unwrap();
    assert!(plan.item(&iid("top")).is_some() && plan.item(&iid("open")).is_some());
    let two = text.replace(r#""lean":-12.5"#, r#""lean":-12.5,"path":"top""#);
    assert!(Book::from_json(&two).unwrap_err().to_string().contains("goes to one of"));
    // What no command would write is not read either.
    let steep = text.replace(r#""lean":-12.5"#, r#""lean":135.0"#);
    assert!(Book::from_json(&steep).unwrap_err().to_string().contains("up to 89 degrees"));
}

#[test]
fn a_loft_that_cannot_be_is_refused() {
    let (mut book, mut h) = scene();
    let holed = |top| Definition { holes: vec![iid("opening")], ..up(500.0, top) };
    let climb = Definition { how: How::Along(Along { climb: f64::NAN, ..Along::new(iid("open")) }), ..frame() };
    for (def, why) in [
        (up(0.0, to("opening", 0)), "height is a number above zero"),
        (up(f64::INFINITY, Top::Lean(5.0)), "height is a number above zero"),
        (up(500.0, Top::Lean(0.0)), "up to 89 degrees"),
        (up(500.0, Top::Lean(90.0)), "up to 89 degrees"),
        (up(500.0, Top::Point(p(f64::NAN, 0.0))), "finite numbers"),
        (up(500.0, to("none", 0)), "no item `none`"),
        (up(500.0, to("open", 0)), "closed drafted paths"),
        (up(500.0, to("outline", 0)), "another path of its figure"),
        (holed(Top::Point(p(1.0, 1.0))), "has no holes"),
        (climb, "finite numbers"),
    ] {
        let said = commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def }], st(3)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn corners_go_the_same_way_round_and_the_nearest_match_is_the_first_of_equals() {
    let low = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 2.0), p(0.0, 2.0)];
    let high = [p(3.0, 1.5), p(3.0, 0.5), p(1.0, 0.5), p(1.0, 1.5)];
    let shift = nearest(&low, &high);
    assert_eq!(shift, 2);
    assert_eq!(matched(&low, &high, shift), [p(1.0, 0.5), p(3.0, 0.5), p(3.0, 1.5), p(1.0, 1.5)]);
    assert_eq!(matched(&low, &high, shift + 4), matched(&low, &high, shift), "once round is the same");
    // All to one middle: any match is as good.
    assert_eq!(nearest(&low, &[p(2.0, 1.0); 4]), 0);
}

#[test]
fn a_point_goes_along_with_its_outline() {
    let mut roof = Loft { height: 900.0, top: Top::Point(p(1.0, 0.0)) };
    let turned = Motion::similar(0.0, 1.0, ludwig_book::Vec2::new(10.0, 0.0)).unwrap();
    roof.carried(|p| turned.point(p));
    assert_eq!(roof.top, Top::Point(p(10.0, 1.0)));
}
