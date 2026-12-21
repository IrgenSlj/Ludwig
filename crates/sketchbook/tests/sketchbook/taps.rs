//! Multi-tap counting and the pen latch, replayed from recorded event traces.

use ludwig_sketchbook::Point2;
use ludwig_sketchbook::taps::{Latch, LiftOn, PenStep, Pointer, TAP_GAP_MS, TAP_GAP_RANGE, TapRules, Taps};

/// One recorded pointer event: press (with the system's click count, 0 for none), move while pressed, release, or a
/// timer tick. Times in ms, positions px.
#[derive(Clone, Copy)]
enum Ev {
    Down(Pointer, f64, [f64; 2]),
    Told(Pointer, f64, [f64; 2], u32),
    Move([f64; 2]),
    Up(f64),
    Tick(f64),
}

/// What the recognizer reported for each event: the press's count, the release's tap count, or a settled series.
#[derive(Debug, PartialEq)]
enum Out {
    Press(u32),
    Tap(Option<u32>),
    Settled(u32),
    Nothing,
}

fn press(t: &mut Taps, p: Pointer, ms: f64, at: [f64; 2], system: u32) -> u32 {
    t.down_with(TapRules::of(p), p, ms, Point2::new(at[0], at[1]), system)
}

fn replay(trace: &[Ev]) -> Vec<Out> {
    let mut t = Taps::new();
    trace
        .iter()
        .map(|e| match *e {
            Ev::Down(p, ms, at) => Out::Press(press(&mut t, p, ms, at, 0)),
            Ev::Told(p, ms, at, n) => Out::Press(press(&mut t, p, ms, at, n)),
            Ev::Move(at) => {
                t.moved(Point2::new(at[0], at[1]));
                Out::Nothing
            }
            Ev::Up(ms) => Out::Tap(t.up(ms)),
            Ev::Tick(ms) => t.settle(ms).map_or(Out::Nothing, Out::Settled),
        })
        .collect()
}

use Ev::*;
use Pointer::*;

#[test]
fn a_double_tap_counts_two_at_the_second_press() {
    let out = replay(&[
        Down(Mouse, 0.0, [100.0, 100.0]),
        Up(80.0),
        Down(Mouse, 180.0, [104.0, 98.0]),
        Up(260.0),
        Tick(900.0),
    ]);
    assert_eq!(out, [Out::Press(1), Out::Tap(Some(1)), Out::Press(2), Out::Tap(Some(2)), Out::Settled(2)]);
}

#[test]
fn the_gap_runs_from_the_release_so_a_slow_hand_still_pairs() {
    // Each click held 300 ms and a 450 ms pause: 750 ms press to press, a double click all the same.
    let slow = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(300.0), Down(Mouse, 750.0, [1.0, 0.0])]);
    assert_eq!(slow[2], Out::Press(2));
    // A trackpad tap sends press and release together; a quick pair is a pair.
    let tapped = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Down(Mouse, 120.0, [0.0, 0.0]), Up(120.0)]);
    assert_eq!(tapped[2], Out::Press(2));
    // A pause longer than the gap starts again.
    let paused = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(100.0), Down(Mouse, 601.0, [0.0, 0.0])]);
    assert_eq!(paused[2], Out::Press(1));
}

#[test]
fn too_slow_too_far_or_another_pointer_starts_again() {
    let slow = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Down(Mouse, 501.0, [0.0, 0.0])]);
    assert_eq!(slow[2], Out::Press(1));
    let far = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Down(Mouse, 100.0, [30.0, 0.0])]);
    assert_eq!(far[2], Out::Press(1));
    // 30 px is within a pen's radius.
    let pen = replay(&[Down(Pen, 0.0, [0.0, 0.0]), Up(0.0), Down(Pen, 100.0, [30.0, 0.0])]);
    assert_eq!(pen[2], Out::Press(2));
    let other = replay(&[Down(Pen, 0.0, [0.0, 0.0]), Up(0.0), Down(Touch, 100.0, [0.0, 0.0])]);
    assert_eq!(other[2], Out::Press(1));
}

#[test]
fn the_system_click_count_pairs_what_the_rules_here_miss() {
    // Slower than the gap, or a click that wobbled past the slop: the system says double, and is believed.
    let slow = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(50.0), Told(Mouse, 800.0, [0.0, 0.0], 2)]);
    assert_eq!(slow[2], Out::Press(2));
    let wobble = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Move([9.0, 0.0]), Up(60.0), Told(Mouse, 200.0, [9.0, 0.0], 2)]);
    assert_eq!(wobble[3], Out::Press(2));
    // Never past two seconds, another pointer, or the radius; and a system count of one changes nothing.
    let stale = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Told(Mouse, 2_500.0, [0.0, 0.0], 2)]);
    assert_eq!(stale[2], Out::Press(1));
    let far = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Told(Mouse, 200.0, [60.0, 0.0], 2)]);
    assert_eq!(far[2], Out::Press(1));
    let one = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Told(Mouse, 700.0, [0.0, 0.0], 1)]);
    assert_eq!(one[2], Out::Press(1));
}

#[test]
fn a_press_that_moved_is_a_drag_and_never_a_tap() {
    let out = replay(&[
        Down(Pen, 0.0, [0.0, 0.0]),
        Move([4.0, 0.0]),
        Move([60.0, 10.0]),
        Up(100.0),
        Down(Pen, 150.0, [2.0, 0.0]),
        Up(200.0),
    ]);
    assert_eq!(out[3], Out::Tap(None), "the stroke is kept as a stroke");
    assert_eq!(out[4], Out::Press(1), "a tap right after a stroke does not pair with it");
    // Jitter within the slop is still a tap.
    let jitter = replay(&[Down(Pen, 0.0, [0.0, 0.0]), Move([6.0, 5.0]), Up(50.0)]);
    assert_eq!(jitter[2], Out::Tap(Some(1)));
}

#[test]
fn a_single_tap_settles_only_after_the_gap_from_its_release_and_while_up() {
    let out = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(200.0), Tick(500.0), Tick(700.0), Tick(701.0), Tick(2_000.0)]);
    assert_eq!(out[2..], [Out::Nothing, Out::Nothing, Out::Settled(1), Out::Nothing]);
    let held = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Tick(5_000.0)]);
    assert_eq!(held[1], Out::Nothing, "a long press is not a tap yet");
    let dragged = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Move([40.0, 0.0]), Up(50.0), Tick(900.0)]);
    assert_eq!(dragged[3], Out::Nothing);
    // Once settled, the rules here no longer pair with it, whatever the clocks say.
    let late = replay(&[Down(Mouse, 0.0, [0.0, 0.0]), Up(0.0), Tick(600.0), Down(Mouse, 400.0, [0.0, 0.0])]);
    assert_eq!(late[3], Out::Press(1));
}

#[test]
fn the_gap_is_a_setting_held_to_its_range() {
    assert_eq!(TapRules::with_gap(Mouse, 800.0).interval_ms, 800.0);
    assert_eq!(TapRules::with_gap(Mouse, 10.0).interval_ms, TAP_GAP_RANGE.0);
    assert_eq!(TapRules::with_gap(Pen, 9_000.0).interval_ms, TAP_GAP_RANGE.1);
    assert_eq!(TapRules::with_gap(Touch, f64::NAN).interval_ms, TAP_GAP_MS);
}

/// Feeds presses' counts to a latch.
fn pen(lift: LiftOn, trace: &[Ev]) -> Vec<PenStep> {
    let mut t = Taps::new();
    let mut l = Latch::new(lift);
    let mut steps = Vec::new();
    for e in trace {
        match *e {
            Down(p, ms, at) => steps.push(l.press(press(&mut t, p, ms, at, 0))),
            Told(p, ms, at, n) => steps.push(l.press(press(&mut t, p, ms, at, n))),
            Move(at) => {
                t.moved(Point2::new(at[0], at[1]));
            }
            Up(ms) => {
                t.up(ms);
            }
            Tick(ms) => {
                t.settle(ms);
            }
        }
    }
    steps
}

#[test]
fn double_tap_puts_the_pen_down_and_a_release_never_lifts_it() {
    use PenStep::{Down as D, Same as S, Up as U};
    let trace = [
        Down(Pen, 0.0, [10.0, 10.0]),
        Up(60.0),
        Down(Pen, 200.0, [12.0, 10.0]),
        Move([300.0, 200.0]),
        Up(400.0),
        Tick(5_000.0),
    ];
    assert_eq!(pen(LiftOn::DoubleTap, &trace), [S, D]);
    // Lifting by double tap: one stray press keeps drawing, a double tap lifts.
    let mut lift = trace.to_vec();
    lift.extend([Down(Pen, 6_000.0, [300.0, 200.0]), Up(6_050.0), Down(Pen, 7_000.0, [500.0, 0.0]), Up(7_050.0)]);
    lift.extend([Down(Pen, 7_150.0, [503.0, 2.0]), Up(7_200.0)]);
    assert_eq!(pen(LiftOn::DoubleTap, &lift), [S, D, S, S, U]);
    // Lifting by press: the first press lifts.
    assert_eq!(pen(LiftOn::Press, &lift), [S, D, U, S, D]);
}

#[test]
fn a_triple_tap_does_not_lift_the_pen_it_just_put_down() {
    use PenStep::{Down as D, Same as S};
    let trace = [
        Down(Pen, 0.0, [0.0, 0.0]),
        Up(50.0),
        Down(Pen, 150.0, [1.0, 0.0]),
        Up(200.0),
        Down(Pen, 300.0, [2.0, 0.0]),
        Up(350.0),
    ];
    assert_eq!(pen(LiftOn::DoubleTap, &trace), [S, D, S]);
}

#[test]
fn a_single_tap_stops_the_pen_by_default() {
    let mut latch = Latch::default();
    assert_eq!(latch.press(2), PenStep::Down);
    assert_eq!(latch.press(1), PenStep::Up);
}
