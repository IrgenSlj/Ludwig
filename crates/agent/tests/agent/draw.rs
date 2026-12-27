//! A step in one call (PLAN OC11f): `draw` checks a row, draws it and answers with what stands. It waits for the person where
//! a commit would, and the same call sent again never draws twice.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table};
use ludwig_sketchbook::pad::{Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue })
}

fn table() -> Table {
    Table::new(&ludwig_drafting::ARGUMENTS).in_one()
}

fn call(table: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: &Value) -> Value {
    let answer = table.call(doc, name, args).unwrap_or_else(|e| panic!("{name} {args}: {e:?}"));
    let tool = table.tools().iter().find(|t| t.name == name).unwrap();
    if let Some(output) = tool.output {
        let schema = serde_json::from_str(output).unwrap();
        ludwig_agent::check::check(&schema, &answer).unwrap_or_else(|e| panic!("{e}: {answer}"));
    }
    answer
}

fn refused(table: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: &Value) -> (&'static str, String) {
    match table.call(doc, name, args) {
        Err(CallError::Refused(r)) => (r.code, r.message),
        other => panic!("{name} {args}: expected a refusal, got {other:?}"),
    }
}

fn step(revision: u64, row: &str, args: Value) -> Value {
    json!({"revision": revision, "sheet": "sheet-1", "row": row, "args": args})
}

fn line(revision: u64, checks: Value) -> Value {
    let mut step = step(revision, "line", json!({"refs": [[10.0, 20.0], [40.0, 60.0]]}));
    step["checks"] = checks;
    step
}

#[test]
fn one_tool_draws_in_place_of_two() {
    let names = |t: &Table| t.tools().iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(&table()), ["rows", "inspect", "measure", "draw"]);
    assert_eq!(names(&table().beside_window()), ["rows", "inspect", "measure", "draw", "views"]);
    assert_eq!(names(&table().read_only()), ["rows", "inspect", "measure", "propose"], "what draws nothing proposes");

    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    let help = call(&mut t, &mut doc, "rows", &json!({"ids": ["line", "area"]}));
    assert_eq!((&help["rows"][0]["tool"], &help["rows"][1]["tool"]), (&json!("draw"), &json!("measure")));
    assert_eq!(t.call(&mut doc, "propose", &line(0, json!([]))), Err(CallError::UnknownTool));
}

/// Its answer is all the next step needs: what stands now, and the revision and sheet to name.
#[test]
fn steps_follow_each_other_without_another_look() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    assert_eq!(refused(&mut t, &mut doc, "draw", &line(0, json!([]))).0, "not_inspected");
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));

    let drawn = call(&mut t, &mut doc, "draw", &line(0, json!([{"item": 0, "length": 50.0}])));
    let id = drawn["made"][0]["id"].clone();
    let made = json!([{"id": id, "shape": "line", "from": [10, 20], "to": [40, 60], "length": 50.0}]);
    assert_eq!(drawn, json!({"drawn": true, "revision": 1, "sheet": "sheet-1", "made": made}));

    let on = |key: &str| drawn[key].clone();
    let by = json!({"items": [id], "base": [0.0, 0.0], "target": [5.0, 0.0]});
    let moved = json!({"revision": on("revision"), "sheet": on("sheet"), "row": "move", "args": by});
    let moved = call(&mut t, &mut doc, "draw", &moved);
    assert_eq!((&moved["revision"], &moved["changed"][0]["was"]), (&json!(2), &json!([10, 20, 40, 60])));
    assert_eq!(moved["changed"][0]["from"], json!([15, 20]));
    assert_eq!(moved.get("reach"), None, "what moved is told once");
    assert_eq!(doc.pad().revision(), 2);
}

#[test]
fn a_failed_check_draws_nothing_and_says_why() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let (code, why) = refused(&mut t, &mut doc, "draw", &line(0, json!([{"item": 0, "length": 49.0}])));
    assert_eq!(code, "check_failed");
    assert!(why.starts_with("nothing is drawn") && why.contains("item 0 is 50 long, not 49"), "{why}");
    assert_eq!(doc.pad().revision(), 0);
    // Put right, it is drawn.
    assert_eq!(call(&mut t, &mut doc, "draw", &line(0, json!([{"item": 0, "length": 50.0}])))["revision"], 1);
}

/// A call names its sheet, so it draws there, also when another was looked at last.
#[test]
fn a_step_is_drawn_on_the_sheet_it_names() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let figure = call(&mut t, &mut doc, "draw", &step(0, "new_figure", json!({"name": "Plan"})));
    let plan = figure["figures"][0]["id"].clone();
    let mut asked = line(1, json!([]));
    for sheet in [json!("sheet-1"), plan.clone(), json!("sheet-1")] {
        asked["sheet"] = sheet.clone();
        let drawn = call(&mut t, &mut doc, "draw", &asked);
        assert_eq!(drawn["sheet"], sheet);
        asked["revision"] = drawn["revision"].clone();
    }
    asked["sheet"] = json!("sheet-9");
    let (code, why) = refused(&mut t, &mut doc, "draw", &asked);
    assert!(code == "no_sheet" && why.contains("sheet-9"), "{why}");
}

/// An answer can be lost on its way, so a client may send a call again.
#[test]
fn the_same_call_again_draws_nothing_more() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let first = call(&mut t, &mut doc, "draw", &line(0, json!([])));
    assert_eq!(first.get("again"), None);
    let mut second = call(&mut t, &mut doc, "draw", &line(0, json!([])));
    assert!(second["again"].take().as_str().is_some_and(|s| s.contains("not drawn twice")), "{second}");
    second.as_object_mut().unwrap().remove("again");
    assert_eq!((second, doc.pad().revision()), (first, 1));
    // On the new revision it is another line.
    assert_eq!(call(&mut t, &mut doc, "draw", &line(1, json!([])))["revision"], 2);
}

/// Where the person is asked, the call waits for their yes, and sent again it goes on waiting for the same step.
#[test]
fn a_step_waits_for_the_yes_where_a_commit_would() {
    let (mut pad, mut t) = (pad(), table().asking());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let asked = line(0, json!([{"item": 0, "length": 50.0}]));
    let Err(CallError::Approve(first)) = t.call(&mut doc, "draw", &asked) else { panic!() };
    let Err(CallError::Approve(again)) = t.call(&mut doc, "draw", &asked) else { panic!() };
    assert_eq!(first, again, "one step, asked about once more");
    assert_eq!(doc.pad().revision(), 0);
    let drawn = t.approved(&mut doc, &first.id).unwrap();
    assert_eq!((&drawn["drawn"], &drawn["revision"]), (&json!(true), &json!(1)));
    assert_eq!(drawn["made"][0]["length"], 50.0);

    // What deletes waits whatever the host allows.
    let mut t = table();
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let gone = step(1, "delete", json!({"items": [drawn["made"][0]["id"]]}));
    let Err(CallError::Approve(pending)) = t.call(&mut doc, "draw", &gone) else { panic!() };
    assert_eq!(doc.pad().revision(), 1, "nothing is gone yet");
    assert_eq!(t.approved(&mut doc, &pending.id).unwrap()["removed"], json!([drawn["made"][0]["id"]]));
}
