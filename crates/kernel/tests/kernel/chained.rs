//! One operation on what another left: a block rounded, its rim eased, then drilled, milled, built on and cut at a slant. The
//! volume is judged by level slices of the result, which know nothing of how it was made or how a volume is reckoned.

use crate::rig::{circle, moved, prism, rect, round_prism};
use ludwig_kernel::{Body, Ease, Join, join};
use ludwig_math::curve::Plane;
use ludwig_math::num::{cos, sin};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

const SIZE: [f64; 3] = [120.0, 90.0, 60.0];
const SLICES: usize = 24;

#[derive(Clone, Debug)]
enum Work {
    Drill { x: f64, y: f64, r: f64, from: f64 },
    Mill { x: f64, y: f64, w: f64, d: f64, from: f64 },
    Peg { x: f64, y: f64, r: f64, tall: f64 },
    Slant { at: f64, lean: f64 },
}

impl Work {
    fn run(&self, b: &Body) -> Result<Body, String> {
        let (tool, how) = match *self {
            Work::Drill { x, y, r, from } => (round_prism(&circle(x, y, r), &[], from, 100.0), Join::Cut),
            Work::Mill { x, y, w, d, from } => (prism(&rect(x, y, x + w, y + d), &[], from, 100.0), Join::Cut),
            Work::Peg { x, y, r, tall } => (round_prism(&circle(x, y, r), &[], 30.0, 30.0 + tall), Join::Union),
            // A wedge over the block, its lower side leaning along x.
            Work::Slant { at, lean } => {
                let side = |x: f64| at + (x - 60.0) * sin(lean) / cos(lean);
                let ring = vec![(-50.0, side(-50.0)), (200.0, side(200.0)), (200.0, 400.0), (-50.0, 400.0)];
                // Laid on its side: its height runs along y.
                let to = Transform::rotation(Point3::ORIGIN, Dir3::X, 90.0);
                let to = to.then(&Transform::translation(Vec3::new(0.0, 200.0, 0.0)));
                (moved(prism(&ring, &[], 0.0, 300.0), &to), Join::Cut)
            }
        };
        let tool = Body::new(tool).map_err(|f| format!("tool: {f:?}"))?;
        join(b, &tool, how).map(|j| j.body).map_err(|e| e.to_string())
    }
}

fn work() -> impl Strategy<Value = Work> {
    prop_oneof![
        (15.0..105.0f64, 15.0..75.0f64, 2.0..20.0f64, prop_oneof![Just(-5.0), 5.0..55.0f64])
            .prop_map(|(x, y, r, from)| Work::Drill { x, y, r, from }),
        (-10.0..100.0f64, -10.0..80.0f64, 5.0..60.0f64, 5.0..50.0f64, prop_oneof![Just(-5.0), 5.0..55.0f64])
            .prop_map(|(x, y, w, d, from)| Work::Mill { x, y, w, d, from }),
        (15.0..105.0f64, 15.0..75.0f64, 2.0..15.0f64, 1.0..40.0f64).prop_map(|(x, y, r, tall)| Work::Peg {
            x,
            y,
            r,
            tall
        }),
        (15.0..70.0f64, -0.5..0.5f64).prop_map(|(at, lean)| Work::Slant { at, lean }),
    ]
}

/// The block with its uprights rounded by `r` and its top rim eased.
fn block(r: f64, rim: Option<Ease>) -> Body {
    let [a, b, c] = SIZE;
    let ends = |b: &Body, i: usize| b.joints().nth(i).unwrap().ends.map(|v| b.vertex(v).unwrap().at);
    let of = |b: &Body, on: &dyn Fn([Point3; 2]) -> bool| -> Vec<usize> {
        (0..b.joints().count()).filter(|&i| on(ends(b, i))).collect()
    };
    let plain = Body::new(prism(&rect(0.0, 0.0, a, b), &[], 0.0, c)).unwrap();
    let round = plain.with_edges_eased(&of(&plain, &|[p, q]| p.z != q.z), Ease::Round(r)).unwrap().body;
    let Some(rim) = rim else { return round };
    round.with_edges_eased(&of(&round, &|e| e.iter().all(|p| (p.z - c).abs() < 1e-9)), rim).unwrap().body
}

/// The volume by slices, `SLICES` between each two heights where the body has corners, and how many slices could not be made.
fn sliced(b: &Body) -> (f64, usize) {
    let mut levels: Vec<f64> = b.joints().flat_map(|j| j.ends.map(|v| b.vertex(v).unwrap().at.z)).collect();
    ludwig_math::sorted::sort_by(&mut levels, |a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let (mut volume, mut lost) = (0.0, 0);
    for w in levels.windows(2) {
        let layer = (w[1] - w[0]) / SLICES as f64;
        for i in 0..SLICES {
            let at = Point3::new(0.0, 0.0, w[0] + (i as f64 + 0.5) * layer);
            match b.section(&Plane::new(at, Dir3::Z)) {
                Ok(s) => volume += s.area * layer,
                Err(_) => lost += 1,
            }
        }
    }
    (volume, lost)
}

#[test]
fn what_is_made_in_a_row_has_the_volume_its_slices_have() {
    let many = std::env::var("CHAINS").ok().and_then(|n| n.parse().ok()).unwrap_or(48);
    let (made, refused) = (RefCell::new(0), RefCell::new(BTreeMap::<String, usize>::new()));
    let rim = prop_oneof![
        Just(None),
        (0.1..0.9f64).prop_map(|k| Some((true, k))),
        (0.1..0.9f64).prop_map(|k| Some((false, k)))
    ];
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(many)
    });
    runner
        .run(&(3.0..14.0f64, rim, prop::collection::vec(work(), 1..4)), |(r, rim, works)| {
            let ease = rim.map(|(round, k)| if round { Ease::Round(k * r) } else { Ease::Cut(k * r) });
            let mut b = block(r, ease);
            for w in &works {
                match w.run(&b) {
                    Ok(next) => b = next,
                    Err(why) => {
                        let why: String = why.chars().filter(|c| !c.is_ascii_digit()).collect();
                        *refused.borrow_mut().entry(why.chars().take(90).collect()).or_default() += 1;
                    }
                }
                *made.borrow_mut() += 1;
            }
            let (by_slices, lost) = sliced(&b);
            let volume = b.measures().volume;
            prop_assert!(lost == 0, "{lost} slices were not made");
            prop_assert!(
                (by_slices - volume).abs() < 3e-4 * SIZE.iter().product::<f64>(),
                "{volume}, but {by_slices} by slices"
            );
            Ok(())
        })
        .unwrap();
    let (made, refused) = (made.take(), refused.take());
    println!("{made} joins, refused {refused:#?}");
    // One limit is known: what crosses a cone, a ball or a ring at a slant is refused yet (docs/KERNEL.md), about 6 joins in
    // 100 here. Any other refusal is a fault, and a join that refused all it is given would pass every check above.
    let (known, other): (BTreeMap<_, _>, BTreeMap<_, _>) =
        refused.into_iter().partition(|(why, _)| why.contains("slant: only a flat face cuts a round"));
    assert!(other.is_empty(), "refused: {other:#?}");
    assert!(known.values().sum::<usize>() * 5 < made, "{known:#?} of {made} joins");
}
