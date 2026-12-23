//! What a laser does to a line, a label and an area (PLAN A6): the look is derived, and what is drawn stays exact.

use ludwig_book::burn::Burn;
use ludwig_book::hatch::{PX_PER_MM, Pattern};
use ludwig_book::light::{self, Light};
use ludwig_book::model::{Body, Fill, Hatch, Path, Place};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::{Outline, Pen, Size};
use ludwig_book::{Point2, json};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path as Laid, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn path(points: &[Point2]) -> Path {
    let spans: Vec<_> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    Path::new(Laid::new(points[0], &spans, Tol::RESOLUTION).unwrap(), 1.0 / PX_PER_MM)
}

fn area(rings: &[&[(f64, f64)]]) -> Hatch {
    let mut rings = rings.iter().map(|r| r.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>());
    Hatch {
        boundary: rings.next().unwrap(),
        holes: rings.collect(),
        spans: Vec::new(),
        scale: 1.0 / PX_PER_MM,
        fill: Fill::Pattern(Pattern::Solid),
    }
}

fn darkness(parts: &[Part]) -> u32 {
    parts.iter().find(|p| matches!(p.geom, Geom::Rings(_))).unwrap().colour.0 & 0xff
}

#[test]
fn a_cut_is_a_dark_line_in_a_brown_edge_and_a_score_is_fainter() {
    let line = path(&[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0)]);
    let core = |burn: Burn| {
        let parts = light::path(&line, burn.pen(Size::default()), Place::IDENTITY);
        assert!(parts.iter().all(|part| matches!(&part.geom, Geom::Path { path, .. } if *path == line.path)));
        let widths: Vec<f64> = parts
            .iter()
            .filter_map(|p| if let Geom::Path { width, .. } = p.geom { Some(width) } else { None })
            .collect();
        assert!(widths.windows(2).all(|w| w[0] > w[1]), "the narrower lies on the wider");
        let last = parts.last().unwrap().colour.0;
        (last >> 24) + (last >> 16 & 0xff) + (255 - (last & 0xff))
    };
    assert!(core(Burn::Cut) + 60 < core(Burn::Score));
}

#[test]
fn an_engraving_is_darker_the_deeper_and_stays_in_its_area() {
    let h = area(&[&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)], &[(20.0, 10.0), (40.0, 10.0), (30.0, 30.0)]]);
    let deep = |size| paint::hatch(&h, Burn::Engrave.pen(size), &|p| p, 1.0);
    assert!(darkness(&deep(Size::FINE)) + 40 < darkness(&deep(Size::BOLD)));
    let parts = deep(Size::default());
    assert!(matches!(&parts[0].geom, Geom::Clip(ring) if !ring.is_empty()), "all of it is drawn within the area");
    assert!(matches!(&parts[parts.len() - 1].geom, Geom::Clip(ring) if ring.is_empty()));
    let Geom::Lines { segs, .. } = &parts[2].geom else { panic!("the lines it is burnt in") };
    assert_eq!(segs.len(), 80, "one each half millimetre");
}

#[test]
fn each_item_keeps_only_the_burn_it_can_have() {
    let both = |burn| Pen { light: Some(Light::Neon), outline: Outline::Ink(None), burn: Some(burn), ..Pen::default() };
    let line = Body::Path(path(&[p(0.0, 0.0), p(1.0, 0.0)]));
    assert_eq!((line.keeps(both(Burn::Cut)).burn, line.keeps(both(Burn::Cut)).light), (Some(Burn::Cut), None));
    let hatch = Body::Hatch(area(&[&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]]));
    assert_eq!(hatch.keeps(both(Burn::Engrave)).burn, Some(Burn::Engrave));
    assert_eq!(hatch.keeps(both(Burn::Cut)).burn, None, "an area is engraved, its outline is cut");
}

#[test]
fn a_pen_says_what_it_burns() {
    for burn in Burn::ALL {
        let pen = burn.pen(Size::BOLD);
        let text = json::to_string(&pen);
        assert!(text.contains("\"burn\""));
        assert_eq!(json::from_str::<Pen>(&text).unwrap(), pen);
    }
    assert!(!json::to_string(&Pen::default()).contains("burn"));
}

/// The three jobs side by side, for a person to look at: `BURN_OUT=file.svg`.
#[test]
fn a_picture_of_the_three_jobs() {
    use ludwig_book::page::{Ink, Mark, Page, svg::svg};
    let mut parts = Vec::new();
    for (i, deep) in [Size::FINE, Size::default(), Size::BOLD].into_iter().enumerate() {
        let x = 10.0 + 36.0 * i as f64;
        let ring = [(x, 10.0), (x + 30.0, 10.0), (x + 30.0, 40.0), (x, 40.0)];
        let hole = [(x + 10.0, 18.0), (x + 22.0, 20.0), (x + 14.0, 32.0)];
        parts.extend(paint::hatch(&area(&[&ring, &hole]), Burn::Engrave.pen(deep), &|p| p, 1.0));
        let burn = Burn::ALL[i];
        let line = path(&[p(x, 50.0), p(x + 10.0, 70.0), p(x + 20.0, 50.0), p(x + 30.0, 70.0)]);
        parts.extend(light::path(&line, burn.pen(Size::default()), Place::IDENTITY));
    }
    let marks: Vec<Mark> = parts
        .into_iter()
        .map(|part| {
            let ink = match part.geom {
                Geom::Path { path, width, .. } => Ink::Stroke { path, width, dash: Vec::new() },
                Geom::Rings(rings) => Ink::Fill { rings, even_odd: true },
                Geom::Lines { segs, width } => Ink::Segments { segs, width },
                Geom::Clip(ring) => Ink::Clip(ring),
                other => panic!("{other:?}"),
            };
            Mark { ink, colour: part.colour }
        })
        .collect();
    let text = svg(&Page { size: ludwig_book::Vec2::new(125.0, 80.0), scale: None, marks, left_out: Vec::new() });
    assert_eq!(text.matches("<clipPath").count(), 3);
    if let Ok(to) = std::env::var("BURN_OUT") {
        std::fs::write(to, text).unwrap();
    }
}
