//! Oil and acrylic: a tuft leaves furrows, runs out of paint, and oil mixes with the wet oil under it.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::{Kind, Stick, Touch};
use ludwig_paint::surface::{SIDE, Surface};

const LEMON: [u8; 3] = [246, 214, 40];
const SKY: [u8; 3] = [40, 120, 200];

fn brush(kind: Kind, colour: [u8; 3]) -> Stick {
    Stick { kind, width: 8.0, colour, worth: 1.0 }
}

fn way(from: [f64; 2], to: [f64; 2]) -> Vec<Touch> {
    let at = |t: f64| [0, 1].map(|k| from[k] + (to[k] - from[k]) * t);
    (0..=20).map(|i| at(f64::from(i) / 20.0)).map(|[x, y]| Touch { x, y, press: 0.5, ..Touch::default() }).collect()
}

fn painted(strokes: &[(Stick, Vec<Touch>)]) -> Surface {
    let mut s = Surface::default();
    strokes.iter().for_each(|(stick, way)| s.draw(stick, way, &|x, y| (x * 7 + y * 13).rem_euclid(256) as u8));
    s
}

/// A cell of the picture: red, green, blue and how much it covers.
fn seen(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    let side = SIDE as i32;
    let tile = s.picture((x.div_euclid(side), y.div_euclid(side)));
    let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize * 4;
    [tile[i], tile[i + 1], tile[i + 2], tile[i + 3]]
}

/// The mean thickness on so many cells.
fn thick(s: &Surface, xs: std::ops::Range<i32>, ys: std::ops::Range<i32>) -> f64 {
    let all: Vec<_> = ys.flat_map(|y| xs.clone().map(move |x| (x, y))).collect();
    all.iter().map(|&(x, y)| f64::from(s.thick(x, y))).sum::<f64>() / all.len() as f64
}

#[test]
fn a_tuft_leaves_furrows_along_its_way() {
    let s = painted(&[(brush(Kind::Oil, SKY), way([10.0, 20.0], [50.0, 20.0]))]);
    let apart = |step: [i32; 2]| {
        let cells = (140..180).flat_map(|y| (200..240).map(move |x| (x, y)));
        cells.map(|(x, y)| s.thick(x, y).abs_diff(s.thick(x + step[0], y + step[1])) as u64).sum::<u64>()
    };
    let (along, across) = (apart([3, 0]), apart([0, 3]));
    assert!(across > 3 * along.max(1), "{along} {across}");
}

#[test]
fn it_runs_out_of_paint_and_then_touches_only_the_peaks() {
    let s = painted(&[(brush(Kind::Oil, SKY), way([10.0, 20.0], [800.0, 20.0]))]);
    let much = |x: i32| thick(&s, x..x + 64, 145..175);
    assert!(much(200) > 1.5 * much(3_000), "{} {}", much(200), much(3_000));
    let bare =
        |x: i32| (x..x + 64).flat_map(|x| (145..175).map(move |y| (x, y))).filter(|&(x, y)| s.much(x, y) == 0).count();
    assert!(bare(200) < 20, "{}", bare(200));
    assert!((1..=400).map(|i| bare(i * 15)).any(|n| (300..1_600).contains(&n)), "nowhere half dry");
    assert_eq!(much(6_200), 0.0);
}

#[test]
fn oil_mixes_with_wet_oil_and_acrylic_covers() {
    let crossed = |kind| {
        painted(&[
            (brush(kind, LEMON), way([10.0, 20.0], [40.0, 20.0])),
            (brush(kind, SKY), way([25.0, 5.0], [25.0, 35.0])),
        ])
    };
    let green = |s: &Surface| {
        let cells = (140..180).flat_map(|y| (180..220).map(move |x| (x, y)));
        cells.filter(|&(x, y)| matches!(seen(s, x, y), [r, g, b, _] if g > r.saturating_add(20) && g > b)).count()
    };
    let [oil, acrylic] = [Kind::Oil, Kind::Acrylic].map(|kind| green(&crossed(kind)));
    assert!(oil > 300 && acrylic < 30, "{oil} {acrylic}");
    // It takes some of the yellow along, and not for ever.
    let s = crossed(Kind::Oil);
    let greens = |y: i32| (180..220).map(|x| u32::from(seen(&s, x, y)[1])).sum::<u32>();
    assert!(greens(200) > greens(262) + 200, "{} {}", greens(200), greens(262));
}

#[test]
fn a_furrow_is_light_where_it_faces_the_light_and_dark_where_it_does_not() {
    let s = painted(&[(brush(Kind::Oil, SKY), way([10.0, 20.0], [50.0, 20.0]))]);
    // The light comes from above: a cell with less paint over it than under it faces it.
    let cells = (135..185).flat_map(|y| (180..320).map(move |x| (x, y)));
    let [mut faces, mut turned] = [(0u32, 0u32); 2];
    for (x, y) in cells {
        let falls = i32::from(s.thick(x, y - 1)) - i32::from(s.thick(x, y + 1));
        let to = if falls > 30 {
            &mut faces
        } else if falls < -30 {
            &mut turned
        } else {
            continue;
        };
        *to = (to.0 + u32::from(seen(&s, x, y)[1]), to.1 + 1);
    }
    let [faces, turned] = [faces, turned].map(|(all, n)| f64::from(all) / f64::from(n));
    assert!(faces > turned * 1.2, "{faces} {turned}");
}

#[test]
fn a_stroke_that_grows_is_the_same_paint_as_one_laid_at_once() {
    for kind in [Kind::Oil, Kind::Acrylic, Kind::Knife] {
        let mark = |way: Vec<Touch>| Mark { stick: brush(kind, SKY), ways: vec![way], spares: Vec::new() };
        let under = Mark { stick: brush(kind, LEMON), ..mark(way([25.0, 5.0], [25.0, 35.0])) };
        let all = way([10.0, 20.0], [40.0, 24.0]);
        let [mut grown, mut once] = [(); 2].map(|()| Run::new(Grain::ROUGH));
        once.show(0, &[under.clone(), mark(all.clone())]);
        grown.show(0, &[under]);
        (1..=all.len()).for_each(|n| {
            grown.show(1, &[mark(all[..n].to_vec())]);
        });
        let pictures = |run: &Run| run.surface().places().map(|at| (at, run.surface().picture(at))).collect::<Vec<_>>();
        assert!(pictures(&grown) == pictures(&once), "{kind:?}");
    }
}

#[test]
fn tape_keeps_it_off_and_a_rubber_takes_it_away() {
    let tape = Spare::new(vec![[200.0, 100.0], [240.0, 100.0], [240.0, 220.0], [200.0, 220.0]]);
    let mark = |kind, spares| Mark { stick: brush(kind, SKY), ways: vec![way([10.0, 20.0], [50.0, 20.0])], spares };
    let mut run = Run::new(Grain::FINE);
    run.show(0, &[mark(Kind::Oil, vec![tape])]);
    assert_eq!(thick(run.surface(), 200..240, 130..190), 0.0);
    let was = thick(run.surface(), 260..320, 145..175);
    run.show(1, &[mark(Kind::Rubber, Vec::new())]);
    assert!(was > 30.0 && thick(run.surface(), 260..320, 145..175) < was * 0.5);
}
