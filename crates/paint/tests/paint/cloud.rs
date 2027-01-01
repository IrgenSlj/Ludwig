//! A can of spray paint: as much as it is near, slow and upright, speckled at its edge, and a full place runs down.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::Surface;

const RED: [u8; 3] = [200, 40, 30];

fn can(width: f64) -> Stick {
    Stick { kind: Kind::Spray, width, colour: RED, worth: 1.0 }
}

fn sprayed(width: f64, way: &[Touch]) -> Surface {
    let mut s = Surface::default();
    s.draw(&can(width), way, &|_, _| 128);
    s
}

/// From (20, 20), 40 mm to the right in so many ms.
fn row(ms: f64) -> Vec<Touch> {
    (0..=20)
        .map(|i| f64::from(i) / 20.0)
        .map(|t| Touch { x: 20.0 + 40.0 * t, y: 20.0, press: 0.5, t: ms * t, ..Touch::default() })
        .collect()
}

/// It stays at (20, 20), leaning.
fn held(ms: f64, lean: [f64; 2]) -> Vec<Touch> {
    [0.0, ms].map(|t| Touch { x: 20.0, y: 20.0, press: 0.5, t, lean }).to_vec()
}

/// The paint on so many mm along and up, and the mean of a cell.
fn on(s: &Surface, [left, right]: [i32; 2], [low, high]: [i32; 2]) -> (f64, f64) {
    let cells = (low * 8..high * 8).flat_map(|y| (left * 8..right * 8).map(move |x| (x, y)));
    let (n, all) = cells.fold((0, 0.0), |(n, all), (x, y)| (n + 1, all + f64::from(s.much(x, y))));
    (all, all / f64::from(n))
}

const ALL: [[i32; 2]; 2] = [[-60, 100], [-60, 100]];

#[test]
fn it_leaves_the_more_the_slower_it_goes_and_time_standing_still_counts() {
    let [slow, fast] = [400.0, 200.0].map(|ms| on(&sprayed(16.0, &row(ms)), ALL[0], ALL[1]).0);
    assert!((1.9..2.1).contains(&(slow / fast)), "{slow} {fast}");
    let [short, long] = [100.0, 300.0].map(|ms| on(&sprayed(16.0, &held(ms, [0.0; 2])), ALL[0], ALL[1]).0);
    assert!((2.5..3.1).contains(&(long / short)), "{short} {long}");
}

#[test]
fn its_way_says_what_it_leaves_and_not_how_often_the_hand_was_asked() {
    let way = row(300.0);
    let few: Vec<Touch> = way.iter().step_by(5).copied().collect();
    let [all, few] = [way, few].map(|way| sprayed(16.0, &way));
    for x in [30, 40, 50] {
        let [all, few] = [&all, &few].map(|s| on(s, [x, x + 4], [18, 22]).1);
        assert!((all - few).abs() < all * 0.05, "{all} {few}");
    }
}

#[test]
fn from_farther_away_it_is_wider_and_thinner_and_less_gets_there() {
    let [near, far] = [10.0, 30.0].map(|width| sprayed(width, &row(300.0)));
    let [near_mid, far_mid] = [&near, &far].map(|s| on(s, [35, 45], [19, 21]).1);
    let [near_out, far_out] = [&near, &far].map(|s| on(s, [35, 45], [28, 30]).1);
    assert!(near_mid > 2.5 * far_mid && near_out == 0.0 && far_out > 0.0, "{near_mid} {far_mid} {far_out}");
    assert!(on(&near, ALL[0], ALL[1]).0 > 1.15 * on(&far, ALL[0], ALL[1]).0);
}

#[test]
fn its_edge_is_speckled_and_its_middle_even() {
    let s = sprayed(16.0, &row(600.0));
    let bare = |up: [i32; 2]| {
        let cells = (up[0]..up[1]).flat_map(|y| (240..400).map(move |x| (x, y)));
        cells.clone().filter(|&(x, y)| s.much(x, y) == 0).count() as f64 / cells.count() as f64
    };
    assert!(bare([156, 164]) < 0.01, "{}", bare([156, 164]));
    assert!((0.5..0.999).contains(&bare([208, 216])), "{}", bare([208, 216]));
}

#[test]
fn held_askew_its_oval_is_longer_away_from_the_can() {
    let s = sprayed(16.0, &held(400.0, [0.7, 0.0]));
    let [left, right] = [[8, 12], [28, 32]].map(|xs| on(&s, xs, [17, 23]).0);
    assert!(left > 2.0 * right, "{left} {right}");
    // Turned a quarter, it is the other way.
    let up = sprayed(16.0, &held(400.0, [0.0, 0.7]));
    assert!(on(&up, [17, 23], [8, 12]).0 > 2.0 * on(&up, [17, 23], [28, 32]).0);
}

#[test]
fn a_full_place_runs_down_the_farther_the_longer_it_is_sprayed() {
    let lowest = |ms: f64| {
        let s = sprayed(16.0, &held(ms, [0.0; 2]));
        let wet = |y: &i32| (60..260).any(|x| s.much(x, *y) > 20_000);
        (-800..160).find(wet).unwrap_or(160) as f64 / 8.0
    };
    let all = [500.0, 3_000.0, 6_000.0].map(lowest);
    assert!(all[0] > 12.0 && all[1] < 11.0 && all[2] < all[1] - 3.0, "{all:?}");
}

/// Half of a plane, as a card that lies there.
fn card() -> Spare {
    Spare::new(vec![[0.0, -400.0], [320.0, -400.0], [320.0, 800.0], [0.0, 800.0]])
}

#[test]
fn a_card_keeps_it_off_with_a_clean_edge() {
    let mut run = Run::new(Grain::ROUGH);
    run.show(0, &[Mark { stick: can(16.0), ways: vec![row(2_000.0)], spares: vec![card()] }]);
    let s = run.surface();
    assert_eq!(on(s, [0, 40], [-50, 100]).0, 0.0);
    let edge = (152..168).filter(|&y| s.much(320, y) > 10_000).count();
    assert_eq!(edge, 16, "the first cells beside it are full of paint");
}

/// It grows with its touches, and is the same as all at once; the number is the same on every computer and in the page.
#[test]
fn in_steps_or_at_once_it_is_the_same_everywhere() {
    let mark = |n: usize| {
        let way: Vec<Touch> =
            row(2_500.0).iter().map(|t| Touch { lean: [0.3, -0.2], ..*t }).chain(held(5_000.0, [0.1, 0.0])).collect();
        Mark { stick: can(14.0), ways: vec![way[..n].to_vec()], spares: vec![card()] }
    };
    let (mut grown, mut once) = (Run::new(Grain::ROUGH), Run::new(Grain::ROUGH));
    for n in 1..=23 {
        grown.show(0, &[mark(n)]);
    }
    once.show(0, &[mark(23)]);
    let hash = |run: &Run| {
        let all = run.surface().places().flat_map(|at| run.surface().picture(at));
        all.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    };
    assert_eq!(hash(&grown), hash(&once));
    assert_eq!(hash(&once), 0x6828_6b38_5883_309e, "{:#x}", hash(&once));
}
