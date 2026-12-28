//! Blocks and DXF (R3): a block of the book is a block of the file and its copies are copies there, where the sheet paints
//! them; and a block of a file stays one where that draws the same as laying its copies out line by line.

use crate::common::p;
use crate::copies::{change, copy, figure, leaf, near, scene};
use crate::dxf::{all, real, records, whole};
use crate::dxf_blocks::{block, file};
use crate::dxf_read::counted;
use crate::prints::lid;
use crate::views::{add, iid, place, sheet, sid};
use ludwig_book::cache::Derived;
use ludwig_book::dxf::dxf;
use ludwig_book::dxf::read::{Answers, Drawing, Drawn, Unread, asked, read};
use ludwig_book::edit::Edit;
use ludwig_book::hatch::Pattern;
use ludwig_book::layer::{LayerDef, Own};
use ludwig_book::model::{Body, Book, Edge, Fill, Hatch, Place, Rect, View};
use ludwig_book::paint::Geom;
use ludwig_book::pen::{Colour, Dash};
use ludwig_book::{Point2, Vec2, json, placed};
use ludwig_plane::path::Path;

fn kept(text: &str) -> Drawing {
    asked(text, &Answers::default()).unwrap()
}

/// Points along a path, enough to tell an arc from its chord and one way round from the other.
fn along(path: &Path, onto: impl Fn(Point2) -> Point2) -> Vec<Point2> {
    // Where a circle starts is no part of it.
    if let Some(c) = path.circle() {
        let (at, on) = (onto(c.center()), onto(c.at(0.0)));
        return vec![at, p(at.distance(on), 0.0)];
    }
    path.curves().iter().flat_map(|c| [0.0, 0.3, 1.0].map(|t| onto(c.at(t)))).collect()
}

type Line = (Vec<Point2>, String, u32, Dash, Option<Colour>);

/// Every path of a drawing where it lies, its layer's name and its look: a copy's come where the copy is.
fn drawn(d: &Drawing) -> Vec<Line> {
    fn go(d: &Drawing, items: &[Drawn], by: Option<usize>, onto: &dyn Fn(Point2) -> Point2, out: &mut Vec<Line>) {
        for i in items {
            let layer = by.filter(|_| i.loose).unwrap_or(i.layer);
            let onto = |q: Point2| onto(i.place.apply(q));
            match &i.body {
                Body::Path(path) => {
                    out.push((along(&path.path, onto), d.layers[layer].name.clone(), i.weight, i.dash, i.colour));
                }
                Body::View(View { scale, mirrored, .. }) => {
                    let over = if *mirrored { -1.0 } else { 1.0 };
                    let onto = |q: Point2| onto(p(over * q.x / scale, q.y / scale));
                    go(d, &d.blocks[d.block(&i.body).unwrap()].items, Some(layer), &onto, out);
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    go(d, &d.items, None, &|q| q, &mut out);
    out
}

/// Whether a file read with its blocks draws what it draws laid out line by line.
fn same_as_flat(text: &str) -> Drawing {
    let (made, flat) = (kept(text), read(text, None).unwrap());
    let (a, b) = (drawn(&made), drawn(&flat));
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert!(a.0.iter().zip(&b.0).all(|(a, b)| a.distance(*b) < 1e-7), "{a:?} is not {b:?}");
        assert_eq!((&a.1, a.2, a.3, a.4), (&b.1, b.2, b.3, b.4));
    }
    let (a, b) = (made.size().unwrap(), flat.size().unwrap());
    assert!((a - b).length() < 1e-7, "{a:?} is not {b:?}");
    let text = json::to_string(&made);
    assert_eq!(json::from_str::<Drawing>(&text).unwrap(), made, "and as text for the page's other module");
    made
}

const DOOR: &str = "0 LINE 8 0 10 5 20 2 11 5 21 902 0 ARC 8 swing 10 5 20 2 40 900 50 0 51 90 0 LWPOLYLINE 8 0 10 5 20 2 42 -0.4 10 60 20 8";

#[test]
fn a_block_of_a_file_stays_one_and_draws_what_its_copies_did() {
    let blocks = block("Door", "10 5 20 2", DOOR)
        + &block(
            "Pair",
            "10 1 20 1",
            "0 INSERT 2 door 10 0 20 0 50 30 0 INSERT 2 Door 10 40 20 7 41 -2 42 2 0 CIRCLE 8 0 10 0 20 0 40 3",
        );
    let copies = [
        "2 Door 10 100 20 50",
        "2 door 10 -7 20 3 41 1.5 42 1.5 50 33",
        "2 Door 10 5 20 3 41 -1 42 1 50 70",
        "2 Door 10 5 20 3 41 1 42 -1 50 200",
        "2 Door 10 5 20 3 50 20 210 0 220 0 230 -1",
        "2 Door 10 5 20 3 50 45 70 3 71 2 44 50 45 10",
        "2 Pair 10 900 20 0 50 12 41 -3 42 -3",
        "2 Pair 10 0 20 900 50 -80 41 0.5 42 -0.5",
    ];
    let entities: String = copies.iter().map(|c| format!("0 INSERT 8 plan {c} ")).collect();
    let made = same_as_flat(&file("", &blocks, &entities));
    assert_eq!(
        made.blocks.iter().map(|b| (b.name.as_str(), b.items.len())).collect::<Vec<_>>(),
        [("Door", 3), ("Pair", 3)]
    );
    assert_eq!(made.items.len(), 7 + 6, "one for each copy, six for the rows and columns");
    // Its base is its origin.
    let Body::Path(leaf) = &made.blocks[0].items[0].body else { panic!("a line") };
    assert_eq!((leaf.path.start(), leaf.path.end()), (p(0.0, 0.0), p(0.0, 900.0)));
}

/// Layer 0 in a block is its copy's: one block serves copies on any layer as long as they look the same, and another look
/// makes another block.
#[test]
fn a_block_is_read_again_only_for_a_copy_that_looks_otherwise() {
    let tables = "0 LAYER 2 a 70 0 62 1 370 50 0 LAYER 2 b 70 0 62 1 370 50 0 LAYER 2 c 70 0 62 3 370 18 0 LAYER 2 off 70 0 62 -1 370 50";
    let blocks = block(
        "own",
        "10 0 20 0",
        "0 LINE 8 0 62 5 370 35 6 CONTINUOUS 10 0 20 0 11 9 21 0 0 LINE 8 a 10 0 20 1 11 9 21 1",
    ) + &block("by", "10 0 20 0", "0 LINE 8 0 10 0 20 0 11 9 21 0 0 LINE 8 c 62 0 10 0 20 1 11 9 21 1");
    let on = |name: &str, layer: &str| format!("0 INSERT 2 {name} 8 {layer} 10 0 20 0 ");
    let entities: String = ["a", "b", "c", "off"]
        .iter()
        .flat_map(|l| [on("own", l), on("by", l), on("by", &format!("{l} 62 2"))])
        .collect();
    let made = same_as_flat(&file(tables, &blocks, &entities));
    let named = |name: &str| made.blocks.iter().filter(|b| b.name == name).count();
    assert_eq!(named("own"), 2, "one that says its own look, and what is left of it on a layer that is off");
    assert_eq!(named("by"), 4 + 2, "red, green, and each with a colour of the copy's; and on a layer that is off");
}

#[test]
fn what_a_copy_would_not_draw_the_same_is_laid_out() {
    let line = "0 LINE 10 0 20 0 11 9 21 0 ";
    let words = block("tag", "10 0 20 0", &format!("{line}0 TEXT 10 0 20 0 40 3 1 W1"));
    let around = words.clone()
        + &block("b", "10 0 20 0", line)
        + &block("in", "10 0 20 0", "0 INSERT 2 tag 10 0 20 0 0 INSERT 2 b 10 4 20 0");
    let made = same_as_flat(&file("", &around, "0 INSERT 2 in 10 1 20 1 "));
    assert_eq!((made.blocks.len(), made.items.len()), (1, 3), "a line, a word, and the block beside them still a copy");
    let made = same_as_flat(&file(
        "",
        &block("b", "10 0 20 0", line),
        "0 INSERT 2 b 10 0 20 0 41 2 42 3 0 INSERT 2 b 10 0 20 0",
    ));
    assert_eq!((made.blocks.len(), made.items.len()), (1, 2), "one stretched, one not");

    // The lines of a pattern lie and turn as the file has them, so only a copy that is as large and upright has them.
    let pattern = |solid: u8| {
        let lines = if solid == 1 { "" } else { "52 0 41 1 77 0 78 1 53 45 43 0 44 0 45 -70 46 70 79 0" };
        format!(
            "0 HATCH 10 0 20 0 30 0 2 X 70 {solid} 71 0 91 1 92 2 72 0 73 1 93 3 10 0 20 0 10 900 20 0 10 0 20 900 97 0 75 0 76 1 {lines} 98 0"
        )
    };
    let copies = "0 INSERT 2 h 10 1 20 0 0 INSERT 2 h 10 2 20 0 50 30 0 INSERT 2 h 10 3 20 0 41 -1 42 1 0 INSERT 2 h 10 3 20 0 41 2 42 2 \
                  0 INSERT 2 h 10 9 20 0 41 2 42 2";
    let views = |solid| {
        let made = kept(&file("", &block("h", "10 0 20 0", &pattern(solid)), copies));
        assert_eq!(counted(&made.unread), []);
        (made.blocks.len(), made.items.iter().map(|i| matches!(i.body, Body::View(_))).collect::<Vec<_>>())
    };
    assert_eq!(views(0), (2, vec![true, false, false, true, true]), "the larger ones share a block that is as large");
    assert_eq!(views(1).1, [true; 5], "a solid area has no lines to turn");
}

/// A curve we have no kind for comes in as arcs within 0.01 mm of it at the size it is read at, so a symbol drawn small
/// and placed large is read as large as it is placed. An ellipse is one at any size.
#[test]
fn a_free_curve_is_as_near_in_a_large_copy() {
    let copies = "0 INSERT 2 o 10 0 20 0 0 INSERT 2 o 10 0 20 0 41 2000 42 2000 0 INSERT 2 o 10 0 20 0 41 1000 42 1000";
    let oval = "0 ELLIPSE 10 0 20 0 11 1 21 0 40 0.5 41 0 42 6.283185307179586";
    assert_eq!(kept(&file("", &block("o", "10 0 20 0", oval), copies)).blocks.len(), 1);
    // A quarter of a circle by weights, stretched to a quarter of the ellipse.
    let part = "0 SPLINE 70 8 71 2 40 0 40 0 40 0 40 1 40 1 40 1 41 1 41 0.7071067811865476 41 1 \
                10 1 20 0 30 0 10 1 20 0.5 30 0 10 0 20 0.5 30 0";
    let made = kept(&file("", &block("o", "10 0 20 0", part), copies));
    assert_eq!(made.blocks.len(), 2, "one at its own size, one for the large copies");
    for (points, ..) in &drawn(&made)[1..] {
        let long = points.iter().map(|q| q.x).fold(0.0, f64::max);
        assert!(points.len() > 8);
        for q in points {
            let on = (q.x / long).powi(2) + (q.y / long * 2.0).powi(2);
            assert!((on.sqrt() - 1.0).abs() * long < 0.03, "{q:?}");
        }
    }
}

/// Many a file has a block's things at its site's coordinates and lays the copy back near the origin.
#[test]
fn a_block_drawn_far_away_comes_near_its_own_origin() {
    let far = "0 LINE 8 0 10 400000000 20 5600000000 11 400000900 21 5600000100 0 CIRCLE 8 0 10 400000000 20 5600000000 40 50";
    let blocks = block("far", "10 0 20 0", far)
        + &block(
            "in",
            "10 0 20 0",
            "0 INSERT 2 far 10 5 20 6 41 -1 0 LINE 10 -400000000 20 5600000000 11 -400000900 21 5600000100",
        );
    let made = same_as_flat(&file(
        "",
        &blocks,
        "0 INSERT 2 far 10 -400000000 20 -5600000000 0 INSERT 2 far 10 5600000000 20 -400000000 50 90 0 INSERT 2 far 10 400000000 20 -5600000000 41 -1 \
         0 INSERT 2 in 10 800000000 20 -11200000000 41 2 42 2",
    ));
    assert_eq!((made.blocks.len(), made.items.len()), (2, 4));
    assert_eq!(counted(&made.unread), []);
}

/// The ends of an outline are joined where they are near, at the size the copy has.
#[test]
fn an_open_outline_is_joined_at_the_size_of_its_copy() {
    let open = "0 HATCH 10 0 20 0 30 0 2 SOLID 70 1 71 0 91 1 92 1 93 3 72 1 10 0 20 0 11 900 21 0 72 1 10 900 20 0 11 0 21 900 72 1 10 0 20 900 11 0 21 5 97 0 75 0 76 1 98 0";
    let blocks = block("h", "10 0 20 0", open);
    let made =
        kept(&file("", &blocks, "0 INSERT 2 h 10 0 20 0 41 0.1 42 0.1 0 INSERT 2 h 10 0 20 0 41 0.1 42 0.1 50 90"));
    assert_eq!((counted(&made.unread), made.blocks.len(), made.items.len()), (vec![], 1, 2));
    let made = kept(&file("", &blocks, "0 INSERT 2 h 10 0 20 0 0 INSERT 2 h 10 0 20 0 41 0.1 42 0.1"));
    assert_eq!(
        (made.unread.len(), made.blocks.len(), made.items.len()),
        (1, 1, 1),
        "five mm open where it is as large"
    );
}

#[test]
fn a_block_tells_once_what_is_not_read_in_it() {
    let things = "0 LINE 10 0 20 0 11 9 21 0 0 WIPEOUT 10 0 20 0 0 LINE 60 1 10 0 20 0 11 9 21 0";
    let blocks = block("b", "10 0 20 0", things)
        + &block("none", "10 0 20 0", "0 WIPEOUT 10 0 20 0")
        + &block("it", "10 0 20 0", "0 INSERT 2 it 10 0 20 0 0 INSERT 2 b 10 0 20 0");
    let made = kept(&file(
        "",
        &blocks,
        "0 INSERT 2 b 10 0 20 0 0 INSERT 2 it 10 3 20 0 0 INSERT 2 b 10 5 20 0 0 INSERT 2 none 10 0 20 0",
    ));
    assert_eq!(
        counted(&made.unread),
        [("INSERT of a block in itself", 1), ("LINE on a hidden layer", 1), ("WIPEOUT", 2)]
    );
    assert_eq!((made.blocks.len(), made.items.len()), (2, 3), "a block with nothing to read is not there");
    // Blocks in blocks draw without end, whether laid out or not.
    let more: String = (1..9)
        .map(|n| block(&format!("n{n}"), "10 0 20 0", &format!("0 INSERT 2 n{} 10 0 20 0 70 9 71 9 44 1 45 1", n - 1)))
        .collect();
    let blocks = block("n0", "10 0 20 0", "0 LINE 10 0 20 0 11 9 21 0") + &more;
    // Without end by the blocks in one another, and by many copies of one that is no more than a drawing can hold.
    for copies in ["0 INSERT 2 n8 10 0 20 0", "0 INSERT 2 n2 10 0 20 0 70 20 71 10 44 1 45 1"] {
        let why = asked(&file("", &blocks, copies), &Answers::default()).unwrap_err();
        assert_eq!(why, Unread::TooMuch.to_string());
    }
}

#[test]
fn a_drawing_as_text_names_only_blocks_before_its_copies() {
    let blocks =
        block("b", "10 0 20 0", "0 LINE 10 0 20 0 11 9 21 0") + &block("c", "10 0 20 0", "0 INSERT 2 b 10 0 20 0");
    let text = json::to_string(&kept(&file("", &blocks, "0 INSERT 2 c 10 0 20 0")));
    assert!(json::from_str::<Drawing>(&text).is_ok());
    for (was, is) in [(r#""of":"1""#, r#""of":"2""#), (r#""of":"0""#, r#""of":"1""#), (r#""of":"0""#, r#""of":"b""#)] {
        assert!(text.contains(was), "{text}");
        assert!(json::from_str::<Drawing>(&text.replace(was, is)).is_err(), "{is}");
    }
}

/// What the plan paints, path by path.
fn painted(book: &Book, on: &str) -> Vec<Vec<Point2>> {
    let parts = book.sheet(&sid(on)).unwrap().live().flat_map(|i| Derived::of(book, i).parts);
    let path = |g| if let Geom::Path { path, place, .. } = g { Some(along(&path, |q| place.apply(q))) } else { None };
    parts.filter_map(|part| path(part.geom)).collect()
}

fn text_of(book: &Book, on: &str) -> (String, Vec<&'static str>) {
    let out = dxf(book, book.sheet(&sid(on)).unwrap()).unwrap();
    (out.bytes.iter().map(|b| char::from(*b)).collect(), out.lost.iter().map(|(_, what)| *what).collect())
}

/// The plan with copies turned, mirrored and larger, and a block of two doors, one of them turned over.
fn house() -> Book {
    let (mut book, _) = scene();
    let turned = |deg: f64, x: f64, y: f64| {
        let (b, a) = deg.to_radians().sin_cos();
        Place { a, b, t: Vec2::new(x, y) }
    };
    let glass = Hatch {
        fill: Fill::Pattern(Pattern::Lines45),
        boundary: vec![p(0.0, 0.0), p(300.0, 0.0), p(300.0, 200.0)],
        holes: vec![],
        spans: vec![],
        scale: 10.0,
    };
    change(
        &mut book,
        vec![
            add("door", "glass", Body::Hatch(glass)),
            sheet("pair", figure("pair")),
            add("pair", "one", Body::View(copy("door"))),
            place("pair", "one", turned(90.0, 10.0, 0.0)),
            add("pair", "two", Body::View(View { mirrored: true, ..copy("door") })),
            add("plan", "b", Body::View(View { mirrored: true, scale: 0.5, ..copy("door") })),
            place("plan", "b", turned(30.0, 100.0, 200.0)),
            add("plan", "wall", Body::Path(leaf(4000.0, 20.0))),
            add("plan", "c", Body::View(View { mirrored: true, scale: 4.0, ..copy("pair") })),
            place("plan", "c", turned(-100.0, 3000.0, 200.0)),
            Edit::StyleSheet {
                sheet: sid("page"),
                paper: None,
                veil: 0.0,
                edge: Edge::default(),
                rect: Some(Rect { min: p(0.0, 0.0), max: p(420.0, 297.0) }),
            },
        ],
    );
    book
}

#[test]
fn a_copy_leaves_as_a_copy_of_a_block_and_lies_where_it_is_painted() {
    let book = house();
    let (text, lost) = text_of(&book, "plan");
    whole(&text);
    let all_of = records(&text);
    let named: Vec<_> = all_of.iter().filter(|r| r.0 == "BLOCK").map(|r| all(r, 2)[0]).collect();
    assert_eq!(named, ["*MODEL_SPACE", "*PAPER_SPACE", "door", "pair"], "each once, one that another holds before it");
    assert_eq!(all_of.iter().filter(|r| r.0 == "INSERT").count(), 3 + 2);
    assert_eq!(all_of.iter().filter(|r| r.0 == "LWPOLYLINE").count(), 2, "the leaf once, and the wall");
    assert_eq!(lost, ["a hatch"], "as on a figure, told once");
    let door = all_of.iter().find(|r| r.0 == "BLOCK_RECORD" && all(r, 2) == ["door"]).unwrap();
    let leaf = all_of.iter().find(|r| r.0 == "LWPOLYLINE").unwrap();
    assert_eq!(all(leaf, 330), all(door, 5), "what is in a block is owned by its record");
    let b = all_of.iter().filter(|r| r.0 == "INSERT").find(|r| real(r, 41) == -2.0).unwrap();
    assert_eq!((real(b, 10), real(b, 20), real(b, 42), real(b, 43)), (100.0, 200.0, 2.0, 2.0));
    assert!((real(b, 50) - 30.0).abs() < 1e-12);

    let back = same_as_flat(&text);
    assert_eq!(back.blocks.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["door", "pair"], "and back as blocks");
    let (want, got) = (painted(&book, "plan"), drawn(&back));
    assert_eq!(got.len(), want.len());
    for (got, want) in got.iter().zip(&want) {
        near(&got.0, want);
    }
}

/// Behind a page a figure's copies are copies too, and their hatches lie on the paper as its own do.
#[test]
fn a_page_s_file_has_the_blocks_behind_it() {
    let book = house();
    let (text, lost) = text_of(&book, "page");
    whole(&text);
    let all_of = records(&text);
    assert_eq!(all_of.iter().filter(|r| r.0 == "INSERT").count(), 3 + 2);
    assert!(all_of.iter().any(|r| r.0 == "LINE" && all(r, 67) == ["1"]), "the glass, on the paper");
    assert_eq!(lost, ["a hatch, kept as its lines"]);
    let (want, got) = (painted(&book, "plan"), drawn(&kept(&text)));
    assert_eq!(got.len(), want.len());
    got.iter().zip(&want).for_each(|(got, want)| near(&got.0, want));
}

/// What is on no layer in a block is on its copy's in the file as here, and a hidden layer hides a whole copy.
#[test]
fn a_block_s_layers_are_the_file_s() {
    let (mut book, _) = scene();
    let layer = |id: &str, name: &str, hidden| Edit::AddLayer {
        id: lid(id),
        def: LayerDef { hidden, ..LayerDef::new(name.into()) },
    };
    let lay = |on: &str, id: &str, layer: &str| Edit::Lay {
        sheet: sid(on),
        id: iid(id),
        layer: Some(lid(layer)),
        own: Own::default(),
    };
    let other = figure("other");
    change(
        &mut book,
        vec![
            layer("doors", "Doors", false),
            layer("zero", "0", false),
            add("door", "sill", Body::Path(leaf(100.0, 20.0))),
            lay("door", "sill", "zero"),
            add("plan", "b", Body::View(copy("door"))),
            lay("plan", "b", "doors"),
            // Another sheet of the same name but for its case.
            Edit::AddSheet {
                id: sid("other"),
                name: "DOOR".into(),
                kind: ludwig_book::model::SheetKind::Paper,
                anchor: other,
            },
            add("other", "x", Body::Path(leaf(50.0, 20.0))),
            add("plan", "o", Body::View(copy("other"))),
        ],
    );
    let (text, _) = text_of(&book, "plan");
    whole(&text);
    let made = same_as_flat(&text);
    assert_eq!(made.blocks.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["door", "DOOR-2"]);
    let names: Vec<String> = drawn(&made).into_iter().map(|line| line.1).collect();
    assert_eq!(names, ["LINES", "0-2", "Doors", "0-2", "LINES"], "one named 0 is no copy's");
    assert_eq!(made.blocks[0].items.iter().map(|i| i.loose).collect::<Vec<_>>(), [true, false]);

    change(
        &mut book,
        vec![Edit::SetLayer { id: lid("doors"), def: LayerDef { hidden: true, ..LayerDef::new("Doors".into()) } }],
    );
    let (text, _) = text_of(&book, "plan");
    assert_eq!(drawn(&same_as_flat(&text)).len(), painted(&book, "plan").len() - painted_by(&book, "b"));
}

/// How many paths a hidden item would paint: a painter passes it over, its parts are there all the same.
fn painted_by(book: &Book, id: &str) -> usize {
    let plan = book.sheet(&sid("plan")).unwrap();
    let parts = Derived::of(book, plan.item(&iid(id)).unwrap()).parts;
    assert!(placed::is_figure(plan));
    parts.iter().filter(|part| matches!(part.geom, Geom::Path { .. })).count()
}
