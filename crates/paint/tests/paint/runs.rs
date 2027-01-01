//! However a run of strokes was shown, in steps, taken back or all at once, its paint is the same to the bit.

use ludwig_paint::grain::Grain;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::stick::{Kind, Stick, Touch};
use std::collections::BTreeMap;

fn mark(kind: Kind, colour: [u8; 3], from: [f64; 2], step: [f64; 2], touches: usize) -> Mark {
    let at = |i: usize| {
        let i = i as f64;
        Touch { x: from[0] + step[0] * i, y: from[1] + step[1] * i, press: 0.3 + 0.02 * i, ..Touch::default() }
    };
    Mark {
        stick: Stick { kind, width: 3.0, colour, worth: 1.0 },
        ways: vec![(0..touches).map(at).collect()],
        spares: Vec::new(),
    }
}

/// Three that cross, left of zero and below it too.
fn three() -> [Mark; 3] {
    [
        mark(Kind::Chalk, [240, 240, 235], [-10.0, -6.0], [1.1, 0.7], 20),
        mark(Kind::Pastel, [200, 90, 40], [-10.0, 6.0], [1.0, -0.6], 20),
        mark(Kind::Charcoal, [30, 30, 32], [0.0, -9.0], [0.05, 0.9], 20),
    ]
}

type Pictures = BTreeMap<(i32, i32), Vec<u8>>;

fn pictures(run: &Run) -> Pictures {
    run.surface().places().map(|at| (at, run.surface().picture(at))).collect()
}

fn fresh(marks: &[Mark]) -> Pictures {
    let mut run = Run::new(Grain::ROUGH);
    run.show(0, marks);
    pictures(&run)
}

/// Shows the next step, and has a page that follows only the tiles it is told of.
fn step(run: &mut Run, page: &mut Pictures, keep: usize, new: &[Mark]) {
    for at in run.show(keep, new) {
        if run.surface().has(at) {
            page.insert(at, run.surface().picture(at));
        } else {
            page.remove(&at);
        }
    }
}

#[test]
fn a_stroke_that_grows_is_the_stroke_and_a_page_told_of_its_tiles_has_all() {
    let marks = three();
    let (mut run, mut page) = (Run::new(Grain::ROUGH), Pictures::new());
    step(&mut run, &mut page, 0, &marks[..2]);
    for n in 1..=marks[2].ways[0].len() {
        let part = Mark { ways: vec![marks[2].ways[0][..n].to_vec()], ..marks[2].clone() };
        step(&mut run, &mut page, 2, &[part]);
    }
    assert_eq!(page, fresh(&marks));
    assert_eq!(pictures(&run), page);
}

#[test]
fn the_end_of_a_stroke_may_change_when_the_hand_lifts() {
    let marks = three();
    let (mut run, mut page) = (Run::new(Grain::ROUGH), Pictures::new());
    step(&mut run, &mut page, 0, &marks);
    let mut lifted = marks.clone();
    lifted[2].ways[0].last_mut().unwrap().press = 0.1;
    step(&mut run, &mut page, 2, &lifted[2..]);
    assert_eq!(page, fresh(&lifted));
}

#[test]
fn a_stroke_taken_back_leaves_no_trace_wherever_it_lay() {
    let marks = three();
    for gone in 0..3 {
        let (mut run, mut page) = (Run::new(Grain::ROUGH), Pictures::new());
        step(&mut run, &mut page, 0, &marks);
        let mut left = marks.to_vec();
        left.remove(gone);
        step(&mut run, &mut page, gone, &left[gone..]);
        assert_eq!(page, fresh(&left), "without {gone}");
        // And back again, as by a second undo.
        step(&mut run, &mut page, gone, &marks[gone..]);
        assert_eq!(page, fresh(&marks), "with {gone} again");
    }
}

/// Each Undo in a frame of its own, as a hand presses it (2027-01-01: the second one left its paint).
#[test]
fn strokes_taken_back_one_after_the_other_leave_no_trace() {
    let marks = three();
    let (mut run, mut page) = (Run::new(Grain::ROUGH), Pictures::new());
    step(&mut run, &mut page, 0, &marks);
    for left in [2, 1, 0] {
        step(&mut run, &mut page, left, &[]);
        assert_eq!(page, fresh(&marks[..left]), "{left} left");
    }
    step(&mut run, &mut page, 0, &marks);
    assert_eq!(page, fresh(&marks), "all again");
}

#[test]
fn what_is_shown_again_changes_nothing() {
    let marks = three();
    let mut run = Run::new(Grain::ROUGH);
    assert!(!run.show(0, &marks).is_empty());
    assert!(run.show(3, &[]).is_empty() && run.show(0, &marks).is_empty() && run.show(1, &marks[1..]).is_empty());
    assert_eq!(run.marks(), marks);
}

/// The number that native and wasm both have to come to.
#[test]
fn the_bits_are_these_on_every_target() {
    let bytes = fresh(&three()).into_values().flatten();
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    assert_eq!(hash, 0x4be8_5adc_20b2_bd55, "{hash:#x}");
}
