//! Line items, fills and trace sheet style: validation, hit tests, the hatch's geometry and its bits.

use ludwig_sketchbook::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_sketchbook::hatch::{Mark, PX_PER_MM, Pattern, area, contains, marks};
use ludwig_sketchbook::hit::{Shape, point_segment};
use ludwig_sketchbook::model::{
    Anchor, Body, Book, DEFAULT_VEIL, Edge, Fill, Hatch, ItemId, Line, Medium, Pen, Rect, SheetId, SheetKind, Size,
};
use ludwig_sketchbook::{Point2, Vec2};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

fn sheet() -> SheetId {
    SheetId("t".into())
}

fn book() -> (Book, History) {
    let mut b = Book::new("Frame detail");
    let mut h = History::default();
    let add = Edit::AddSheet {
        id: sheet(),
        name: "Trace 1".into(),
        kind: SheetKind::Trace,
        anchor: Anchor::View {
            view: "plan-1".into(),
            frame: ludwig_sketchbook::frame::Frame::plan(Default::default()),
        },
    };
    commit(&mut b, &mut h, vec![add], st(1)).unwrap();
    (b, h)
}

fn add(id: &str, size: Size, body: Body) -> Edit {
    Edit::Add {
        sheet: sheet(),
        id: ItemId(id.into()),
        pen: Pen { medium: Medium::TechnicalPen, size, ..Pen::default() },
        body,
    }
}

fn pts(p: &[[f64; 2]]) -> Vec<Point2> {
    p.iter().map(|&[x, y]| Point2::new(x, y)).collect()
}

/// An L-shaped room with a column in it; one hatch millimetre is `mm` sheet units.
fn room(pattern: Pattern, mm: f64) -> Hatch {
    Hatch {
        fill: Fill::Pattern(pattern),
        spans: Vec::new(),
        boundary: pts(&[[0.0, 0.0], [400.0, 0.0], [400.0, 180.0], [250.0, 180.0], [250.0, 300.0], [0.0, 300.0]]),
        holes: vec![pts(&[[100.0, 100.0], [130.0, 100.0], [130.0, 130.0], [100.0, 130.0]])],
        scale: mm / PX_PER_MM,
    }
}

fn dashes(marks: &[Mark]) -> Vec<(Point2, Point2)> {
    marks.iter().filter_map(|m| if let Mark::Dash(a, b) = m { Some((*a, *b)) } else { None }).collect()
}

fn on_boundary(f: &Hatch, p: Point2) -> bool {
    std::iter::once(&f.boundary)
        .chain(&f.holes)
        .any(|r| (0..r.len()).any(|i| point_segment(p, r[i], r[(i + 1) % r.len()]) < 1e-9))
}

#[test]
fn hatch_covers_the_area_and_ends_on_the_boundary() {
    for pattern in [Pattern::Lines45, Pattern::Lines0, Pattern::Cross, Pattern::Grid] {
        let f = room(pattern, 1.0);
        let fams = pattern.families();
        let marks = dashes(&marks(&f, Size::MEDIUM));
        let length: f64 = marks.iter().map(|(a, b)| a.distance(*b)).sum();
        // Each family's lines, times its pitch, sweep the area once.
        let swept: f64 = fams.iter().map(|fam| fam.pitch).sum::<f64>() / fams.len() as f64 * length;
        let expected = area(&f) * fams.len() as f64;
        assert!((swept - expected).abs() / expected < 0.01, "{pattern:?}: {swept} vs {expected}");
        for (a, b) in marks {
            assert!(on_boundary(&f, a) && on_boundary(&f, b), "{pattern:?} {a:?} {b:?}");
            assert!(contains(&f, a.lerp(b, 0.5)), "{pattern:?} midpoint outside");
        }
    }
}

#[test]
fn hatch_scales_exactly_and_neighbours_line_up() {
    let f = room(Pattern::Cross, 1.0);
    let mut g = f.clone();
    for p in g.boundary.iter_mut().chain(g.holes.iter_mut().flatten()) {
        *p = Point2::ORIGIN + p.to_vec() * 2.0;
    }
    g.scale *= 2.0;
    let twice: Vec<_> = dashes(&marks(&f, Size::BOLD))
        .iter()
        .map(|(a, b)| (Point2::ORIGIN + a.to_vec() * 2.0, Point2::ORIGIN + b.to_vec() * 2.0))
        .collect();
    assert_eq!(dashes(&marks(&g, Size::BOLD)), twice);

    // Two rooms side by side: every line of either lies on the same grid of offsets.
    let left = room(Pattern::Lines45, 1.0);
    let mut right = left.clone();
    for p in right.boundary.iter_mut().chain(right.holes.iter_mut().flatten()) {
        *p = *p + Vec2::new(400.0, 37.0);
    }
    let n = Pattern::Lines45.families()[0].dir().unwrap().perp();
    for (a, _) in dashes(&marks(&left, Size::MEDIUM)).into_iter().chain(dashes(&marks(&right, Size::MEDIUM))) {
        let k = a.to_vec().dot(n.vec()) / 2.0;
        assert!((k - k.round()).abs() < 1e-9, "line off the grid: {k}");
    }
}

#[test]
fn dashes_and_dots_follow_the_pattern() {
    let f = room(Pattern::Dash45, 1.0);
    for (a, b) in dashes(&marks(&f, Size::MEDIUM)) {
        assert!(a.distance(b) <= 2.0 + 1e-9);
        assert!(contains(&f, a.lerp(b, 0.5)), "{a:?} {b:?} {}", a.distance(b));
    }
    let f = room(Pattern::Dots, 1.0);
    let dots: Vec<Point2> =
        marks(&f, Size::MEDIUM).into_iter().filter_map(|m| if let Mark::Dot(p) = m { Some(p) } else { None }).collect();
    assert!(dots.iter().all(|p| contains(&f, *p)));
    let per = area(&f) / (1.5 * 1.5);
    assert!((dots.len() as f64 - per).abs() / per < 0.02, "{} dots for {per}", dots.len());
    assert!(marks(&room(Pattern::Solid, 1.0), Size::MEDIUM).is_empty());
}

#[test]
fn lines_and_fills_are_checked_and_hit() {
    let (mut b, mut h) = book();
    let open = Line { vertices: pts(&[[0.0, 0.0], [200.0, 0.0]]), closed: false, scale: 1.0 };
    let tri = Line { vertices: pts(&[[0.0, 0.0], [200.0, 0.0]]), closed: true, scale: 1.0 };
    commit(&mut b, &mut h, vec![add("l", Size::MEDIUM, Body::Line(open))], st(2)).unwrap();
    assert!(matches!(
        commit(&mut b, &mut h, vec![add("x", Size::MEDIUM, Body::Line(tri))], st(3)),
        Err(EditError::Invalid(_))
    ));
    // Fills: no area, and a hatch too fine for its size, are refused.
    let flat = Hatch { boundary: pts(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]), ..room(Pattern::Solid, 1.0) };
    assert!(commit(&mut b, &mut h, vec![add("x", Size::MEDIUM, Body::Hatch(flat))], st(4)).is_err());
    assert!(
        commit(&mut b, &mut h, vec![add("x", Size::FINE, Body::Hatch(room(Pattern::Lines0, 0.001)))], st(5)).is_err()
    );
    commit(&mut b, &mut h, vec![add("f", Size::MEDIUM, Body::Hatch(room(Pattern::Lines45, 1.0)))], st(6)).unwrap();
    // Dots half a millimetre apart: few lines, but more marks than MAX_MARKS, so refused, and painted as the outline.
    let (dots, coarse) = (room(Pattern::Dots, 0.5), room(Pattern::Dots, 1.0));
    assert!(commit(&mut b, &mut h, vec![add("x", Size::MEDIUM, Body::Hatch(dots.clone()))], st(7)).is_err());
    assert!(marks(&dots, Size::MEDIUM).is_empty());
    assert!(marks(&coarse, Size::MEDIUM).len() > 20_000);

    let s = b.sheet(&sheet()).unwrap();
    let shape = |id: &str| Shape::of(s.item(&ItemId(id.into())).unwrap());
    // The line is hit midway between its two vertices; the fill inside its outer ring, not in the column.
    assert!(shape("l").erased_by(Point2::new(100.0, -1.0), Point2::new(100.0, 1.0), 0.0));
    let f = shape("f");
    assert!(f.erased_by(Point2::new(50.0, 50.0), Point2::new(51.0, 50.0), 0.0));
    assert!(!f.erased_by(Point2::new(110.0, 110.0), Point2::new(111.0, 111.0), 0.5));
    assert!(!f.erased_by(Point2::new(500.0, 50.0), Point2::new(501.0, 50.0), 0.5));
    // The round trip keeps both.
    assert_eq!(Book::from_json(&b.to_json()).unwrap(), b);
}

#[test]
fn trace_sheet_style_is_an_edit() {
    let (mut b, mut h) = book();
    let style = |veil, rect| Edit::StyleSheet { sheet: sheet(), paper: None, veil, edge: Edge::Torn, rect };
    let r = Some(Rect { min: Point2::new(-50.0, -50.0), max: Point2::new(1250.0, 870.0) });
    assert!(commit(&mut b, &mut h, vec![style(0.95, r)], st(2)).is_err());
    assert!(
        commit(
            &mut b,
            &mut h,
            vec![style(0.6, Some(Rect { min: Point2::new(5.0, 0.0), max: Point2::new(5.0, 9.0) }))],
            st(3)
        )
        .is_err()
    );
    commit(&mut b, &mut h, vec![style(0.7, r)], st(4)).unwrap();
    let text = b.to_json();
    assert!(text.contains(r#""veil":0.7,"edge":"torn","rect":[-50.0,-50.0,1250.0,870.0]"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), b);
    undo(&mut b, &mut h, st(5));
    let head = &b.sheet(&sheet()).unwrap().head;
    assert_eq!((head.veil, head.edge, head.rect), (DEFAULT_VEIL, Edge::Cut, None));
    // Defaults are not written, so books from before the style still read the same.
    assert!(!b.to_json().contains("veil"));
}

/// Bits of a fixed hatch: identical on every target (run on wasm too).
#[test]
fn hatch_is_deterministic() {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for pattern in Pattern::ALL {
        for m in marks(&room(pattern, 3.7), Size::FINE) {
            let ps = match m {
                Mark::Dash(a, b) => vec![a, b],
                Mark::Dot(p) => vec![p],
            };
            for p in ps {
                for b in [p.x.to_bits(), p.y.to_bits()] {
                    h = (h ^ b).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
    }
    assert_eq!(h, HATCH_BITS, "hatch bits changed: {h:#x}");
}

const HATCH_BITS: u64 = 0x9acc_bc27_9375_d979;
