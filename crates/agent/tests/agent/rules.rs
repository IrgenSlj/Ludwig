//! What holds for the project reaches an agent with its first look, and again when it changed.

use crate::pad::{Open, pad};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Query, Refusal};
use ludwig_agent::rules;
use serde_json::{Value, json};

/// A page that keeps rules beside its book, as `apps/pad/app.js` adds them to what the pad answers.
struct Ruled(Open, Value);

impl Page for Ruled {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        let mut answer: Value = serde_json::from_str(&self.0.ask(question)?).unwrap();
        answer["rules"] = self.1.clone();
        Ok(answer.to_string())
    }

    fn rest(&mut self, _: u32) -> bool {
        false
    }
}

fn told(doc: &mut dyn Document) -> Option<Value> {
    doc.inspect(Query::Items { offset: 0 }).unwrap().record.get("holds_for_this_project").cloned()
}

#[test]
fn an_agent_in_a_window_is_told_once_and_again_when_they_change() {
    let mut doc = PageDocument::new(Ruled(Open(pad()), json!([])), pad());
    assert_eq!(told(&mut doc), None, "without any nothing is said");
    doc.page_mut().1 = json!(["Posts stand on the grid"]);
    assert_eq!(told(&mut doc), Some(json!(["Posts stand on the grid"])));
    assert_eq!(told(&mut doc), None, "it knows them");
    doc.begin();
    assert_eq!(told(&mut doc), Some(json!(["Posts stand on the grid"])), "the next agent does not");
    doc.page_mut().1 = json!([]);
    assert_eq!(told(&mut doc), Some(json!([])), "that none holds any more is news too");
}

#[test]
fn a_file_without_a_window_tells_them_too() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    doc.hold(rules::read(br#"{"kind":"ludwig.rules","version":1,"lines":["Steel is white"]}"#));
    assert_eq!(told(&mut doc), Some(json!(["Steel is white"])));
    assert_eq!(told(&mut doc), None);
}

#[test]
fn a_file_from_anyone_says_no_more_than_the_page_would_write() {
    let long = "a\n b ".repeat(400);
    let many: Vec<Value> =
        [json!(long), json!("  "), json!(7)].into_iter().chain((0..40).map(|i| json!(format!("r{i}")))).collect();
    let text = |version: u32| json!({"kind": "ludwig.rules", "version": version, "lines": many}).to_string();
    let read = rules::read(text(1).as_bytes());
    assert_eq!((read.len(), read[0].chars().count(), read[0].contains('\n'), &*read[1]), (20, 200, false, "r0"));
    assert!(rules::read(text(2).as_bytes()).is_empty() && rules::read(b"{").is_empty());
}
