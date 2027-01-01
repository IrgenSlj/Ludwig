//! What is open in the project reaches an agent beside a window with its first look, and again when it changed (3.22, V529).

use crate::pad::{Open, pad};
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Query, Refusal};
use ludwig_agent::tools::Table;
use ludwig_book::model::SheetKind;
use ludwig_sketchbook::pad::Command;
use serde_json::{Value, json};

/// A page that says which solids did not pass, as `apps/pad/app.js` adds them to what the pad answers, and its clock.
struct Built(Open, Value);

impl Page for Built {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        let mut answer: Value = serde_json::from_str(&self.0.ask(question)?).unwrap();
        answer["faults"] = self.1.clone();
        Ok(answer.to_string())
    }

    fn rest(&mut self, _: u32) -> bool {
        false
    }
}

fn told(doc: &mut dyn Document) -> Option<Value> {
    doc.inspect(Query::Sheets { offset: 0 }).unwrap().record.get("open").cloned()
}

fn draw(doc: &mut PageDocument<Built>, row: &str, args: &Value) -> Value {
    let mut table = Table::new(&ludwig_drafting::ARGUMENTS).in_one().beside_window();
    let at = table.call(doc, "inspect", &json!({"what": "sheets"})).unwrap();
    let step = json!({"revision": at["revision"], "sheet": at["sheet"], "row": row, "args": args});
    table.call(doc, "draw", &step).unwrap()
}

#[test]
fn solids_that_did_not_pass_are_told_by_name_once_and_when_they_change() {
    let mut doc = PageDocument::new(Built(Open(pad()), Value::Null), pad());
    assert_eq!(told(&mut doc), None, "nothing is open in an empty project");
    doc.page_mut().0.0.command(Command::NewFigure { name: "Plan".into() }).unwrap();
    draw(&mut doc, "box", &json!({"corners": [[0, 0], [300, 300]], "height": 2500, "name": "Foot"}));
    let part = doc.page_mut().0.0.book().parts[0].meta.id.clone();
    doc.begin();
    assert_eq!(told(&mut doc), None, "a solid that passed is not open");

    let fault = |part: &str| json!([{"part": part, "why": "it shows, but without Slab, which does not touch it"}]);
    doc.page_mut().1 = fault(&part);
    let row = json!({"id": part, "name": "Foot", "why": "it shows, but without Slab, which does not touch it"});
    let open = json!({"solids_that_did_not_pass": [row]});
    assert_eq!(told(&mut doc), Some(open.clone()));
    assert_eq!(told(&mut doc), None, "it knows them");
    doc.begin();
    assert_eq!(told(&mut doc), Some(open), "the next agent does not");
    doc.page_mut().1 = fault("gone");
    assert_eq!(told(&mut doc), Some(json!({})), "mended, or no longer there, is news too");

    // A sketch over the plan, drawn after the last solid: nobody built it yet.
    let hand = &mut doc.page_mut().0.0;
    hand.tick(60_000.0);
    hand.command(Command::NewSheet { kind: SheetKind::Trace, name: "Sketch 1".into() }).unwrap();
    let sketch = hand.active_sheet().0.clone();
    assert_eq!(told(&mut doc), None, "an empty one asks for nothing");
    draw(&mut doc, "line", &json!({"refs": [[0, 0], [900, 0]]}));
    let newer = json!({"sketches_newer_than_the_solids": [{"sheet": sketch, "name": "Sketch 1"}]});
    assert_eq!(told(&mut doc), Some(newer));
}

#[test]
fn views_that_come_to_lie_over_one_another_are_told_by_their_page() {
    let mut doc = PageDocument::new(Built(Open(pad()), Value::Null), pad());
    let page = doc.page_mut().0.0.active_sheet().0.clone();
    let mut figure = |name: &str| {
        doc.page_mut().0.0.command(Command::NewFigure { name: name.into() }).unwrap();
        draw(&mut doc, "rectangle", &json!({"corners": [[0, 0], [4000, 2000]]}));
        doc.page_mut().0.0.active_sheet().0.clone()
    };
    let (plan, front) = (figure("Plan"), figure("Front"));
    doc.page_mut().0.0.command(Command::Select { sheet: page.clone() }).unwrap();
    for (of, x) in [(&plan, 60), (&front, 150)] {
        draw(&mut doc, "place_view", &json!({"figure": of, "scale": 50, "middle": [x, 150]}));
    }
    assert_eq!(told(&mut doc), None, "80 mm wide each, side by side");

    doc.page_mut().0.0.command(Command::Select { sheet: plan }).unwrap();
    draw(&mut doc, "rectangle", &json!({"corners": [[0, 0], [9000, 2000]]}));
    let name = doc.page_mut().0.0.book().sheets[0].head.name.clone();
    let row = json!({"sheet": page, "name": name, "views": ["Plan", "Front"]});
    assert_eq!(told(&mut doc), Some(json!({"views_over_one_another": [row]})), "the plan has grown over the other");
}
