//! A path with pieces of an ellipse and cubics in the book: kept to the bit, turned over in a mirrored copy, picked along
//! its curve, filled, and written to pages and drawing files.

use crate::common::p;
use crate::copies::{change, copy, scene};
use crate::dxf::{all, path as body, real, records, sid, whole};
use crate::dxf_read::paths;
use crate::views::{add, iid};
use ludwig_book::cache::Cache;
use ludwig_book::dxf::{dxf, read};
use ludwig_book::hit::Shape;
use ludwig_book::model::{Body, Book, Fill, Hatch, Span as Bend, View};
use ludwig_book::paint::Geom;
use ludwig_book::{Point2, Vec2, hatch, outline};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Curve, Way};
use ludwig_plane::path::{Path, Span};
use std::f64::consts::{PI, TAU};

const OVAL: Way = Way::Ellipse { center: Point2::new(0.0, 0.0), long: Vec2::new(300.0, 400.0), ratio: 0.3, ccw: true };
const BEND: Way = Way::Cubic { a: Point2::new(-200.0, -700.0), b: Point2::new(100.0, -600.0) };

/// Half of an ellipse from one end of its long axis to the other, a cubic on from there, and a line home.
fn leaf() -> Vec<Span> {
    vec![
        Span::Free { way: OVAL, to: p(-300.0, -400.0) },
        Span::Free { way: BEND, to: p(300.0, -500.1) },
        Span::Line { to: p(300.0, 400.0) },
    ]
}

/// The ellipse on its own.
fn ring() -> Vec<Span> {
    vec![Span::Free { way: OVAL, to: p(-300.0, -400.0) }, Span::Free { way: OVAL, to: p(300.0, 400.0) }]
}

fn book() -> Book {
    let (mut book, _) = scene();
    change(
        &mut book,
        vec![
            add("door", "leaf2", body(p(300.0, 400.0), &leaf())),
            add("plan", "m", Body::View(View { mirrored: true, ..copy("door") })),
        ],
    );
    book
}

fn curves(book: &Book, on: &str, id: &str) -> Vec<Vec<Curve>> {
    let (sheet, mut cache) = (book.sheet(&sid(on)).unwrap(), Cache::default());
    let parts = cache.get(book, &sid(on), sheet.item(&iid(id)).unwrap()).parts.clone();
    let of = |g| if let Geom::Path { path, .. } = g { Some(path.curves().to_vec()) } else { None };
    parts.into_iter().filter_map(|part| of(part.geom)).collect()
}

#[test]
fn it_reads_back_from_the_file_to_the_bit() {
    let book = book();
    let text = book.to_json();
    let says = concat!(
        r#""spans":[{"to":[-300.0,-400.0],"center":[0.0,0.0],"long":[300.0,400.0],"ratio":0.3,"ccw":true},"#,
        r#"{"to":[300.0,-500.1],"a":[-200.0,-700.0],"b":[100.0,-600.0]},{"to":[300.0,400.0]}]"#
    );
    assert!(text.contains(says), "{text}");
    let back = Book::from_json(&text).unwrap();
    assert_eq!((&back, back.to_json()), (&book, text));
}

#[test]
fn a_mirrored_copy_is_turned_over() {
    let book = book();
    let (own, turned) = (&curves(&book, "door", "leaf2")[0], &curves(&book, "plan", "m")[1]);
    for (a, b) in own.iter().zip(turned) {
        for k in 0..=8 {
            let (q, r) = (a.at(f64::from(k) / 8.0), b.at(f64::from(k) / 8.0));
            assert!(r.distance(p(-q.x, q.y)) < 1e-9, "{q:?} {r:?}");
        }
    }
}

#[test]
fn it_is_picked_along_its_curve() {
    let book = book();
    let shape = Shape::of(&book, book.sheet(&sid("door")).unwrap().item(&iid("leaf2")).unwrap());
    let oval = curves(&book, "door", "leaf2")[0][0];
    let (at, across) = (oval.at(0.3), oval.tangent(0.3).perp().vec());
    let reach = 30.0;
    assert!(shape.erased_by(at + across * reach, at - across * reach, 0.0), "across it");
    let along = oval.tangent(0.3).vec() * 5.0;
    assert!(shape.erased_by(at + across * reach - along, at + across * reach + along, 40.0), "beside it");
    assert!(!shape.erased_by(p(20.0, 20.0), p(25.0, 25.0), 1.0), "inside it");
}

#[test]
fn an_area_within_it_is_filled_to_its_edge() {
    let boundary = vec![p(300.0, 400.0), p(-300.0, -400.0)];
    let spans = vec![vec![Bend::Free { way: OVAL }; 2]];
    let fill = Fill::Pattern(hatch::Pattern::Solid);
    let area = Hatch { fill, boundary, holes: vec![], spans, scale: 1.0 };
    let drawn = &hatch::drawn(&area, 0.01)[0];
    let doubled: f64 = (0..drawn.len()).map(|i| drawn[i].to_vec().cross(drawn[(i + 1) % drawn.len()].to_vec())).sum();
    let whole = PI * 500.0 * 150.0;
    assert!((doubled / 2.0 - whole).abs() < 0.01 * 2200.0 && drawn.len() < 400, "{} of {whole}", doubled / 2.0);
    let points = outline::path_points(&ludwig_book::model::Path::new(
        Path::new(p(300.0, 400.0), &ring(), Tol::RESOLUTION).unwrap(),
        1.0,
    ));
    assert!(points.len() > 180, "{}", points.len());
}

#[test]
fn a_drawing_file_holds_an_ellipse_and_a_spline() {
    let mut book = crate::dxf::book();
    change(
        &mut book,
        vec![
            add("frame", "ring", body(p(300.0, 400.0), &ring())),
            add("frame", "leaf", body(p(300.0, 400.0), &leaf())),
        ],
    );
    let file = dxf(&book, book.sheet(&sid("frame")).unwrap()).unwrap();
    let told = |id: &str| file.lost.iter().any(|(item, what)| *item == iid(id) && what.contains("free curves"));
    assert!(told("leaf") && !told("ring"), "{:?}", file.lost);
    let text: String = file.bytes.iter().map(|b| char::from(*b)).collect();
    whole(&text);
    let of = |kind: &str| records(&text).into_iter().filter(|r| r.0 == kind).collect::<Vec<_>>();
    let ovals = of("ELLIPSE");
    assert_eq!(ovals.len(), 2);
    for oval in &ovals {
        assert_eq!([10, 20, 11, 21, 40, 41].map(|c| real(oval, c)), [0.0, 0.0, 300.0, 400.0, 0.3, 0.0]);
    }
    assert_eq!([real(&ovals[0], 42), real(&ovals[1], 42)], [TAU, PI]);
    let bends = of("SPLINE");
    assert_eq!((bends.len(), all(&bends[0], 40).len(), all(&bends[0], 10).len()), (1, 8, 4));
    // Our own reader, which finds them by another way, has them where they were.
    let back = read::read(&text, Some(1.0)).unwrap();
    let was: Vec<Curve> = [ring(), leaf()]
        .iter()
        .flat_map(|spans| Path::new(p(300.0, 400.0), spans, Tol::RESOLUTION).unwrap().curves().to_vec())
        .collect();
    let off = |q: Point2, all: &[Curve]| all.iter().map(|c| c.nearest(q).unwrap().1.distance(q)).fold(1e9, f64::min);
    let read: Vec<Curve> = paths(&back).iter().flat_map(|path| path.curves().to_vec()).collect();
    for c in &was {
        for k in 0..=50 {
            assert!(off(c.at(f64::from(k) / 50.0), &read) < 0.011, "{c:?}");
        }
    }
}
