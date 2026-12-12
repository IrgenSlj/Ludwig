//! Oracles for M1: coverage, ends on the boundary, exact scaling, origin anchoring, the pattern text round trip,
//! paper and model space, the minimum gap, and the hatch bits on every target.

use ludwig_material::catalogue::{Density, MIN_GAP_MM, Material, catalogue, closest_gap, hatch_pen_mm};
use ludwig_material::hatch::{HatchError, MAX_LINES, Mark, Placement, area, contains, hatch};
use ludwig_material::pattern::{Family, Pattern, Space, Units, parse, write};
use ludwig_math::vec::{Point2 as P2, Vec2};

/// A wall corner in plan with a duct through it, model mm.
fn region() -> Vec<Vec<P2>> {
    let ring = |p: &[[f64; 2]]| p.iter().map(|&[x, y]| P2::new(x, y)).collect::<Vec<_>>();
    vec![
        ring(&[[0.0, 0.0], [4000.0, 0.0], [4000.0, 365.0], [365.0, 365.0], [365.0, 3000.0], [0.0, 3000.0]]),
        ring(&[[1000.0, 100.0], [1250.0, 100.0], [1250.0, 250.0], [1000.0, 250.0]]),
    ]
}

fn dashes(marks: &[Mark], family: usize) -> Vec<(P2, P2)> {
    marks
        .iter()
        .filter_map(|m| match *m {
            Mark::Dash { family: f, a, b } if f == family => Some((a, b)),
            _ => None,
        })
        .collect()
}

fn on_boundary(rings: &[Vec<P2>], p: P2) -> bool {
    rings.iter().any(|r| {
        (0..r.len()).any(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let d = b - a;
            let t = ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t)) < 1e-9
        })
    })
}

/// Inside, or on the boundary: a line that falls on an edge runs along it, on the material's side.
fn inside(rings: &[Vec<P2>], p: P2) -> bool {
    contains(rings, p) || on_boundary(rings, p)
}

fn perimeter(rings: &[Vec<P2>]) -> f64 {
    rings.iter().map(|r| (0..r.len()).map(|i| r[i].distance(r[(i + 1) % r.len()])).sum::<f64>()).sum()
}

#[test]
fn solid_lines_sweep_the_area_and_end_on_the_boundary() {
    let rings = region();
    for m in Material::ALL {
        let p = m.pattern();
        let place = Placement::of(&p, 20.0, 1.0);
        let marks = hatch(&p, &rings, &place).unwrap();
        for (k, f) in p.families.iter().enumerate().filter(|(_, f)| f.dashes.is_empty()) {
            let lines = dashes(&marks, k);
            let swept: f64 = lines.iter().map(|(a, b)| a.distance(*b)).sum::<f64>() * f.pitch * place.mm_per_unit;
            // Each line stands for a band one pitch wide, so the sweep differs from the area by at most a pitch
            // along the region's extent across the lines, per crossing of the boundary.
            let pitch = f.pitch * place.mm_per_unit;
            assert!((swept - area(&rings)).abs() <= pitch * perimeter(&rings) / 2.0, "{m:?} family {k}");
            for (a, b) in lines {
                assert!(on_boundary(&rings, a) && on_boundary(&rings, b), "{m:?} {a:?} {b:?}");
                assert!(inside(&rings, a.lerp(b, 0.5)), "{m:?} midpoint outside");
            }
        }
    }
}

#[test]
fn lines_cover_a_fitting_rectangle_exactly() {
    // Precast at 1:20: horizontal and vertical lines 60 mm apart, ten of each across a 600 mm square.
    let p = Material::PrecastConcrete.pattern();
    let square = vec![vec![P2::new(30.0, 30.0), P2::new(630.0, 30.0), P2::new(630.0, 630.0), P2::new(30.0, 630.0)]];
    let marks = hatch(&p, &square, &Placement::of(&p, 20.0, 1.0)).unwrap();
    for k in 0..2 {
        let lines = dashes(&marks, k);
        assert_eq!(lines.len(), 10);
        assert_eq!(lines.iter().map(|(a, b)| a.distance(*b)).sum::<f64>() * 60.0, area(&square));
    }
}

#[test]
fn dashes_and_dots_stay_inside_and_keep_their_lengths() {
    let rings = region();
    for m in Material::ALL {
        let p = m.pattern();
        let place = Placement::of(&p, 20.0, 1.0);
        for mark in hatch(&p, &rings, &place).unwrap() {
            match mark {
                Mark::Dash { family, a, b } => {
                    let f = &p.families[family];
                    let longest = f.dashes.iter().fold(0.0_f64, |x, d| x.max(*d)) * place.mm_per_unit;
                    assert!(f.dashes.is_empty() || a.distance(b) <= longest + 1e-9, "{m:?}");
                    assert!(inside(&rings, a.lerp(b, 0.5)), "{m:?}");
                }
                Mark::Dot { at, .. } => assert!(inside(&rings, at), "{m:?}"),
            }
        }
    }
    // Plaster dots: one per 1 × 1 mm of paper, so at 1:20 exactly 20 × 20 in a 400 mm square.
    let p = Material::Plaster.pattern();
    let square = vec![vec![P2::new(10.0, 10.0), P2::new(410.0, 10.0), P2::new(410.0, 410.0), P2::new(10.0, 410.0)]];
    let marks = hatch(&p, &square, &Placement::of(&p, 20.0, 1.0)).unwrap();
    assert_eq!(marks.len(), 400);
    assert!(marks.iter().all(|m| matches!(m, Mark::Dot { .. })));
}

#[test]
fn hatch_scales_exactly_and_follows_its_origin() {
    let p = Material::ReinforcedConcrete.pattern();
    let rings = region();
    let place = Placement::of(&p, 20.0, 1.0);
    let base = hatch(&p, &rings, &place).unwrap();
    // Region, scale and origin doubled: every mark doubles, bit for bit.
    let twice = |q: P2| P2::ORIGIN + q.to_vec() * 2.0;
    let big: Vec<Vec<P2>> = rings.iter().map(|r| r.iter().map(|&q| twice(q)).collect()).collect();
    let doubled_marks = hatch(&p, &big, &Placement::of(&p, 40.0, 1.0)).unwrap();
    let doubled: Vec<Mark> = base
        .iter()
        .map(|m| match *m {
            Mark::Dash { family, a, b } => Mark::Dash { family, a: twice(a), b: twice(b) },
            Mark::Dot { family, at } => Mark::Dot { family, at: twice(at) },
        })
        .collect();
    assert_eq!(doubled_marks, doubled);
    // Region and origin moved together: the same marks, moved.
    let by = Vec2::new(1234.5, -678.25);
    let moved: Vec<Vec<P2>> = rings.iter().map(|r| r.iter().map(|&q| q + by).collect()).collect();
    let shifted = hatch(&p, &moved, &Placement { origin: P2::ORIGIN + by, ..place }).unwrap();
    assert_eq!(shifted.len(), base.len());
    for (m, n) in base.iter().zip(&shifted) {
        let (Mark::Dash { a, .. }, Mark::Dash { a: b, .. }) = (m, n) else { panic!("dashes only") };
        assert!((*a + by).distance(*b) < 1e-6, "{a:?} {b:?}");
    }
}

#[test]
fn paper_and_model_space() {
    let mut p = Material::Masonry.pattern();
    assert_eq!(Placement::of(&p, 50.0, 1.5).mm_per_unit, 75.0);
    p.units = Units::Inch;
    assert_eq!(Placement::of(&p, 50.0, 1.0).mm_per_unit, 25.4 * 50.0);
    p.space = Space::Model;
    assert_eq!(Placement::of(&p, 50.0, 1.5).mm_per_unit, 25.4);
    assert_eq!((hatch_pen_mm(50.0), hatch_pen_mm(100.0)), (0.35, 0.25));
}

#[test]
fn no_two_lines_closer_than_the_minimum_gap() {
    for p in catalogue() {
        for d in [Density::Fine, Density::Normal, Density::Coarse] {
            if !p.is_solid() {
                let gap = closest_gap(&p) * d.factor(&p);
                assert!(gap >= MIN_GAP_MM - 1e-12, "{} {d:?}: {gap}", p.name);
            }
        }
    }
    assert_eq!(closest_gap(&Material::WoodPanel.pattern()), 1.0);
    assert_eq!(Density::for_area(100.0), Density::Fine);
}

#[test]
fn pattern_text_round_trips() {
    let all = catalogue();
    let text = write(&all);
    assert_eq!(parse(&text).unwrap(), all);
    assert_eq!(write(&parse(&text).unwrap()), text);
    assert!(text.lines().all(|l| l.len() <= 80), "a line is longer than 80 characters");

    // Directives, comments, inch units, a model pattern and a solid one.
    let other = ";; a library\n;%UNITS=INCH\n*BOARDS,Cladding boards ; fixed to the wall\n;%TYPE=MODEL\n\
                 0, 0,0, 0,6\n90, 0,0, 6,6, 6,-6\n*FILL\n";
    let ps = parse(other).unwrap();
    assert_eq!(ps.len(), 2);
    assert_eq!((ps[0].units, ps[0].space, ps[0].description.as_str()), (Units::Inch, Space::Model, "Cladding boards"));
    assert_eq!(
        ps[0].families[1],
        Family { origin: Vec2::ZERO, shift: 6.0, dashes: vec![6.0, -6.0], ..Family::line(90.0, 6.0) }
    );
    assert!(ps[1].is_solid() && ps[1].space == Space::Drafting && ps[1].units == Units::Inch);

    let bad = |t: &str| parse(t).unwrap_err().line;
    assert_eq!(bad("45, 0,0, 0,2\n"), 1);
    assert_eq!(bad("*A\n45, 0,0, 0\n"), 2);
    assert_eq!(bad("*A\n45, 0,0, 0,0\n"), 2);
    assert_eq!(bad("*A\n45, 0,0, 0,2, 0\n"), 2);
    assert_eq!(bad("*A B\n"), 1);
    assert_eq!(bad(";%UNITS=FEET\n"), 1);
}

#[test]
fn refuses_what_it_cannot_draw() {
    let p = Pattern {
        name: "X".into(),
        description: String::new(),
        units: Units::Mm,
        space: Space::Model,
        families: vec![Family::line(0.0, 0.001)],
    };
    match hatch(&p, &region(), &Placement::of(&p, 1.0, 1.0)) {
        Err(HatchError::TooDense { lines, .. }) => assert!(lines > MAX_LINES),
        other => panic!("{other:?}"),
    }
    let nan = Placement { mm_per_unit: f64::NAN, origin: P2::ORIGIN };
    assert_eq!(hatch(&p, &region(), &nan), Err(HatchError::Invalid));
    assert!(hatch(&Material::Metal.pattern(), &region(), &Placement::of(&p, 20.0, 1.0)).unwrap().is_empty());
}

/// Bits of every catalogue hatch at an odd scale and an odd angle: the same on every target (run on wasm too).
#[test]
fn hatch_is_deterministic() {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |p: P2| {
        for b in [p.x.to_bits(), p.y.to_bits()] {
            h = (h ^ b).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let mut odd = Material::Concrete.pattern();
    odd.families[0].angle_deg = 37.0;
    for p in catalogue().into_iter().chain([odd]) {
        let place = Placement { origin: P2::new(3.3, 7.7), ..Placement::of(&p, 25.0, 0.6) };
        for m in hatch(&p, &region(), &place).unwrap() {
            match m {
                Mark::Dash { a, b, .. } => {
                    mix(a);
                    mix(b);
                }
                Mark::Dot { at, .. } => mix(at),
            }
        }
    }
    assert_eq!(h, HATCH_BITS, "hatch bits changed: {h:#x}");
}

const HATCH_BITS: u64 = 0xba61_8cf2_1640_0335;
