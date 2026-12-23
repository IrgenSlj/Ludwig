//! Screen prints (PLAN A5): ink within the stencil, one hair for a whole ink, a tone as dense as it says, and inks that
//! multiply on the page.

use ludwig_book::ground::on_dark;
use ludwig_book::hatch::{self, PX_PER_MM};
use ludwig_book::model::Hatch;
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::{Colour, Pen};
use ludwig_book::screen::{Pulled, astray, print};
use ludwig_book::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A square of 60 mm with a window of 20, on paper.
fn square(tone: Option<[Point2; 2]>) -> Hatch {
    let ring = |lo: f64, hi: f64| [p(lo, lo), p(hi, lo), p(hi, hi), p(lo, hi)].map(|p| (p, false)).to_vec();
    print(vec![ring(0.0, 60.0), ring(20.0, 40.0)], Pulled { tone }, 1.0 / PX_PER_MM)
}

fn ink(rgb: u32) -> Pen {
    Pen { colour: Some(Colour(rgb)), ..Pen::default() }
}

fn drawn(h: &Hatch, pen: Pen) -> Vec<Part> {
    paint::hatch(h, pen, &|p| p, 1.0)
}

#[test]
fn an_ink_is_a_hair_out_of_place_and_all_of_it_the_same_way() {
    let colours = [0xc9_4030, 0x2f_62ab, 0xf0_c23f, 0x1c_1a22];
    let hairs = colours.map(|c| astray(ink(c)));
    assert!(hairs.iter().all(|v| (0.1..=0.4).contains(&v.length())), "{hairs:?}");
    assert!(hairs[1..].iter().all(|v| (*v - hairs[0]).length() > 0.02), "no two inks alike: {hairs:?}");
    let parts = drawn(&square(None), ink(colours[0]));
    let [Geom::Press(true), Geom::Rings(rings), Geom::Press(false)] =
        &parts.iter().map(|p| p.geom.clone()).collect::<Vec<_>>()[..]
    else {
        panic!("{parts:?}")
    };
    assert!((rings[0][0] - Point2::ORIGIN - hairs[0]).length() < 1e-12);
}

#[test]
fn pinholes_lie_in_the_ink_and_are_few() {
    let h = square(None);
    let hair = astray(ink(1));
    let parts = drawn(&h, ink(1));
    let Geom::Rings(rings) = &parts[1].geom else { panic!("a film") };
    let holes = &rings[2..];
    assert!((5..200).contains(&holes.len()), "{}", holes.len());
    assert!(holes.iter().flatten().all(|&q| hatch::contains(&h, q - hair)), "none in the window or past the edge");
}

#[test]
fn a_tone_runs_from_three_quarters_ink_to_hardly_any() {
    let h = square(Some([p(0.0, 0.0), p(60.0, 0.0)]));
    let parts = drawn(&h, ink(7));
    assert!(matches!(&parts[1].geom, Geom::Clip(ring) if ring.len() == 4 + 1 + 4 + 2), "{:?}", parts[1]);
    // How much of a strip across the pull is covered: dots by their own area, below the window.
    let covered = |from: f64, to: f64| {
        let of = |part: &Part| {
            let Geom::Dots { at, r } = &part.geom else { return 0.0 };
            let within = |c: &&Point2| (from..to).contains(&c.x) && (2.0..18.0).contains(&c.y);
            at.iter().filter(within).count() as f64 * r * r * std::f64::consts::PI
        };
        parts.iter().map(of).sum::<f64>() / ((to - from) * 16.0)
    };
    for (from, want) in [(2.0, 0.70), (24.0, 0.42), (48.0, 0.13)] {
        let got = covered(from, from + 10.0);
        assert!((got - want).abs() < 0.06, "from {from}: {got}, not {want}");
    }
    let largest = parts.iter().filter_map(|p| if let Geom::Dots { r, .. } = p.geom { Some(r) } else { None });
    assert!(largest.fold(0.0, f64::max) < 0.75, "they do not touch, so none is laid twice");
}

#[test]
fn a_print_turned_and_scaled_keeps_its_hair_on_the_sheet() {
    let h = square(None);
    let turned = paint::hatch(&h, ink(3), &|p| Point2::new(-2.0 * p.y, 2.0 * p.x), 2.0);
    let Geom::Rings(rings) = &turned[1].geom else { panic!("a film") };
    let hair: Vec2 = rings[0][0] - Point2::ORIGIN;
    assert!((hair - astray(ink(3)) * 2.0).length() < 1e-12, "{hair:?}");
}

#[test]
fn on_dark_paper_an_ink_covers_and_keeps_its_colour() {
    let shown = on_dark(&drawn(&square(None), ink(0x1c_1a22)));
    assert!(matches!(&shown[..], [Part { geom: Geom::Rings(_), colour }] if colour.0 >> 8 == 0x1c_1a22), "{shown:?}");
}

#[test]
fn a_tone_with_no_run_is_refused() {
    let h = square(Some([p(1.0, 1.0), p(1.0, 1.0)]));
    assert_eq!(hatch::fault(&h, Pen::default().size), Some("a tone runs from one point to another"));
}

/// Two inks over each other on an A4 page: the SVG and the PDF say that they multiply, and end it.
#[test]
fn a_page_says_that_inks_multiply() {
    use ludwig_book::page::{Ink, Mark, Page, pdf::pdf, svg::svg};
    let marks = |h: &Hatch, pen| {
        drawn(h, pen).into_iter().filter_map(|part| {
            let ink = match part.geom {
                Geom::Press(on) => Ink::Press(on),
                Geom::Rings(rings) => Ink::Fill { rings, even_odd: true },
                Geom::Clip(ring) => Ink::Clip(ring),
                Geom::Dots { at, r } => Ink::Dots { at, r },
                _ => return None,
            };
            Some(Mark { ink, colour: part.colour })
        })
    };
    let toned = square(Some([p(0.0, 0.0), p(60.0, 60.0)]));
    let marks = marks(&square(None), ink(0xf0_c23f)).chain(marks(&toned, ink(0x2f_62ab))).collect();
    let page = Page { size: Vec2::new(80.0, 80.0), scale: None, marks, left_out: Vec::new() };
    let text = svg(&page);
    assert_eq!(text.matches("mix-blend-mode:multiply").count(), 2);
    assert_eq!(text.matches("<g").count(), text.matches("</g>").count());
    let file = String::from_utf8(pdf(&page)).unwrap();
    assert!(file.contains("/m << /BM /Multiply >>"));
    assert_eq!(file.matches("q /m gs\n").count(), 2);
    let stream = file.split("stream\n").nth(1).unwrap();
    let count = |what: &str| stream.split_whitespace().filter(|w| *w == what).count();
    assert_eq!(count("q"), count("Q"), "every state is given back");
    if let Ok(to) = std::env::var("PRINT_OUT") {
        std::fs::write(format!("{to}.svg"), text).unwrap();
        std::fs::write(format!("{to}.pdf"), file).unwrap();
    }
}
/// The dots lie on a grid of the sheet, so a small stencil prints those of a large one that touch it, each once: here one with
/// a window, a notch and a sliver thinner than the dots are apart.
#[test]
fn a_stencil_prints_every_dot_that_touches_it() {
    let tone = Some([p(-10.0, 0.0), p(70.0, 0.0)]);
    let places = |h: &Hatch| -> Vec<(Point2, f64)> {
        let parts = drawn(h, ink(7));
        let of = |part: &Part| match &part.geom {
            Geom::Dots { at, r } => at.iter().map(|&at| (at - astray(ink(7)), *r)).collect(),
            _ => Vec::new(),
        };
        parts.iter().flat_map(of).collect()
    };
    let ring = |ps: &[(f64, f64)]| ps.iter().map(|&(x, y)| (p(x, y), false)).collect::<Vec<_>>();
    let sheet = |rings| print(rings, Pulled { tone }, 1.0 / PX_PER_MM);
    let large = sheet(vec![ring(&[(-10.0, -10.0), (70.0, -10.0), (70.0, 70.0), (-10.0, 70.0)])]);
    let outer = ring(&[(0.0, 0.0), (50.0, 5.0), (60.0, 5.4), (50.0, 5.9), (55.0, 50.0), (30.0, 20.0), (5.0, 55.0)]);
    let small = sheet(vec![outer, ring(&[(10.0, 10.0), (20.0, 12.0), (12.0, 24.0)])]);
    let got = places(&small);
    let found = |q: Point2| got.iter().filter(|(at, _)| at.distance(q) < 1e-9).count();
    let mut touching = 0;
    for (q, r) in places(&large) {
        let round = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r), (0.7 * r, 0.7 * r), (-0.7 * r, -0.7 * r)];
        let touches = round.iter().any(|&(x, y)| hatch::contains(&small, q + Vec2::new(x, y)));
        touching += usize::from(touches);
        assert!(!touches || found(q) == 1, "{q:?} is printed {} times", found(q));
    }
    assert!(touching > 500 && got.len() < touching * 5 / 4, "{touching} touch and {} are printed", got.len());
}
