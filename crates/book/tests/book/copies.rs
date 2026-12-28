//! Copies of a block (R3): a door drawn once, a leaf and its swing, placed on a plan turned, mirrored and larger.

use crate::common::p;
use crate::prints::{lid, look, on};
use crate::views::{add, iid, place, sheet, sid, st};
use ludwig_book::cache::Cache;
use ludwig_book::edit::{Edit, History, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::layer::{LayerDef, Own};
use ludwig_book::model::{Anchor, Body, Book, Dimension, DimensionKind, Fill, Hatch, Number, Path, Place, View};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_book::prints::{Base, Of, PrintId};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

const RED: u32 = 0xc82020;

pub fn change(book: &mut Book, edits: Vec<Edit>) {
    commit(book, &mut History::default(), edits, st(5)).unwrap();
}

pub fn figure(id: &str) -> Anchor {
    placed::block_anchor(&sid(id), Frame::plan(Point3::ORIGIN))
}

pub fn copy(of: &str) -> View {
    View::copy(sid(of))
}

/// The leaf of a door, 900 up from its hinge at the origin, and the quarter turn it swings to the right.
pub fn leaf(size: f64, scale: f64) -> Path {
    let spans = [Span::Line { to: p(0.0, size) }, Span::Arc { center: p(0.0, 0.0), to: p(size, 0.0), ccw: false }];
    Path::new(path::Path::new(p(0.0, 0.0), &spans, Tol::RESOLUTION).unwrap(), scale)
}

pub fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("House"), History::default());
    let edits = vec![
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) }),
        sheet("door", figure("door")),
        add("door", "leaf", Body::Path(leaf(900.0, 20.0))),
        add("plan", "a", Body::View(copy("door"))),
        place("plan", "a", Place::translate(Vec2::new(5000.0, 1000.0))),
        sheet("page", Anchor::PAGE),
        add("page", "view", Body::View(View::whole(sid("plan"), 50.0))),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

/// The points each path of an item goes through, and its width.
fn lines(book: &Book, on: &str, id: &str) -> Vec<(Vec<Point2>, f64)> {
    let (sheet, mut cache) = (book.sheet(&sid(on)).unwrap(), Cache::default());
    let parts = cache.get(book, &sid(on), sheet.item(&iid(id)).unwrap()).parts.clone();
    let of = |g: Geom| match g {
        Geom::Path { path, place, width, .. } => {
            let points = std::iter::once(path.start()).chain(path.spans().map(|s| s.to()));
            Some((points.map(|q| place.apply(q)).collect(), width))
        }
        _ => None,
    };
    parts.into_iter().filter_map(|part| of(part.geom)).collect()
}

pub fn near(got: &[Point2], want: &[Point2]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(got.iter().zip(want).all(|(a, b)| a.distance(*b) < 1e-9), "{got:?} is not {want:?}");
}

#[test]
fn a_copy_lies_turned_mirrored_and_larger_with_the_lines_of_its_block() {
    let (mut book, _) = scene();
    let own = lines(&book, "door", "leaf")[0].1;
    let at = Vec2::new(5000.0, 1000.0);
    near(&lines(&book, "plan", "a")[0].0, &[p(5000.0, 1000.0), p(5000.0, 1900.0), p(5900.0, 1000.0)]);
    let size = |scale: f64, mirrored: bool, a: f64, b: f64| Edit::Resize {
        sheet: sid("plan"),
        id: iid("a"),
        scale,
        mirrored,
        place: Place { a, b, t: at },
    };
    // Mirrored it opens to the left; turned a quarter then, the leaf lies along -x and it opens downwards.
    change(&mut book, vec![size(1.0, true, 1.0, 0.0)]);
    near(&lines(&book, "plan", "a")[0].0, &[p(5000.0, 1000.0), p(5000.0, 1900.0), p(4100.0, 1000.0)]);
    change(&mut book, vec![size(0.5, true, 0.0, 1.0)]);
    let all = lines(&book, "plan", "a");
    near(&all[0].0, &[p(5000.0, 1000.0), p(3200.0, 1000.0), p(5000.0, -800.0)]);
    assert!((all[0].1 - own).abs() < 1e-12, "twice as large, its lines as wide: {} and {own}", all[0].1);
    // A page shows it with the plan, at 1:50 and as wide as any line on paper.
    let page = lines(&book, "page", "view");
    near(&page[0].0, &[p(100.0, 20.0), p(64.0, 20.0), p(100.0, -16.0)]);
    let item = book.sheet(&sid("page")).unwrap().item(&iid("view")).unwrap();
    assert_eq!(placed::whole(&book, item).map(|b| (b.min.x, b.max.y)), Some((64.0, 20.0)));
}

#[test]
fn a_change_to_a_block_shows_in_every_copy_as_one_step() {
    let (mut book, mut h) = scene();
    let more = vec![add("plan", "b", Body::View(copy("door")))];
    commit(&mut book, &mut h, more, st(2)).unwrap();
    let mut cache = Cache::default();
    let mut tips = |book: &Book| -> Vec<f64> {
        [("plan", "a"), ("plan", "b"), ("page", "view")]
            .iter()
            .flat_map(|(on, id)| {
                let item = book.sheet(&sid(on)).unwrap().item(&iid(id)).unwrap();
                let b = cache.get(book, &sid(on), item).bounds.unwrap();
                [(b.max.y - b.min.y).round()]
            })
            .collect()
    };
    let was = tips(&book);
    let reshape = Edit::Reshape { sheet: sid("door"), id: iid("leaf"), path: leaf(1000.0, 20.0).path };
    commit(&mut book, &mut h, vec![reshape], st(3)).unwrap();
    assert_eq!(tips(&book), [was[0] + 100.0, was[1] + 100.0, was[2] + 2.0], "one cache, no copy stale");
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(tips(&book), was);
}

#[test]
fn a_block_lies_in_another_but_never_in_itself() {
    let (mut book, mut h) = scene();
    change(&mut book, vec![sheet("flat", figure("flat")), add("flat", "door", Body::View(copy("door")))]);
    change(&mut book, vec![add("plan", "flat", Body::View(copy("flat")))]);
    assert_eq!(lines(&book, "plan", "flat").len(), 1);
    assert_eq!(lines(&book, "page", "view").len(), 2, "and through both on paper");
    for (on, of) in [("door", "door"), ("door", "flat"), ("door", "plan"), ("flat", "plan")] {
        let made = commit(&mut book, &mut h, vec![add(on, "loop", Body::View(copy(of)))], st(8));
        assert!(made.is_err(), "{of} in {on}");
    }
    // Paper takes a view and a figure a copy; a copy is all of its block.
    let part = View { within: Some([0.0, 0.0, 1.0, 1.0].into()), ..copy("door") };
    for (on, view) in [
        ("page", copy("door")),
        ("plan", View::whole(sid("door"), 1.0)),
        ("plan", part),
        ("page", View { mirrored: true, ..View::whole(sid("door"), 1.0) }),
    ] {
        assert!(
            commit(&mut book, &mut h, vec![add(on, "no", Body::View(view.clone()))], st(8)).is_err(),
            "{on} {view:?}"
        );
    }
    // A program reads which block a copy is of.
    let rows = ludwig_book::inspect::sheet(&book, "plan").unwrap();
    let rows = ludwig_book::json::to_string(&rows.items(&book, 0));
    assert!(rows.contains(r#"{"id":"flat","kind":"copy","of":"flat"}"#), "{rows}");
    let again: Book = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(again, book);
}

#[test]
fn what_lies_on_no_layer_in_a_block_takes_the_layer_of_its_copy() {
    let (mut book, _) = scene();
    let named = |id: &str| Edit::AddLayer { id: lid(id), def: LayerDef::new(id.into()) };
    let hidden =
        |id: &str, hidden| Edit::SetLayer { id: lid(id), def: LayerDef { hidden, ..LayerDef::new(id.into()) } };
    let lay = |on: &str, id: &str, layer: &str| Edit::Lay {
        sheet: sid(on),
        id: iid(id),
        layer: Some(lid(layer)),
        own: Own::default(),
    };
    let glass = Hatch {
        fill: Fill::Pattern(ludwig_book::hatch::Pattern::Lines45),
        boundary: vec![p(0.0, 0.0), p(300.0, 0.0), p(300.0, 200.0)],
        holes: vec![],
        spans: vec![],
        scale: 10.0,
    };
    change(
        &mut book,
        vec![
            named("Doors"),
            named("Glass"),
            add("door", "glass", Body::Hatch(glass)),
            lay("door", "glass", "Glass"),
            lay("plan", "a", "Doors"),
        ],
    );
    let parts = |book: &Book, on: &str, id: &str| {
        let item = book.sheet(&sid(on)).unwrap().item(&iid(id)).unwrap();
        let d = ludwig_book::cache::Derived::of(book, item);
        let path = d.parts.iter().any(|q| matches!(q.geom, Geom::Path { .. }));
        (path, d.parts.iter().any(|q| matches!(q.geom, Geom::Lines { .. })))
    };
    assert_eq!(parts(&book, "plan", "a"), (true, true));
    change(&mut book, vec![hidden("Glass", true)]);
    assert_eq!((parts(&book, "plan", "a"), parts(&book, "page", "view")), ((true, false), (true, true)));
    change(&mut book, vec![hidden("Glass", false), hidden("Doors", true)]);
    assert_eq!(parts(&book, "plan", "a"), (false, false), "hidden with all it holds");
    let out = |of: &str| Edit::LeaveOut { sheet: sid("page"), id: iid("view"), without: vec![lid(of)] };
    change(&mut book, vec![out("Glass")]);
    assert_eq!(parts(&book, "page", "view"), (true, false));
    change(&mut book, vec![out("Doors")]);
    assert_eq!(parts(&book, "page", "view"), (false, false), "the copy is left out with its layer");
}

#[test]
fn a_dimension_on_a_copy_reads_it_and_follows_its_block() {
    let (mut book, _) = scene();
    let tip = |t: f64| Some(On::End { curve: CurveRef { item: iid("leaf"), span: 0 }, t });
    let d = Dimension {
        kind: DimensionKind::Aligned,
        on: Box::new([tip(0.0), tip(1.0), None]),
        through: Some(iid("a")),
        number: Number::Plain,
        ..Dimension::new(p(5000.0, 1000.0), p(5000.0, 1900.0), String::new(), 2.5, 0.25)
    };
    change(&mut book, vec![add("plan", "size", Body::Dimension(d))]);
    let read = |book: &Book| {
        let item = book.sheet(&sid("plan")).unwrap().item(&iid("size")).unwrap().clone();
        let Body::Dimension(d) = item.body else { panic!() };
        (d.text.clone(), item.place.apply(d.b), d.unresolved)
    };
    let door = |size: f64| Edit::Reshape { sheet: sid("door"), id: iid("leaf"), path: leaf(size, 20.0).path };
    change(&mut book, vec![door(1000.0)]);
    assert_eq!(read(&book), ("1000".into(), p(5000.0, 2000.0), false));
    // Twice as large it is measured so: the plan is in real mm.
    let place = Place { a: 0.0, b: 1.0, t: Vec2::new(5000.0, 1000.0) };
    let twice = Edit::Resize { sheet: sid("plan"), id: iid("a"), scale: 0.5, mirrored: true, place };
    change(&mut book, vec![twice]);
    let (text, end, lost) = read(&book);
    assert_eq!((&*text, lost), ("2000", false));
    assert!(end.distance(p(3000.0, 1000.0)) < 1e-9, "{end:?}");
    change(&mut book, vec![Edit::Delete { sheet: sid("plan"), id: iid("a") }]);
    assert!(read(&book).2, "a dimension of nothing says so");
}

/// In a copy that is turned over, what is turned in the block turns the other way.
#[test]
fn a_turned_copy_in_a_mirrored_one_opens_the_other_way() {
    let (mut book, _) = scene();
    let turned = Place { a: 0.0, b: 1.0, t: Vec2::new(200.0, 0.0) };
    let flat =
        [sheet("flat", figure("flat")), add("flat", "door", Body::View(copy("door"))), place("flat", "door", turned)];
    let over = Body::View(View { mirrored: true, ..copy("flat") });
    change(&mut book, flat.into_iter().chain([add("plan", "over", over)]).collect());
    near(&lines(&book, "flat", "door")[0].0, &[p(200.0, 0.0), p(-700.0, 0.0), p(200.0, 900.0)]);
    let there = [p(-200.0, 0.0), p(700.0, 0.0), p(-200.0, 900.0)];
    near(&lines(&book, "plan", "over")[0].0, &there);
    // Taken apart, the copy in it lies as it did.
    let own = placed::apart(&book, book.sheet(&sid("plan")).unwrap().item(&iid("over")).unwrap());
    let [Body::View(door)] = &own.iter().map(|i| i.body.clone()).collect::<Vec<_>>()[..] else { panic!("one copy") };
    change(&mut book, vec![add("plan", "own", Body::View(door.clone())), place("plan", "own", own[0].place)]);
    near(&lines(&book, "plan", "own")[0].0, &there);
}

#[test]
fn a_copy_prints_as_its_layer_does_and_a_change_to_its_block_reaches_the_page() {
    let (mut book, _) = scene();
    let doors = lid("Doors");
    let red = look(Base::Black, vec![on(Of::Layer(doors.clone()), Some(RED))]);
    let lay = Edit::Lay { sheet: sid("plan"), id: iid("a"), layer: Some(doors.clone()), own: Own::default() };
    let id = PrintId("red".into());
    change(
        &mut book,
        vec![
            Edit::AddLayer { id: doors, def: LayerDef::new("Doors".into()) },
            lay,
            Edit::AddPrint { id: id.clone(), def: red },
            Edit::PrintIn { sheet: sid("page"), print: Some(id) },
        ],
    );
    let page = book.sheet(&sid("page")).unwrap();
    let parts = Cache::default().get(&book, &sid("page"), page.item(&iid("view")).unwrap()).parts.clone();
    let red: Vec<u32> = parts.iter().map(|part| part.colour.0 >> 8).collect();
    assert_eq!(red, [RED], "in the colour of the layer the copy lies on");

    let mut after = book.clone();
    let reshape = Edit::Reshape { sheet: sid("door"), id: iid("leaf"), path: leaf(1000.0, 20.0).path };
    change(&mut after, vec![reshape]);
    let reach = ludwig_book::reach::Reach::between(&book, &after, &sid("door"));
    assert_eq!(reach.sheets, [sid("plan"), sid("page")], "the plan it lies on, and the page that shows the plan");
}
