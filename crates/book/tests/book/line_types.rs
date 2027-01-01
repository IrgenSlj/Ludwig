//! Line types made by hand (2.5, V282): pieces of line, gap and dot, each as strong as one likes, the same on the page and in
//! a drawing file.

use crate::common::p;
use crate::dxf::{all, path, records, sid, whole};
use ludwig_book::cache::Derived;
use ludwig_book::dash::Layer;
use ludwig_book::dxf::{dxf, read::read};
use ludwig_book::edit::{Edit, History, Stamp, commit, merge};
use ludwig_book::frame::Frame;
use ludwig_book::hit::Shape;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::line_type::{LineTypeDef, LineTypeId};
use ludwig_book::model::{Anchor, Body, Book, ItemId, Line, Path, SheetKind};
use ludwig_book::outline::Node;
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::{Dash, Pen};
use ludwig_book::{Point2, json};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{self, Span};

/// A long line, a dot and a short faint line.
const SAID: &str = "made 10 -3 0 -3 6@40 -3";

fn circle(c: Point2, r: f64) -> Body {
    let circle = Circle::new(c, r, Tol::RESOLUTION).unwrap();
    Body::Path(Path::new(path::Path::from_circle(circle, Tol::RESOLUTION).unwrap(), 1.0))
}

fn made(said: &str) -> Dash {
    Dash::read_said(said).unwrap()
}

fn book(items: Vec<(Pen, Body)>) -> Book {
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let mut edits = vec![Edit::AddSheet { id: sid("figure"), name: "Plan".into(), kind: SheetKind::Paper, anchor }];
    edits.extend(items.into_iter().enumerate().map(|(n, (pen, body))| Edit::Add {
        sheet: sid("figure"),
        id: ItemId(format!("i{n}")),
        pen,
        layer: None,
        body,
    }));
    let mut book = Book::new("Line types");
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

fn parts(book: &Book, n: usize) -> Vec<Part> {
    Derived::of(book, book.sheet(&sid("figure")).unwrap().live().nth(n).unwrap()).parts
}

#[test]
fn what_is_said_is_read_again_and_a_usual_one_has_its_usual_name() {
    for said in [SAID, "made 10 5@25", "made 0.5 -2 4@10 -1.25", "made 1 -2 3 -4 5 -6 7 -8"] {
        assert_eq!(made(said).said(), said);
        assert_eq!(json::from_str::<Dash>(&json::to_string(&made(said))).unwrap(), made(said));
        assert_eq!(made(said).name(), "made");
    }
    let same = [
        ("made 6 -4", "dashed"),
        ("made 10 -5", "dashed 10 5"),
        ("made 0 -4", "dotted 4"),
        ("made 8 -3 0 -3", "dash_dot"),
        // Pieces as strong as the one before them are that one, longer.
        ("made 4 2 -2 -2", "dashed"),
        ("made 4 -2 0 -2 1", "dash_dot 5 2"),
    ];
    for (said, usual) in same {
        assert_eq!(made(said).said(), usual, "{said}");
    }
    let refused = [
        "made",
        "made 10",
        "made -3 10",
        "made 10 -1",
        "made 10 -3 6@5 -3",
        "made 10 -3 6@101 -3",
        "made 10 -3 x",
        "made 501 -3",
        "made 1 -2 3 -4 5 -6 7 -8 9@50",
    ];
    for said in refused {
        assert!(Dash::read_said(said).is_err(), "{said}");
    }
    assert!(made(SAID).with([1.0, 2.0]).is_err());
}

#[test]
fn each_strength_is_a_line_of_its_own_from_its_first_piece_on() {
    let layers = made(SAID).layers();
    let told: Vec<_> = layers.iter().map(|l| (l.strong, l.lead, ludwig_book::dash::sample(l.dash))).collect();
    assert_eq!(told, [(40, 16.0, vec![6.0, 19.0]), (100, 0.0, vec![10.0, 3.0, 0.0, 12.0])]);
    assert_eq!(Dash::Dashed.layers(), [Layer { strong: 100, lead: 0.0, dash: Dash::Dashed }]);
}

/// Where along the way the pieces of one colour are, each from and to.
type Spans = Vec<(u32, Vec<[f64; 2]>)>;

/// Of an exact path: its pattern laid from where its way begins, as every painter does.
fn exact(parts: &[Part], whole: f64) -> Spans {
    let spans = |part: &Part| {
        let Geom::Path { path, place, width, dash } = &part.geom else { panic!("a path") };
        let long: f64 = path.curves().iter().map(|c| c.length()).sum::<f64>() * place.scale();
        let pattern = ludwig_book::dash::stroked(*dash, *width, long);
        let (mut at, mut out) = (0.0, Vec::new());
        for (i, l) in pattern.iter().cycle().enumerate() {
            if at >= long {
                break;
            }
            let to = f64::min(at + l * width, long);
            if i % 2 == 0 {
                out.push([at + whole - long, to + whole - long]);
            }
            at = to;
        }
        (part.colour.0 & 0xff, out)
    };
    parts.iter().map(spans).collect()
}

#[test]
fn a_hand_line_and_an_exact_one_have_their_pieces_in_the_same_places() {
    let pen = Pen { dash: made(SAID), ..Pen::default() };
    // Round a corner, so that a way begins past it as well.
    let (a, b, c) = (p(0.0, 0.0), p(1.0, 0.0), p(1.0, 40.0));
    let there = |at: f64| if at < 1.0 { a.lerp(b, at) } else { b.lerp(c, (at - 1.0) / 40.0) };
    let of = book(vec![(pen, path(a, &[Span::Line { to: b }, Span::Line { to: c }]))]);
    let laid = exact(&parts(&of, 0), 41.0);
    assert_eq!(laid.iter().map(|l| l.0).collect::<Vec<_>>(), [102, 255], "faint first");
    let Geom::Path { width, .. } = parts(&of, 0)[0].geom else { panic!() };
    let node = |at: Point2| Node { at, r: width / 2.0, press: 0.5, t: 0.0 };
    let inks = paint::line(&[a, b, c].map(node), pen);
    for (alpha, spans) in laid {
        let same = || inks.iter().filter(|i| i.colour.0 & 0xff == alpha);
        let rings: Vec<_> = same().filter_map(|i| if let Geom::Ink(r) = &i.geom { Some(r) } else { None }).collect();
        let dots: Vec<_> =
            same().flat_map(|i| if let Geom::Dots { at, .. } = &i.geom { &at[..] } else { &[] }).collect();
        let (dotted, lines): (Vec<[f64; 2]>, Vec<_>) = spans.iter().partition(|s| s[1] - s[0] < 1e-9);
        assert_eq!((rings.len(), dots.len()), (lines.len(), dotted.len()), "{alpha}");
        assert!(dotted.iter().zip(dots).all(|(s, at)| there(s[0]).distance(*at) < 1e-9));
        // A ring goes round its ends: the middle of a piece lies in it, and what is a width past its ends does not.
        for ([from, to], ring) in lines.iter().zip(rings) {
            let inside = |at| ludwig_book::hit::winding(there(at), ring) != 0;
            assert!(inside((from + to) / 2.0) && !inside(to + width) && !inside(from - width), "{alpha}: {from} {to}");
        }
    }
}

#[test]
fn a_circle_and_a_short_line_have_what_fits_on_them() {
    let pen = Pen { dash: made(SAID), ..Pen::default() };
    let short = path(p(0.0, 0.0), &[Span::Line { to: p(1.0, 0.0) }]);
    let of = book(vec![(pen, circle(p(0.0, 0.0), 20.0)), (pen, short)]);
    let round = parts(&of, 0);
    assert_eq!(round.len(), 2);
    let long = 40.0 * std::f64::consts::PI;
    let Geom::Path { path: way, width, .. } = &round[0].geom else { panic!() };
    let left: f64 = way.curves().iter().map(|c| c.length()).sum();
    assert!((long - left - 16.0 * width).abs() < 1e-9 && way.end().distance(p(20.0, 0.0)) < 1e-9);
    assert_eq!(parts(&of, 1).len(), 1, "it ends before the faint piece");
}

#[test]
fn a_file_has_the_same_line_and_comes_back_as_the_same() {
    let pen = Pen { dash: made(SAID), ..Pen::default() };
    let of = book(vec![(pen, path(p(0.0, 0.0), &[Span::Line { to: p(3000.0, 0.0) }]))]);
    let file = dxf(&of, of.sheet(&sid("figure")).unwrap()).unwrap();
    let text: String = file.bytes.iter().map(|b| char::from(*b)).collect();
    whole(&text);
    let records = records(&text);
    let lines: Vec<_> = records.iter().filter(|r| r.0 == "LWPOLYLINE").collect();
    assert_eq!(lines.len(), 2, "one for each strength");
    assert_eq!(lines.iter().map(|r| all(r, 6)[0]).collect::<Vec<_>>(), ["MADE-600-1900", "MADE-1000-300-0-1200"]);
    assert_eq!(all(lines[0], 62).len(), 1, "the faint one has a paler colour");
    let start: f64 = all(lines[0], 10)[0].parse().unwrap();
    let width: f64 = all(lines[0], 48)[0].parse().unwrap();
    assert!((start / width - 16.0).abs() < 1e-6, "it begins with its first piece: {start} {width}");
    let kind = records.iter().find(|r| r.0 == "LTYPE" && all(r, 2) == ["MADE-1000-300-0-1200"]).unwrap();
    let steps: Vec<f64> = all(kind, 49).iter().map(|l| l.parse().unwrap()).collect();
    assert_eq!(steps.iter().map(|l| (l / steps[0] * 10.0).round()).collect::<Vec<_>>(), [10.0, -3.0, 0.0, -12.0]);
    assert!(file.lost.iter().any(|l| l.1.contains("faint pieces")), "{:?}", file.lost);
    let back = read(&text, None).unwrap();
    let dashes: Vec<String> = back.items.iter().map(|d| d.dash.said()).collect();
    assert_eq!(dashes, ["dashed 6 19", "made 10 -3 0 -12"]);
}

#[test]
fn a_layer_gives_its_line_type_and_a_line_of_corners_has_it_too() {
    let id = LayerId("axes".into());
    let mut of = book(Vec::new());
    let def = LayerDef { dash: made(SAID), ..LayerDef::new("Axes".into()) };
    // What is added in its layer's look says nothing of its own.
    let pen = def.onto(Pen::default(), true, Own::default());
    let vertices = vec![p(0.0, 0.0), p(6000.0, 0.0)];
    let bodies = [
        path(vertices[0], &[Span::Line { to: vertices[1] }]),
        Body::Line(Line { vertices, closed: false, scale: 1.0 }),
    ];
    let mut edits = vec![Edit::AddLayer { id: id.clone(), def }];
    let add =
        |(n, body)| Edit::Add { sheet: sid("figure"), id: ItemId(format!("i{n}")), pen, layer: Some(id.clone()), body };
    edits.extend(bodies.into_iter().enumerate().map(add));
    commit(&mut of, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    for n in 0..2 {
        let strengths: Vec<u32> = parts(&of, n).iter().map(|q| q.colour.0 & 0xff).collect();
        assert!(strengths.contains(&102) && strengths.contains(&255), "{n}: {strengths:?}");
    }
    let sheet = of.sheet(&sid("figure")).unwrap();
    assert!(matches!(Derived::of(&of, sheet.live().next().unwrap()).shape, Shape::Path { .. }), "one line to pick");
    assert_eq!(Book::from_json(&of.to_json()).unwrap(), of);
    // In 3D its pieces are laid longer, all of them in one line.
    let seen = ludwig_book::figures::pieces(&of);
    assert!(seen.len() > 4 && seen.iter().all(|s| s.ends[0].x < s.ends[1].x));
}

/// The project keeps them by name (2.18, V403), in its file and through a merge; an older file has none and is written as it was.
#[test]
fn a_project_keeps_line_types_by_a_name_and_pieces_of_their_own() {
    let (mut book, mut history) = (book(vec![]), History::default());
    let old = json::to_string(&book);
    assert!(!old.contains("line_types"));
    let id = |id: &str| LineTypeId(id.into());
    let add = |at: &str, name: &str, said: &str| Edit::AddLineType {
        id: id(at),
        def: LineTypeDef { name: name.into(), dash: Dash::read_said(said).unwrap() },
    };
    let mut change = |book: &mut Book, edit| commit(book, &mut history, vec![edit], Stamp { nonce: 7, at_ms: 7 });
    change(&mut book, add("a", "Fence", SAID)).unwrap();
    for (name, said) in [("fence ", "made 4 -2"), ("Hedge", SAID), (" ", "made 4 -2"), ("Broken", "dashed")] {
        assert!(change(&mut book, add("b", name, said)).is_err(), "{name}: {said}");
    }
    let file = json::to_string(&book);
    assert!(file.contains(&format!(r#""name":"Fence","dash":"{SAID}""#)), "{file}");
    assert_eq!(json::from_str::<Book>(&file).unwrap(), book);

    let mut other: Book = json::from_str(&old).unwrap();
    assert_eq!(merge(&mut other, &book), 1);
    assert_eq!(other.live_line_types().map(|l| &*l.def.name).collect::<Vec<_>>(), ["Fence"]);

    change(&mut book, Edit::DeleteLineType { id: id("a") }).unwrap();
    assert_eq!(book.live_line_types().count(), 0);
    change(&mut book, add("b", "Fence", SAID)).unwrap();
}
