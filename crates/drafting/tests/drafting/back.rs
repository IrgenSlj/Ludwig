//! "Back to before this" (N3.8e): a no to a step that is drawn asks whether all goes back to before it.

use crate::rig::Rig;
use ludwig_book::json::{self, Value};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Said, Stand};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn ask(r: &mut Rig, question: &str) -> Value {
    json::parse(&r.pad.answer(question).0).unwrap()
}

/// A program draws a line at this height; its proposal.
fn program(r: &mut Rig, y: i32) -> String {
    let (session, revision, sheet) = (read(r, "session"), r.pad.revision(), read(r, "sheet"));
    let at = format!(r#"{{"session":"{session}","revision":{revision},"sheet":"{sheet}"}}"#);
    let request = format!(r#"{{"id":"line","args":{{"refs":[[0,{y}],[30,{y}]]}}}}"#);
    ask(r, &format!(r#"{{"ask":"propose","at":{at},"request":{request}}}"#));
    let id = said(r).last().unwrap().proposal.clone();
    answer(r, &id, true);
    id
}

fn read(r: &mut Rig, what: &str) -> String {
    let all = ask(r, r#"{"ask":"read"}"#);
    all.get(what).unwrap().as_str().unwrap().to_owned()
}

fn answer(r: &mut Rig, proposal: &str, yes: bool) {
    let words = String::new();
    r.pad.command(Command::Answer { proposal: proposal.to_owned(), yes, words }).unwrap();
}

fn hand(r: &mut Rig, y: f64) {
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.tap(Point2::new(-60.0, y));
    r.tap(Point2::new(-20.0, y));
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
}

fn said(r: &Rig) -> Vec<Said> {
    r.pad.chrome().agent.clone()
}

/// Whether each step of the program can be gone back to.
fn backs(r: &Rig) -> Vec<bool> {
    said(r).iter().filter(|s| !s.yours).map(|s| s.back).collect()
}

/// How many marks were drawn paler since it was asked last.
fn faded(r: &mut Rig) -> usize {
    r.pad.take_scene().upserts.iter().filter(|u| u.parts.iter().any(|p| p.colour.0 & 0xff == 64)).count()
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

#[test]
fn all_goes_back_to_before_a_step_and_one_undo_brings_it_again() {
    let mut r = rig();
    hand(&mut r, -40.0);
    let first = program(&mut r, 0);
    hand(&mut r, -20.0);
    let last = program(&mut r, 10);
    hand(&mut r, 30.0);
    assert_eq!((r.drawn().len(), backs(&r)), (5, vec![true, true]));

    faded(&mut r);
    answer(&mut r, &first, false);
    let open = said(&r).last().unwrap().clone();
    assert!(open.yours && open.stand == Stand::Open && r.pad.chrome().ai.waits, "{open:?}");
    assert!(open.summary.starts_with("Back to before Line on "), "{}", open.summary);
    assert!(open.summary.ends_with(": takes back 4 steps, 2 of them yours."), "{}", open.summary);
    assert_eq!(r.drawn().len(), 5, "it only asks");
    assert_eq!(faded(&mut r), 4, "and shows what would go");
    answer(&mut r, &open.proposal, true);
    assert_eq!((r.drawn().len(), backs(&r)), (1, vec![false, false]), "what was there before stays");
    assert_eq!(said(&r).last().unwrap().stand, Stand::Saved);

    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((r.drawn().len(), backs(&r)), (5, vec![true, true]), "one undo brings all of it again");
    answer(&mut r, &last, false);
    let open = said(&r).last().unwrap().clone();
    assert!(open.summary.ends_with(": takes back 2 steps, 1 of them yours."), "{}", open.summary);
    answer(&mut r, &open.proposal, false);
    assert_eq!((r.drawn().len(), said(&r).last().unwrap().stand), (5, Stand::Declined), "left as it is");
}

/// After going back the drawing goes on, and one can go back again over what was gone back over before.
#[test]
fn one_can_go_back_again() {
    let mut r = rig();
    let first = program(&mut r, 0);
    let second = program(&mut r, 10);
    answer(&mut r, &second, false);
    let open = said(&r).last().unwrap().proposal.clone();
    answer(&mut r, &open, true);
    let third = program(&mut r, 20);
    assert_eq!((r.drawn().len(), backs(&r)), (2, vec![true, false, true]));
    answer(&mut r, &first, false);
    let open = said(&r).last().unwrap().clone();
    assert!(
        open.summary.ends_with(": takes back 2 steps."),
        "one that was taken back does not count: {}",
        open.summary
    );
    answer(&mut r, &open.proposal, true);
    assert_eq!((r.drawn().len(), backs(&r)), (0, vec![false; 3]));
    for left in [2, 1, 2, 1, 0] {
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(r.drawn().len(), left);
    }
    // What was undone is not there to go back to, and what is drawn now ends it for good.
    assert_eq!(backs(&r), [false; 3]);
    hand(&mut r, 50.0);
    assert_eq!(backs(&r), [false; 3]);
    let refused = Command::Answer { proposal: third, yes: false, words: String::new() };
    assert!(r.pad.command(refused).is_err());
}

/// The program cannot say yes for the person, whichever key is on.
#[test]
fn only_the_person_says_yes_to_going_back() {
    let mut r = rig();
    let first = program(&mut r, 0);
    r.cmd(r#"{"do":"ai","ask":"never"}"#);
    answer(&mut r, &first, false);
    let open = said(&r).last().unwrap().proposal.clone();
    let (session, revision, sheet) = (read(&mut r, "session"), r.pad.revision(), read(&mut r, "sheet"));
    let at = format!(r#"{{"session":"{session}","revision":{revision},"sheet":"{sheet}"}}"#);
    let told = ask(&mut r, &format!(r#"{{"ask":"commit","at":{at},"proposal":"{open}"}}"#));
    assert!(told.get("waiting").is_some(), "{told:?}");
    assert_eq!(r.drawn().len(), 1);
}
