//! Blocks of a DXF file (D2e): each copy's things lie where the copy puts them, on its layer and in its line type, and
//! a file whose blocks go on for ever is refused.

use crate::dxf::p;
use crate::dxf_read::{base, counted, notes, paths};
use ludwig_book::dxf::read::{Answers, Ask, Drawing, Unread, asked, read};
use ludwig_book::layer::LayerDef;
use ludwig_book::pen::{Colour, Dash};
use ludwig_book::{Point2, Vec2};
use ludwig_plane::path::Span;

/// A file in mm; groups are given on one line, a code and its value in turn.
pub fn file(tables: &str, blocks: &str, entities: &str) -> String {
    let sections = [("HEADER", "9 $INSUNITS 70 4"), ("TABLES", tables), ("BLOCKS", blocks), ("ENTITIES", entities)];
    let all: String = sections.map(|(name, body)| format!("0 SECTION 2 {name} {body} 0 ENDSEC ")).concat();
    all.split_whitespace().chain(["0", "EOF"]).map(|word| word.replace('_', " ") + "\n").collect()
}

pub fn block(name: &str, more: &str, things: &str) -> String {
    format!("0 BLOCK 8 0 2 {name} {more} {things} 0 ENDBLK 8 0 ")
}

pub fn drawn(blocks: &str, entities: &str) -> Drawing {
    read(&file("", blocks, entities), None).unwrap()
}

fn near(a: Point2, b: Point2) {
    assert!(a.distance(b) < 1e-9, "{a:?} is not {b:?}");
}

const LINE: &str = "0 LINE 10 0 20 0 11 9 21 0";

#[test]
fn a_copy_is_scaled_and_turned_about_its_base_point_and_then_laid_down() {
    let arm = block("Arm", "70 0 10 1 20 0", "0 LINE 10 1 20 0 11 4 21 0");
    // Names are the same in capitals and small letters.
    let read = drawn(&arm, "0 INSERT 2 ARM 10 100 20 50 41 2 42 2 43 2 50 90 0 INSERT 2 Arm 10 -7 20 0");
    let paths = paths(&read);
    assert_eq!((paths[0].start(), paths[0].end()), (p(100.0, 50.0), p(100.0, 56.0)));
    assert_eq!((paths[1].start(), paths[1].end()), (p(-7.0, 0.0), p(-4.0, 0.0)));
    assert!(read.unread.is_empty() && read.changed.is_empty());
}

/// A door handed the other way: its swing is still an exact arc, run the other way round.
#[test]
fn a_mirrored_copy_turns_its_arcs_and_bulges() {
    let door =
        block("door", "10 0 20 0", "0 ARC 10 0 20 0 40 900 50 0 51 90 0 LWPOLYLINE 70 0 10 0 20 0 42 1 10 100 20 0");
    // By a scale below zero, and by a plane turned over.
    for copy in ["10 5000 20 0 41 -1 42 1 43 1", "10 -5000 20 0 210 0 220 0 230 -1"] {
        let read = drawn(&door, &format!("0 INSERT 2 door {copy}"));
        let paths = paths(&read);
        let middle = p(5000.0, 0.0);
        assert_eq!((paths[0].start(), paths[0].end()), (p(4100.0, 0.0), p(5000.0, 900.0)), "{copy}");
        assert!(matches!(paths[0].spans().next(), Some(Span::Arc { center, ccw: false, .. }) if center == middle));
        near(paths[0].curves()[0].at(0.5), middle + Vec2::new(-0.5_f64.sqrt(), 0.5_f64.sqrt()) * 900.0);
        // The bulge of 1 is a half circle under its line; mirrored it stays under it.
        near(paths[1].curves()[0].at(0.5), p(4950.0, -50.0));
    }
    let upside = drawn(&door, "0 INSERT 2 door 10 0 20 0 41 1 42 -1");
    assert_eq!((paths(&upside)[0].start(), paths(&upside)[0].end()), (p(900.0, 0.0), p(0.0, -900.0)));
}

/// Two levels of copies against the same sums done here by hand, for many places, turns and scales.
#[test]
fn copies_in_copies_lie_where_the_format_puts_them() {
    let put = |q: Point2, base: Point2, at: Point2, (sx, sy): (f64, f64), turn: f64| {
        let (sin, cos) = turn.to_radians().sin_cos();
        let d = Vec2::new((q.x - base.x) * sx, (q.y - base.y) * sy);
        at + Vec2::new(cos * d.x - sin * d.y, sin * d.x + cos * d.y)
    };
    let things =
        "0 LINE 10 3 20 1 11 40 21 25 0 ARC 10 12 20 5 40 30 50 20 51 140 0 LWPOLYLINE 10 1 20 1 42 -0.4 10 60 20 8";
    let plain = drawn("", things);
    for n in 0..40 {
        let f = f64::from(n);
        let (a, b) = (
            (0.4 + f * 0.1) * if n % 2 == 0 { 1.0 } else { -1.0 },
            (0.4 + f * 0.1) * if n % 3 == 0 { -1.0 } else { 1.0 },
        );
        let (inner, outer) = (17.0 * f, -31.0 * f);
        let c = 1.0 + f * 0.05;
        let blocks = block("in", "10 2 20 -3", things)
            + &block("out", "10 7 20 9", &format!("0 INSERT 2 in 10 {f} 20 4 41 {a} 42 {b} 50 {inner}"));
        let read = drawn(&blocks, &format!("0 INSERT 2 out 10 100 20 {f} 41 {c} 42 -{c} 50 {outer}"));
        assert!(read.unread.is_empty(), "{:?}", read.unread);
        for (made, from) in paths(&read).iter().zip(paths(&plain)) {
            for t in [0.0, 0.3, 1.0] {
                let q = put(from.curves()[0].at(t), p(2.0, -3.0), p(f, 4.0), (a, b), inner);
                near(made.curves()[0].at(t), put(q, p(7.0, 9.0), p(100.0, f), (c, -c), outer));
            }
        }
    }
}

#[test]
fn a_copy_stretched_one_way_keeps_its_lines_and_draws_its_curves_as_arcs() {
    let things = "0 LINE 10 0 20 0 11 10 21 10 0 CIRCLE 10 0 20 0 40 5 0 ARC 10 0 20 0 40 5 50 0 51 90 \
                  0 LWPOLYLINE 10 0 20 0 42 1 10 9 20 0 0 LWPOLYLINE 10 0 20 0 10 9 20 3 0 TEXT 10 1 20 1 40 7 1 HALL";
    let read = drawn(&block("b", "10 0 20 0", things), "0 INSERT 2 b 10 0 20 0 41 2 42 3");
    let ends: Vec<_> = paths(&read).iter().map(|q| q.end()).collect();
    let want = [p(20.0, 30.0), p(10.0, 0.0), p(0.0, 15.0), p(18.0, 0.0), p(18.0, 9.0)];
    assert!(ends.iter().zip(want).all(|(a, b)| a.distance(b) < 1e-9) && ends.len() == 5, "{ends:?}");
    assert!(counted(&read.unread).is_empty());
    let changed = [
        ("ARC drawn as arcs that lie within 0.01 mm of it", 1),
        ("CIRCLE drawn as arcs that lie within 0.01 mm of it", 1),
        ("LWPOLYLINE drawn as arcs that lie within 0.01 mm of it", 1),
        ("TEXT stretched, set in plain letters", 1),
    ];
    assert_eq!(counted(&read.changed), changed);
    assert!((notes(&read)[0].0.em - 30.0).abs() < 1e-9, "as high as the copy is");
}

/// Rows and columns turn with the copy, and their spacing is not scaled.
#[test]
fn an_array_of_copies_turns_and_keeps_its_spacing() {
    let read = drawn(&block("b", "10 0 20 0", LINE), "0 INSERT 2 b 10 100 20 0 41 2 42 2 50 90 70 3 71 2 44 50 45 10");
    let starts: Vec<_> = paths(&read).iter().map(|q| q.start()).collect();
    let want = [(100.0, 0.0), (100.0, 50.0), (100.0, 100.0), (90.0, 0.0), (90.0, 50.0), (90.0, 100.0)];
    assert_eq!(starts, want.map(|(x, y)| p(x, y)));
    assert_eq!(paths(&read)[0].end(), p(100.0, 18.0));
}

#[test]
fn layer_0_and_by_block_are_the_copy_s_and_a_frozen_layer_hides_it_all() {
    let tables = "0 LTYPE 2 Hidden 49 6 49 -3 0 LTYPE 2 Centre 49 32 49 -6 49 6 49 -6 0 LTYPE 2 Dots 49 0 49 -3 \
                  0 LAYER 2 axes 70 0 62 7 6 Centre 0 LAYER 2 off 70 0 62 -7 0 LAYER 2 ice 70 1 62 7 0 LAYER 2 dots 70 0 62 7 6 Dots";
    let ends = "10 0 20 0 11 9 21 0";
    let things = format!("0 LINE 8 0 {ends} 0 LINE 8 0 6 BYBLOCK {ends} 0 LINE 8 dots {ends} 0 LINE 8 off {ends}");
    // In a copy inside a copy, layer 0 is the outer copy's.
    let blocks = block("b", "10 0 20 0", &things) + &block("c", "10 0 20 0", "0 INSERT 2 b 8 0 10 0 20 0");
    let read = |copy: &str| read(&file(tables, &blocks, &format!("0 INSERT {copy} 10 0 20 0")), None).unwrap();
    let dashes = |d: &Drawing| d.items.iter().map(|i| i.dash).collect::<Vec<_>>();

    let seen = read("2 b 8 axes 6 Hidden");
    assert_eq!(dashes(&seen), [Dash::DashDot, Dash::Dashed, Dash::Dotted]);
    assert_eq!(counted(&seen.unread), [("LINE on a hidden layer", 1)]);
    assert_eq!(dashes(&read("2 c 8 axes")), [Dash::DashDot, Dash::DashDot, Dash::Dotted]);
    // Off: what lies on layers of its own still shows. Frozen, or hidden itself: nothing does.
    let off = read("2 b 8 off");
    assert_eq!((dashes(&off), counted(&off.unread)), (vec![Dash::Dotted], vec![("LINE on a hidden layer", 3)]));
    for hidden in ["2 b 8 ice", "2 b 8 axes 60 1"] {
        let none = read(hidden);
        assert_eq!((none.items.len(), counted(&none.unread)), (0, vec![("INSERT on a hidden layer", 1)]));
    }
}

/// The words of a copy are its own attributes, in the model's coordinates; the block holds only the blanks for them.
#[test]
fn a_copy_s_attributes_are_its_words() {
    let blanks = "0 ATTDEF 10 0 20 0 40 7 1 room 2 NAME 70 0 0 ATTDEF 10 0 20 0 40 7 1 FIXED 2 KIND 70 2";
    let copy = "0 INSERT 2 tag 66 1 10 500 20 0 41 2 42 2 0 ATTRIB 10 0 20 0 40 7 1 HALL 2 NAME 70 0 72 1 74 3 11 520 21 30 \
                0 ATTRIB 10 0 20 0 40 7 1 SECRET 2 COST 70 1 0 SEQEND 0 LINE 10 0 20 0 11 9 21 0";
    let read = drawn(&block("tag", "10 0 20 0", blanks), copy);
    let notes = notes(&read);
    let texts: Vec<_> = notes.iter().map(|n| (n.0.text.as_str(), (n.0.em * 0.7).round())).collect();
    assert_eq!(texts, [("HALL", 7.0), ("FIXED", 14.0)]);
    let wide = ludwig_plane::letter::width("HALL", 7.0).unwrap();
    near(base(notes[0]), p(520.0 - wide / 2.0, 23.0));
    assert_eq!((paths(&read).len(), counted(&read.unread)), (1, vec![("ATTRIB that is hidden", 1)]));
}

/// In a mirrored copy a text fills the place its mirror image would, and reads the right way round.
#[test]
fn a_text_in_a_mirrored_copy_can_be_read() {
    let wide = ludwig_plane::letter::width("HALL", 7.0).unwrap();
    let text = |more: &str, copy: &str| {
        let things = format!("0 TEXT 10 10 20 2 40 7 1 HALL {more}");
        let read = drawn(&block("b", "10 0 20 0", &things), &format!("0 INSERT 2 b 10 0 20 0 {copy}"));
        let told = "TEXT written backwards or upside down, set straight";
        assert_eq!(counted(&read.changed), [(told, 1)]);
        let (note, place) = notes(&read)[0];
        (base((note, place)), place.apply(note.at + Vec2::new(1.0, 0.0)) - place.apply(note.at))
    };
    let (at, along) = text("", "41 -1 42 1");
    near(at, p(-10.0 - wide, 2.0));
    assert_eq!(along, Vec2::new(1.0, 0.0));
    // Set from its right end, it ends where the mirror image starts.
    near(text("72 2 11 10 21 2", "41 -1 42 1").0, p(-10.0, 2.0));
    // Upright in the block, it runs down in a copy mirrored left to right, from its upper end.
    let (at, along) = text("50 90", "41 -1 42 1");
    near(at, p(-10.0, 2.0 + wide));
    near(Point2::ORIGIN + along, p(0.0, -1.0));
}

#[test]
fn a_copy_that_cannot_be_drawn_is_counted() {
    let blocks = block("a", "10 0 20 0", &format!("{LINE} 0 INSERT 2 b 10 0 20 0"))
        + &block("b", "10 0 20 0", "0 INSERT 2 A 10 0 20 0")
        + &block("far", "70 4 10 0 20 0 1 other.dwg", "");
    let read = drawn(
        &blocks,
        "0 INSERT 2 a 10 0 20 0 0 INSERT 2 far 10 0 20 0 0 INSERT 2 none 10 0 20 0 0 INSERT 2 a 10 0 20 0 41 0 \
         0 INSERT 2 a 10 0 20 0 210 1 220 0 230 0",
    );
    assert_eq!(read.items.len(), 1);
    let want = [
        ("INSERT of a block in itself", 1),
        ("INSERT of another file", 1),
        ("INSERT that does not lie flat", 1),
        ("INSERT whose block is missing", 1),
        ("INSERT with a value missing", 1),
    ];
    assert_eq!(counted(&read.unread), want);
}

/// Ten copies in each of ten copies, and so on: a short file that names more than a drawing can hold; and a block that
/// holds nothing, in more rows than anyone counts.
#[test]
fn a_file_whose_blocks_multiply_without_end_is_refused() {
    let mut blocks = block("b0", "10 0 20 0", LINE);
    for n in 1..12 {
        blocks += &block(&format!("b{n}"), "10 0 20 0", &format!("0 INSERT 2 b{} 10 0 20 0 ", n - 1).repeat(10));
    }
    assert_eq!(read(&file("", &blocks, "0 INSERT 2 b11 10 0 20 0"), None), Err(Unread::TooMuch));
    let rows = "0 INSERT 2 b 10 0 20 0 70 2000000000 71 2000000000";
    assert_eq!(read(&file("", &block("b", "10 0 20 0", ""), rows), None), Err(Unread::TooMuch));
}

/// A plan drawn at its site's coordinates inside a block, its one copy at the origin.
#[test]
fn a_far_block_is_moved_near_the_origin() {
    let read = drawn(
        &block("site", "10 0 20 0", "0 LINE 10 476123000 20 4205500000 11 476126000 21 4205500000"),
        "0 INSERT 2 site 10 0 20 0",
    );
    assert_eq!(read.moved, Vec2::new(476_123_000.0, 4_205_500_000.0));
    assert_eq!((paths(&read)[0].start(), paths(&read)[0].end()), (p(0.0, 0.0), p(3000.0, 0.0)));
}

/// What a thing lies on and how it is drawn: its own look, its copy's or its layer's, and a weight that no one states is
/// asked for by the colour, as a plot table has it.
#[test]
fn layers_come_with_their_look_and_an_unstated_weight_is_asked_by_colour() {
    let tables = "0 LAYER 2 walls 70 0 62 1 370 50 0 LAYER 2 thin 70 4 62 3 370 -3 290 0 0 LAYER 2 empty 70 0 62 7";
    let ends = "10 0 20 0 11 9 21 0";
    let things = format!("0 LINE 8 0 370 -2 {ends} 0 LINE 8 thin 370 -2 {ends} 0 LINE 8 0 {ends}");
    let entities = format!(
        "0 LINE 8 walls {ends} 0 LINE 8 thin {ends} 0 LINE 8 walls 370 0 {ends} 0 LINE 8 walls 370 -3 {ends} \
         0 INSERT 2 b 8 walls 370 70 10 0 20 0 0 LINE 8 lost {ends}"
    );
    let text = file(tables, &block("b", "10 0 20 0", &things), &entities);
    let green = Some(Colour(0x00_ff00));
    let red = Some(Colour(0xff_0000));
    let answers = Answers { unit: Some("mm".into()), weights: vec![(green, 13), (None, 35)] };
    let read = asked(&text, &answers).unwrap();
    let layer = |name: &str, weight, colour, locked| LayerDef { weight, colour, locked, ..LayerDef::new(name.into()) };
    let layers = [layer("walls", 50, red, false), layer("thin", 13, green, true), layer("lost", 35, None, false)];
    assert_eq!(read.layers, layers, "only those that hold something");
    let laid = read.items[..4].iter().chain(&read.blocks[0].items).chain(&read.items[5..]);
    let got: Vec<_> = laid.map(|i| (i.layer, i.weight, i.colour)).collect();
    let copy = [(0, 70, red), (1, 70, green), (0, 50, red)];
    assert_eq!(got[..4], [(0, 50, red), (1, 13, green), (0, 5, red), (0, 25, red)]);
    assert_eq!((&got[4..7], got[7]), (&copy[..], (2, 35, None)));
    let ask = |colour, weight| Ask { colour, items: 1, weight };
    assert_eq!(read.asks, [ask(green, 13), ask(red, 25), ask(None, 35)]);
    assert_eq!(read.notes, ["never printed from the file: thin"]);
}

/// The format has one name in any case, and a thing with no layer's name lies on layer 0.
#[test]
fn a_layer_s_name_is_the_same_in_any_case() {
    let ends = "10 0 20 0 11 9 21 0";
    let entities = format!("0 LINE 8 Walls {ends} 0 LINE 8 WALLS {ends} 0 LINE 8 _ {ends} 0 LINE {ends}");
    let read = read(&file("0 LAYER 2 walls 70 0 62 1 370 50", "", &entities), None).unwrap();
    let names: Vec<_> = read.layers.iter().map(|l| (l.name.as_str(), l.weight)).collect();
    assert_eq!(names, [("Walls", 50), ("0", 25)]);
    assert_eq!(read.items.iter().map(|i| i.layer).collect::<Vec<_>>(), [0, 0, 1, 1]);
}
