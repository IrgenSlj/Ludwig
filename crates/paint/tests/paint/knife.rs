//! The palette knife: it lays thick and flat, runs out soon, and what it scrapes goes before it and to its sides.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::Surface;

const WHITE: [u8; 3] = [245, 243, 236];
const RED: [u8; 3] = [190, 40, 30];

fn stick(kind: Kind, width: f64, colour: [u8; 3]) -> Stick {
    Stick { kind, width, colour, worth: 1.0 }
}

fn way(from: [f64; 2], to: [f64; 2], press: f64) -> Vec<Touch> {
    let at = |t: f64| [0, 1].map(|k| from[k] + (to[k] - from[k]) * t);
    (0..=40).map(|i| at(f64::from(i) / 40.0)).map(|[x, y]| Touch { x, y, press, ..Touch::default() }).collect()
}

fn draw(s: &mut Surface, stick: &Stick, way: &[Touch]) {
    s.draw(stick, way, &|_, _| 128);
}

fn all(s: &Surface, xs: std::ops::Range<i32>, ys: std::ops::Range<i32>) -> Vec<f64> {
    ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| f64::from(s.thick(x, y))).collect()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

#[test]
fn it_lays_thicker_and_flatter_than_a_brush() {
    let [brush, knife] = [Kind::Oil, Kind::Knife].map(|kind| {
        let mut s = Surface::default();
        draw(&mut s, &stick(kind, 10.0, RED), &way([10.0, 20.0], [40.0, 20.0], 0.5));
        let [cells, above] = [140..180, 141..181].map(|ys| all(&s, 120..220, ys));
        let rough = cells.iter().zip(above).map(|(a, b)| (a - b).abs()).sum::<f64>() / cells.len() as f64;
        (mean(&cells), rough / mean(&cells))
    });
    assert!(knife.0 > 1.4 * brush.0 && knife.1 < brush.1, "{brush:?} {knife:?}");
}

/// Its paint is gone long before it comes to the red, which it then only moves.
#[test]
fn what_it_scrapes_is_not_lost() {
    let mut s = Surface::default();
    draw(&mut s, &stick(Kind::Oil, 12.0, RED), &way([200.0, 2.0], [200.0, 38.0], 0.5));
    let whole = || (1_400..2_400, 0..330);
    let (xs, ys) = whole();
    let before = all(&s, xs, ys);
    draw(&mut s, &stick(Kind::Knife, 10.0, WHITE), &way([20.0, 20.0], [215.0, 20.0], 0.9));
    let (xs, ys) = whole();
    let after = all(&s, xs, ys);
    let [was, is] = [&before, &after].map(|v| v.iter().sum::<f64>());
    assert!((was - is).abs() < 1.0, "{was} {is}");
    // Where the red was it lies thin now, and beyond there is a ridge of it.
    let under = mean(&all(&s, 1_580..1_620, 140..180));
    assert!(under < 60.0, "{under}");
    let ridge = all(&s, 1_650..1_760, 120..200).into_iter().fold(0.0, f64::max);
    assert!(ridge > 300.0, "{ridge}");
}

#[test]
fn a_light_hand_leaves_more_than_a_firm_one() {
    let [light, firm] = [0.15, 0.95].map(|press| {
        let mut s = Surface::default();
        draw(&mut s, &stick(Kind::Knife, 10.0, RED), &way([10.0, 20.0], [30.0, 20.0], press));
        mean(&all(&s, 120..180, 140..180))
    });
    assert!(light > 1.3 * firm && firm > 20.0, "{light} {firm}");
}

/// On bare paper its paint is its own colour everywhere, and over another paint mostly.
#[test]
fn its_colour_is_clean_on_paper_and_covers_what_lies_there() {
    let mut s = Surface::default();
    draw(&mut s, &stick(Kind::Oil, 12.0, RED), &way([20.0, 2.0], [20.0, 38.0], 0.5));
    draw(&mut s, &stick(Kind::Knife, 10.0, WHITE), &way([8.0, 20.0], [36.0, 20.0], 0.4));
    let green = |x: i32, y: i32| {
        let tile = s.picture((x.div_euclid(64), y.div_euclid(64)));
        tile[((y.rem_euclid(64) * 64 + x.rem_euclid(64)) * 4 + 1) as usize]
    };
    let darkest =
        |xs: std::ops::Range<i32>| xs.flat_map(|x| (140..180).map(move |y| (x, y))).map(|(x, y)| green(x, y)).min();
    assert!(
        darkest(80..105) > Some(140) && darkest(225..270) > Some(140),
        "{:?} {:?}",
        darkest(80..105),
        darkest(225..270)
    );
    let over: Vec<f64> = (140..180).map(|y| f64::from(green(160, y))).collect();
    assert!(mean(&over) > 170.0, "{}", mean(&over));
}

/// It scrapes paint right up to a tape, and none of it gets under that.
#[test]
fn nothing_is_pushed_under_tape() {
    let tape = Spare::new(vec![[200.0, 100.0], [240.0, 100.0], [240.0, 220.0], [200.0, 220.0]]);
    let mark = |stick, way, spares| Mark { stick, ways: vec![way], spares };
    let mut run = Run::new(Grain::FINE);
    run.show(
        0,
        &[
            mark(stick(Kind::Oil, 10.0, RED), way([21.0, 5.0], [21.0, 35.0], 0.5), vec![tape.clone()]),
            mark(stick(Kind::Knife, 10.0, WHITE), way([14.0, 20.0], [40.0, 20.0], 0.9), vec![tape]),
        ],
    );
    assert_eq!(all(run.surface(), 200..240, 100..220).iter().sum::<f64>(), 0.0);
    assert!(mean(&all(run.surface(), 245..300, 145..175)) > 20.0);
}
