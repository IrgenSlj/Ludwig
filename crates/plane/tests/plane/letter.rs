//! The lettering (`docs/PLANE.md` 13.2, 13.3): each glyph fills its box, strokes that do not meet keep a line width
//! apart, and the table is one golden on every target; a line set is as wide as its glyphs, stands on its anchor,
//! turns a quarter exactly and sets 8.5 km out as at home.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::hit::hits;
use ludwig_plane::letter::{self, Anchor, HEIGHT, LINE, Letter, Set, Unset, set};
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;

const GOLDEN: &str = include_str!("../golden/letter.txt");

/// A centre line keeps half a line width inside the outline.
const IN: f64 = LINE / 2.0;

fn curves(g: &Letter) -> Vec<Vec<Curve>> {
    g.paths().iter().map(|p| p.curves().to_vec()).collect()
}

#[test]
fn the_table_is_in_order_and_holds_what_dimensions_and_labels_write() {
    let chars: Vec<char> = letter::table().map(|g| g.ch).collect();
    let twice: Vec<_> = chars.iter().enumerate().filter(|(i, c)| chars[..*i].contains(c)).collect();
    assert!(twice.is_empty(), "each character is drawn one way: {twice:?}");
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
        "abcdefghijklmnopqrstuvwxyz",
        "Living room (24.5 m²): 60 % glass & oak; \"as built\"?",
        "Door #3 = 2.1 m³, don't scale!",
        "Grundriß Außenwände Öl größer ÄÖÜ äöüß ẞ „Küche“ – 1. OG",
        "Façade à l’œil : « élévation », forêt, naïve, Où ÀÂÇÉÈÊËÎÏÔŒÙÛÜŸÆ àâçéèêëîïôœùûüÿæ",
        "Città, perché, più, così, però ÀÈÉÌÒÙ íóú 1º 2ª",
        "Baño ¿qué? ¡Señal! ÁÉÍÑÓÚÜ áéíñóúü 25 €…",
        "Κάτοψη ισογείου, όψη Α, τομή Β-Β· ΆΈΉΊΌΎΏ ΪΫ άέήίόύώ ϊϋ ΐΰ",
        "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ αβγδεζηθικλμνξοπρσςτυφχψω",
        "info@studio.example [A] <B> C:\\plans\\a_b* ~5 $ | — “x” ‘y’",
    ] {
        for c in text.chars() {
            assert_eq!(letter::glyph(c).map(|g| g.ch), Some(c), "{c:?} in {text:?}");
        }
    }
    assert!(letter::glyph('ж').is_none() && letter::glyph('\n').is_none(), "nothing for what the table lacks");
}

/// How low and how high the letters beyond the plain ones stand: a mark has the 4 above a small letter or a capital.
const STAND: [(&str, f64, f64); 12] = [
    ("ÆŒẞßΓΔΘΛΞΠΣΦΨΩΆΈΉΊΌΎΏΑΒΕΖΗΙΚΜΝΟΡΤΥΧ", 0.0, 10.0),
    ("ÀÈÌÒÙÁÉÍÓÚÂÊÎÔÛÑ", 0.0, 14.0),
    ("ÄËÏÖÜŸΪΫ", 0.0, 13.0),
    ("Ç", -3.0, 10.0),
    ("æœıαεικνοπστυω", 0.0, 7.0),
    ("àèìòùáéíóúâêîôûñάέίόύώΐΰ", 0.0, 11.0),
    ("äëïöüϊϋ", 0.0, 10.0),
    ("ÿ", -3.0, 10.0),
    ("çγημρςχψµ", -3.0, 7.0),
    ("ή", -3.0, 11.0),
    ("βζξφ", -3.0, 10.0),
    ("δθλ", 0.0, 10.0),
];

#[test]
fn each_glyph_fills_its_width_and_stays_in_its_box() {
    for g in letter::table().collect::<Vec<_>>() {
        assert_eq!(g.advance(), g.width + 2.0 * LINE, "{:?}", g.ch);
        let all: Vec<Curve> = curves(&g).concat();
        if let Some(gap) =
            [('\u{2009}', 0.0), ('\u{202f}', 0.0), (' ', 2.0), ('\u{a0}', 2.0)].iter().find(|(c, _)| *c == g.ch)
        {
            assert!(all.is_empty() && g.width == gap.1, "{:?} is a gap", g.ch);
            continue;
        }
        let (mut lo, mut hi) = (all[0].bbox().min, all[0].bbox().max);
        for c in &all {
            let b = c.bbox();
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(b.min.x), lo.y.min(b.min.y), hi.x.max(b.max.x), hi.y.max(b.max.y));
        }
        // The width is the outline's: the centre lines reach half a line width from either side.
        assert_eq!((lo.x, hi.x), (IN, g.width - IN), "{:?} width", g.ch);
        assert!(lo.y >= -3.0 + IN && hi.y <= HEIGHT + 4.0 - IN, "{:?} between the tail and a capital's mark", g.ch);
        // A small letter is 7 high; some rise to a capital's height, some hang 3 below the base.
        let (low, high) = match g.ch {
            'g' | 'p' | 'q' | 'y' => (-3.0, 7.0),
            'j' => (-3.0, HEIGHT),
            'b' | 'd' | 'f' | 'h' | 'i' | 'k' | 'l' | 't' => (0.0, HEIGHT),
            'a'..='z' => (0.0, 7.0),
            'A'..='Z' | '0'..='9' => (0.0, HEIGHT),
            c => match STAND.iter().find(|s| s.0.contains(c)) {
                Some(&(_, low, high)) => (low, high),
                None => continue,
            },
        };
        assert_eq!((lo.y, hi.y), (low + IN, high - IN), "{:?} stands its height", g.ch);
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

/// Whether a third piece joins `a` and `b` where they come near: it meets both, less than the gap itself apart, as
/// the short side of a small letter's bowl joins its two arcs.
fn joined(a: &Curve, b: &Curve, pieces: &[(usize, usize, &Curve)]) -> bool {
    let meets = |x: &Curve, c: &Curve| -> Vec<Point2> {
        hits(x, c, Tol::RESOLUTION).iter().map(|h| x.at(h.t1())).collect::<Vec<_>>()
    };
    pieces.iter().filter(|(_, _, c)| !std::ptr::eq(*c, a) && !std::ptr::eq(*c, b)).any(|(_, _, c)| {
        let (on_a, on_b) = (meets(a, c), meets(b, c));
        on_a.iter().any(|p| on_b.iter().any(|q| p.distance(*q) < 2.0 * LINE))
    })
}

#[test]
fn strokes_that_do_not_meet_keep_a_line_width_between_their_outlines() {
    let (tol, mut near) = (Tol::RESOLUTION, Vec::new());
    for g in letter::table().collect::<Vec<_>>() {
        let strokes = curves(&g);
        // Each piece with its stroke and place: pieces next to each other in a stroke meet at their shared end.
        let pieces: Vec<(usize, usize, &Curve)> =
            strokes.iter().enumerate().flat_map(|(s, cs)| cs.iter().enumerate().map(move |(i, c)| (s, i, c))).collect();
        for (n, &(s, i, a)) in pieces.iter().enumerate() {
            for &(t, j, b) in &pieces[n + 1..] {
                let last = strokes[s].len() - 1;
                let closed = strokes[s][0].ends().map(|e| e.0) == strokes[s][last].ends().map(|e| e.1);
                let next = s == t && (j == i + 1 || (closed && i == 0 && j == last));
                if next || !hits(a, b, tol).is_empty() || joined(a, b, &pieces) {
                    continue;
                }
                let gap = apart(a, b).min(apart(b, a));
                if gap < 2.0 * LINE - 1e-3 {
                    near.push(format!("{:?}: pieces {s}.{i} and {t}.{j} only {gap} apart", g.ch));
                }
            }
        }
    }
    assert!(near.is_empty(), "{near:#?}");
}

#[test]
fn the_table_is_one_golden_on_every_target() {
    let text: String = letter::table()
        .map(|g| {
            format!(
                "{:?} {} {}\n{}",
                g.ch,
                g.width,
                g.advance(),
                curves(&g).iter().map(|s| format!("  {s:?}\n")).collect::<String>()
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

const NUMBER: &str = "Ø10\u{2009}000";

#[test]
fn a_line_is_as_wide_as_its_glyphs_and_their_spacing() {
    // R2500: R, 2, 5, 0, 0 are 6, 6, 5.5, 6, 6 wide, with four spacings of 2 between them.
    assert_eq!(letter::width("R2500", HEIGHT), Ok(37.5));
    // Ø 7, 1 4, 0 6 four times, the thin space 0, and six spacings: the thin space doubles one gap.
    assert_eq!(letter::width(NUMBER, HEIGHT), Ok(47.0));
    assert_eq!(letter::width("W", 5.0), Ok(4.5));
    assert_eq!(letter::width("", 3.5), Ok(0.0));
    assert!((letter::width("R2500", 3.5).unwrap() - 37.5 * 0.35).abs() < 1e-12);
    // Words stand 6 apart, six tenths of the height: the space and a spacing on either side of it.
    assert_eq!(letter::width("m m", HEIGHT), Ok(9.0 + 6.0 + 9.0));
    assert_eq!(letter::width("1ж я", 3.5), Err(Unset::Char('ж')), "names the first it lacks");
    assert_eq!(
        set(NUMBER, 3.5, Point2::ORIGIN, Dir2::X, Anchor::Start).unwrap().width,
        letter::width(NUMBER, 3.5).unwrap()
    );
}

/// The set's centre lines along and across its direction, from the point it was set from.
fn reach(s: &Set, at: Point2, along: Dir2) -> [f64; 4] {
    let up = Dir2::new(Vec2::new(-along.y(), along.x())).unwrap();
    let mut r = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for c in s.paths.iter().flat_map(|p| p.curves()) {
        for i in 0..=64 {
            let v = c.at(f64::from(i) / 64.0) - at;
            let (u, w) = (v.dot(along * 1.0), v.dot(up * 1.0));
            r = [r[0].min(u), r[1].max(u), r[2].min(w), r[3].max(w)];
        }
    }
    r
}

#[test]
fn the_anchor_puts_the_start_centre_or_end_on_the_point() {
    let (h, at) = (5.0, Point2::new(-40.0, 12.5));
    let (w, d) = (letter::width("R2500", h).unwrap(), h / HEIGHT);
    for (anchor, from) in [(Anchor::Start, 0.0), (Anchor::Centre, w / 2.0), (Anchor::End, w)] {
        let r = reach(&set("R2500", h, at, Dir2::X, anchor).unwrap(), at, Dir2::X);
        let want = [d / 2.0 - from, w - d / 2.0 - from, d / 2.0, h - d / 2.0];
        assert!(r.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{anchor:?}: {r:?} against {want:?}");
    }
}

#[test]
fn a_quarter_turn_is_exact() {
    let flat = set(NUMBER, 3.5, Point2::ORIGIN, Dir2::X, Anchor::Centre).unwrap();
    let up = set(NUMBER, 3.5, Point2::ORIGIN, Dir2::Y, Anchor::Centre).unwrap();
    let turn = Motion::turned(Point2::ORIGIN, Dir2::Y);
    let turned: Vec<Path> = flat.paths.iter().map(|p| turn.path(p, Tol::RESOLUTION).unwrap()).collect();
    assert_eq!(up.paths, turned);
}

#[test]
fn far_out_it_sets_as_at_home() {
    let along = Dir2::new(Vec2::new(3.0, 4.0)).unwrap();
    let (home, away) = (Point2::ORIGIN, Point2::new(8.5e6, -8.5e6));
    let near = set(NUMBER, 2.5, home, along, Anchor::End).unwrap();
    let far = set(NUMBER, 2.5, away, along, Anchor::End).unwrap();
    let points = |s: &Set, at: Point2| -> Vec<Vec2> {
        s.paths
            .iter()
            .flat_map(|p| p.curves())
            .flat_map(|c| (0..=4).map(move |i| c.at(f64::from(i) / 4.0) - at))
            .collect()
    };
    let gap = points(&near, home).iter().zip(points(&far, away)).map(|(a, b)| (*a - b).length()).fold(0.0, f64::max);
    assert!(gap < 1e-8, "{gap} mm apart");
}

#[test]
fn what_cannot_be_set_is_refused_and_named() {
    let at = Point2::ORIGIN;
    for h in [0.0, -3.5, f64::NAN, f64::INFINITY] {
        assert_eq!(set("12", h, at, Dir2::X, Anchor::Start), Err(Unset::Height), "{h}");
    }
    assert_eq!(set("12ж", 3.5, at, Dir2::X, Anchor::Start), Err(Unset::Char('ж')));
    assert_eq!(
        set(".", 1e-6, at, Dir2::X, Anchor::Start),
        Err(Unset::Stroke(Refusal::Degenerate)),
        "the dot under the tolerance"
    );
    assert_eq!(set("1", 3.5, Point2::new(1e7, 0.0), Dir2::X, Anchor::Start), Err(Unset::Stroke(Refusal::OutOfSpace)));
}
