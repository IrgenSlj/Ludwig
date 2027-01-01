//! Offsets at the distances where the outline changes its shape, and a hair beside them (6.12).

use crate::common::p;
use ludwig_math::num::{cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::offset::{self, Fault, Join};
use ludwig_plane::path::{Path, Span};
use ludwig_plane::shapes::{How, shape};
use std::f64::consts::TAU;

const TOL: Tol = Tol::RESOLUTION;

fn polygon(points: &[(f64, f64)]) -> Path {
    let spans: Vec<_> = points[1..].iter().chain(&points[..1]).map(|&(x, y)| Span::Line { to: p(x, y) }).collect();
    Path::new(p(points[0].0, points[0].1), &spans, TOL).unwrap()
}

/// What is offset: a region of a plate with a star and a bore in it, the star alone, or the star left open.
#[derive(Clone, Copy, Debug)]
enum What {
    Region,
    Closed,
    Open,
}

fn sources(what: What, star: &[(f64, f64)]) -> Vec<Path> {
    let island = polygon(star);
    match what {
        What::Region => {
            let plate = polygon(&[(-120.0, -110.0), (120.0, -110.0), (120.0, 110.0), (-120.0, 110.0)]);
            let bore = Circle::new(p(95.0, 85.0), 12.0, TOL).unwrap();
            vec![plate, island, Path::from_circle(bore, TOL).unwrap()]
        }
        What::Closed => vec![island],
        What::Open => {
            let spans: Vec<_> = island.spans().take(star.len() - 1).collect();
            vec![Path::new(island.start(), &spans, TOL).unwrap()]
        }
    }
}

/// The spans of each loop at a distance, none where nothing is left. Any other refusal is a fault, and so is a piece that
/// does not lie at the distance.
fn reached(what: What, from: &[Path], out: f64, join: Join) -> Vec<usize> {
    let made = match what {
        What::Region => shape(from, How::Offset { out, join }, TOL),
        _ => offset::path(&from[0], out, join, TOL),
    };
    let made = match made {
        Err(Fault::Collapsed) => return Vec::new(),
        made => made.unwrap_or_else(|why| panic!("{what:?} {join:?} by {out:?}: {why:?} of {from:?}")),
    };
    if join == Join::Round {
        for c in made.iter().flat_map(Path::curves) {
            let at = c.at(0.5);
            let near = from.iter().flat_map(Path::curves).filter_map(|c| c.nearest(at)).map(|(_, q)| q.distance(at));
            let off = near.fold(f64::MAX, f64::min) - out.abs();
            assert!(off.abs() < 1e-4, "{what:?} by {out:?}: {off:e} off at {at:?} of {from:?}");
        }
    }
    made.iter().map(|l| l.curves().len()).collect()
}

/// A star of 3 to 7 corners about a centre, each time the same for its number.
fn star(number: u64) -> Vec<(f64, f64)> {
    let mut state = number.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut draw = |from: f64, to: f64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        from + (to - from) * (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let n = 3 + number % 5;
    let (x, y) = (draw(-30.0, 30.0), draw(-30.0, 30.0));
    let corner = |i| {
        let (angle, r) = ((i as f64 + draw(0.1, 0.9)) / n as f64 * TAU, draw(15.0, 60.0));
        (x + r * cos(angle), y + r * sin(angle))
    };
    (0..n).map(corner).collect()
}

#[test]
fn an_offset_answers_a_hair_from_where_its_shape_changes() {
    let mut changes = 0;
    for number in 0..10 {
        let star = star(number);
        let join = [Join::Round, Join::Miter { limit: 4.0 }, Join::Bevel][number as usize % 3];
        for what in [What::Region, What::Closed, What::Open] {
            let from = sources(what, &star);
            let at = |out| reached(what, &from, out, join);
            let mut last: (f64, _) = (-25.0, at(-25.0));
            for i in 1..=50 {
                let out = -25.0 + f64::from(i);
                let now = at(out);
                if now != last.1 {
                    let (mut low, mut high): (f64, f64) = (last.0, out);
                    while high - low > 1e-13 {
                        let mid = low.midpoint(high);
                        if at(mid) == last.1 { low = mid } else { high = mid }
                    }
                    for by in [1e-10, 1e-8, 3e-7, 1e-6, 2e-6, 5e-6, 1e-5, 4e-5] {
                        at(low - by);
                        at(high + by);
                    }
                    changes += 1;
                }
                last = (out, now);
            }
        }
    }
    assert!(changes > 100, "{changes} changes of shape are too few to say anything");
}

/// Found by halving, before an offset gave way: each was refused.
#[test]
fn distances_that_were_refused_have_an_answer() {
    let kite = [
        (21.296135177488182, 32.140649331086294),
        (-55.36380309865645, 31.805857554665145),
        (-30.877764283252596, 14.172301152684629),
        (31.338927936230398, -21.11270985353313),
    ];
    let wedge = [
        (-22.077894120769216, 71.54067131464072),
        (-55.1629896629269, 56.082192309694506),
        (-18.49129310166595, -17.244453046181235),
    ];
    // A corner of the plate comes to lie on the bore's circle, and an end of an arc off its own.
    for (star, out) in [(kite, -9.674097899302259), (kite, -1.0981136845051535e-5), (kite, 7.071067855695008e-7)] {
        assert!(!reached(What::Region, &sources(What::Region, &star), out, Join::Round).is_empty());
    }
    assert!(!reached(What::Region, &sources(What::Region, &wedge), -19.229663842679646, Join::Round).is_empty());
    reached(What::Closed, &sources(What::Closed, &kite), 18.130791469416483, Join::Round);
}

/// Run back on its other side a path has the same offset to the bit, also where the distance gives way.
#[test]
fn a_path_run_backwards_gives_way_to_the_same_side() {
    let star = star(1);
    let mut back = star.clone();
    back.reverse();
    for out in [3.0, 1.5e-6, 9.0e-6, 11.0] {
        let [on, off] =
            [(&star, out), (&back, -out)].map(|(s, d)| offset::path(&polygon(s), d, Join::Round, TOL).unwrap());
        let points = |made: &[Path]| {
            let mut all: Vec<_> = made.iter().flat_map(Path::curves).map(|c| c.ends().unwrap().0).collect();
            sort_by(&mut all, |a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
            all
        };
        assert_eq!(points(&on), points(&off), "by {out}");
    }
}
