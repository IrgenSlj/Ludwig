//! Hide, lock, alone, back and swap as one function (2.62), on marks alone.

use ludwig_book::off::{Act, Mark, Off, Others, act, depth};

/// Each as `h` hidden, `f` faint, `l` locked or `.` none of it: `. hl f`.
fn marks(text: &str) -> Vec<Mark> {
    let one = |t: &str| Off { hidden: t.contains('h'), faded: t.contains('f'), locked: t.contains('l') };
    text.split(' ').map(|t| Mark { off: one(t), was: vec![] }).collect()
}

fn read(all: &[Mark]) -> String {
    let one = |m: &Mark| {
        let on = [(m.off.hidden, 'h'), (m.off.faded, 'f'), (m.off.locked, 'l')];
        let said: String = on.iter().filter(|(is, _)| *is).map(|(_, c)| *c).collect();
        if said.is_empty() { ".".into() } else { said }
    };
    all.iter().map(one).collect::<Vec<_>>().join(" ")
}

/// Does it with those at `picked`, and says what all are then.
fn done(all: &mut Vec<Mark>, what: Act, picked: &[usize]) -> String {
    let mut with: Vec<(Mark, bool)> = all.drain(..).enumerate().map(|(i, m)| (m, picked.contains(&i))).collect();
    act(&mut with, what);
    all.extend(with.into_iter().map(|(m, _)| m));
    read(all)
}

#[test]
fn hide_lock_show_and_unlock_touch_what_is_picked_alone() {
    let mut all = marks(". . l h");
    assert_eq!(done(&mut all, Act::Hide, &[0, 2]), "h . hl h", "a locked one is hidden too");
    assert_eq!(done(&mut all, Act::Show, &[2, 3]), "h . l .", "and is locked still when it is back");
    assert_eq!(done(&mut all, Act::Lock, &[0, 1]), "hl l l .");
    assert_eq!(done(&mut all, Act::Unlock, &[0, 1, 2, 3]), "h . . .");
}

#[test]
fn alone_inside_alone_goes_back_one_at_a_time_and_what_was_hidden_before_stays_so() {
    let mut all = marks(". . . l h");
    assert_eq!(done(&mut all, Act::Alone(Others::Hidden), &[0, 1]), ". . h hl h");
    assert_eq!(done(&mut all, Act::Alone(Others::Hidden), &[0]), ". h h hl h");
    assert_eq!(depth(&all), 2);
    assert_eq!(done(&mut all, Act::Back, &[]), ". . h hl h");
    assert_eq!(done(&mut all, Act::Back, &[]), ". . . l h");
    assert_eq!((done(&mut all, Act::Back, &[]).as_str(), depth(&all)), (". . . l h", 0), "no further");
}

#[test]
fn one_that_was_hidden_is_seen_while_it_is_alone_and_hidden_again_after() {
    let mut all = marks(". h f");
    assert_eq!(done(&mut all, Act::Alone(Others::Hidden), &[1]), "h . hf");
    assert_eq!(done(&mut all, Act::Back, &[]), ". h f");
}

#[test]
fn the_others_are_faint_or_locked_where_that_is_asked() {
    let mut all = marks(". . h l");
    assert_eq!(done(&mut all, Act::Alone(Others::Faded), &[0]), ". f h fl");
    assert_eq!(done(&mut all, Act::Alone(Others::Locked), &[0]), ". fl h fl");
    assert_eq!(done(&mut all, Act::Back, &[]), ". f h fl");
    assert_eq!(done(&mut all, Act::Back, &[]), ". . h l");
}

#[test]
fn what_a_hand_changed_meanwhile_stays_as_it_is() {
    let mut all = marks(". . .");
    done(&mut all, Act::Alone(Others::Hidden), &[0]);
    assert_eq!(done(&mut all, Act::Show, &[1]), ". . h");
    assert_eq!(done(&mut all, Act::Lock, &[1]), ". l h");
    assert_eq!(done(&mut all, Act::Back, &[]), ". l .");
    // The same where the change comes from elsewhere, as a field that is set.
    done(&mut all, Act::Alone(Others::Hidden), &[0]);
    let hand = Mark { off: Off::default(), was: all[2].was.clone() };
    all[2] = hand.over(&all[2].clone());
    assert_eq!(all[2].was, []);
    let same = all[1].clone().over(&all[1].clone());
    assert_eq!(same.was.len(), 1, "what changes nothing of it forgets nothing");
}

#[test]
fn what_a_hand_says_while_some_are_alone_holds_after() {
    let mut all = marks(". . h");
    done(&mut all, Act::Alone(Others::Hidden), &[2]);
    assert_eq!(done(&mut all, Act::Hide, &[1]), "h h .", "hidden already, and now by hand");
    assert_eq!(done(&mut all, Act::Show, &[2]), "h h .");
    assert_eq!(done(&mut all, Act::Back, &[]), ". h .");
    done(&mut all, Act::Alone(Others::Faded), &[0]);
    assert_eq!(done(&mut all, Act::Free, &[0, 1, 2]), ". . .");
    assert_eq!(depth(&all), 0, "nothing to go back to");
}

#[test]
fn swapped_twice_all_are_as_they_were() {
    let mut all = marks(". h l hl");
    assert_eq!(done(&mut all, Act::SwapHidden, &[]), "h . hl l");
    assert_eq!(done(&mut all, Act::SwapHidden, &[]), ". h l hl");
    assert_eq!(done(&mut all, Act::SwapLocked, &[]), "l hl . h");
}

/// To unlock all while others are hidden for now says nothing of what is hidden: they still come back (2.63).
#[test]
fn unlocking_all_keeps_what_going_back_shows() {
    let mut all = marks(". .");
    done(&mut all, Act::Alone(Others::Hidden), &[0]);
    let was = all.clone();
    assert_eq!(done(&mut all, Act::Unlock, &[0, 1]), ". h");
    assert_eq!(all, was, "nothing is locked, so nothing is otherwise");
    assert_eq!(done(&mut all, Act::Lock, &[0, 1]), "l hl");
    assert_eq!(done(&mut all, Act::Back, &[]), "l l");
    assert_eq!(depth(&all), 0);
}
