//! What the person writes in the window reaches the agent with its next answer, and what it says stands there.

use crate::pad::{Open, pad};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Refusal};
use ludwig_agent::tools::{CallError, Table};
use ludwig_sketchbook::pad::{Command, Voice};
use serde_json::{Value, json};

/// A page whose answers can be lost on the way, and a person who writes once the agent has waited so often.
struct Link {
    page: Open,
    loses: u32,
    writes: Option<(u32, &'static str)>,
    asked: u32,
    /// Another call of the program is there.
    wanted: bool,
}

impl Page for Link {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        self.asked += 1;
        let answer = self.page.ask(question)?;
        if self.loses > 0 {
            self.loses -= 1;
            return Err(Refusal { code: "no_answer", message: "the page did not answer".into(), step: None });
        }
        Ok(answer)
    }

    fn rest(&mut self, asked: u32) -> bool {
        if let Some((_, words)) = self.writes.take_if(|(after, _)| *after == asked) {
            tell(self, words);
        }
        asked < 5
    }

    fn wanted(&self) -> bool {
        self.wanted
    }
}

fn tell(link: &mut Link, words: &str) {
    link.page.0.command(Command::Tell { words: words.into() }).unwrap();
}

/// An agent on the open page, by the name its program gives.
fn connected() -> (PageDocument<Link>, Table) {
    let mut doc = PageDocument::new(Link { page: Open(pad()), loses: 0, writes: None, asked: 0, wanted: false }, pad());
    doc.called_by("Draughty");
    (doc, Table::new(&ludwig_drafting::ARGUMENTS).in_one().beside_window())
}

fn sheets(doc: &mut PageDocument<Link>, table: &mut Table) -> Result<Value, CallError> {
    table.call(doc, "inspect", &json!({"what": "sheets"}))
}

#[test]
fn words_come_with_the_next_answer_once_and_in_order() {
    let (mut doc, mut table) = connected();
    assert!(sheets(&mut doc, &mut table).unwrap().get("person_says").is_none());
    tell(doc.page_mut(), "make it wider");
    tell(doc.page_mut(), "and blue");
    assert_eq!(sheets(&mut doc, &mut table).unwrap()["person_says"], json!(["make it wider", "and blue"]));
    let read = |doc: &mut PageDocument<Link>| doc.page_mut().page.0.chrome().ai.talk.iter().all(|w| w.read);
    assert!(read(&mut doc), "the person sees at once that it was read");
    assert!(sheets(&mut doc, &mut table).unwrap().get("person_says").is_none());

    // The answer with the words is lost: they come with the one after.
    tell(doc.page_mut(), "no, green");
    doc.page_mut().loses = 1;
    assert!(sheets(&mut doc, &mut table).is_err());
    assert_eq!(sheets(&mut doc, &mut table).unwrap()["person_says"], json!(["no, green"]));
}

#[test]
fn an_agent_answers_and_waits_for_the_next_word() {
    let (mut doc, mut table) = connected();
    doc.page_mut().writes = Some((2, "and now the roof"));
    let said = table.call(&mut doc, "talk", &json!({"say": "The walls stand.", "wait": true})).unwrap();
    assert_eq!(said, json!({"person_says": ["and now the roof"]}));
    let ai = doc.page_mut().page.0.chrome().ai;
    let lines: Vec<_> = ai.talk.iter().map(|w| (w.voice, &*w.text)).collect();
    assert_eq!(lines, [(Voice::Program, "The walls stand."), (Voice::Person, "and now the roof")]);

    // Nobody writes: it is told so, and the window no longer says that it waits.
    let said = table.call(&mut doc, "talk", &json!({"wait": true})).unwrap();
    assert!(said.get("person_says").is_none() && said["again"].is_string(), "{said}");
    assert!(!doc.page_mut().page.0.chrome().ai.program.unwrap().waits);

    // Another call of its own ends the wait at once.
    let before = doc.page_mut().asked;
    doc.page_mut().wanted = true;
    let said = table.call(&mut doc, "talk", &json!({"wait": true})).unwrap();
    assert!(said["again"].is_string() && doc.page_mut().asked == before + 2, "{said}");

    // Without a wait one question is enough.
    let before = doc.page_mut().asked;
    assert_eq!(table.call(&mut doc, "talk", &json!({"say": "Done."})).unwrap(), json!({}));
    assert_eq!(doc.page_mut().asked, before + 1);
}

/// Words that came with a call that was refused are not lost, and an agent that waits is given them at once.
#[test]
fn words_that_came_with_a_refusal_are_given_next() {
    let (mut doc, mut table) = connected();
    let at = sheets(&mut doc, &mut table).unwrap();
    tell(doc.page_mut(), "stop");
    let area = json!({"revision": at["revision"], "sheet": at["sheet"], "row": "area", "args": {"at": [5, 5]}});
    assert!(table.call(&mut doc, "measure", &area).is_err(), "nothing is there to measure");
    let before = doc.page_mut().asked;
    let said = table.call(&mut doc, "talk", &json!({"wait": true})).unwrap();
    assert_eq!(said["person_says"], json!(["stop"]));
    assert!(doc.page_mut().asked <= before + 2, "it does not wait for more");
}

#[test]
fn talk_is_for_a_window_and_reads_its_arguments() {
    let code = |r: Result<Value, CallError>| match r {
        Err(CallError::Refused(refusal)) => refusal.code,
        other => panic!("{other:?}"),
    };
    let (mut doc, mut table) = connected();
    for odd in [json!({"say": 1}), json!({"wait": "yes"}), json!({"text": "hello"})] {
        assert_eq!(code(table.call(&mut doc, "talk", &odd)), "bad_arguments", "{odd}");
    }
    let mut pad = pad();
    assert_eq!(code(table.call(&mut PadDocument::new(&mut pad), "talk", &json!({"say": "x"}))), "no_window");
    let mut plain = Table::new(&ludwig_drafting::ARGUMENTS);
    assert_eq!(plain.call(&mut PadDocument::new(&mut pad), "talk", &Value::Null), Err(CallError::UnknownTool));
}

#[test]
fn answers_to_press_end_a_turn_and_wait() {
    let (mut doc, mut table) = connected();
    doc.page_mut().writes = Some((2, "In the east wing."));
    let asks = json!({"say": "Where to?", "choices": ["North of the patio.", "In the east wing."]});
    assert_eq!(table.call(&mut doc, "talk", &asks).unwrap(), json!({"person_says": ["In the east wing."]}));
    for odd in [
        json!({"choices": ["One.", "Two."]}),
        json!({"say": "Which?", "choices": ["One."]}),
        json!({"say": "Which?", "choices": ["1", "2", "3", "4", "5"]}),
        json!({"say": "Which?", "choices": ["One.", " "]}),
        json!({"say": "Which?", "choices": ["One.", "x".repeat(91)]}),
        json!({"say": "Which?", "choices": ["One.", "Two."], "steps": ["Slab"]}),
    ] {
        let Err(CallError::Refused(why)) = table.call(&mut doc, "talk", &odd) else { panic!("{odd}") };
        assert_eq!(why.code, "bad_arguments", "{odd}");
    }
}
