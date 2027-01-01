//! The papers' grain: what a light hand leaves on it, and where it repeats.

use ludwig_paint::grain::{Grain, PERIOD};
use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::Surface;

const ALL: [Grain; 4] = [Grain::SMOOTH, Grain::FINE, Grain::ROUGH, Grain::CARD];

/// The cells in the middle of a stroke, and whether each is marked.
fn stroke(kind: Kind, grain: Grain, press: f64) -> Vec<(u8, bool)> {
    let mut s = Surface::default();
    let way: Vec<_> = (0..=20).map(|i| Touch { x: 5.0 + f64::from(i), y: 6.0, press }).collect();
    s.draw(&Stick { kind, width: 4.0, colour: [200, 40, 30], worth: 1.0 }, &way, &|x, y| grain.height(x, y));
    (40..56)
        .flat_map(|y| (60..180).map(move |x| (x, y)))
        .map(|(x, y)| (grain.height(x, y), s.much(x, y) > 2_000))
        .collect()
}

/// How far the height of a paper leaves its mean, on the mean.
fn spread(grain: Grain) -> f64 {
    let all = || (0..PERIOD).flat_map(|y| (0..PERIOD).map(move |x| f64::from(grain.height(x, y))));
    let cells = f64::from(PERIOD * PERIOD);
    let mean = all().sum::<f64>() / cells;
    assert!((mean - 127.0).abs() < 8.0, "{grain:?} lies half way up: {mean}");
    all().map(|h| (h - mean).abs()).sum::<f64>() / cells
}

/// How much higher the paper is where a light stroke marks it than where it stays bare, on the mean.
fn lifted(kind: Kind, grain: Grain) -> f64 {
    let cells = stroke(kind, grain, 0.15);
    let mean = |on: bool| {
        let of: Vec<_> = cells.iter().filter(|c| c.1 == on).map(|c| f64::from(c.0)).collect();
        assert!(!of.is_empty(), "{kind:?} on {grain:?}: marked and bare cells");
        of.iter().sum::<f64>() / of.len() as f64
    };
    mean(true) - mean(false)
}

#[test]
fn a_light_stroke_lies_on_the_hills_of_its_paper_and_shows_a_rough_one_the_most() {
    for kind in Kind::ALL {
        let all = ALL.map(|grain| lifted(kind, grain));
        let [smooth, _, rough, _] = all;
        assert!(all.iter().all(|up| *up > 0.0) && rough > 2.0 * smooth, "{kind:?}: {all:?}");
    }
}

#[test]
fn watercolour_paper_is_the_roughest() {
    let [smooth, fine, rough, card] = ALL.map(spread);
    assert!(
        smooth * 1.5 < fine && fine < rough && smooth * 1.5 < card && card < rough,
        "{smooth} {fine} {rough} {card}"
    );
}

#[test]
fn a_paper_repeats_and_has_the_same_bits_everywhere() {
    for grain in ALL {
        for (x, y) in [(0, 0), (-1, 7), (300, -40), (511, 511)] {
            assert_eq!(grain.height(x, y), grain.height(x + PERIOD, y - PERIOD));
        }
    }
    let bits = ALL.map(|g| {
        let cells = (0..96).flat_map(|y| (0..96).map(move |x| g.height(x, y)));
        cells.fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
    assert_eq!(
        bits,
        [0xd592_7ae6_b3c8_293e, 0xc616_5ec3_76bb_9d2d, 0xcd73_0b58_506a_85f3, 0x4c76_2575_2021_05c1],
        "{bits:#x?}"
    );
}
