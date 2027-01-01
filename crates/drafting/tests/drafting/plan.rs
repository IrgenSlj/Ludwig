//! The plan of a program that works together with the person (2.8 c, V525): it says its steps, the person changes them and presses Start,
//! and before that it draws nothing.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::Does;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// What a program named Helper is answered.
fn asks(r: &mut Rig, question: &str) -> String {
    r.pad.answer(&format!(r#"{{{question},"program":{{"name":"Helper"}}}}"#)).0
}

fn together() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"ai","tab":"mcp","pace":"together"}"#);
    r
}

fn says(r: &mut Rig, steps: &str) -> String {
    asks(r, &format!(r#""ask":"talk","steps":[{steps}],"waits":true"#))
}

/// Each step as the window has it, and where the program is.
fn plan(r: &Rig) -> (Vec<(String, Does)>, bool, Option<usize>) {
    let plan = r.pad.chrome().ai.plan.expect("a plan");
    let started = plan.started();
    (plan.steps.into_iter().map(|s| (s.text, s.does)).collect(), started, plan.at)
}

fn refused(r: &mut Rig, command: &str) -> bool {
    r.pad.command(json::from_str(command).unwrap()).is_err()
}

const FREE: &str = r#"{"waiting":false}"#;
const WAITS: &str = r#"{"waiting":false,"plan":"waits"}"#;

#[test]
fn nothing_is_drawn_before_start() {
    let mut r = together();
    assert_eq!(asks(&mut r, r#""ask":"hand""#), r#"{"waiting":false,"plan":"none"}"#);
    assert_eq!(says(&mut r, r#""Slab","Columns""#), r#"{"waiting":true}"#);
    assert!(r.pad.chrome().ai.open, "the window comes, for it waits for the person");
    assert_eq!(asks(&mut r, r#""ask":"hand","step":1"#), WAITS);
    r.cmd(r#"{"do":"plan","start":true}"#);
    let heard = asks(&mut r, r#""ask":"talk","waits":true"#);
    assert!(heard.contains(r#""said":["Start."]"#) && heard.contains(r#""waiting":false"#), "{heard}");
    assert!(asks(&mut r, r#""ask":"hand","step":2"#).starts_with(r#"{"waiting":false,"words""#), "nothing holds it");
    assert_eq!((plan(&r).1, plan(&r).2), (true, Some(1)));
    assert!(refused(&mut r, r#"{"do":"plan","step":0,"does":"nobody"}"#), "it stays as it was started");
}

#[test]
fn the_person_moves_a_step_takes_one_and_leaves_one_out() {
    let mut r = together();
    says(&mut r, r#""Slab","Columns","Stairs","Garden""#);
    r.cmd(r#"{"do":"plan","step":2,"to":1}"#);
    r.cmd(r#"{"do":"plan","step":1,"does":"person"}"#);
    r.cmd(r#"{"do":"plan","step":3,"does":"nobody"}"#);
    assert!(refused(&mut r, r#"{"do":"plan","step":4,"does":"person"}"#));
    assert!(refused(&mut r, r#"{"do":"plan","step":0,"to":4}"#));
    says(&mut r, r#""Slab","Columns","Stairs","Garden""#);
    let (steps, started, _) = plan(&r);
    let names: Vec<&str> = steps.iter().map(|(s, _)| &**s).collect();
    assert_eq!(
        (names, started),
        (vec!["Slab", "Stairs", "Columns", "Garden"], false),
        "said again, it stays as they have it"
    );
    r.cmd(r#"{"do":"plan","start":true}"#);
    let heard = asks(&mut r, r#""ask":"talk""#);
    let told = r"Start, with this plan:\n1. Slab\n2. Stairs (I do this)\n3. Columns\n4. Garden (leave it out)";
    assert!(heard.contains(told), "{heard}");
    for (step, why) in [(2, "person"), (4, "nobody"), (5, "unknown"), (0, "unknown")] {
        let said = asks(&mut r, &format!(r#""ask":"hand","step":{step}"#));
        assert!(said.contains(&format!(r#""plan":"{why}""#)), "{step}: {said}");
    }
}

#[test]
fn a_new_plan_waits_for_a_start_of_its_own() {
    let mut r = together();
    says(&mut r, r#""Slab""#);
    r.cmd(r#"{"do":"plan","start":true}"#);
    says(&mut r, r#""Slab""#);
    assert!(plan(&r).1, "its answer was lost on the way: it says the same again");
    let visit = asks(&mut r, r#""ask":"talk""#);
    let heard = visit.split_once(r#""heard":"#).unwrap().1.split_once('}').unwrap().0;
    let program = format!(r#""program":{{"name":"Helper","heard":{heard}}}}}"#);
    r.pad.answer(&format!(r#"{{"ask":"talk","steps":["Slab"],{program}}}"#));
    assert!(!plan(&r).1, "it read the Start of the first, so this is another");
    assert_eq!(asks(&mut r, r#""ask":"hand""#), WAITS);

    // Fast is not to wait: what waits starts. Another program has no plan yet.
    r.cmd(r#"{"do":"ai","pace":"fast"}"#);
    assert!(plan(&r).1);
    assert!(asks(&mut r, r#""ask":"hand""#).starts_with(&FREE[..FREE.len() - 1]));
    r.pad.answer(r#"{"ask":"hand","program":{"name":"Other"}}"#);
    assert!(r.pad.chrome().ai.plan.is_none());
}
