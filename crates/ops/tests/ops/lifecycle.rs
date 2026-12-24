//! The lifecycle: the owner's sequences step by step, then its invariants over any run of inputs.

use ludwig_ops::life::{Input, Lifecycle, REST, Step};
use ludwig_ops::spec::{CommandSpec, Life};
use ludwig_ops::table::{ludwig, pad, shared};
use proptest::prelude::*;

type Cmd = &'static CommandSpec;

fn steps(lc: &mut Lifecycle, input: Input) -> Vec<Step> {
    lc.step(input).into_iter().collect()
}

fn id(aid: Option<Cmd>) -> Option<&'static str> {
    aid.map(|c| c.id)
}

/// Esc ends the instrument's command and it leaves the paper; Enter completes it and it stays; another tool keeps
/// it; a double tap removes it.
#[test]
fn instruments_follow_esc_and_enter() {
    let mut lc = Lifecycle::new(&pad::PENCIL);
    assert_eq!(steps(&mut lc, Input::Start(&pad::RULE)), [Step::Lay(&pad::RULE)]);
    assert_eq!(lc.current(), &pad::RULE);
    assert_eq!(lc.tool(), &pad::PENCIL, "the pencil stays in hand");

    // Drawing along the rule: Esc drops the stroke first, then the rule goes.
    assert_eq!(steps(&mut lc, Input::Esc { busy: true }), [Step::Drop]);
    assert_eq!(lc.current(), &pad::RULE);
    assert_eq!(steps(&mut lc, Input::Esc { busy: false }), [Step::Remove(&pad::RULE)]);
    assert_eq!((lc.current(), lc.out()), (&pad::PENCIL as Cmd, None));

    // Enter keeps the rule out and gives the key back to the pencil; Esc then puts the pencil down and leaves the
    // rule alone.
    steps(&mut lc, Input::Start(&pad::RULE));
    assert_eq!(steps(&mut lc, Input::Enter { busy: false }), []);
    assert_eq!(lc.current(), &pad::PENCIL);
    assert_eq!(steps(&mut lc, Input::Esc { busy: false }), [Step::Drop, Step::Hand(REST)]);
    assert_eq!(id(lc.out()), Some("rule"));

    // Another aid takes its place; another tool leaves it.
    assert_eq!(steps(&mut lc, Input::Start(&pad::SQUARE45)), [Step::Lay(&pad::SQUARE45)]);
    assert_eq!(steps(&mut lc, Input::Start(&pad::COMPASS)), [Step::Keep, Step::Hand(&pad::COMPASS)]);
    assert_eq!(id(lc.out()), Some("square45"));

    // Started while it is out, as when it is out of sight, it is shown; its key tapped again takes it away.
    assert_eq!(steps(&mut lc, Input::Start(&pad::SQUARE45)), [Step::Show(&pad::SQUARE45)]);
    assert_eq!(steps(&mut lc, Input::Again(&pad::SQUARE45)), [Step::Remove(&pad::SQUARE45)]);
    assert_eq!((lc.current(), lc.out()), (&pad::COMPASS as Cmd, None));

    // A double tap on the rule's body.
    steps(&mut lc, Input::Start(&pad::RULE));
    assert_eq!(steps(&mut lc, Input::Removed(&pad::RULE)), [Step::Remove(&pad::RULE)]);
    assert_eq!(lc.current(), &pad::COMPASS);
    assert_eq!(steps(&mut lc, Input::Removed(&pad::RULE)), [], "gone already");
}

#[test]
fn tools_keep_what_is_in_progress() {
    let mut lc = Lifecycle::new(&shared::LINE);
    assert_eq!(steps(&mut lc, Input::Enter { busy: true }), [Step::Keep]);
    assert_eq!(steps(&mut lc, Input::Esc { busy: true }), [Step::Drop]);
    assert_eq!(steps(&mut lc, Input::Start(&shared::LINE)), [], "the same tool again changes nothing");
    assert_eq!(steps(&mut lc, Input::Start(&pad::FREE)), [Step::Keep, Step::Hand(&pad::FREE)]);
    assert_eq!(steps(&mut lc, Input::Enter { busy: false }), [], "nothing to repeat yet");
}

/// A tool runs until Esc with nothing in progress, a tap on its pressed key, or another tool; then the program
/// rests in select.
#[test]
fn a_tool_put_down_rests_in_select() {
    let mut lc = Lifecycle::new(&pad::PENCIL);
    assert_eq!(steps(&mut lc, Input::Esc { busy: true }), [Step::Drop], "the stroke goes first");
    assert_eq!(lc.tool(), &pad::PENCIL);
    assert_eq!(steps(&mut lc, Input::Esc { busy: false }), [Step::Drop, Step::Hand(REST)]);
    assert_eq!((lc.tool(), lc.current()), (REST, REST));
    assert_eq!(steps(&mut lc, Input::Esc { busy: false }), [Step::Drop], "select is where it rests");

    // The pressed key tapped again keeps what the tool holds and puts it down.
    steps(&mut lc, Input::Start(&shared::LINE));
    assert_eq!(steps(&mut lc, Input::Again(&shared::LINE)), [Step::Keep, Step::Hand(REST)]);
    assert_eq!(steps(&mut lc, Input::Again(&shared::SELECT)), [], "select's own key stays pressed");

    // A key that is not pressed picks as usual; so does an aid's.
    assert_eq!(steps(&mut lc, Input::Again(&pad::FREE)), [Step::Keep, Step::Hand(&pad::FREE)]);
    assert_eq!(steps(&mut lc, Input::Again(&pad::RULE)), [Step::Lay(&pad::RULE)]);
    assert_eq!(steps(&mut lc, Input::Again(&pad::FREE)), [], "the rule had the turn: it goes back to the tool");
    assert_eq!((lc.tool(), lc.current()), (&pad::FREE as Cmd, &pad::FREE as Cmd));
}

#[test]
fn instants_leave_everything_as_it_is() {
    let mut lc = Lifecycle::new(&pad::PENCIL);
    steps(&mut lc, Input::Start(&pad::RULE));
    assert_eq!(steps(&mut lc, Input::Start(&shared::UNDO)), [Step::Run(&shared::UNDO)]);
    assert_eq!(lc.current(), &pad::RULE, "undo does not end the rule's turn");
}

#[test]
fn operators_finish_cancel_and_repeat() {
    let mut lc = Lifecycle::new(&shared::SELECT);
    assert_eq!(steps(&mut lc, Input::Start(&ludwig::EXTRUDE)), [Step::Keep, Step::Begin(&ludwig::EXTRUDE)]);
    assert_eq!(steps(&mut lc, Input::Enter { busy: true }), [Step::Keep]);
    assert_eq!(lc.current(), &shared::SELECT);
    assert_eq!(steps(&mut lc, Input::Enter { busy: false }), [Step::Keep, Step::Begin(&ludwig::EXTRUDE)], "repeat");
    assert_eq!(steps(&mut lc, Input::Esc { busy: false }), [Step::Drop]);
    assert_eq!(lc.current(), &shared::SELECT);
    steps(&mut lc, Input::Start(&ludwig::MOVE));
    assert_eq!(steps(&mut lc, Input::Start(&ludwig::ROTATE)), [Step::Keep, Step::Begin(&ludwig::ROTATE)]);
    steps(&mut lc, Input::Done);
    assert_eq!(lc.current(), &shared::SELECT);
}

const ROWS: [Cmd; 10] = [
    &pad::PENCIL,
    &shared::LINE,
    &shared::SELECT,
    &pad::RULE,
    &pad::SQUARE45,
    &pad::TEMPLATE,
    &ludwig::EXTRUDE,
    &ludwig::MOVE,
    &shared::UNDO,
    &shared::ZOOM_FIT,
];

fn input() -> impl Strategy<Value = Input> {
    let row = (0..ROWS.len()).prop_map(|i| ROWS[i]);
    let aid = (3..6usize).prop_map(|i| ROWS[i]);
    prop_oneof![
        3 => row.prop_map(Input::Start),
        1 => (0..ROWS.len()).prop_map(|i| Input::Again(ROWS[i])),
        2 => any::<bool>().prop_map(|busy| Input::Enter { busy }),
        2 => any::<bool>().prop_map(|busy| Input::Esc { busy }),
        1 => aid.prop_map(Input::Removed),
        1 => Just(Input::Done),
    ]
}

fn state(lc: &Lifecycle) -> (&'static str, &'static str, Option<&'static str>) {
    (lc.tool().id, lc.current().id, id(lc.out()))
}

proptest! {
    #[test]
    fn any_run_keeps_the_rules(inputs in proptest::collection::vec(input(), 0..40)) {
        let mut lc = Lifecycle::new(&pad::PENCIL);
        for input in inputs {
            let before = lc.clone();
            let out: Vec<Step> = lc.step(input).into_iter().collect();

            // The state stays whole.
            prop_assert_eq!(lc.tool().life, Life::Tool);
            match lc.current().life {
                Life::Tool => prop_assert_eq!(lc.current(), lc.tool()),
                Life::Aid => prop_assert!(lc.is_out(lc.current())),
                Life::Operator => {}
                Life::Instant => prop_assert!(false, "an instant is never current"),
            }
            prop_assert!(lc.out().is_none_or(|a| a.life == Life::Aid));

            // Keep comes first, and only an aid that was current, or was taken away by hand, is removed.
            prop_assert!(out.iter().skip(1).all(|s| *s != Step::Keep && *s != Step::Drop));
            for s in &out {
                match *s {
                    Step::Remove(a) => {
                        prop_assert!(before.is_out(a) && !lc.is_out(a));
                        let current = matches!(input, Input::Esc { busy: false }) && before.current() == a;
                        let hand = input == Input::Removed(a) || input == Input::Again(a);
                        prop_assert!(current || hand, "{} removed by {:?}", a.id, input);
                    }
                    Step::Lay(a) => prop_assert!(!before.is_out(a) && lc.is_out(a)),
                    Step::Show(a) => prop_assert!(before.is_out(a) && lc.is_out(a)),
                    _ => {}
                }
            }
            if let Input::Start(c) = input && c.life == Life::Instant {
                prop_assert_eq!(state(&before), state(&lc));
                prop_assert_eq!(out, vec![Step::Run(c)]);
            }
            if let Input::Esc { busy: true } = input && before.current().life != Life::Operator {
                prop_assert_eq!(state(&before), state(&lc), "Esc while busy only drops");
            }
            if let Input::Again(c) = input && c.life == Life::Tool && before.current() == c {
                prop_assert_eq!(lc.tool(), REST, "the pressed key puts its tool down");
            }
        }
    }
}
