//! Dimensions (G4, M12): one body for the pad's and Ludwig's; a measured number kept as text and measured again by
//! the writer, in the same undo step, when its place or its sheet's scale changes; a typed one kept as typed; an
//! earlier book's reads unchanged.

use ludwig_book::edit::{Edit, History, Stamp, Went, commit, undo};
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, DimensionKind, ItemId, Number, Path, Pen, Place, SheetId, SheetKind,
};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

const SHEET: &str = "s";

/// A page at 1:100 in paper mm, with a dimension 30 mm long on it.
fn page(number: Number) -> (Book, History) {
    let mut book = Book::new("Flat");
    let mut h = History::default();
    let sheet = SheetId(SHEET.into());
    let add_sheet = Edit::AddSheet {
        id: sheet.clone(),
        name: "Plan".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::Page { scale: Some(100.0) },
    };
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(Point2::new(15.0, -10.0)),
        number,
        ..Dimension::new(Point2::new(0.0, 0.0), Point2::new(30.0, 40.0), "?".into(), 3.5, 0.25)
    };
    let add = Edit::Add { sheet, id: ItemId("d".into()), pen: Pen::default(), layer: None, body: Body::Dimension(d) };
    commit(&mut book, &mut h, vec![add_sheet, add], st(1)).unwrap();
    (book, h)
}

fn dimension(book: &Book) -> Dimension {
    let sheet = book.sheet(&SheetId(SHEET.into())).unwrap();
    let Some(Body::Dimension(d)) = sheet.live().map(|i| &i.body).find(|b| matches!(b, Body::Dimension(_))) else {
        panic!("no dimension")
    };
    d.clone()
}

fn number(book: &Book) -> String {
    dimension(book).text
}

fn rescale(book: &mut Book, h: &mut History, n: f64, nonce: u32) {
    commit(book, h, vec![Edit::ScaleSheet { sheet: SheetId(SHEET.into()), scale: Some(n) }], st(nonce)).unwrap();
}

#[test]
fn the_writer_measures_a_measured_number_when_it_is_laid_and_when_its_sheet_is_rescaled() {
    let (mut book, mut h) = page(Number::Plain);
    assert_eq!(number(&book), "3000", "30 mm along it at 1:100, whole millimetres, no unit");
    rescale(&mut book, &mut h, 50.0, 2);
    assert_eq!(number(&book), "1500");
    assert!(undo(&mut book, &mut h, st(3)));
    assert_eq!(number(&book), "3000", "the scale and the number are one step");
    commit(&mut book, &mut h, vec![Edit::ScaleSheet { sheet: SheetId(SHEET.into()), scale: None }], st(4)).unwrap();
    assert_eq!(number(&book), "", "nothing to scale, nothing measured");
}

#[test]
fn a_measured_number_follows_its_place_and_a_typed_one_stays() {
    let (mut book, mut h) = page(Number::Readout);
    assert_eq!(number(&book), "3\u{2009}000 mm", "read the way the pad reads a length");
    // Turned a quarter and doubled: the horizontal measure turns with it, so it reads twice as long.
    let place = Place { a: 0.0, b: 2.0, t: Vec2::new(5.0, 5.0) };
    let moved = Edit::Place { sheet: SheetId(SHEET.into()), id: ItemId("d".into()), place };
    commit(&mut book, &mut h, vec![moved], st(2)).unwrap();
    assert_eq!(number(&book), "6\u{2009}000 mm");

    let typed =
        Edit::Retext { sheet: SheetId(SHEET.into()), id: ItemId("d".into()), text: "6 m".into(), extent: Vec2::ZERO };
    commit(&mut book, &mut h, vec![typed], st(3)).unwrap();
    rescale(&mut book, &mut h, 20.0, 4);
    assert_eq!(number(&book), "6 m", "typed over, it is kept as typed");
}

#[test]
fn a_dimension_keeps_its_kind_placement_and_number_through_the_file_and_an_earlier_book_reads_as_typed() {
    let (book, _) = page(Number::Plain);
    let again = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(again, book);

    let earlier = r#"{"kind":"dimension","a":[0,0],"b":[3,4],"text":"5.00","em":2,"scale":0.5}"#;
    let body: Body = ludwig_book::json::from_str(earlier).unwrap();
    let plain = Dimension::new(Point2::new(0.0, 0.0), Point2::new(3.0, 4.0), "5.00".into(), 2.0, 0.5);
    assert_eq!(body, Body::Dimension(plain));
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn polyline(points: &[Point2]) -> path::Path {
    let spans: Vec<Span> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    path::Path::new(points[0], &spans, Tol::RESOLUTION).unwrap()
}

fn end(item: &str, t: f64) -> On<CurveRef> {
    On::End { curve: CurveRef { item: ItemId(item.into()), span: 0 }, t }
}

fn edit(book: &mut Book, h: &mut History, e: Edit, nonce: u32) {
    commit(book, h, vec![e], st(nonce)).unwrap();
}

/// A wall from (0, 0) to (30, 0) on the 1:100 page, dimensioned end to end, each point kept on its end.
fn wall() -> (Book, History) {
    let (mut book, mut h) = page(Number::Plain);
    let sheet = SheetId(SHEET.into());
    edit(&mut book, &mut h, Edit::Delete { sheet: sheet.clone(), id: ItemId("d".into()) }, 2);
    let line = Body::Path(Path::new(polyline(&[p(0.0, 0.0), p(30.0, 0.0)]), 1.0));
    edit(
        &mut book,
        &mut h,
        Edit::Add { sheet: sheet.clone(), id: ItemId("wall".into()), pen: Pen::default(), layer: None, body: line },
        3,
    );
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(p(15.0, -10.0)),
        on: Box::new([Some(end("wall", 0.0)), Some(end("wall", 1.0)), None]),
        number: Number::Plain,
        ..Dimension::new(p(0.0, 0.0), p(30.0, 0.0), String::new(), 3.5, 0.25)
    };
    let add = Edit::Add { sheet, id: ItemId("dim".into()), pen: Pen::default(), layer: None, body: Body::Dimension(d) };
    edit(&mut book, &mut h, add, 4);
    (book, h)
}

fn reshape(book: &mut Book, h: &mut History, id: &str, points: &[Point2], nonce: u32) {
    let e = Edit::Reshape { sheet: SheetId(SHEET.into()), id: ItemId(id.into()), path: polyline(points) };
    edit(book, h, e, nonce);
}

fn kept(d: &Dimension) -> [bool; 2] {
    [d.on[0].is_some(), d.on[1].is_some()]
}

#[test]
fn a_kept_point_follows_its_curve_in_the_same_undo_step() {
    let (mut book, mut h) = wall();
    assert_eq!(number(&book), "3000");
    reshape(&mut book, &mut h, "wall", &[p(0.0, 0.0), p(42.0, 0.0)], 5);
    let d = dimension(&book);
    assert_eq!((d.a, d.b, d.text.as_str(), kept(&d)), (p(0.0, 0.0), p(42.0, 0.0), "4200", [true, true]));
    assert!(undo(&mut book, &mut h, st(6)));
    assert_eq!(
        (dimension(&book).b, number(&book)),
        (p(30.0, 0.0), "3000".into()),
        "the wall and its dimension are one step"
    );

    let moved = Place::translate(Vec2::new(5.0, 7.0));
    edit(&mut book, &mut h, Edit::Place { sheet: SheetId(SHEET.into()), id: ItemId("wall".into()), place: moved }, 7);
    let d = dimension(&book);
    assert_eq!((d.a, d.b, d.text.as_str()), (p(5.0, 7.0), p(35.0, 7.0), "3000"), "its ends where the wall lies");
}

#[test]
fn a_construction_is_let_go_when_it_no_longer_makes_its_point_and_the_dimension_stays() {
    // A fillet or a trim may change a path's span count, and its spans' indices with it: let go, not misfollow.
    let (mut book, mut h) = wall();
    reshape(&mut book, &mut h, "wall", &[p(0.0, 0.0), p(20.0, 0.0), p(20.0, 10.0)], 5);
    let d = dimension(&book);
    assert_eq!((d.a, d.b, kept(&d), d.text.as_str()), (p(0.0, 0.0), p(30.0, 0.0), [false, false], "3000"));

    // Its curve deleted.
    let (mut book, mut h) = wall();
    edit(&mut book, &mut h, Edit::Delete { sheet: SheetId(SHEET.into()), id: ItemId("wall".into()) }, 5);
    let d = dimension(&book);
    assert_eq!((d.b, kept(&d)), (p(30.0, 0.0), [false, false]));

    // The dimension moved alone: it keeps where it was put.
    let (mut book, mut h) = wall();
    let away = Place::translate(Vec2::new(0.0, 50.0));
    edit(&mut book, &mut h, Edit::Place { sheet: SheetId(SHEET.into()), id: ItemId("dim".into()), place: away }, 5);
    let d = dimension(&book);
    assert_eq!((d.a, kept(&d)), (p(0.0, 0.0), [false, false]));

    // Followed onto each other: it stays where it was and lets both go.
    let (mut book, mut h) = wall();
    let second = Body::Path(Path::new(polyline(&[p(30.0, 0.0), p(30.0, 20.0)]), 1.0));
    let add = Edit::Add {
        sheet: SheetId(SHEET.into()),
        id: ItemId("jamb".into()),
        pen: Pen::default(),
        layer: None,
        body: second,
    };
    edit(&mut book, &mut h, add, 5);
    let mut d = dimension(&book);
    d.on[1] = Some(end("jamb", 1.0));
    d.b = p(30.0, 20.0);
    let swap = Edit::Delete { sheet: SheetId(SHEET.into()), id: ItemId("dim".into()) };
    edit(&mut book, &mut h, swap, 6);
    let again = Edit::Add {
        sheet: SheetId(SHEET.into()),
        id: ItemId("dim2".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Dimension(d),
    };
    edit(&mut book, &mut h, again, 7);
    reshape(&mut book, &mut h, "jamb", &[p(30.0, 20.0), p(0.0, 0.0)], 8);
    let d = dimension(&book);
    assert_eq!((d.a, d.b, kept(&d)), (p(0.0, 0.0), p(30.0, 20.0), [false, false]));
}

#[test]
fn a_kept_construction_goes_through_the_file_and_must_name_a_curve() {
    let (book, _) = wall();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    let text = book.to_json();
    let at = text.find("b_on").unwrap();
    assert!(text[at..].starts_with(r#"b_on":{"on":"end","curve":{"item":"wall"},"t":1.0}"#), "{}", &text[at..at + 80]);

    let mut on_no_curve = dimension(&book);
    on_no_curve.on[0] = Some(On::Grid { i: 1, j: 2 });
    let (mut book, mut h) = wall();
    let add = Edit::Add {
        sheet: SheetId(SHEET.into()),
        id: ItemId("x".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Dimension(on_no_curve),
    };
    assert!(commit(&mut book, &mut h, vec![add], st(9)).is_err());

    let point = r#"{"kind":"dimension","a":[0,0],"b":[3,4],"a_on":[0,0],"em":2,"scale":0.5}"#;
    assert!(ludwig_book::json::from_str::<Body>(point).is_err(), "a construction, not a point");
}

/// A dimension of `kind` about (0, 0) through (10, 0), its third point (0, 10), laid on the 1:100 page.
fn round(kind: DimensionKind) -> String {
    let (mut book, mut h) = page(Number::Plain);
    let sheet = SheetId(SHEET.into());
    let d = Dimension {
        kind,
        c: kind.three().then_some(p(0.0, 10.0)),
        number: Number::Plain,
        ..Dimension::new(p(0.0, 0.0), p(10.0, 0.0), String::new(), 3.5, 0.25)
    };
    let add =
        Edit::Add { sheet, id: ItemId("round".into()), pen: Pen::default(), layer: None, body: Body::Dimension(d) };
    edit(&mut book, &mut h, add, 2);
    let sheet = book.sheet(&SheetId(SHEET.into())).unwrap();
    let Some(Body::Dimension(d)) = sheet.live().find(|i| i.meta.id == "round").map(|i| &i.body) else { panic!() };
    d.text.clone()
}

#[test]
fn the_writer_measures_an_angle_in_degrees_and_a_radius_a_diameter_and_an_arc_length_at_the_sheets_scale() {
    assert_eq!(round(DimensionKind::Angular), "90°");
    assert_eq!(round(DimensionKind::Radius), "1000");
    assert_eq!(round(DimensionKind::Diameter), "2000");
    assert_eq!(round(DimensionKind::ArcLength), "1571");
}

#[test]
fn a_radius_kept_on_its_circle_follows_it_and_measures_again() {
    let (mut book, mut h) = page(Number::Plain);
    let sheet = SheetId(SHEET.into());
    let circle = |r: f64| {
        let c = ludwig_plane::curve::Circle::new(p(0.0, 0.0), r, Tol::RESOLUTION).unwrap();
        path::Path::from_circle(c, Tol::RESOLUTION).unwrap()
    };
    let ring = Body::Path(Path::new(circle(10.0), 1.0));
    edit(
        &mut book,
        &mut h,
        Edit::Add { sheet: sheet.clone(), id: ItemId("ring".into()), pen: Pen::default(), layer: None, body: ring },
        2,
    );
    let on = |item: &str| CurveRef { item: ItemId(item.into()), span: 0 };
    let d = Dimension {
        kind: DimensionKind::Radius,
        on: Box::new([
            Some(On::Centre { curve: on("ring") }),
            Some(On::Quadrant { curve: on("ring"), quarter: 0 }),
            None,
        ]),
        number: Number::Plain,
        ..Dimension::new(p(0.0, 0.0), p(10.0, 0.0), String::new(), 3.5, 0.25)
    };
    let add = Edit::Add {
        sheet: sheet.clone(),
        id: ItemId("r".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Dimension(d),
    };
    edit(&mut book, &mut h, add, 3);
    let radius = |book: &Book| {
        let s = book.sheet(&SheetId(SHEET.into())).unwrap();
        let Some(Body::Dimension(d)) = s.live().find(|i| i.meta.id == "r").map(|i| &i.body) else { panic!() };
        d.clone()
    };
    assert_eq!(radius(&book).text, "1000");
    let grown = Edit::Reshape { sheet, id: ItemId("ring".into()), path: circle(15.0) };
    edit(&mut book, &mut h, grown, 4);
    let d = radius(&book);
    assert_eq!((d.a, d.b, d.text.as_str()), (p(0.0, 0.0), p(15.0, 0.0), "1500"), "out with its circle");
    assert!(d.on.iter().take(2).all(Option::is_some), "still kept");
}

/// A dimension's number is drawn in the lettering, a tenth of its height wide, in its pen's colour: the strokes'
/// centre lines lie in its box and run from half a line in at its start to half a line in at its end, whichever way
/// the dimension reads, after a radius's R or an arc length's sign, and 8.5 km out as at home. A number the
/// lettering cannot set keeps the hand's font.
#[test]
fn the_number_is_drawn_in_the_lettering_and_fills_its_box() {
    use ludwig_book::dimension::{height, shown, slot};
    use ludwig_book::paint::{self, Geom};
    use ludwig_plane::letter;

    let pen = Pen::default();
    let at = |d: &Dimension| Dimension { at: Some(d.a.midpoint(d.b) + Vec2::new(0.0, 10.0)), ..d.clone() };
    let line = |a: Point2, b: Point2, text: &str| Dimension::new(a, b, text.into(), 4.0, 0.25);
    let round = |kind, text: &str| Dimension {
        kind,
        c: kind.three().then_some(p(0.0, 10.0)),
        ..line(p(0.0, 0.0), p(10.0, 0.0), text)
    };
    let far = Vec2::new(8_500_000.0, -8_500_000.0);
    let cases = [
        line(p(0.0, 0.0), p(100.0, 0.0), "2.40"),
        line(p(100.0, 0.0), p(0.0, 0.0), "1250"),
        line(p(0.0, 0.0), p(-30.0, -40.0), "50"),
        line(p(0.0, 100.0), p(0.0, 0.0), "±0.5"),
        at(&line(p(0.0, 0.0) + far, p(30.0, 40.0) + far, "3.50")),
        at(&round(DimensionKind::Radius, "10")),
        round(DimensionKind::Diameter, "20"),
        round(DimensionKind::Angular, "90°"),
        round(DimensionKind::ArcLength, "15.71"),
    ];
    for d in &cases {
        let (s, h) = (slot(d), height(d));
        let parts = paint::dimension(d, pen, &Place::IDENTITY);
        assert!(!parts.iter().any(|q| matches!(q.geom, Geom::Text { .. })), "{}: no font", shown(d));
        let strokes: Vec<_> = parts
            .iter()
            .filter_map(|q| match &q.geom {
                Geom::Path { path, width, .. } if *width == h / letter::HEIGHT => Some((path, q.colour)),
                _ => None,
            })
            .collect();
        let set = letter::set(&shown(d), h, s.at, s.along, letter::Anchor::Start).unwrap();
        assert_eq!(strokes.len(), set.paths.len(), "{}", shown(d));
        assert!(strokes.iter().all(|(_, c)| *c == paint::colour(pen)), "the pen's colour");

        let (t, up, base) = (s.along.vec(), s.along.perp().vec(), s.corners[3]);
        let (len, from) = (s.corners[2].distance(base), s.at.distance(base));
        let (d10, eps) = (h / letter::HEIGHT, 1e-9 * (1.0 + base.to_vec().length()));
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (path, _) in &strokes {
            for q in path.curves().iter().flat_map(|c| (0..=16).map(|i| c.at(f64::from(i) / 16.0))) {
                let (x, y) = ((q - base).dot(t), (q - base).dot(up));
                assert!(
                    x >= from - eps && x <= len + eps && y >= -eps && y <= h + eps,
                    "{}: {q:?} out of its box",
                    shown(d)
                );
                (lo, hi) = (lo.min(x), hi.max(x));
            }
        }
        assert!(
            (lo - from - d10 / 2.0).abs() < eps && (hi - len + d10 / 2.0).abs() < eps,
            "{}: {lo}..{hi} of {from}..{len}",
            shown(d)
        );
    }

    let odd = line(p(0.0, 0.0), p(100.0, 0.0), "2.4ж");
    let parts = paint::dimension(&odd, pen, &Place::IDENTITY);
    assert!(parts.iter().any(|q| matches!(&q.geom, Geom::Text { text, .. } if text == "2.4ж")), "the hand's font");
}

/// One batch hands the wall's side to a new path, and that path's to another: the dimension ends on the last.
#[test]
fn a_kept_point_follows_through_two_changes_of_one_batch_and_the_rest_stay() {
    let (mut book, mut h) = wall();
    let sheet = SheetId("s".into());
    let apart = [p(0.0, 900.0), p(400.0, 900.0)];
    let add = |id: &str, body| Edit::Add {
        sheet: sheet.clone(),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: None,
        body,
    };
    let other = Dimension {
        on: Box::new([Some(end("apart", 0.0)), Some(end("apart", 1.0)), None]),
        number: Number::Plain,
        ..Dimension::new(apart[0], apart[1], String::new(), 3.5, 1.0)
    };
    edit(&mut book, &mut h, add("apart", Body::Path(Path::new(polyline(&apart), 1.0))), 20);
    edit(&mut book, &mut h, add("other", Body::Dimension(other)), 21);
    let was = book.sheet(&sheet).unwrap().item(&ItemId("other".into())).unwrap().clone();
    let before = dimension(&book);
    let Some(On::End { curve, .. }) = before.on[0].clone() else { panic!("kept on an end") };
    let (a, b) = (before.a, before.b);
    let named = |id: &str| CurveRef { item: ItemId(id.into()), span: 0 };
    let (heir, last) = (named("heir"), named("last"));
    let up = Vec2::new(0.0, 50.0);
    let line = |a, b| Body::Path(Path::new(polyline(&[a, b]), 1.0));
    let hand = |from: &CurveRef, to: &CurveRef| Edit::RebuildPath {
        sheet: sheet.clone(),
        id: from.item.clone(),
        path: polyline(&[a + up * 9.0, b + up * 9.0]),
        kept: vec![None],
        moved: vec![Went::whole(0, to.clone())],
    };
    let batch =
        vec![add("heir", line(a, b)), add("last", line(a + up, b + up * 2.0)), hand(&curve, &heir), hand(&heir, &last)];
    commit(&mut book, &mut h, batch, st(22)).unwrap();
    let after = dimension(&book);
    assert_eq!((after.a, after.b, after.unresolved), (a + up, b + up * 2.0, false));
    assert!(after.on.iter().flatten().all(|on| on.curves() == [&last]));
    assert_eq!(book.sheet(&sheet).unwrap().item(&ItemId("other".into())), Some(&was), "it names nothing that moved");
}

/// A wall of 100 with a dimension from its start to its middle and one from its end; then it is cut at 30 and its first
/// piece runs the other way round. The points stay, each kept on the piece where it lies.
#[test]
fn points_follow_the_stretch_of_a_cut_span_they_lie_on() {
    let (mut book, mut h) = wall();
    let sheet = SheetId("s".into());
    let of = |id: &str, span| CurveRef { item: ItemId(id.into()), span };
    let add = |id: &str, body| Edit::Add {
        sheet: sheet.clone(),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: None,
        body,
    };
    let laid = |a: On<CurveRef>, b: On<CurveRef>, from, to| {
        let on = Box::new([Some(a), Some(b), None]);
        Body::Dimension(Dimension { on, number: Number::Plain, ..Dimension::new(from, to, String::new(), 3.5, 1.0) })
    };
    let (start, middle, last) = (p(0.0, 0.0), p(50.0, 0.0), p(100.0, 0.0));
    let half = laid(end("long", 0.0), On::Middle { curve: of("long", 0) }, start, middle);
    let whole = laid(end("long", 1.0), end("long", 0.0), last, start);
    let drawn = Body::Path(Path::new(polyline(&[start, last]), 1.0));
    commit(&mut book, &mut h, vec![add("long", drawn), add("half", half), add("whole", whole)], st(20)).unwrap();
    let cut = |moved| Edit::RebuildPath {
        sheet: sheet.clone(),
        id: ItemId("long".into()),
        path: polyline(&[p(30.0, 0.0), start]),
        kept: vec![None],
        moved,
    };
    let rest = || add("rest", Body::Path(Path::new(polyline(&[p(30.0, 0.0), last]), 1.0)));
    let first = Went { span: 0, to: of("long", 1), from: 0.3, till: 0.0 };
    let second = Went { span: 0, to: of("rest", 0), from: 0.3, till: 1.0 };
    let read = |book: &Book, id: &str| {
        let Body::Dimension(d) = &book.sheet(&sheet).unwrap().item(&ItemId(id.into())).unwrap().body else { panic!() };
        d.clone()
    };
    commit(&mut book, &mut h, vec![rest(), cut(vec![first.clone(), second])], st(21)).unwrap();
    let (half, whole) = (read(&book, "half"), read(&book, "whole"));
    assert!(half.a == start && half.b.distance(middle) < 1e-9 && !half.unresolved);
    assert_eq!(half.on[0], Some(On::End { curve: of("long", 1), t: 1.0 }));
    assert!(matches!(&half.on[1], Some(On::Nearest { curve, .. }) if *curve == of("rest", 0)), "{:?}", half.on[1]);
    assert_eq!((whole.a, whole.b, whole.unresolved), (last, start, false));
    assert_eq!(whole.on[0], Some(end("rest", 1.0)));
    // Without the second piece two of the points lie in no stretch: they stay where they were, said to be lost.
    assert!(undo(&mut book, &mut h, st(22)));
    commit(&mut book, &mut h, vec![cut(vec![first])], st(23)).unwrap();
    let (half, whole) = (read(&book, "half"), read(&book, "whole"));
    assert!(half.unresolved && half.on[0].is_some() && half.on[1].is_none() && half.b == middle);
    assert!(whole.unresolved && whole.on[0].is_none() && whole.on[1].is_some() && whole.a == last);
}
