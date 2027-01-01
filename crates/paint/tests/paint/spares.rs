//! Tape on the paper: a stroke leaves the cells under it as they are, to the cell, and is as it was beside it.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::spare::Spare;
use ludwig_paint::stick::{Kind, Stick, Touch};

/// A strip that lies askew over the stroke, in cells.
const STRIP: [[f32; 2]; 4] = [[90.0, 10.0], [120.0, 10.0], [140.0, 90.0], [110.0, 90.0]];
const KINDS: [Kind; 4] = [Kind::Chalk, Kind::Pastel, Kind::Charcoal, Kind::Rubber];

fn mark(kind: Kind, colour: [u8; 3], touches: i32, spares: &[[[f32; 2]; 4]]) -> Mark {
    let way = (0..=touches).map(|i| Touch { x: 5.0 + f64::from(i), y: 6.0, press: 0.7, ..Touch::default() }).collect();
    let stick = Stick { kind, width: 4.0, colour, worth: 1.0 };
    Mark { stick, ways: vec![way], spares: spares.iter().map(|s| Spare::new(s.to_vec())).collect() }
}

fn run(marks: &[Mark]) -> Run {
    let mut run = Run::new(Grain::FINE);
    run.show(0, marks);
    run
}

/// Whether the middle of a cell lies in the strip, whose sides lean by a cell in four.
fn under(x: i32, y: i32) -> bool {
    let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
    let left = 90.0 + (y - 10.0) / 4.0;
    (10.0..90.0).contains(&y) && (left..left + 30.0).contains(&x)
}

#[test]
fn nothing_reaches_the_cells_under_a_tape_and_those_far_from_it_are_as_without() {
    let first = mark(Kind::Pastel, [30, 60, 200], 20, &[]);
    let was = run(std::slice::from_ref(&first));
    for kind in KINDS {
        let after = |spares: &[_]| run(&[first.clone(), mark(kind, [220, 180, 40], 20, spares)]);
        let (bare, taped) = (after(&[]), after(&[STRIP]));
        let mut changed = 0;
        for (x, y) in (20..80).flat_map(|y| (20..220).map(move |x| (x, y))) {
            let [was, bare, taped] = [&was, &bare, &taped].map(|r| r.surface().much(x, y));
            if under(x, y) {
                assert_eq!(taped, was, "{kind:?} under the tape at {x}, {y}");
                changed += u32::from(bare != was);
            } else if x < 60 {
                assert_eq!(taped, bare, "{kind:?} far from it at {x}, {y}");
            }
        }
        assert!(changed > 300, "{kind:?} would have changed the cells there: {changed}");
    }
}

#[test]
fn a_stroke_over_a_tape_grows_as_if_drawn_at_once_and_the_bits_are_the_same_everywhere() {
    let mut grown = Run::new(Grain::FINE);
    for touches in [1, 7, 12, 20] {
        grown.show(0, &[mark(Kind::Chalk, [200, 40, 30], touches, &[STRIP])]);
    }
    let whole = run(&[mark(Kind::Chalk, [200, 40, 30], 20, &[STRIP])]);
    let bits = |run: &Run| {
        let mix = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        run.surface().places().flat_map(|at| run.surface().picture(at)).fold(0xcbf2_9ce4_8422_2325, mix)
    };
    assert_eq!(bits(&grown), bits(&whole));
    assert_eq!(bits(&whole), 0x0a0e_2ac7_da6b_844d, "{:#018x}", bits(&whole));
    // A tape that it comes to on its way is told of as it comes near: what lies far behind is not worked out again.
    let far = STRIP.map(|[x, y]| [x + 128.0, y]);
    let shown = |touches, spares: &[_]| mark(Kind::Chalk, [200, 40, 30], touches, spares);
    let mut grown = run(&[shown(17, &[])]);
    let changed = grown.show(0, &[shown(40, &[far])]);
    assert_eq!(bits(&grown), bits(&run(&[shown(40, &[far])])));
    assert!(grown.surface().has((0, 0)) && !changed.contains(&(0, 0)), "{changed:?}");
    // The tape was not there as it began: that is another stroke.
    let other = mark(Kind::Chalk, [200, 40, 30], 20, &[]);
    grown.show(0, &[shown(20, &[STRIP])]);
    grown.show(0, std::slice::from_ref(&other));
    assert_eq!(bits(&grown), bits(&run(&[other])));
}
