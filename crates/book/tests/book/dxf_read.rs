//! DXF read in (D2c): our own file comes back as it was drawn, another program's comes in at true size whatever its
//! unit, and every thing in it is either drawn or counted.

use crate::common::p;
use crate::dxf::{arch, records, sid, text_of};
use ludwig_book::dxf::dxf;
use ludwig_book::dxf::read::{Drawing, Unread, read, text, unit};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::model::{Body, ItemId, Note, Place};
use ludwig_book::pen::{Dash, Pen};
use ludwig_book::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Span};

/// A file with these variables, tables and entities; groups are given on one line, a code and its value in turn.
pub fn file(header: &str, tables: &str, entities: &str) -> String {
    let sections = [("HEADER", header), ("TABLES", tables), ("ENTITIES", entities)];
    let all: String = sections.map(|(name, body)| format!("0 SECTION 2 {name} {body} 0 ENDSEC ")).concat();
    all.split_whitespace().chain(["0", "EOF"]).map(|word| word.replace('_', " ") + "\r\n").collect()
}

pub fn in_unit(code: u8, entities: &str) -> Drawing {
    read(&file(&format!("9 $INSUNITS 70 {code}"), "", entities), None).unwrap()
}

/// Entities drawn in mm.
pub fn mm(entities: &str) -> Drawing {
    in_unit(4, entities)
}

pub fn paths(d: &Drawing) -> Vec<&Path> {
    d.items.iter().filter_map(|i| if let Body::Path(p) = &i.body { Some(&p.path) } else { None }).collect()
}

pub fn notes(d: &Drawing) -> Vec<(&Note, Place)> {
    d.items.iter().filter_map(|i| if let Body::Note(n) = &i.body { Some((n, i.place)) } else { None }).collect()
}

/// Where a note's first base line starts.
pub fn base((n, place): (&Note, Place)) -> Point2 {
    place.apply(n.text_at() - Vec2::new(0.0, n.em))
}

pub fn counted(all: &ludwig_book::keyed::Keyed<String, usize>) -> Vec<(&str, usize)> {
    all.iter().map(|(k, n)| (k.as_str(), *n)).collect()
}

/// The same curves: every end to the bit, every arc about the same centre.
fn same(a: &Path, b: &Path) {
    assert_eq!((a.start(), a.closed(), a.spans().count()), (b.start(), b.closed(), b.spans().count()));
    for (a, b) in a.spans().zip(b.spans()) {
        assert_eq!(a.to(), b.to());
        match (a, b) {
            (Span::Line { .. }, Span::Line { .. }) => {}
            (Span::Arc { center: c, ccw, .. }, Span::Arc { center: d, ccw: e, .. }) => {
                assert!(ccw == e && c.distance(d) < 1e-9, "{c:?} {d:?}");
            }
            _ => panic!("{a:?} came back as {b:?}"),
        }
    }
}

#[test]
fn our_own_figure_comes_back_as_it_was_drawn() {
    let written = text_of(&crate::dxf::book());
    let read = read(&written, None).unwrap();
    assert_eq!((read.unit, read.moved), (1.0, Vec2::ZERO));
    let paths = paths(&read);
    let Body::Path(drawn) = arch() else { unreachable!() };
    same(paths[0], &drawn.path);
    assert_eq!(read.items.iter().map(|i| i.dash).take(3).collect::<Vec<_>>(), [Dash::Solid, Dash::Dashed, Dash::Solid]);
    let hole = paths[2].circle().expect("a circle is a circle");
    assert_eq!((hole.center(), hole.radius()), (p(600.0, 1300.0), 160.0));

    // The label stood turned a quarter, 15 in and 115 down from its corner, its capitals 70 high.
    let notes = notes(&read);
    assert_eq!(notes.iter().map(|n| n.0.text.as_str()).collect::<Vec<_>>(), ["Oak 100 %", "1.2 m²", "ask", "1200"]);
    let first = notes[0];
    assert!(first.0.lettered && (first.0.em - 100.0).abs() < 1e-9 && (first.1.a, first.1.b) == (0.0, 1.0));
    assert!(base(first).distance(p(-485.0, 115.0)) < 1e-9, "{:?}", base(first));
}

/// Whatever is in the file is drawn or counted, never neither.
#[test]
fn every_entity_of_a_page_s_file_is_drawn_or_counted() {
    let book = crate::dxf_page::book();
    let bytes = dxf(&book, book.sheet(&sid("page")).unwrap()).unwrap().bytes;
    let written = text(&bytes);
    let read = read(&written, None).unwrap();
    let all = records(&written);
    let start = all.iter().position(|r| r.0 == "SECTION" && r.1 == [(2, "ENTITIES")]).unwrap();
    let entities = all[start + 1..].iter().take_while(|r| r.0 != "ENDSEC").count();
    // All but the window that stands for the paper itself.
    assert_eq!(read.items.len() + read.unread.values().sum::<usize>(), entities - 1);
    let want = [("LINE on the paper", 13), ("TEXT on the paper", 2), ("VIEWPORT on the paper", 3)];
    assert_eq!((read.items.len(), counted(&read.unread)), (3, want.to_vec()));
}

#[test]
fn the_file_s_unit_or_the_caller_s_word_gives_true_size() {
    let line = "0 LINE 10 0 20 0 11 1.2 21 0";
    for (code, long) in [(4, 1.2), (5, 12.0), (6, 1200.0), (1, 30.48), (2, 365.76)] {
        let end = paths(&in_unit(code, line))[0].end();
        assert!((end.x - long).abs() < 1e-9, "unit {code}: {end:?}");
    }
    let silent = file("9 $INSUNITS 70 0", "", line);
    assert_eq!(read(&silent, None), Err(Unread::NoUnit));
    assert_eq!(paths(&read(&silent, unit("m")).unwrap())[0].end(), p(1200.0, 0.0));
    let stated = file("9 $INSUNITS 70 4", "", line);
    assert_eq!(paths(&read(&stated, unit("cm")).unwrap())[0].end(), p(12.0, 0.0), "the caller's word goes first");
    assert_eq!(unit("league"), None);
}

#[test]
fn an_arc_runs_as_the_format_says_in_its_own_plane_and_one_turned_over() {
    let read = mm("0 ARC 10 100 20 50 40 10 50 270 51 90 \
                   0 ARC 10 100 20 50 40 10 50 270 51 90 210 0 220 0 230 -1.0 \
                   0 ARC 10 100 20 50 40 10 50 30 51 390 \
                   0 CIRCLE 10 100 20 50 40 10 210 0 220 0 230 -1");
    let want = [(p(100.0, 40.0), p(100.0, 60.0), p(110.0, 50.0)), (p(-100.0, 40.0), p(-100.0, 60.0), p(-110.0, 50.0))];
    let paths = paths(&read);
    for (path, (from, to, middle)) in paths.iter().zip(want) {
        assert_eq!((path.start(), path.end()), (from, to), "exact at a quarter turn");
        assert!(path.curves()[0].at(0.5).distance(middle) < 1e-9, "{:?}", path.curves()[0].at(0.5));
    }
    assert_eq!(paths[2].circle().unwrap().center(), p(100.0, 50.0), "a whole turn");
    assert_eq!(paths[3].circle().unwrap().center(), p(-100.0, 50.0));
}

/// What a polyline with a bulge means, new form and old, plain and turned over; a spline's frame is not on its curve.
#[test]
fn a_polyline_keeps_its_arcs_in_either_form() {
    let new = "10 0 20 0 42 1 10 100 20 0 42 0 10 100 20 80";
    let old = "0 VERTEX 10 0 20 0 42 1 0 VERTEX 10 100 20 0 0 VERTEX 10 100 20 80 0 SEQEND";
    let read = mm(&format!(
        "0 LWPOLYLINE 90 3 70 1 {new} 0 POLYLINE 66 1 70 1 10 0 20 0 {old} 0 LWPOLYLINE 90 3 70 0 {new} 230 -1 \
         0 POLYLINE 66 1 70 4 10 0 20 0 230 -1 0 VERTEX 10 5 20 5 70 16 {old}"
    ));
    assert!(read.unread.is_empty() && read.items.len() == 4, "{:?}", read.unread);
    let paths = paths(&read);
    let half = |x: f64, ccw| Span::Arc { center: p(x / 2.0, 0.0), to: p(x, 0.0), ccw };
    let closed = [half(100.0, true), Span::Line { to: p(100.0, 80.0) }, Span::Line { to: p(0.0, 0.0) }];
    let want = Path::new(p(0.0, 0.0), &closed, Tol::RESOLUTION).unwrap();
    same(paths[0], &want);
    same(paths[1], &want);
    let over = [half(-100.0, false), Span::Line { to: p(-100.0, 80.0) }];
    let over = Path::new(p(0.0, 0.0), &over, Tol::RESOLUTION).unwrap();
    same(paths[2], &over);
    same(paths[3], &over);
}

#[test]
fn a_vertex_drawn_twice_makes_no_edge_and_a_last_one_on_the_first_closes() {
    let read = mm("0 LWPOLYLINE 70 1 10 0 20 0 10 0 20 0 10 50 20 0 10 50 20 50 10 0.0000004 20 0 \
                   0 LWPOLYLINE 70 1 10 5 20 5 10 5 20 5");
    let paths = paths(&read);
    assert_eq!((paths.len(), paths[0].spans().count(), paths[0].closed()), (1, 3, true));
    assert_eq!(counted(&read.unread), [("LWPOLYLINE too small to draw", 1)]);
}

#[test]
fn what_is_not_read_is_counted_by_kind_and_reason() {
    let tables = "0 TABLE 2 LAYER 0 LAYER 2 off 70 0 62 -7 0 LAYER 2 frozen 70 1 62 7 0 LAYER 2 on 70 0 62 7 0 ENDTAB";
    let line = "10 0 20 0 11 9 21 0";
    let entities = format!(
        "0 INSERT 2 door 10 0 20 0 0 INSERT 2 door 10 9 20 0 0 HATCH 10 0 20 0 0 WIPEOUT 10 0 20 0 1 hello \
         0 LINE 8 off {line} 0 LINE 8 frozen {line} 0 LINE 8 on {line} 0 LINE 60 1 {line} 0 LINE 67 1 {line} \
         0 LINE 10 0 20 0 30 0 11 9 21 0 31 5 0 LINE 10 0 20 0 11 9 0 LINE 10 0 20 zero 11 9 21 0 \
         0 CIRCLE 10 0 20 0 40 5 210 1 220 0 230 0 0 CIRCLE 10 0 20 0 40 0 \
         0 POLYLINE 70 64 0 VERTEX 10 0 20 0 0 SEQEND 0 CIRCLE 10 0 20 0 30 250 40 5 0 TEXT 10 0 20 0 40 5 1 _"
    );
    let read = read(&file("9 $INSUNITS 70 4", tables, &entities), None).unwrap();
    let want = [
        ("CIRCLE that does not lie flat", 1),
        ("CIRCLE too small to draw", 1),
        ("HATCH with a value missing", 1),
        ("INSERT whose block is missing", 2),
        ("LINE on a hidden layer", 3),
        ("LINE on the paper", 1),
        ("LINE that does not lie flat", 1),
        ("LINE with a value missing", 2),
        ("POLYLINE that is a mesh", 1),
        ("TEXT that is empty", 1),
        ("WIPEOUT", 1),
    ];
    assert_eq!(counted(&read.unread), want);
    assert_eq!((read.items.len(), counted(&read.changed)), (2, vec![("CIRCLE above the plane, laid on it", 1)]));
}

/// A line type is known by its pattern, and a line without one of its own has its layer's.
#[test]
fn dashes_come_from_the_pattern_and_the_layer() {
    let tables = "0 LTYPE 2 Continuous 73 0 0 LTYPE 2 Versteckt 49 6.0 49 -3.0 0 LTYPE 2 Mitte 49 32 49 -6 49 6 49 -6 \
                  0 LTYPE 2 Punkt 49 0.0 49 -3 0 LAYER 2 axes 70 0 62 7 6 Mitte";
    let line = "10 0 20 0 11 9 21 0";
    let entities = format!(
        "0 LINE 8 axes {line} 0 LINE 8 axes 6 ByLayer {line} 0 LINE 8 axes 6 Versteckt {line} \
         0 LINE 8 axes 6 Punkt {line} 0 LINE 8 axes 6 Continuous {line} 0 LINE 8 0 {line}"
    );
    let read = read(&file("9 $INSUNITS 70 4", tables, &entities), None).unwrap();
    let dashes: Vec<_> = read.items.iter().map(|i| i.dash).collect();
    assert_eq!(dashes, [Dash::DashDot, Dash::DashDot, Dash::Dashed, Dash::Dotted, Dash::Solid, Dash::Solid]);
}

/// Words stand where the file has them: by their left end, or by the point and the side it names.
#[test]
fn text_stands_where_the_file_has_it_and_its_codes_are_read() {
    let read = mm("0 TEXT 10 100 20 50 40 7 1 %%c20_%%p0.5_90%%d \
                   0 TEXT 10 1 20 1 40 7 1 HALL 72 1 11 100 21 50 \
                   0 TEXT 10 1 20 1 40 7 1 HALL 72 2 73 3 11 100 21 50 \
                   0 TEXT 10 1 20 1 40 7 1 HALL 72 0 73 2 11 100 21 50 50 180 \
                   0 TEXT 10 1 20 1 40 7 1 HALL 73 1 11 100 21 50 \
                   0 TEXT 10 0 20 0 40 7 1 \\U+0416_%%uDOOR%%u_100%");
    let notes = notes(&read);
    let texts: Vec<_> = notes.iter().map(|n| n.0.text.as_str()).collect();
    assert_eq!(texts, ["Ø20 ±0.5 90°", "HALL", "HALL", "HALL", "HALL", "Ж DOOR 100%"]);
    assert!(notes.iter().all(|n| (n.0.em - 10.0).abs() < 1e-9), "7 high, so 10 to the em");
    let wide = ludwig_plane::letter::width("HALL", 7.0).unwrap();
    let want = [
        p(100.0, 50.0),
        p(100.0 - wide / 2.0, 50.0),
        p(100.0 - wide, 43.0),
        p(100.0, 53.5),
        p(100.0, 53.0),
        p(0.0, 0.0),
    ];
    for (n, want) in notes.iter().zip(want) {
        assert!(base(*n).distance(want) < 1e-9, "{:?} stands at {:?}, not {want:?}", n.0.text, base(*n));
    }
    let kept = "TEXT with letters our lettering lacks, kept as a note";
    assert_eq!((counted(&read.changed), notes[5].0.lettered), (vec![(kept, 1)], false));
}

/// A site in national coordinates lies far outside model space: it is moved by whole metres, and told.
#[test]
fn a_far_drawing_is_moved_near_the_origin_by_whole_metres() {
    let far = "0 LINE 10 476123.25 20 4205500.5 11 476135.25 21 4205500.5 0 LINE 10 0 20 0 11 1 21 0";
    let read = in_unit(6, &format!("{far} 0 CIRCLE 10 476130 20 4205510 40 2"));
    assert_eq!(read.moved, Vec2::new(476_123_000.0, 4_205_501_000.0));
    let paths = paths(&read);
    assert_eq!((paths[0].start(), paths[0].end()), (p(250.0, -500.0), p(12_250.0, -500.0)));
    assert_eq!(counted(&read.unread), [("LINE too far away or too wide", 1)], "a stray one at the old origin");
    assert_eq!(in_unit(6, "0 LINE 10 900 20 0 11 901 21 0").moved, Vec2::ZERO);
}

#[test]
fn a_file_that_is_none_is_refused_in_words() {
    let whole = file("9 $INSUNITS 70 4", "", "0 LINE 10 0 20 0 11 9 21 0");
    assert_eq!(
        read(whole.trim_end().strip_suffix("EOF").unwrap().trim_end().strip_suffix('0').unwrap(), None),
        Err(Unread::Cut)
    );
    assert_eq!(read("AutoCAD Binary DXF\r\n\u{1a}\0", None), Err(Unread::Binary));
    assert_eq!(read("%PDF-1.7\n1 0 obj", None), Err(Unread::Broken { line: 1 }));
    assert_eq!(read("", None), Err(Unread::Cut));
    // The old character set, whose degree sign is one byte, and today's.
    assert_eq!((text(b"90\xb0 \x80"), text("90° €".as_bytes())), ("90° €".to_owned(), "90° €".to_owned()));
    let greek =
        file("9 $ACADVER 1 AC1015 9 $DWGCODEPAGE 3 ANSI_1253 9 $INSUNITS 70 4", "", "0 TEXT 10 0 20 0 40 5 1 Ê");
    let changed = read(&greek.replace("ANSI 1253", "ANSI_1253"), None).unwrap().changed;
    assert!(
        changed.iter().any(|(k, _)| k == "TEXT in an older character set, whose letters may be wrong"),
        "{changed:?}"
    );
}

/// Items made of what is read are ones a book takes, as they are.
#[test]
fn what_is_read_can_be_kept_in_a_book() {
    let mut book = crate::dxf::book();
    let read = read(&text_of(&book), None).unwrap();
    let mut edits = Vec::new();
    for (n, item) in read.items.into_iter().enumerate() {
        let (sheet, id) = (sid("frame"), ItemId(format!("in-{n}")));
        let pen = Pen { dash: item.dash, ..Pen::default() };
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: None, body: item.body });
        if !item.place.is_identity() {
            edits.push(Edit::Place { sheet, id, place: item.place });
        }
    }
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 3, at_ms: 3 }).unwrap();
}

/// Run by hand: `cargo test --release -p ludwig-book --test book big_file -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn big_file() {
    let line =
        |n: usize| format!("0 LWPOLYLINE 8 walls 70 1 10 {n} 20 0 10 {n}.5 20 0 42 0.5 10 {n}.5 20 7 10 {n} 20 7 ");
    let text = file("9 $INSUNITS 70 4", "", &(0..50_000).map(line).collect::<String>());
    let start = std::time::Instant::now();
    let read = read(&text, None).unwrap();
    let took = start.elapsed();
    let mut book = ludwig_book::model::Book::new("big");
    let anchor = ludwig_book::model::Anchor::PAGE;
    let kind = ludwig_book::model::SheetKind::Paper;
    let mut edits = vec![Edit::AddSheet { id: sid("s"), name: "s".into(), kind, anchor }];
    let count = read.items.len();
    edits.extend(read.items.into_iter().enumerate().map(|(n, item)| Edit::Add {
        sheet: sid("s"),
        id: ItemId(format!("in-{n}")),
        pen: Pen::default(),
        layer: None,
        body: item.body,
    }));
    let start = std::time::Instant::now();
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 3, at_ms: 3 }).unwrap();
    println!("{} MB, {count} items: read {took:?}, kept {:?}", text.len() / 1_000_000, start.elapsed());
}
