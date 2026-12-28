//! Families (R5): a door and a window drawn once as blocks, their named values, types, and copies that have their own. Each
//! number here is one a person would read off the drawing.

use crate::common::p;
use crate::copies::{change, copy, figure, near};
use crate::dxf::whole;
use crate::views::{add, iid, place, sheet, sid, st};
use ludwig_book::cache::Cache;
use ludwig_book::dxf::dxf;
use ludwig_book::dxf::read::{Answers, asked};
use ludwig_book::edit::{Edit, History, commit, redo, undo};
use ludwig_book::family::{Family, Fit, Values};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::hit::Bounds;
use ludwig_book::json;
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, DimensionKind, Fill, Hatch, Item, ItemId, Number, Path, Place, View,
};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_book::refs::{CurveRef, Curves};
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

fn path(from: Point2, spans: &[Span]) -> Body {
    Body::Path(Path::new(path::Path::new(from, spans, Tol::RESOLUTION).unwrap(), 20.0))
}

fn lines(points: &[(f64, f64)]) -> Body {
    let spans: Vec<Span> = points[1..].iter().map(|&(x, y)| Span::Line { to: p(x, y) }).collect();
    path(p(points[0].0, points[0].1), &spans)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Body {
    lines(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)])
}

/// A door 900 wide in plan, its hinge at the origin: a post on each side, the leaf open, its swing and the sill.
fn door() -> Vec<Edit> {
    let swing = Span::Arc { center: p(0.0, 0.0), to: p(0.0, 900.0), ccw: true };
    vec![
        sheet("door", figure("door")),
        add("door", "left", rect(-50.0, -100.0, 0.0, 0.0)),
        add("door", "right", rect(900.0, -100.0, 950.0, 0.0)),
        add("door", "leaf", rect(0.0, 0.0, 40.0, 900.0)),
        add("door", "swing", path(p(900.0, 0.0), &[swing])),
        add("door", "sill", lines(&[(0.0, -100.0), (900.0, -100.0)])),
    ]
}

/// Its width, from post to post: the right post slides, the leaf and its swing grow, the sill reaches on.
const WIDTH: &str = r#"{"name":"width","across":[{"item":"left","span":1},{"item":"right","span":3}],"moves":[
    {"item":"right","along":[1,0]},{"item":"leaf","span":2,"by":1},{"item":"swing","by":-1},
    {"item":"sill","end":"last","along":[1,0]}],"least":600,"most":1200}"#;

fn family(values: &str, types: &str) -> Family {
    json::from_str(&format!(r#"{{"values":[{values}],"types":[{types}]}}"#)).unwrap()
}

fn set(of: &str, family: Family) -> Edit {
    Edit::SetFamily { sheet: sid(of), family: Some(family) }
}

fn fit(id: &str, kind: Option<&str>, values: &[(&str, f64)]) -> Edit {
    let values = Values(values.iter().map(|(n, v)| (n.to_string(), *v)).collect());
    Edit::FitView { sheet: sid("plan"), id: iid(id), fit: Fit { kind: kind.map(Into::into), values } }
}

/// The door with two types, on a plan as drawn, as an 800 and at a width of its own.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("House"), History::default());
    let mut edits = door();
    edits.extend([
        set("door", family(WIDTH, r#"{"name":"800","values":{"width":800}},{"name":"1000","values":{"width":1000}}"#)),
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) }),
        add("plan", "a", Body::View(copy("door"))),
        add("plan", "b", Body::View(copy("door"))),
        add("plan", "c", Body::View(copy("door"))),
        place("plan", "b", Place::translate(Vec2::new(5000.0, 0.0))),
        fit("b", Some("800"), &[]),
        fit("c", Some("800"), &[("width", 850.0)]),
    ]);
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

/// The points each path of an item goes through.
fn drawn(book: &Book, on: &str, id: &str) -> Vec<Vec<Point2>> {
    let (sheet, mut cache) = (book.sheet(&sid(on)).unwrap(), Cache::default());
    points(cache.get(book, &sid(on), sheet.item(&iid(id)).unwrap()).parts.iter().map(|p| &p.geom))
}

fn points<'a>(geoms: impl Iterator<Item = &'a Geom>) -> Vec<Vec<Point2>> {
    let of = |g: &Geom| match g {
        Geom::Path { path, place, .. } => {
            let points = std::iter::once(path.start()).chain(path.spans().map(|s| s.to()));
            Some(points.map(|q| place.apply(q)).collect())
        }
        _ => None,
    };
    geoms.filter_map(of).collect()
}

/// That a copy at `x` shows the door at this width.
fn is_door(got: &[Vec<Point2>], x: f64, w: f64) {
    let at = |points: &[(f64, f64)]| points.iter().map(|&(a, b)| p(a + x, b)).collect::<Vec<_>>();
    near(&got[0], &at(&[(-50.0, -100.0), (0.0, -100.0), (0.0, 0.0), (-50.0, 0.0), (-50.0, -100.0)]));
    near(&got[1], &at(&[(w, -100.0), (w + 50.0, -100.0), (w + 50.0, 0.0), (w, 0.0), (w, -100.0)]));
    near(&got[2], &at(&[(0.0, 0.0), (40.0, 0.0), (40.0, w), (0.0, w), (0.0, 0.0)]));
    near(&got[3], &at(&[(w, 0.0), (0.0, w)]));
    near(&got[4], &at(&[(0.0, -100.0), (w, -100.0)]));
}

#[test]
fn a_door_is_drawn_once_and_each_copy_has_its_type_or_its_own_width() {
    let (mut book, mut h) = scene();
    is_door(&drawn(&book, "plan", "a"), 0.0, 900.0);
    is_door(&drawn(&book, "plan", "b"), 5000.0, 800.0);
    is_door(&drawn(&book, "plan", "c"), 0.0, 850.0);

    // The type is another width: what is of the type follows, what has its own does not. One undo, and redo.
    let mut cache = Cache::default();
    let b = |book: &Book, cache: &mut Cache| {
        let item = book.sheet(&sid("plan")).unwrap().item(&iid("b")).unwrap().clone();
        points(cache.get(book, &sid("plan"), &item).parts.iter().map(|p| &p.geom))
    };
    is_door(&b(&book, &mut cache), 5000.0, 800.0);
    let wider = family(WIDTH, r#"{"name":"800","values":{"width":810}}"#);
    commit(&mut book, &mut h, vec![set("door", wider)], st(2)).unwrap();
    is_door(&b(&book, &mut cache), 5000.0, 810.0);
    is_door(&drawn(&book, "plan", "c"), 0.0, 850.0);
    undo(&mut book, &mut h, st(3));
    is_door(&b(&book, &mut cache), 5000.0, 800.0);
    redo(&mut book, &mut h, st(4));
    is_door(&b(&book, &mut cache), 5000.0, 810.0);

    // It reads back as it was written, and a plain block writes nothing of it.
    let text = book.to_json();
    assert_eq!(Book::from_json(&text).unwrap(), book);
    assert!(text.contains(r#""type":"800","values":{"width":850.0}"#), "{text}");
    assert_eq!(text.matches("\"family\"").count(), 1);
}

#[test]
fn a_change_in_the_block_goes_to_every_type() {
    let (mut book, _) = scene();
    // The left post's inner face goes 10 to the left: the door is drawn 910 wide, and an 800 is still 800.
    let Body::Path(post) = rect(-50.0, -100.0, -10.0, 0.0) else { unreachable!() };
    change(&mut book, vec![Edit::Reshape { sheet: sid("door"), id: iid("left"), path: post.path }]);
    let got = drawn(&book, "plan", "b");
    near(&got[1][..1], &[p(5790.0, -100.0)]);
    near(&got[0][1..2], &[p(4990.0, -100.0)]);
    // One with nothing left to measure on is as drawn, and does not fail.
    change(&mut book, vec![Edit::Delete { sheet: sid("door"), id: iid("left") }]);
    near(&drawn(&book, "plan", "b")[0][..1], &[p(5900.0, -100.0)]);
}

#[test]
fn a_window_widens_about_its_middle_and_its_height_goes_up() {
    let mut book = Book::new("House");
    let half = |item: &str, span: usize, by: f64| format!(r#"{{"item":"{item}","span":{span},"by":{by}}}"#);
    let across = |a: usize, b: usize| format!(r#"[{{"item":"frame","span":{a}}},{{"item":"frame","span":{b}}}]"#);
    let sides: Vec<String> = ["frame", "glass"].iter().flat_map(|i| [half(i, 1, 0.5), half(i, 3, 0.5)]).collect();
    let tops: Vec<String> = ["frame", "glass"].iter().map(|i| half(i, 2, 1.0)).collect();
    let values = format!(
        r#"{{"name":"width","across":{},"moves":[{}]}},{{"name":"height","across":{},"moves":[{},{}]}}"#,
        across(3, 1),
        sides.join(","),
        across(0, 2),
        tops.join(","),
        r#"{"item":"catch","along":[0,0.5]},{"item":"shade","along":[0,1]}"#,
    );
    let shade = Hatch {
        fill: Fill::Pattern(Pattern::Lines45),
        boundary: vec![p(-100.0, 1100.0), p(100.0, 1100.0), p(100.0, 1150.0)],
        holes: vec![],
        spans: vec![],
        scale: 20.0,
    };
    change(
        &mut book,
        vec![
            sheet("catch", figure("catch")),
            add("catch", "bar", rect(-10.0, -10.0, 10.0, 10.0)),
            sheet("window", figure("window")),
            add("window", "frame", rect(-500.0, 0.0, 500.0, 1200.0)),
            add("window", "glass", rect(-450.0, 50.0, 450.0, 1150.0)),
            add("window", "catch", Body::View(copy("catch"))),
            place("window", "catch", Place::translate(Vec2::new(0.0, 600.0))),
            add("window", "shade", Body::Hatch(shade)),
            set("window", family(&values, r#"{"name":"tall","values":{"width":800,"height":2000}}"#)),
            sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) }),
            add("plan", "a", Body::View(View { mirrored: true, scale: 0.5, ..copy("window") })),
            fit("a", Some("tall"), &[]),
        ],
    );
    // Twice as large and turned over: the drawing's own millimetres are doubled, whatever its values.
    let got = drawn(&book, "plan", "a");
    near(&got[0], &[p(800.0, 0.0), p(-800.0, 0.0), p(-800.0, 4000.0), p(800.0, 4000.0), p(800.0, 0.0)]);
    near(&got[1][..3], &[p(700.0, 100.0), p(-700.0, 100.0), p(-700.0, 3900.0)]);
    near(&got[2][..1], &[p(20.0, 1980.0)]);
    let whole = placed::whole(&book, book.sheet(&sid("plan")).unwrap().item(&iid("a")).unwrap()).unwrap();
    assert_eq!(whole, Bounds { min: p(-800.0, 0.0), max: p(800.0, 4000.0) });
    // Taken apart, what it showed lies on the sheet: the copy in it moved with it, and the area too.
    let item = book.sheet(&sid("plan")).unwrap().item(&iid("a")).unwrap();
    let apart = placed::apart(&book, item);
    let place = |id: &str| apart.iter().find(|i| i.meta.id == id).unwrap().place;
    near(&[place("catch").apply(Point2::ORIGIN)], &[p(0.0, 2000.0)]);
    let shade = apart.iter().find(|i| i.meta.id == "shade").unwrap();
    let Body::Hatch(h) = &shade.body else { panic!() };
    near(&[shade.place.apply(h.boundary[0])], &[p(200.0, 3800.0)]);
}

#[test]
fn a_radius_is_a_value_too() {
    let mut book = Book::new("House");
    let round =
        |r: f64| path::Path::from_circle(Circle::new(p(0.0, 0.0), r, Tol::RESOLUTION).unwrap(), Tol::RESOLUTION);
    let radius = r#"{"name":"radius","across":[{"item":"eye"}],"moves":[{"item":"eye","by":1}]}"#;
    let edits = vec![
        sheet("eye", figure("eye")),
        add("eye", "eye", Body::Path(Path::new(round(100.0).unwrap(), 20.0))),
        // Where an item lies in the block changes nothing in what its edges do.
        place("eye", "eye", Place { a: 0.0, b: 2.0, t: Vec2::new(7.0, 0.0) }),
        set("eye", family(radius, "")),
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) }),
        add("plan", "a", Body::View(copy("eye"))),
        fit("a", None, &[("radius", 300.0)]),
    ];
    change(&mut book, edits);
    near(&drawn(&book, "plan", "a")[0][..1], &[p(7.0, 300.0)]);
}

fn refused(book: &mut Book, edit: Edit, want: &str) -> String {
    let was = book.clone();
    let why = commit(book, &mut History::default(), vec![edit], st(9)).expect_err(want).to_string();
    assert_eq!(*book, was);
    why
}

#[test]
fn what_breaks_is_named_before_a_rule_is_kept() {
    let (mut book, _) = scene();
    let types = r#"{"name":"800","values":{"width":800}}"#;
    let but = |was: &str, now: &str| {
        assert!(WIDTH.contains(was), "{was}");
        family(&WIDTH.replace(was, now), types)
    };
    let cases = [
        // The post stays while the rest goes: the width is not what is asked for.
        (but(r#"{"item":"right","along":[1,0]},"#, ""), "at type 800 (width 800): width measures 900 and not 800"),
        (
            but(r#""along":[1,0]},{"item":"leaf""#, r#""along":[0.5,0]},{"item":"leaf""#),
            "width measures 850 and not 800",
        ),
        // Each end of the range is drawn too, though no type is there.
        (but(r#""span":2,"by":1"#, r#""span":2,"by":4"#), "at width 600: edge 1 of `leaf` would fold over"),
        (but(r#""span":2,"by":1"#, r#""span":2,"by":-4"#), "at width 1200: edge 1 of `leaf` would fold over"),
        (but(r#""span":2,"by":1"#, r#""span":7,"by":1"#), "width moves `leaf`, which has no such edge"),
        (but(r#""item":"swing""#, r#""item":"gone""#), "width moves `gone`, which is not in the block"),
        (but(r#""item":"sill""#, r#""item":"leaf""#), "width moves `leaf`, which has no such edge or end"),
        (but("\"span\":3}", "\"span\":2}"), "width is measured between two parallel edges"),
        (but("\"least\":600", "\"least\":950"), "holds the 900 it is drawn at"),
        (but("\"most\":1200", "\"most\":700"), "holds the 900 it is drawn at"),
        (family(WIDTH, r#"{"name":"800","values":{"width":500}}"#), "width 500 is not in its range, 600 to 1200"),
        (family(WIDTH, r#"{"name":"800","values":{"depth":500}}"#), "door has no value `depth`"),
        (family(WIDTH, &format!("{types},{types}")), "a type needs a name of its own"),
        (family(&format!("{WIDTH},{WIDTH}"), types), "a value needs a name of its own"),
        // A copy is of it, or has a value of its own.
        (family(WIDTH, ""), "door has no type `800`"),
        (family("", types), "door has no value `width`"),
    ];
    for (family, why) in cases {
        let got = refused(&mut book, set("door", family), why);
        assert!(got.contains(why), "{got}\nis not\n{why}");
    }
    let none = Edit::SetFamily { sheet: sid("door"), family: None };
    assert!(refused(&mut book, none, "in use").contains("door has no named values"));
    assert!(refused(&mut book, set("plan", family("", "")), "a plan").contains("are a block's"));
    for (edit, why) in [
        (fit("a", Some("700"), &[]), "door has no type `700`"),
        (fit("a", None, &[("width", 1300.0)]), "width 1300 is not in its range"),
        (fit("a", None, &[("height", 1.0)]), "door has no value `height`"),
        (
            add(
                "plan",
                "d",
                Body::View(View { fit: Fit { kind: Some("x".into()), ..Fit::default() }, ..copy("door") }),
            ),
            "no type `x`",
        ),
    ] {
        let got = refused(&mut book, edit, why);
        assert!(got.contains(why), "{got}");
    }
}

#[test]
fn values_that_hold_alone_are_drawn_together_too() {
    // A notch up from below and one in from the right, which run into each other only when both are at their deepest.
    let notched = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 30.0),
        (30.0, 30.0),
        (30.0, 0.0),
        (100.0, 0.0),
        (100.0, 50.0),
        (60.0, 50.0),
        (60.0, 55.0),
        (100.0, 55.0),
        (100.0, 100.0),
        (0.0, 100.0),
        (0.0, 0.0),
    ];
    let deep = |name: &str, from: usize, to: usize, most: f64| {
        let edge = |n: usize| format!(r#"{{"item":"plate","span":{n}"#);
        let (from, to) = (edge(from), edge(to));
        format!(r#"{{"name":"{name}","across":[{from}}},{to}}}],"moves":[{to},"by":-1}}],"most":{most}}}"#)
    };
    let mut book = Book::new("Plate");
    change(&mut book, vec![sheet("plate", figure("plate")), add("plate", "plate", lines(&notched))]);
    let (up, across) = (deep("up", 0, 2, 60.0), |most: f64| deep("across", 5, 7, most));
    let both = refused(&mut book, set("plate", family(&format!("{up},{}", across(85.0)), "")), "both");
    assert!(both.contains("at up 60, across 85: edge"), "{both}");
    change(&mut book, vec![set("plate", family(&up, ""))]);
    change(&mut book, vec![set("plate", family(&across(85.0), ""))]);
    change(&mut book, vec![set("plate", family(&format!("{up},{}", across(65.0)), ""))]);
}

#[test]
fn a_dimension_on_a_copy_reads_its_own_width_and_follows_it() {
    let (mut book, mut h) = scene();
    let on = |item: &str, span: usize| Some(On::Middle { curve: CurveRef { item: ItemId(item.into()), span } });
    let d = |id: &str, w: f64, x: f64| {
        let d = Dimension {
            kind: DimensionKind::Aligned,
            on: Box::new([on("left", 1), on("right", 3), None]),
            through: Some(iid(id)),
            number: Number::Plain,
            ..Dimension::new(p(x, -50.0), p(x + w, -50.0), w.to_string(), 2.5, 0.25)
        };
        add("plan", &format!("d{id}"), Body::Dimension(d))
    };
    commit(&mut book, &mut h, vec![d("a", 900.0, 0.0), d("b", 800.0, 5000.0), d("c", 850.0, 0.0)], st(5)).unwrap();
    let read = |book: &Book, id: &str| {
        let Body::Dimension(d) = &book.sheet(&sid("plan")).unwrap().item(&iid(id)).unwrap().body else { panic!() };
        assert!(!d.unresolved && d.on[0].is_some() && d.on[1].is_some(), "{id}: {d:?}");
        (d.b.x, d.text.clone())
    };
    let all = |book: &Book| ["da", "db", "dc"].map(|id| read(book, id).1);
    assert_eq!(read(&book, "db").0, 5800.0);
    commit(&mut book, &mut h, vec![fit("a", None, &[("width", 1100.0)])], st(6)).unwrap();
    assert_eq!(all(&book), ["1100", "800", "850"], "a copy that changes");
    commit(&mut book, &mut h, vec![set("door", family(WIDTH, r#"{"name":"800","values":{"width":820}}"#))], st(7))
        .unwrap();
    assert_eq!(all(&book), ["1100", "820", "850"], "a type that changes");
    // The block is drawn 910 wide from its other post: every copy with a width keeps it, and starts elsewhere.
    let Body::Path(post) = rect(-50.0, -100.0, -10.0, 0.0) else { unreachable!() };
    commit(&mut book, &mut h, vec![Edit::Reshape { sheet: sid("door"), id: iid("left"), path: post.path }], st(8))
        .unwrap();
    assert_eq!(all(&book), ["1100", "820", "850"]);
    assert_eq!(read(&book, "db").0, 5810.0);
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book, "a file holds what they read");
}

/// Other programs read no named values, so a file has a plain block for each set of them that is used.
#[test]
fn a_file_has_a_block_for_each_set_of_values() {
    let (mut book, _) = scene();
    change(
        &mut book,
        vec![
            add("plan", "d", Body::View(copy("door"))),
            fit("d", None, &[("width", 800.0)]),
            // Asked for what it is drawn at, it is the block as drawn.
            add("plan", "e", Body::View(copy("door"))),
            fit("e", None, &[("width", 900.0)]),
        ],
    );
    let file = dxf(&book, book.sheet(&sid("plan")).unwrap()).unwrap();
    assert_eq!(file.lost, []);
    let text: String = file.bytes.iter().map(|b| char::from(*b)).collect();
    whole(&text);
    let made = asked(&text, &Answers::default()).unwrap();
    let blocks: Vec<&str> = made.blocks.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(blocks, ["door", "door 800", "door width 850"]);
    let of: Vec<usize> = made.items.iter().map(|i| made.block(&i.body).unwrap()).collect();
    assert_eq!(of, [0, 1, 2, 1, 0]);
    for (block, w) in made.blocks.iter().zip([900.0, 800.0, 850.0]) {
        let of = |i: usize| {
            let Body::Path(path) = &block.items[i].body else { panic!() };
            let points = std::iter::once(path.path.start()).chain(path.path.spans().map(|s| s.to()));
            points.map(|q| block.items[i].place.apply(q)).collect::<Vec<_>>()
        };
        near(&of(4), &[p(0.0, -100.0), p(w, -100.0)]);
        near(&of(2)[2..4], &[p(40.0, w), p(0.0, w)]);
    }
}

#[test]
fn a_view_on_paper_shows_the_block_as_drawn() {
    let (mut book, _) = scene();
    let kind = Fit { kind: Some("800".into()), ..Fit::default() };
    let view = |of: &str, fit: &Fit| Body::View(View { fit: fit.clone(), ..View::whole(sid(of), 50.0) });
    change(&mut book, vec![sheet("page", Anchor::PAGE), add("page", "v", view("plan", &Fit::default()))]);
    assert!(refused(&mut book, add("page", "w", view("door", &kind)), "a view").contains("only a copy has a type"));
    // The plan's copies show in it as they are there.
    let got = drawn(&book, "page", "v");
    near(&got[9][..], &[p(100.0, -2.0), p(116.0, -2.0)]);
}

/// A door in a block of its own: the type it has there is seen wherever the block is, also when only the type changes.
#[test]
fn a_type_in_a_block_in_a_block_is_seen_through_both() {
    let (mut book, _) = scene();
    let kind = Fit { kind: Some("800".into()), ..Fit::default() };
    let edits = vec![
        sheet("pair", figure("pair")),
        add("pair", "one", Body::View(View { fit: kind, ..copy("door") })),
        add("plan", "p", Body::View(copy("pair"))),
    ];
    change(&mut book, edits);
    let item = book.sheet(&sid("plan")).unwrap().item(&iid("p")).unwrap().clone();
    let mut cache = Cache::default();
    let mut width =
        |book: &Book, item: &Item| points(cache.get(book, &sid("plan"), item).parts.iter().map(|p| &p.geom))[4][1].x;
    let one = book.sheet(&sid("plan")).unwrap().item(&iid("b")).unwrap().clone();
    assert_eq!((width(&book, &item), width(&book, &one)), (800.0, 5800.0));
    change(&mut book, vec![set("door", family(WIDTH, r#"{"name":"800","values":{"width":820}}"#))]);
    assert_eq!((width(&book, &item), width(&book, &one)), (820.0, 5820.0));
}

#[test]
fn a_pick_through_a_copy_is_on_the_edges_it_shows() {
    let (book, _) = scene();
    let item = book.sheet(&sid("plan")).unwrap().item(&iid("c")).unwrap();
    let Body::View(view) = &item.body else { panic!() };
    let curves = Curves::through(&book, view, book.sheet(&sid("door")).unwrap(), Tol::RESOLUTION);
    let jamb = curves.curve(&CurveRef { item: iid("right"), span: 3 }).unwrap();
    near(&[jamb.at(0.0)], &[p(850.0, 0.0)]);
}

#[test]
fn a_block_drawn_again_so_that_a_rule_fails_shows_that_item_as_drawn() {
    let (mut book, _) = scene();
    // A leaf only 50 long cannot give 100: it stays, and what else goes along still does.
    let Body::Path(short) = rect(0.0, 0.0, 40.0, 50.0) else { unreachable!() };
    change(&mut book, vec![Edit::Reshape { sheet: sid("door"), id: iid("leaf"), path: short.path }]);
    let got = drawn(&book, "plan", "b");
    near(&got[2][2..3], &[p(5040.0, 50.0)]);
    near(&got[4], &[p(5000.0, -100.0), p(5800.0, -100.0)]);
}

#[test]
fn an_end_goes_the_way_it_is_told_however_its_line_lies() {
    let mut book = Book::new("House");
    change(&mut book, door());
    // The sill drawn upright and turned a quarter to lie where it did, twice as large.
    let turned = Place { a: 0.0, b: -2.0, t: Vec2::new(0.0, -100.0) };
    let edits = vec![
        Edit::Delete { sheet: sid("door"), id: iid("sill") },
        add("door", "step", lines(&[(0.0, 0.0), (0.0, 450.0)])),
        place("door", "step", turned),
        set("door", family(&WIDTH.replace("sill", "step"), r#"{"name":"800","values":{"width":800}}"#)),
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::ORIGIN) }),
        add("plan", "a", Body::View(copy("door"))),
        fit("a", Some("800"), &[]),
    ];
    change(&mut book, edits);
    near(&drawn(&book, "plan", "a")[4], &[p(0.0, -100.0), p(800.0, -100.0)]);
    let idle = json::from_str::<Family>(
        r#"{"values":[{"name":"width","across":[{"item":"left","span":1},{"item":"right","span":3}],"moves":[]}]}"#,
    );
    assert!(refused(&mut book, set("door", idle.unwrap()), "idle").contains("width moves nothing"));
}
