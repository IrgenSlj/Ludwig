//! How the person wants to work with an agent, which they say in their window (V510), reaches it with its first look, and again when
//! they changed it.

use crate::pad::{Open, pad};
use ludwig_agent::page::PageDocument;
use ludwig_agent::port::{Document, Query};
use ludwig_sketchbook::pad::{Command, Pace};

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
