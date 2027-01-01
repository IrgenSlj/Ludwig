//! Water on the paper: it carries paint, runs together while it is wet, and dries with a dark rim. None of the paint is made or lost.

use ludwig_paint::grain::Grain;
use ludwig_paint::stick::Touch;
use ludwig_paint::water::{Brush, CELL_MM, Water};

const BLUE: [i32; 3] = [96_000, 40_000, 12_000];
const RED: [i32; 3] = [12_000, 60_000, 96_000];

fn touch(x: f64, y: f64) -> Touch {
    Touch { x, y, press: 0.5, ..Touch::default() }
}

/// A stroke from one place to another, all at once.
fn lay(water: &mut Water, stroke: u32, paint: [i32; 3], from: (f64, f64), to: (f64, f64)) {
    let brush = Brush { width: 20.0, paint };
    let (a, b) = (touch(from.0, from.1), touch(to.0, to.1));
    water.lay(stroke, &brush, &[], &a, &a);
    water.lay(stroke, &brush, &[], &a, &b);
}

fn dry(water: &mut Water) -> u32 {
    let mut steps = 0;
    while water.wet() {
        water.go(1);
        steps += 1;
        assert!(steps < 5000, "it dries some time");
    }
    steps
}

/// The mean of a colour over the cells whose place in mm is as told.
fn mean(water: &Water, k: usize, within: impl Fn(f64, f64) -> bool) -> f64 {
    let (mut sum, mut n) = (0.0, 0);
    for (x, y) in (-80..240).flat_map(|y| (-80..240).map(move |x| (x, y))) {
        if within((f64::from(x) + 0.5) * CELL_MM, (f64::from(y) + 0.5) * CELL_MM) {
            sum += f64::from(water.paint(x, y)[k]);
            n += 1;
        }
    }
    sum / f64::from(n.max(1))
}

fn all(water: &Water) -> [i64; 3] {
    let mut sum = [0; 3];
    for (x, y) in (-400..400).flat_map(|y| (-400..400).map(move |x| (x, y))) {
        water.paint(x, y).iter().zip(&mut sum).for_each(|(v, sum)| *sum += i64::from(*v));
    }
    sum
}

/// How far from the middle of a stroke along y = 20 from x = 20 to 60 mm.
fn off(x: f64, y: f64) -> f64 {
    let over = (x - x.clamp(20.0, 60.0)).abs();
    (over * over + (y - 20.0) * (y - 20.0)).sqrt()
}

#[test]
fn it_dries_with_a_rim_darker_than_its_middle_and_keeps_all_its_paint() {
    for grain in [Grain::SMOOTH, Grain::ROUGH] {
        let mut water = Water::new(grain);
        lay(&mut water, 1, BLUE, (20.0, 20.0), (60.0, 20.0));
        let laid = all(&water);
        assert!(laid.iter().all(|v| *v > 0));
        let steps = dry(&mut water);
        assert!((200..1500).contains(&steps), "dry after {steps} steps");
        assert_eq!(all(&water), laid);
        let (middle, rim) =
            (mean(&water, 0, |x, y| off(x, y) < 6.0), mean(&water, 0, |x, y| (8.5..9.7).contains(&off(x, y))));
        assert!(rim > 1.25 * middle && middle > 0.5 * 96_000.0, "{grain:?}: middle {middle}, rim {rim}");
        assert!(mean(&water, 0, |x, y| off(x, y) > 11.5) == 0.0, "it stays where the brush was");
    }
}

#[test]
fn two_wet_strokes_run_into_each_other_and_over_a_dry_one_a_new_one_lies_with_a_rim_of_its_own() {
    let beyond = |x: f64, y: f64| (31.0..33.0).contains(&y) && (30.0..50.0).contains(&x);
    let [wet, late] = [false, true].map(|waits| {
        let mut water = Water::new(Grain::ROUGH);
        lay(&mut water, 1, BLUE, (20.0, 20.0), (60.0, 20.0));
        if waits {
            dry(&mut water);
        }
        let before = mean(&water, 0, beyond);
        lay(&mut water, 2, RED, (20.0, 34.0), (60.0, 34.0));
        let laid = mean(&water, 0, beyond);
        dry(&mut water);
        assert_eq!(before, 0.0);
        (mean(&water, 0, beyond) / laid, water)
    });
    assert!(wet.0 > 1.5 && late.0 < 1.4, "blue that came over: {} wet, {} dry", wet.0, late.0);
    // The later stroke's own rim lies within the first one.
    let red = |from: f64| mean(&late.1, 2, |x, y| (30.0..50.0).contains(&x) && (from..from + 1.2).contains(&y));
    assert!(red(24.3) > red(28.0) + 10_000.0, "{} {}", red(24.3), red(28.0));
}

#[test]
fn a_stroke_lays_its_paint_once_however_often_it_comes_by() {
    let mut once = Water::new(Grain::FINE);
    lay(&mut once, 1, BLUE, (20.0, 20.0), (60.0, 20.0));
    let mut thrice = once.clone();
    lay(&mut thrice, 1, BLUE, (60.0, 20.0), (20.0, 20.0));
    assert_eq!(all(&once), all(&thrice));
    lay(&mut thrice, 2, BLUE, (60.0, 20.0), (20.0, 20.0));
    assert_eq!(all(&once).map(|v| 2 * v), all(&thrice));
}

/// A field laid row by row, as a hand does it, is one wash if the hand goes on; if each row is dry before the next one comes, they show.
#[test]
fn rows_laid_one_after_the_other_dry_as_one_field() {
    for grain in [Grain::SMOOTH, Grain::ROUGH] {
        let [goes_on, rests] = [120, 1200].map(|between| {
            let mut water = Water::new(grain);
            for row in 0..4 {
                let y = 20.0 + 16.0 * f64::from(row);
                lay(&mut water, row + 1, BLUE, (20.0, y), (60.0, y));
                water.go(between);
            }
            dry(&mut water);
            // The darkest line along the rows against the whole, away from the field's own edge.
            let line = |y: f64| mean(&water, 0, |x, at| (28.0..52.0).contains(&x) && (y..y + 1.0).contains(&at));
            let lines: Vec<f64> = (18..70).map(|y| line(f64::from(y))).collect();
            lines.iter().copied().fold(0.0, f64::max) * lines.len() as f64 / lines.iter().sum::<f64>()
        });
        assert!(goes_on < 1.25 && rests > 1.6, "{grain:?}: darkest line {goes_on}, and with rests {rests}");
    }
}

/// Two paints that touch while both are wet bleed into each other: how much of the one there is falls slowly across the seam.
#[test]
fn wet_paints_that_touch_have_no_hard_seam() {
    let mut water = Water::new(Grain::ROUGH);
    lay(&mut water, 1, BLUE, (20.0, 20.0), (60.0, 20.0));
    water.go(60);
    lay(&mut water, 2, RED, (20.0, 38.0), (60.0, 38.0));
    dry(&mut water);
    // The share of the blue in all the paint of a line, by its red part: 0.89 in blue alone, 0.11 in red.
    let share = |y: i32| {
        let of =
            |k| mean(&water, k, |x, at| (30.0..50.0).contains(&x) && (f64::from(y)..f64::from(y) + 1.0).contains(&at));
        of(0) / (of(0) + of(2))
    };
    let between = (10..48).filter(|y| (0.2..0.8).contains(&share(*y))).count();
    assert!((5..14).contains(&between), "the seam is {between} mm wide");
    assert!(share(14) > 0.87 && share(44) < 0.13, "far from it each is itself: {} {}", share(14), share(44));
}

/// Deep water comes to rest: in a pool of several coats no cell differs much from those beside it.
#[test]
fn a_deep_pool_lies_still() {
    let mut water = Water::new(Grain::FINE);
    for coat in 0..4 {
        lay(&mut water, coat + 1, BLUE, (20.0, 20.0), (60.0, 20.0));
        water.go(30);
    }
    let at = |x: i32, y: i32| f64::from(water.paint(x, y)[0]);
    let cells = || (30..50).flat_map(|y| (50..110).map(move |x| (x, y)));
    let off =
        cells().map(|(x, y)| (at(x, y) - (at(x + 1, y) + at(x - 1, y) + at(x, y + 1) + at(x, y - 1)) / 4.0).abs());
    let (most, whole) = (off.fold(0.0, f64::max), cells().map(|(x, y)| at(x, y)).sum::<f64>() / 1200.0);
    assert!(most < 0.05 * whole, "{most} of {whole}");
}

/// The cells grow with the water: wherever a deep dab lies by the first and runs over its edge, there are enough, and time goes on.
#[test]
fn a_dab_at_any_distance_from_another_dries() {
    for off in 20..60 {
        let mut water = Water::new(Grain::SMOOTH);
        let brush = Brush { width: 4.0, paint: BLUE };
        for (stroke, at) in [(1, 0.0), (2, -f64::from(off) * CELL_MM), (3, -f64::from(off) * CELL_MM)] {
            water.lay(stroke, &brush, &[], &touch(at, at), &touch(at, at));
        }
        dry(&mut water);
    }
}

#[test]
fn played_in_slices_or_at_once_it_is_the_same_everywhere() {
    let play = |slice: u32| {
        let mut water = Water::new(Grain::ROUGH);
        lay(&mut water, 1, BLUE, (-20.0, -10.0), (30.0, 25.0));
        (0..60 / slice).for_each(|_| water.go(slice));
        lay(&mut water, 2, RED, (40.0, 0.0), (40.0, 30.0));
        (0..2400 / slice).for_each(|_| water.go(slice));
        assert!(!water.wet());
        lay(&mut water, 3, BLUE, (80.0, 60.0), (80.0, 60.0));
        water.go(120);
        let cells = (-80..240).flat_map(|y| (-80..240).map(move |x| (x, y)));
        cells
            .flat_map(|(x, y)| water.paint(x, y))
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, v| (h ^ u64::from(v as u32)).wrapping_mul(0x0000_0100_0000_01b3))
    };
    let whole = play(60);
    assert_eq!(play(1), whole);
    assert_eq!(play(12), whole);
    assert_eq!(whole, 0x4f41_1062_428f_efeb, "{whole:#018x}");
}
