//! Chalk in a book (7.1): a stroke that is stored as the hand made it, and paint that follows from it alone.

use crate::common::p;
use ludwig_book::dry::{self, Dry};
use ludwig_book::json;
use ludwig_book::model::{Body, Guide, Line, Pressure, Sample, Stroke};
use ludwig_book::outline::{line_nodes, trace};
use ludwig_book::paint::{self, Geom};
use ludwig_book::paper::Stock;
use ludwig_book::pen::{Dash, Medium, Pen, Size};
use ludwig_book::{Point2, Vec2};
use ludwig_paint::run::Run;
use ludwig_paint::stick::Kind;

/// Sheet units to a px at true size, near enough: 4.5 px to the mm.
const TRUE: f64 = 1.0 / 4.5;

fn chalk() -> Pen {
    Pen { medium: Medium::Chalk, ..Pen::default() }
}

/// An arc drawn by a pen that presses harder and harder.
fn stroke(scale: f64) -> Stroke {
    let sample = |i: u32| {
        let t = f64::from(i) / 30.0;
        Sample {
            at: Point2::new((t * 160.0 - 40.0) * scale, (t * (1.0 - t) * 200.0) * scale),
            pressure: 0.1 + 0.8 * t,
            tilt_deg: 10.0,
            toward_deg: 0.0,
            t_ms: t * 500.0,
        }
    };
    Stroke {
        pressure: Pressure::Device,
        scale,
        samples: (0..=30).map(sample).collect(),
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: None,
        kept: Vec::new(),
    }
}

fn dry(stroke: &Stroke, pen: Pen) -> Dry {
    let parts = paint::line(&trace(pen.medium, pen.size, stroke), pen);
    let [Geom::Dry(dry)] = &parts.iter().map(|p| p.geom.clone()).collect::<Vec<_>>()[..] else { panic!("{parts:?}") };
    dry.clone()
}

/// A number for all the tiles of a run.
fn painted(all: &[Dry]) -> u64 {
    let mut run = Run::new(Stock::Watercolour.relief());
    run.show(0, &all.iter().map(|d| d.mark(Kind::Chalk, paint::colour(chalk()))).collect::<Vec<_>>());
    let surface = run.surface();
    assert!(surface.places().count() > 4);
    let bytes = surface.places().flat_map(|at| surface.picture(at));
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The same number in a native build and in wasm: what one saw is what is printed.
#[test]
fn a_chalk_stroke_from_a_file_has_the_same_paint_everywhere() {
    let one = stroke(TRUE);
    let text = json::to_string(&Body::Stroke(one.clone()));
    let Body::Stroke(again) = json::from_str(&text).unwrap() else { panic!("{text}") };
    let paint = painted(&[dry(&one, chalk())]);
    assert_eq!(paint, painted(&[dry(&again, chalk())]));
    assert_eq!(paint, 0x687b_a232_b295_bd36, "{paint:#x}");
}

#[test]
fn a_stick_is_as_wide_at_any_pressure_and_keeps_how_hard_it_was_pressed() {
    let d = dry(&stroke(TRUE), chalk());
    assert!(d.ways[0].iter().all(|n| (2.0 * n.r - d.width).abs() < 1e-12));
    let press: Vec<f64> = d.ways[0].iter().map(|n| n.press).collect();
    assert!(press.windows(2).all(|w| w[0] <= w[1]) && press[0] < 0.2 && press[press.len() - 1] > 0.85, "{press:?}");
    // A mouse does not say how hard: a stroke with it has no thin ends.
    let by_mouse = Stroke { pressure: Pressure::Simulated, ..stroke(TRUE) };
    let d = dry(&by_mouse, chalk());
    assert!(d.ways[0].iter().all(|n| (2.0 * n.r - d.width).abs() < 1e-12 && (0.3..0.8).contains(&n.press)));
}

/// Drawn near or from afar, a stroke has about as many cells across, and its cells are a power of two of each other: so two strokes drawn at
/// one zoom lie on one grid, whatever their pens are.
#[test]
fn cells_go_with_the_zoom_and_not_with_the_size() {
    assert_eq!(dry(&stroke(TRUE), chalk()).cell, 0.125);
    for zoom in [0.01, 0.37, 1.0, 3.0, 50.0, 4000.0] {
        let scale = TRUE * zoom;
        let cells =
            [Size::FINE, Size::MEDIUM, Size::BOLD].map(|size| dry(&stroke(scale), Pen { size, ..chalk() }).cell);
        assert!(cells.iter().all(|&c| c == cells[0]), "{cells:?}");
        assert!((0.45..=0.9).contains(&(cells[0] / scale)), "{}", cells[0] / scale);
        assert_eq!((cells[0] / 0.125).log2().fract(), 0.0);
    }
    assert!(dry::cell(0.0) > 0.0 && dry::cell(f64::NAN) > 0.0 && dry::cell(f64::INFINITY).is_finite());
}

/// A line of a kilometre, typed while one looked at a detail, would be millions of tiles.
#[test]
fn a_mark_covers_no_more_cells_than_a_few_screens() {
    let drawn = |to: Point2| {
        let line = Line { vertices: vec![p(0.0, 0.0), to], closed: false, scale: TRUE };
        let parts = paint::line(&line_nodes(Medium::Chalk, Size::BOLD, &line), Pen { size: Size::BOLD, ..chalk() });
        let Geom::Dry(d) = &parts[0].geom else { panic!("{parts:?}") };
        (to.distance(Point2::default()) * d.width / (d.cell * d.cell), d.cell)
    };
    assert_eq!(drawn(p(400.0, 300.0)).1, 0.125, "a line on the screen is as fine as ever");
    for to in [p(1e6, 0.0), p(7e5, 7e5), p(-1e9, 3e8)] {
        let (cells, _) = drawn(to);
        assert!((1e6..=16_777_216.0).contains(&cells), "{cells}");
    }
}

/// As dark from near and from afar, though a stroke has more cells across or fewer.
#[test]
fn a_stroke_is_as_strong_at_every_zoom() {
    let strength = |zoom: f64| {
        let scale = TRUE * zoom;
        let d = dry(&stroke(scale), chalk());
        let mut run = Run::new(Stock::Smooth.relief());
        run.show(0, &[d.mark(Kind::Chalk, paint::colour(chalk()))]);
        let surface = run.surface();
        let covers = surface.places().flat_map(|at| surface.picture(at)).skip(3).step_by(4).map(f64::from).sum::<f64>();
        covers * (d.cell / scale).powi(2)
    };
    let all = [0.75, 1.0, 1.3, 1.7, 2.9, 40.0].map(strength);
    let (least, most) = all.iter().fold((f64::MAX, 0.0f64), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    assert!(most < 1.15 * least, "{all:?}");
}

#[test]
fn a_ruled_line_and_a_dashed_one_are_chalk_too() {
    let line = Line { vertices: vec![p(0.0, 0.0), p(300.0, 0.0)], closed: false, scale: TRUE };
    let drawn = |dash| {
        let pen = Pen { dash, ..chalk() };
        paint::line(&line_nodes(pen.medium, pen.size, &line), pen)
    };
    let ways = |parts: &[paint::Part]| {
        let [paint::Part { geom: Geom::Dry(d), .. }] = parts else { panic!("{parts:?}") };
        assert!(d.ways.iter().flatten().all(|n| n.press == 0.5));
        d.ways.len()
    };
    assert_eq!(ways(&drawn(Dash::Solid)), 1);
    assert!(ways(&drawn(Dash::Dashed)) > 3);
}

#[test]
fn a_moved_mark_finds_other_grain_and_its_bounds_hold_all_of_it() {
    let d = dry(&stroke(TRUE), chalk());
    let part = paint::Part { geom: Geom::Dry(d.clone()), colour: paint::colour(chalk()) };
    let Geom::Dry(far) = part.moved(Vec2::new(3.3, 1.7)).geom else { panic!("still chalk") };
    assert_ne!(painted(&[far]), painted(std::slice::from_ref(&d)));
    let inside = |q: Point2| {
        let (mut lo, mut hi) = (q, q);
        for c in part.points() {
            (lo.x, lo.y) = (lo.x.min(c.x), lo.y.min(c.y));
            (hi.x, hi.y) = (hi.x.max(c.x), hi.y.max(c.y));
        }
        lo.x <= q.x - d.width / 2.0 && q.x + d.width / 2.0 <= hi.x && lo.y <= q.y - d.width / 2.0
    };
    assert!(d.ways[0].iter().all(|n| inside(n.at)));
}

/// A hand with a mouse: how fast it goes stands for how hard it presses, and that too is the same numbers everywhere.
#[test]
fn without_a_pen_a_slow_hand_presses_harder_and_its_paint_is_the_same_everywhere() {
    let drawn = |speed: f64| {
        let slower = |s: Sample| Sample { t_ms: s.t_ms / speed, pressure: 0.5, ..s };
        let samples = stroke(TRUE).samples.into_iter().map(slower).collect();
        dry(&Stroke { pressure: Pressure::Simulated, samples, ..stroke(TRUE) }, chalk())
    };
    let mean = |d: &Dry| d.ways[0].iter().map(|n| n.press).sum::<f64>() / d.ways[0].len() as f64;
    let (slow, fast) = (drawn(0.25), drawn(4.0));
    assert!(mean(&slow) > mean(&fast) + 0.1, "{} {}", mean(&slow), mean(&fast));
    let paint = painted(&[slow, fast]);
    assert_eq!(paint, 0x981e_7199_c7eb_414f, "{paint:#x}");
}
