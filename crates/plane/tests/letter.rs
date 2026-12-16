//! The lettering's glyph table (`docs/PLANE.md` 13.2): each glyph fills its box, strokes that do not meet keep a
//! line width apart, and the table is one golden on every target.

use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::hit::hits;
use ludwig_plane::letter::{self, Glyph, HEIGHT, LINE};

const GOLDEN: &str = include_str!("golden/letter.txt");

/// A centre line keeps half a line width inside the outline.
const IN: f64 = LINE / 2.0;

fn curves(g: &Glyph) -> Vec<Vec<Curve>> {
    g.paths().iter().map(|p| p.curves().to_vec()).collect()
}

#[test]
fn the_table_is_in_order_and_holds_what_dimensions_write() {
    let chars: Vec<char> = letter::table().iter().map(|g| g.ch).collect();
    assert!(chars.windows(2).all(|w| w[0] < w[1]), "one glyph each, in order: {chars:?}");
    for text in [
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "0123456789",
        "R2500",
        "Ø10\u{2009}000",
        "53.13°",
        "±0.5",
        "12′30″",
        "2×45°",
        "+1,5",
        "-3/4",
    ] {
        for c in text.chars() {
            assert_eq!(letter::glyph(c).map(|g| g.ch), Some(c), "{c:?} in {text:?}");
        }
    }
    assert!(letter::glyph('?').is_none() && letter::glyph(' ').is_none(), "nothing for what the table lacks");
}

#[test]
fn each_glyph_fills_its_width_and_stays_in_its_box() {
    for g in letter::table() {
        assert_eq!(g.advance(), g.width + 2.0 * LINE, "{:?}", g.ch);
        let all: Vec<Curve> = curves(g).concat();
        if g.ch == '\u{2009}' {
            assert!(all.is_empty() && g.width == 0.0, "the thin space is a gap");
            continue;
        }
        let (mut lo, mut hi) = (all[0].bbox().min, all[0].bbox().max);
        for c in &all {
            let b = c.bbox();
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(b.min.x), lo.y.min(b.min.y), hi.x.max(b.max.x), hi.y.max(b.max.y));
        }
        // The width is the outline's: the centre lines reach half a line width from either side.
        assert_eq!((lo.x, hi.x), (IN, g.width - IN), "{:?} width", g.ch);
        assert!(lo.y >= -3.0 + IN && hi.y <= HEIGHT - IN, "{:?} between the tail and the capital height", g.ch);
        if g.ch.is_ascii_alphanumeric() {
            assert_eq!((lo.y, hi.y), (IN, HEIGHT - IN), "{:?} stands a full height", g.ch);
        }
    }
}

/// The least distance from `a` to `b`, from 2001 points along `a` to their nearest on `b`.
fn apart(a: &Curve, b: &Curve) -> f64 {
    (0..=2000)
        .filter_map(|i| {
            let p = a.at(f64::from(i) / 2000.0);
            b.nearest(p).map(|(_, q)| p.distance(q))
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn strokes_that_do_not_meet_keep_a_line_width_between_their_outlines() {
    let tol = Tol::RESOLUTION;
    for g in letter::table() {
        let strokes = curves(g);
        // Each piece with its stroke and place: pieces next to each other in a stroke meet at their shared end.
        let pieces: Vec<(usize, usize, &Curve)> =
            strokes.iter().enumerate().flat_map(|(s, cs)| cs.iter().enumerate().map(move |(i, c)| (s, i, c))).collect();
        for (n, &(s, i, a)) in pieces.iter().enumerate() {
            for &(t, j, b) in &pieces[n + 1..] {
                let last = strokes[s].len() - 1;
                let closed = strokes[s][0].ends().map(|e| e.0) == strokes[s][last].ends().map(|e| e.1);
                let next = s == t && (j == i + 1 || (closed && i == 0 && j == last));
                if next || !hits(a, b, tol).is_empty() {
                    continue;
                }
                let gap = apart(a, b).min(apart(b, a));
                assert!(gap >= 2.0 * LINE - 1e-3, "{:?}: pieces {s}.{i} and {t}.{j} only {gap} apart", g.ch);
            }
        }
    }
}

#[test]
fn the_table_is_one_golden_on_every_target() {
    let text: String = letter::table()
        .iter()
        .map(|g| {
            format!(
                "{:?} {} {}\n{}",
                g.ch,
                g.width,
                g.advance(),
                curves(g).iter().map(|s| format!("  {s:?}\n")).collect::<String>()
            )
        })
        .collect();
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/letter.txt"), &text)
            .unwrap();
        return;
    }
    assert!(text == GOLDEN, "the glyph table drifted:\n got {text}\nwant {GOLDEN}");
}
