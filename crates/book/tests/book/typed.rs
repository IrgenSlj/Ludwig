//! Typed letters (PLAN A4): a cell to each character, a key askew the same way each time, and strikes that differ.

use ludwig_book::Point2;
use ludwig_book::model::{CAPITAL, NOTE_LINE, Note, Place};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::Pen;
use ludwig_book::typed::PITCH;
use std::collections::BTreeSet;

/// Set with capitals 10 high, so a cell is ten pitches wide.
const EM: f64 = 10.0 / CAPITAL;

fn typed(text: &str) -> (Note, Vec<Part>) {
    let note = Note::typed(text.into(), Point2::new(0.0, 0.0), EM);
    let parts = paint::note(&note, Pen::default(), &Place::IDENTITY);
    (note, parts)
}

/// The strokes of the type itself, whatever their strength: the second pass.
fn struck(parts: &[Part]) -> Vec<([Point2; 2], u32)> {
    let mut widths: Vec<f64> = parts.iter().filter_map(width).collect();
    widths.dedup();
    let of = |p: &Part| match &p.geom {
        Geom::Lines { segs, width } if *width == widths[1] => segs.iter().map(|s| (*s, p.colour.0 & 0xff)).collect(),
        _ => Vec::new(),
    };
    parts.iter().flat_map(of).collect()
}

fn width(p: &Part) -> Option<f64> {
    if let Geom::Lines { width, .. } = p.geom { Some(width) } else { None }
}

#[test]
fn every_character_has_a_cell_of_its_own() {
    let cell = PITCH * 10.0;
    assert_eq!(typed("iiii").0.extent, typed("WWWW").0.extent);
    for ch in ludwig_plane::letter::table().map(|l| l.ch).filter(|c| *c != ' ') {
        let (note, parts) = typed(&format!("  {ch}"));
        let left = note.text_at().x + 2.0 * cell;
        for (seg, _) in struck(&parts) {
            for p in seg {
                assert!(p.x > left - 0.12 * cell && p.x < left + 1.12 * cell, "{ch} at {} of {left}", p.x);
            }
        }
    }
}

#[test]
fn a_key_sits_askew_the_same_way_and_a_strike_differs() {
    let strokes = struck(&typed("l\nl\nl\nl\nl\nl\nl\nl\nl\nl\nl\nl").1);
    let line = EM * NOTE_LINE;
    let first = strokes[0].0[0];
    let on_a_line = |p: Point2| {
        let rows = (first.y - p.y) / line;
        (rows - (rows + 0.5).floor()).abs() < 1e-9 && (p.x - first.x).abs() < 1e-9
    };
    assert_eq!(strokes.iter().filter(|(s, _)| on_a_line(s[0])).count(), 12, "one key, one place in its cell");
    let strengths: BTreeSet<u32> = strokes.iter().map(|(_, a)| *a).collect();
    assert!(strengths.len() >= 3, "the ribbon and the hand are uneven: {strengths:?}");
}

#[test]
fn a_page_of_text_is_a_few_marks_and_the_same_each_time() {
    let page = ["The quick brown fox jumps over the lazy dog, 1234567890 times."; 50].join("\n");
    let (_, parts) = typed(&page);
    assert!(parts.len() <= 15, "{}", parts.len());
    assert_eq!(parts, typed(&page).1);
}

#[test]
fn a_character_with_no_type_leaves_the_text_in_the_hands_font() {
    let (_, parts) = typed("漢");
    assert!(parts.iter().any(|p| matches!(p.geom, Geom::Text { .. })));
}

#[test]
fn saying_something_else_keeps_it_typed() {
    let (note, _) = typed("Dear Sir");
    let again = note.saying("Dear all,\nno.".into(), Some(99.0));
    assert_eq!(again, Note::typed("Dear all,\nno.".into(), note.at, EM));
}
