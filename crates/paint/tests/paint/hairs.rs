//! Ink from a tuft: soft hair spreads under the hand, and every tuft runs dry strand by strand.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::Surface;
use std::collections::BTreeSet;

const BOTH: [Kind; 2] = [Kind::Hair, Kind::Bristle];
const INK: [u8; 3] = [24, 25, 29];

fn tuft(kind: Kind) -> Stick {
    Stick { kind, width: 6.0, colour: INK, worth: 1.0 }
}

/// Along x from 10 mm, 20 mm up.
fn way(long: f64, press: f64) -> Vec<Touch> {
    let at = |i: i32| 10.0 + long * f64::from(i) / 40.0;
    (0..=40).map(|i| Touch { x: at(i), y: 20.0, press, ..Touch::default() }).collect()
}

fn tooth(x: i32, y: i32) -> u8 {
    (x * 7 + y * 13).rem_euclid(256) as u8
}

fn drawn(kind: Kind, long: f64, press: f64) -> Surface {
    let mut s = Surface::default();
    s.draw(&tuft(kind), &way(long, press), &tooth);
    s
}

/// The cells with ink on them, of 64 along the way from `x`, row by row from the lowest.
fn rows(s: &Surface, x: i32) -> Vec<usize> {
    (100..220).map(|y| (x..x + 64).filter(|&x| s.much(x, y) > 0).count()).collect()
}

fn inked(s: &Surface, x: i32) -> usize {
    rows(s, x).iter().sum()
}

#[test]
fn soft_hair_spreads_under_the_hand_and_bristles_stay_as_wide() {
    let wide = |kind, press| rows(&drawn(kind, 30.0, press), 180).iter().filter(|n| **n > 0).count();
    let [light, half, hard] = [0.2, 0.5, 1.0].map(|press| wide(Kind::Hair, press));
    // Half a hand makes it as wide as it is called: 48 cells.
    assert!((46..=51).contains(&half), "{half}");
    assert!(light * 2 <= half && hard * 2 >= half * 3, "{light} {half} {hard}");
    let [light, hard] = [0.2, 1.0].map(|press| wide(Kind::Bristle, press));
    assert!(light.abs_diff(hard) <= 2 && (46..=51).contains(&hard), "{light} {hard}");
}

#[test]
fn it_runs_dry_strand_by_strand_and_then_leaves_nothing() {
    for kind in BOTH {
        let s = drawn(kind, 800.0, 0.5);
        let first = inked(&s, 120);
        assert!(first > 46 * 64, "{kind:?}: a full tuft leaves nothing bare, {first}");
        let later: Vec<_> = (1..98).map(|i| rows(&s, 120 + 64 * i)).collect();
        // Somewhere one strand is dry and another one full: streaks along the way.
        let streaks = |r: &&Vec<usize>| {
            r.iter().filter(|n| **n == 64).count() > 5 && r[38..82].iter().filter(|n| **n < 10).count() > 5
        };
        assert!(later.iter().filter(streaks).count() > 2, "{kind:?}");
        assert_eq!(inked(&s, 6_200), 0, "{kind:?}");
    }
    // Bristles hold less than hair.
    let until = |kind| (0..98).take_while(|i| inked(&drawn(kind, 800.0, 0.5), 120 + 64 * i) > 1_500).count();
    assert!(until(Kind::Bristle) < until(Kind::Hair));
}

#[test]
fn under_a_light_hand_it_goes_over_the_hills_alone() {
    let share = |press| {
        let s = drawn(Kind::Bristle, 20.0, press);
        inked(&s, 160) as f64 / (48.0 * 64.0)
    };
    let [light, full] = [0.1, 0.6].map(share);
    assert!(light < 0.85 && light > 0.3 && full > 0.95, "{light} {full}");
}

#[test]
fn ink_has_no_thickness_and_covers() {
    for kind in BOTH {
        let mut s = drawn(kind, 30.0, 0.5);
        assert_eq!(s.thick(200, 160), 0);
        let was = s.much(200, 160);
        s.draw(&tuft(kind), &way(30.0, 0.5), &tooth);
        assert_eq!(s.much(200, 160), was, "{kind:?}: twice is as dark as once");
        s.draw(&Stick { colour: [200, 40, 30], ..tuft(kind) }, &way(30.0, 0.5), &tooth);
        let side = 64;
        let cell = ((160 % side) * side + 200 % side) as usize * 4;
        let seen = s.picture((200 / side, 160 / side));
        assert!(seen[cell] > 180 && seen[cell + 1] < 60, "{kind:?}: {:?}", &seen[cell..cell + 4]);
    }
}

/// The colours of the picture of one tile, without how much they cover.
fn tones(s: &Surface) -> BTreeSet<u8> {
    s.picture((4, 2)).chunks(4).filter(|c| c[3] > 0).map(|c| c[0]).collect()
}

#[test]
fn ink_lies_flat_on_the_hills_and_chalk_over_it_does_not() {
    for kind in BOTH {
        let red = Stick { colour: [200, 40, 30], ..tuft(kind) };
        let mut s = Surface::default();
        s.draw(&red, &way(40.0, 0.9), &tooth);
        assert_eq!(tones(&s), BTreeSet::from([200]), "{kind:?}");
        s.draw(&Stick { kind: Kind::Chalk, ..red }, &way(40.0, 0.9), &tooth);
        assert!(tones(&s).len() > 20, "{kind:?}");
    }
}

#[test]
fn bristles_begin_with_a_straight_edge() {
    let s = drawn(Kind::Bristle, 30.0, 0.5);
    let first = |y: i32| (0..200).find(|&x| s.much(x, y) > 0).unwrap();
    let all: Vec<_> = (142..178).map(first).collect();
    assert!(all.iter().max().unwrap() - all.iter().min().unwrap() <= 6, "{all:?}");
}

#[test]
fn a_stroke_that_grows_is_the_same_ink_as_one_laid_at_once() {
    for kind in BOTH {
        let mark = |way: Vec<Touch>| Mark { stick: tuft(kind), ways: vec![way], spares: Vec::new() };
        // The hand swells and turns.
        let all: Vec<_> = (0..=60)
            .map(f64::from)
            .map(|i| Touch {
                x: 10.0 + i,
                y: 20.0 + (i - 30.0) * (i - 30.0) / 60.0,
                press: 0.1 + i / 70.0,
                ..Touch::default()
            })
            .collect();
        let [mut grown, mut once] = [(); 2].map(|()| Run::new(Grain::ROUGH));
        once.show(0, &[mark(all.clone())]);
        (1..=all.len()).for_each(|n| {
            grown.show(0, &[mark(all[..n].to_vec())]);
        });
        let pictures = |run: &Run| run.surface().places().map(|at| (at, run.surface().picture(at))).collect::<Vec<_>>();
        assert!(pictures(&grown) == pictures(&once), "{kind:?}");
    }
}

#[test]
fn tape_keeps_it_off_and_a_rubber_takes_it_away() {
    let tape = Spare::new(vec![[200.0, 100.0], [264.0, 100.0], [264.0, 220.0], [200.0, 220.0]]);
    for kind in BOTH {
        let mark = |kind, spares| Mark { stick: tuft(kind), ways: vec![way(40.0, 0.9)], spares };
        let mut run = Run::new(Grain::FINE);
        run.show(0, &[mark(kind, vec![tape.clone()])]);
        assert_eq!(inked(run.surface(), 200), 0);
        let much = |run: &Run| (150..170).map(|y| u32::from(run.surface().much(300, y))).sum::<u32>();
        let was = much(&run);
        run.show(1, &[mark(Kind::Rubber, Vec::new())]);
        assert!(was > 100_000 && much(&run) * 2 < was, "{kind:?}: {was} {}", much(&run));
    }
}
