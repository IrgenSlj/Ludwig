//! Paragraphs read in (D2h): one label to a line, each where the file has it.

use crate::common::p;
use crate::dxf_read::{base, counted, mm, notes};
use ludwig_book::dxf::read::Drawing;
use ludwig_book::{Point2, Vec2};
use ludwig_plane::letter;

/// Each line's words, its letters' height and where its base line starts.
fn lines(d: &Drawing) -> Vec<(String, f64, Point2)> {
    notes(d).into_iter().map(|n| (n.0.text.clone(), n.0.em * 0.7, base(n))).collect()
}

fn check(entity: &str, want: &[(&str, f64, Point2)]) -> Drawing {
    let read = mm(entity);
    let got = lines(&read);
    assert!(read.unread.iter().next().is_none(), "{entity}: {:?}", counted(&read.unread));
    let words: Vec<_> = got.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(words, want.iter().map(|w| w.0).collect::<Vec<_>>(), "{entity}");
    for (got, want) in got.iter().zip(want) {
        assert!((got.1 - want.1).abs() < 1e-9 && got.2.distance(want.2) < 1e-9, "{entity}: {got:?}, not {want:?}");
    }
    read
}

fn wide(text: &str) -> f64 {
    letter::width(text, 3.0).unwrap()
}

/// Three high, so five from a base line to the next. The point it names is one of nine of its box, by default the first.
#[test]
fn each_line_stands_where_the_file_has_it() {
    let (a, b) = (wide("HALL"), wide("DOOR 1"));
    let at = |x: f64, y: f64| p(100.0 + x, 50.0 + y);
    for (corner, middle, top) in [
        ("", 0.0, 0.0),
        ("71 2", 0.5, 0.0),
        ("71 3", 1.0, 0.0),
        ("71 4", 0.0, 6.5),
        ("71 5", 0.5, 6.5),
        ("71 9", 1.0, 13.0),
    ] {
        // A blank line keeps its place.
        let want = [("HALL", 3.0, at(-a * middle, top - 3.0)), ("DOOR 1", 3.0, at(-b * middle, top - 13.0))];
        check(&format!("0 MTEXT 10 100 20 50 40 3 {corner} 1 HALL\\P\\PDOOR_1"), &want);
    }
    check(
        "0 MTEXT 10 100 20 50 40 3 44 1.5 1 HALL\\PDOOR_1",
        &[("HALL", 3.0, at(0.0, -3.0)), ("DOOR 1", 3.0, at(0.0, -10.5))],
    );
}

/// By an angle or a direction, whichever is written last; and not by what newer files say again after their mark.
#[test]
fn a_paragraph_is_turned_by_the_last_word_on_it() {
    for turn in
        ["50 90", "11 0 21 2", "50 30 11 0 21 1", "11 1 21 0 50 90", "50 90 101 Embedded_Object 10 1 20 0 11 7 21 7"]
    {
        let read = check(
            &format!("0 MTEXT 10 100 20 50 40 3 1 HALL\\PDOOR {turn}"),
            &[("HALL", 3.0, p(103.0, 50.0)), ("DOOR", 3.0, p(108.0, 50.0))],
        );
        let place = notes(&read)[1].1;
        assert!((place.a.abs() < 1e-12) && place.b == 1.0, "{turn}");
    }
}

/// The plane turned over: the letters would run backwards, and fill the same place the right way round.
#[test]
fn a_mirrored_paragraph_fills_its_place_and_is_told() {
    let want = [("HALL", 3.0, p(100.0 - wide("HALL"), 47.0)), ("DOOR 1", 3.0, p(100.0 - wide("DOOR 1"), 42.0))];
    let read = check("0 MTEXT 10 100 20 50 40 3 230 -1 1 HALL\\PDOOR_1", &want);
    assert_eq!(counted(&read.changed), [("MTEXT written backwards or upside down, set straight", 1)]);
}

#[test]
fn its_codes_are_read_or_dropped() {
    for (said, want) in [
        ("{\\fArial|b0|i0;\\C1;\\W0.8;\\Q5;\\T1.1;\\A1;\\LOAK\\l}_\\Oa\\o\\Kb\\k", "OAK ab"),
        ("a\\\\b\\~c", "a\\b c"),
        ("%%c20_\\S+0.1^-0.2;_\\S1/2;_\\S3#4;_\\S^5;", "Ø20 +0.1/-0.2 1/2 3/4 5"),
        ("\\U+0394^Ix^M", "Δ x"),
        ("a\\Hb", "ab"),
        ("a\\zb\\", "a\\zb\\"),
        ("a}b{", "ab"),
    ] {
        let read = mm(&format!("0 MTEXT 10 0 20 0 40 3 1 {said}"));
        assert_eq!(lines(&read).iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), [want], "{said}");
        assert!(counted(&read.changed).is_empty(), "{said}");
    }
    check("0 MTEXT 10 0 20 0 40 3 1 \\{a\\}", &[("{a}", 3.0, p(0.0, -3.0))]);
    check("0 MTEXT 10 0 20 0 40 3 1 OAK^JASH", &[("OAK", 3.0, p(0.0, -3.0)), ("ASH", 3.0, p(0.0, -8.0))]);
    // A long one is cut into groups 3 anywhere, before its group 1.
    check(
        "0 MTEXT 10 0 20 0 40 3 3 HALL_ 3 AND\\ 1 PDOOR",
        &[("HALL AND", 3.0, p(0.0, -3.0)), ("DOOR", 3.0, p(0.0, -8.0))],
    );
    for (said, why) in [
        ("40 3 1 \\P_", "MTEXT that is empty"),
        ("40 0 1 a", "MTEXT with a value missing"),
        ("40 3 1 a 11 0 21 0", "MTEXT with a value missing"),
    ] {
        assert_eq!(counted(&mm(&format!("0 MTEXT 10 0 20 0 {said}")).unread), [(why, 1)]);
    }
    let long = "a".repeat(4001);
    assert_eq!(counted(&mm(&format!("0 MTEXT 10 0 20 0 40 3 1 {long}")).unread), [("MTEXT that is too long", 1)]);
}

/// A line is as high as its first letters; the space above it is its own.
#[test]
fn a_height_holds_to_the_end_of_its_braces() {
    let want = [("PLAN", 6.0, p(0.0, -6.0)), ("OAK", 3.0, p(0.0, -11.0)), ("ASH", 1.5, p(0.0, -13.5))];
    let read = check("0 MTEXT 10 0 20 0 40 3 1 {\\H2x;PLAN}\\POAK\\P\\H1.5;ASH", &want);
    assert!(counted(&read.changed).is_empty());
    let read = check("0 MTEXT 10 0 20 0 40 3 1 OAK_{\\H0.5x;ASH}", &[("OAK ASH", 3.0, p(0.0, -3.0))]);
    assert_eq!(counted(&read.changed), [("MTEXT with several heights in a line, set in the first", 1)]);
}

/// A column breaks a line between its words, by our letters' width; a line may keep to another side of it.
#[test]
fn a_column_breaks_its_lines_and_is_told() {
    let column = wide("OAK AND") + 0.1;
    let text = format!("0 MTEXT 10 0 20 0 40 3 41 {column}");
    let two = [("OAK AND", 3.0, p(0.0, -3.0)), ("ASH", 3.0, p(0.0, -8.0))];
    let read = check(&format!("{text} 1 OAK_AND_ASH"), &two);
    assert_eq!(counted(&read.changed), [("MTEXT broken into lines anew, by the width of our letters", 1)]);
    // The file's own height says that its one line fitted, though ours is wider.
    let read = check(&format!("{text} 43 3.1 1 OAK_AND_ASH"), &[("OAK AND ASH", 3.0, p(0.0, -3.0))]);
    assert!(counted(&read.changed).is_empty());
    check(&format!("{text} 43 8.1 1 OAK_AND_ASH"), &two);
    // A word wider than the column stays whole, and a line keeps its indent.
    check(&format!("{text} 1 __STAIRCASES_A"), &[("  STAIRCASES", 3.0, p(0.0, -3.0)), ("A", 3.0, p(0.0, -8.0))]);
    let end = column - wide("ASH");
    let sides = [("ASH", 3.0, p(end / 2.0, -3.0)), ("ASH", 3.0, p(end, -8.0)), ("ASH", 3.0, p(0.0, -13.0))];
    check(&format!("{text} 1 \\pxqc;ASH\\P\\pqr;ASH\\P\\pxql;ASH"), &sides);
    let from = |x: f64| p(x - column / 2.0, -3.0);
    check(&format!("{text} 71 2 1 \\pqr;ASH"), &[("ASH", 3.0, from(end))]);
}

/// In a file drawn in metres a paragraph is as high as the metres say, its column too.
#[test]
fn a_paragraph_is_read_at_true_size() {
    let read = crate::dxf_read::in_unit(6, "0 MTEXT 10 1 20 2 40 0.003 41 0.02 1 OAK_AND_ASH");
    let want = [("OAK AND", p(1000.0, 1997.0)), ("ASH", p(1000.0, 1992.0))];
    for (got, want) in lines(&read).iter().zip(want) {
        assert!(got.0 == want.0 && got.2.distance(want.1) < 1e-9 && (got.1 - 3.0).abs() < 1e-9, "{got:?}");
    }
    assert_eq!((read.items.len(), Vec2::ZERO), (2, read.moved));
    // Two lines high, as the file says in metres too: it broke the line itself.
    let read = crate::dxf_read::in_unit(6, "0 MTEXT 10 1 20 2 40 0.003 41 0.02 43 0.008 1 OAK_AND_ASH");
    assert_eq!(read.items.len(), 2);
}
