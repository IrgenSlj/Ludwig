//! Section fills and arc edges: exact area and inside test, dashes ending on arcs, the file, the checks.

use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::hatch::{Mark, Pattern, area, contains, drawn, fault, marks};
use ludwig_book::model::{Anchor, Body, Book, Fill, Hatch, ItemId, Pen, Section, SheetId, SheetKind, Size, Span};
use ludwig_book::{Point2, Vec2};
use ludwig_material::pattern::Family;

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

const R: f64 = 40.0;

fn arc(ccw: bool) -> Span {
    Span::Arc { center: Point2::ORIGIN, ccw }
}

fn section(families: Vec<Family>, unit: f64) -> Fill {
    Fill::Section(Section { material: "LW-CONCRETE".into(), families, unit })
}

/// A disc of radius `R` in two half arcs, with a square hole when `hole`.
fn disc(fill: Fill, hole: bool) -> Hatch {
    let p = Point2::new;
    let mut f = Hatch {
        fill,
        boundary: vec![p(R, 0.0), p(-R, 0.0)],
        holes: Vec::new(),
        spans: vec![vec![arc(true), arc(true)]],
        scale: 0.5,
    };
    if hole {
        f.holes.push(vec![p(-5.0, -5.0), p(5.0, -5.0), p(5.0, 5.0), p(-5.0, 5.0)]);
        f.spans.push(vec![Span::Line; 4]);
    }
    f
}

fn ends(ms: &[Mark]) -> Vec<Point2> {
    ms.iter().flat_map(|m| if let Mark::Dash(a, b) = m { vec![*a, *b] } else { vec![] }).collect()
}

#[test]
fn a_disc_of_two_arcs_has_its_exact_area_and_inside() {
    let f = disc(Fill::Pattern(Pattern::Lines0), true);
    let exact = std::f64::consts::PI * R * R - 100.0;
    assert!((area(&f) - exact).abs() < 1e-9 * exact, "{} against {exact}", area(&f));
    // Just inside the arc, far outside the two-point chord; in the hole is out.
    assert!(contains(&f, Point2::new(0.0, R - 0.01)));
    assert!(!contains(&f, Point2::new(0.0, R + 0.01)));
    assert!(!contains(&f, Point2::new(1.0, 1.0)));
    assert_eq!(fault(&f, Size::MEDIUM), None);
}

#[test]
fn dashes_end_on_the_arc_or_the_hole() {
    let fam = Family { dashes: vec![3.0, -1.0], ..Family::line(30.0, 1.5) };
    for fill in [Fill::Pattern(Pattern::Lines45), section(vec![fam, Family::line(120.0, 2.0)], 2.0)] {
        let f = disc(fill, true);
        let ms = marks(&f, Size::MEDIUM);
        assert!(ms.len() > 20, "{} marks", ms.len());
        for p in ends(&ms) {
            let on_arc = (p.to_vec().length() - R).abs() < 1e-9;
            let in_hole_edge = p.x.abs().max(p.y.abs()) <= 5.0 + 1e-9;
            assert!(on_arc || in_hole_edge || contains(&f, p), "{p:?} is outside");
            assert!(p.to_vec().length() <= R + 1e-9, "{p:?} past the arc");
        }
        // Some dash ends lie exactly on the circle, not on a chord inside it.
        assert!(ends(&ms).iter().any(|p| (p.to_vec().length() - R).abs() < 1e-9 && p.y.abs() > 1.0));
    }
}

#[test]
fn drawn_arcs_stay_within_the_tolerance() {
    let f = disc(Fill::Pattern(Pattern::Solid), false);
    let rings = drawn(&f, 0.05);
    assert!(rings[0].len() > 40 && rings[0].len() <= 2 * 360, "{} points", rings[0].len());
    for w in rings[0].windows(2) {
        let mid = Point2::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0);
        assert!(R - mid.to_vec().length() <= 0.05 + 1e-9);
    }
}

#[test]
fn a_section_is_kept_refilled_and_reopened() {
    let mut b = Book::new("Section");
    let mut h = History::default();
    let sheet = SheetId("s".into());
    let add_sheet = Edit::AddSheet {
        id: sheet.clone(),
        name: "Sheet".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::Page { scale: None },
    };
    commit(&mut b, &mut h, vec![add_sheet], st(1)).unwrap();
    let id = ItemId("f".into());
    let add = |f: Hatch| Edit::Add {
        sheet: sheet.clone(),
        id: id.clone(),
        pen: Pen::default(),
        layer: None,
        body: Body::Hatch(f),
    };
    let fam = Family {
        origin: Vec2::new(0.5, 0.0),
        shift: 0.25,
        dashes: vec![2.0, -0.5, 0.0, -0.5],
        ..Family::line(45.0, 1.0)
    };
    commit(&mut b, &mut h, vec![add(disc(section(vec![fam], 1.25), true))], st(2)).unwrap();
    let text = b.to_json();
    assert!(text.contains(r#""section":{"material":"LW-CONCRETE","families":[{"angle":45.0"#), "{text}");
    assert!(text.contains(r#""spans":[[{"center":[0.0,0.0],"ccw":true},"#), "{text}");
    assert!(text.contains(r#"[null,null,null,null]"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), b);

    // A refill is one edit, undone back to the section.
    let refill = Edit::Refill { sheet: sheet.clone(), id: id.clone(), fill: Fill::Pattern(Pattern::Cross) };
    commit(&mut b, &mut h, vec![refill], st(3)).unwrap();
    let fill = |b: &Book| match &b.sheet(&sheet).unwrap().item(&id).unwrap().body {
        Body::Hatch(f) => f.fill.clone(),
        _ => panic!("a hatch"),
    };
    assert_eq!(fill(&b), Fill::Pattern(Pattern::Cross));
    // A refill to a section that could not be laid is refused, as an add would be.
    let bad =
        Edit::Refill { sheet: sheet.clone(), id: id.clone(), fill: section(vec![Family::line(f64::NAN, 1.0)], 1.0) };
    assert!(matches!(commit(&mut b, &mut h, vec![bad], st(4)), Err(EditError::Invalid(_))));
    undo(&mut b, &mut h, st(5));
    assert!(matches!(fill(&b), Fill::Section(_)));
}

#[test]
fn bad_sections_and_spans_are_refused() {
    let ok = disc(section(vec![Family::line(45.0, 1.0)], 1.0), false);
    assert_eq!(fault(&ok, Size::MEDIUM), None);
    let with = |fill: Fill| Hatch { fill, ..ok.clone() };
    let bad = [
        with(section(vec![Family::line(45.0, 1.0)], 0.0)),
        with(section(vec![Family::line(45.0, 1.0)], f64::NAN)),
        with(section(vec![Family::line(f64::NAN, 1.0)], 1.0)),
        with(section(vec![Family::line(45.0, 0.0)], 1.0)),
        with(section(vec![Family { dashes: vec![0.0], ..Family::line(45.0, 1.0) }], 1.0)),
        // Too fine: a hundred thousand lines across, or along.
        with(section(vec![Family::line(45.0, 1e-3)], 1e-3)),
        with(section(vec![Family { dashes: vec![1e-6, -1e-6], ..Family::line(45.0, 1.0) }], 1.0)),
        Hatch { spans: vec![vec![arc(true)]], ..ok.clone() },
        Hatch { spans: vec![vec![arc(true), arc(true)], vec![]], ..ok.clone() },
        // An arc whose ends are not on one circle about its center.
        Hatch { boundary: vec![Point2::new(R, 0.0), Point2::new(-2.0 * R, 0.0)], ..ok.clone() },
    ];
    for (i, f) in bad.iter().enumerate() {
        assert!(fault(f, Size::MEDIUM).is_some(), "case {i} was kept");
    }
    // The edit refuses them too.
    let mut b = Book::new("Bad");
    let mut h = History::default();
    let sheet = SheetId("s".into());
    let add_sheet = Edit::AddSheet {
        id: sheet.clone(),
        name: "Sheet".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::Page { scale: None },
    };
    commit(&mut b, &mut h, vec![add_sheet], st(1)).unwrap();
    let add = Edit::Add {
        sheet,
        id: ItemId("f".into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Hatch(bad[0].clone()),
    };
    assert!(matches!(commit(&mut b, &mut h, vec![add], st(2)), Err(EditError::Invalid(_))));
}
