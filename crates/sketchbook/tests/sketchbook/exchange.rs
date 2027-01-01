//! What the person and a program beside the hand write to each other in the AI window: the program reads each of the
//! person's words once and in order, also where an answer was lost on the way, and the window says who reads them.

use crate::rig::Rig;
use ludwig_sketchbook::pad::{Command, Tab, Voice};

/// What the program is told, as JSON; `rest` is its question after its name and how far it has heard.
fn ask(r: &mut Rig, heard: &str, rest: &str) -> String {
    r.pad.answer(&format!(r#"{{"program":{{"name":"Draughty","heard":{heard}}},{rest}}}"#)).0
}

fn tell(r: &mut Rig, words: &str) {
    r.pad.command(Command::Tell { words: words.into() }).unwrap();
}

/// How far the program has heard once it has this answer.
fn heard(said: &str) -> String {
    let (_, from) = said.split_once(r#""heard":"#).expect("the answer has words");
    from.split_once('}').unwrap().0.to_owned() + "}"
}

const LOOK: &str = r#""ask":"talk""#;

#[test]
fn the_program_reads_what_was_written_once_and_in_order() {
    let mut r = Rig::new();
    tell(&mut r, "make the patio round");
    tell(&mut r, "  and deeper  ");
    let first = ask(&mut r, "null", LOOK);
    assert!(first.contains(r#""said":["make the patio round","and deeper"]"#), "{first}");
    assert!(r.pad.chrome().ai.talk.iter().all(|w| !w.read), "the program has not said yet that it has them");
    let again = ask(&mut r, "null", LOOK);
    assert_eq!(again, first, "the first answer was lost on the way");

    let at = heard(&first);
    let next = ask(&mut r, &at, LOOK);
    assert!(!next.contains("said"), "{next}");
    assert!(r.pad.chrome().ai.talk.iter().all(|w| w.read));
    let anew = ask(&mut r, "null", LOOK);
    assert!(!anew.contains("said"), "another program does not read them a second time: {anew}");
    tell(&mut r, "stop there");
    let last = ask(&mut r, &at, LOOK);
    assert!(last.contains(r#""said":["stop there"]"#), "{last}");
}

/// Whatever the program asks, the words come along with its answer. One that gives no name is the model in the page, which has its own
/// way to be talked to.
#[test]
fn words_come_with_any_answer_but_only_to_a_program() {
    let mut r = Rig::new();
    tell(&mut r, "wider");
    for rest in [r#""ask":"read""#, r#""ask":"settings""#, r#""ask":"receipt","proposal":"none""#] {
        let said = ask(&mut r, "null", rest);
        assert!(said.contains(r#""said":["wider"]"#), "{rest}: {said}");
    }
    assert!(!r.pad.answer(r#"{"ask":"read"}"#).0.contains("wider"));
}

/// A page loaded again counts from the start: what was heard in the visit before says nothing about this one.
#[test]
fn what_was_heard_in_another_visit_hides_nothing() {
    let mut r = Rig::new();
    tell(&mut r, "wider");
    let said = ask(&mut r, r#"{"visit":"another","to":9}"#, LOOK);
    assert!(said.contains(r#""said":["wider"]"#), "{said}");
}

#[test]
fn the_window_says_who_reads_and_has_the_answer_under_the_words() {
    let mut r = Rig::new();
    assert_eq!(r.pad.chrome().ai.program, None, "none is connected");
    tell(&mut r, "make the patio round");
    let first = ask(&mut r, "null", r#""ask":"talk","waits":true"#);
    assert!(first.contains(r#""waiting":false"#), "there are words, so it need not wait: {first}");
    let at = heard(&first);
    let waits = ask(&mut r, &at, r#""ask":"talk","say":"Round, 4 m wide.","waits":true"#);
    assert!(waits.contains(r#""waiting":true"#), "{waits}");
    let ai = r.pad.chrome().ai;
    let program = ai.program.expect("one is connected");
    assert_eq!((&*program.name, program.waits), ("Draughty", true));
    let lines: Vec<_> = ai.talk.iter().map(|w| (w.voice, &*w.text)).collect();
    assert_eq!(lines, [(Voice::Person, "make the patio round"), (Voice::Program, "Round, 4 m wide.")]);
    assert!(ai.open && ai.talk[0].n < ai.talk[1].n, "an answer comes to the person");

    ask(&mut r, &at, r#""ask":"talk","say":"Round, 4 m wide.""#);
    let ai = r.pad.chrome().ai;
    assert_eq!(ai.talk.len(), 2, "sent again after an answer that was lost, it stands once");
    assert!(!ai.program.unwrap().waits);
}

/// Shut by the person, the window stays so; what is written is cut to what a field takes, and nothing is no word.
#[test]
fn it_stays_shut_and_keeps_to_its_bounds() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"ai","open":true,"tab":"mcp"}"#);
    r.cmd(r#"{"do":"ai","open":false}"#);
    ask(&mut r, "null", r#""ask":"talk","say":"Done.""#);
    let ai = r.pad.chrome().ai;
    assert!(!ai.open && ai.tab == Some(Tab::Mcp));
    r.cmd(r#"{"do":"tell","words":"   "}"#);
    assert_eq!(r.pad.chrome().ai.talk.len(), 1);
    tell(&mut r, &"é".repeat(9000));
    assert_eq!(r.pad.chrome().ai.talk[1].text.chars().count(), 4000);
    // Many more lines than are listed: none that is unread is lost.
    for n in 0..60 {
        tell(&mut r, &format!("word {n}"));
    }
    let said = ask(&mut r, "null", LOOK);
    assert!(said.contains("word 0\"") && said.contains("word 59\""));
    let at = heard(&said);
    ask(&mut r, &at, LOOK);
    assert!(r.pad.chrome().ai.talk.len() <= 20);
}

/// Answers to press stand under the program's last line until either of them writes again. A press is the person's own line.
#[test]
fn answers_to_press_stand_until_the_next_line() {
    let mut r = Rig::new();
    let offers = |r: &Rig| r.pad.chrome().ai.choices;
    let say = r#""ask":"talk","say":"Where to?","choices":["North of the patio."," In the east wing. ","In the east wing."],"waits":true"#;
    assert!(ask(&mut r, "null", say).contains(r#""waiting":true"#));
    assert_eq!(offers(&r), ["North of the patio.", "In the east wing."], "each once");
    assert!(r.pad.chrome().ai.open, "they come to the person");
    ask(&mut r, "null", r#""ask":"talk","waits":true"#);
    assert_eq!(offers(&r).len(), 2, "they stay while it waits");

    tell(&mut r, "In the east wing.");
    assert!(offers(&r).is_empty());
    let first = ask(&mut r, "null", LOOK);
    assert!(first.contains(r#""said":["In the east wing."]"#), "{first}");
    ask(&mut r, &heard(&first), r#""ask":"talk","choices":["Yes.","No."]"#);
    assert!(offers(&r).is_empty(), "the last line is the person's, so there is nothing to answer");

    ask(&mut r, &heard(&first), say);
    ask(&mut r, &heard(&first), r#""ask":"talk","say":"It stands.""#);
    assert!(offers(&r).is_empty(), "they were to the line before");
    ask(&mut r, &heard(&first), say);
    r.pad.answer(r#"{"ask":"talk","program":{"name":"Other"}}"#);
    assert!(offers(&r).is_empty(), "another program did not offer them");
}
