//! How the person wants to work with an agent, which they say in their window (V510), reaches it with its first look, and again when
//! they changed it.

use crate::pad::{Open, line, pad};
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Query, Refusal, Scope};
use ludwig_sketchbook::pad::{Command, Does, Pace};
use serde_json::{Value, json};

fn told(doc: &mut PageDocument<Open>) -> String {
    doc.inspect(Query::Items { offset: 0 }).unwrap();
    let said = doc.person_says();
    assert!(said.len() < 2, "{said:?}");
    said.first().map_or_else(String::new, |s| s.split([')', ':']).nth(1).unwrap().trim().to_owned())
}

fn choose(doc: &mut PageDocument<Open>, pace: Pace) {
    let ai = Command::Ai { open: None, tab: None, model: None, ask: None, pace: Some(pace), follow: None };
    doc.page_mut().0.command(ai).unwrap();
}

#[test]
fn an_agent_is_told_once_and_again_when_it_changes() {
    let mut doc = PageDocument::new(Open(pad()), pad());
    assert_eq!(told(&mut doc), "", "fast is what it is anyway");
    choose(&mut doc, Pace::Together);
    assert_eq!([told(&mut doc), told(&mut doc)], ["Together", ""], "it knows it then");
    doc.begin();
    assert_eq!(told(&mut doc), "Together", "the next agent does not");
    choose(&mut doc, Pace::Fast);
    assert_eq!([told(&mut doc), told(&mut doc)], ["Fast", ""]);
}

/// A page whose person is in the middle of something for so many questions, and which writes down what it was asked and when it rested.
struct Link {
    page: Open,
    held: u32,
    asked: Vec<String>,
}

impl Page for Link {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        let asked: Value = serde_json::from_str(question).unwrap();
        self.asked.push(asked["ask"].as_str().unwrap().to_owned());
        if asked["ask"] == "hand" && self.held > 0 {
            self.held -= 1;
            return Ok(json!({"waiting": true}).to_string());
        }
        self.page.ask(question)
    }

    fn rest(&mut self, asked: u32) -> bool {
        self.asked.push("rest".into());
        asked < 5
    }
}

/// A connected agent that has looked at the drawing, in this pace; together, its plan is started.
fn linked(pace: Pace) -> (PageDocument<Link>, Scope) {
    let mut page = Open(pad());
    page.0
        .command(Command::Ai { open: None, tab: None, model: None, ask: None, pace: Some(pace), follow: None })
        .unwrap();
    let mut doc = PageDocument::new(Link { page, held: 0, asked: vec![] }, pad());
    if pace == Pace::Together {
        doc.talk(None, &["Lines".into(), "Arcs".into()], &[], false).unwrap();
        start(&mut doc);
    }
    let scope = doc.inspect(Query::Items { offset: 0 }).unwrap().scope;
    (doc, scope)
}

fn start(doc: &mut PageDocument<Link>) {
    doc.page_mut().page.0.command(Command::Plan { step: None, to: None, does: None, start: true }).unwrap();
}

fn asked(doc: &mut PageDocument<Link>) -> String {
    std::mem::take(&mut doc.page_mut().asked).join(" ")
}

/// Together a step waits until the person's hand is free, and is seen as a proposal for a moment before it is drawn.
#[test]
fn a_step_waits_for_the_hand_and_is_seen_before_it_is_drawn() {
    for (pace, want) in [
        (Pace::Fast, "propose commit read"),
        (Pace::Together, "hand rest hand rest hand propose rest rest commit read"),
    ] {
        let (mut doc, scope) = linked(pace);
        doc.page_mut().held = 2;
        asked(&mut doc);
        let made = doc.propose(&scope, &line(10.0, 10.0)).unwrap();
        assert_eq!(doc.commit(&scope, &made.id).unwrap(), scope.revision + 1);
        assert_eq!(asked(&mut doc), want);
    }
}

#[test]
fn a_hand_that_stays_busy_and_a_step_too_large_to_follow_are_told() {
    let (mut doc, scope) = linked(Pace::Together);
    doc.page_mut().held = 5;
    let why = doc.propose(&scope, &line(10.0, 10.0)).unwrap_err();
    assert!(why.code == "not_answered" && why.message.contains("same call again"), "{why:?}");
    let made = doc.propose(&scope, &line(10.0, 10.0)).unwrap();
    doc.commit(&scope, &made.id).unwrap();

    let with = |n: usize| {
        let mut step = line(10.0, 10.0);
        step["then"] = vec![line(20.0, 20.0); n].into();
        step
    };
    let scope = doc.inspect(Query::Items { offset: 0 }).unwrap().scope;
    let why = doc.propose(&scope, &with(5)).unwrap_err();
    assert!(why.code == "bad_request" && why.message.contains("6 parts"), "{why:?}");
    doc.propose(&scope, &with(4)).unwrap();
    let (mut doc, scope) = linked(Pace::Fast);
    doc.propose(&scope, &with(5)).unwrap();
}

/// Together nothing is drawn before the person started the plan, and then only what it has the agent do (V525).
#[test]
fn a_step_is_drawn_once_its_plan_is_started() {
    let mut page = Open(pad());
    let ai = |pace| Command::Ai { open: None, tab: None, model: None, ask: None, pace: Some(pace), follow: None };
    page.0.command(ai(Pace::Together)).unwrap();
    let mut doc = PageDocument::new(Link { page, held: 0, asked: vec![] }, pad());
    let scope = doc.inspect(Query::Items { offset: 0 }).unwrap().scope;
    doc.called_by("Helper");
    let step = |n: Value| {
        let mut step = line(10.0, 10.0);
        step["plan"] = n;
        step
    };
    let why = doc.propose(&scope, &step(1.into())).unwrap_err();
    assert!(why.code == "no_plan" && why.message.contains("`steps` with `talk`"), "{why:?}");
    assert!(doc.talk(None, &["Lines".into(), "Arcs".into()], &[], true).unwrap(), "nothing yet");
    let why = doc.propose(&scope, &step(1.into())).unwrap_err();
    assert!(why.code == "no_plan" && why.message.contains("not started"), "{why:?}");
    doc.page_mut()
        .page
        .0
        .command(Command::Plan { step: Some(1), to: None, does: Some(Does::Person), start: true })
        .unwrap();
    assert!(!doc.talk(None, &[], &[], true).unwrap());
    let heard = doc.person_says();
    assert!(heard.iter().any(|s| s.contains("2. Arcs (I do this)")), "{heard:?}");
    let why = doc.propose(&scope, &step(2.into())).unwrap_err();
    assert!(why.code == "not_yours" && why.message.contains("Nothing is drawn"), "{why:?}");
    assert_eq!(doc.propose(&scope, &step(3.into())).unwrap_err().code, "bad_request");
    doc.propose(&scope, &step(1.into())).unwrap();
    doc.propose(&scope, &line(10.0, 10.0)).unwrap();
}
