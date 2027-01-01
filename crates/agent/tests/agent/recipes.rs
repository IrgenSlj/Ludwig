//! Recipes by an agent (3.3, V463): one that it kept is seen by the next with all it needs to run it, and read whole to change it.

use crate::pad::pad;
use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::Table;
use ludwig_sketchbook::pad::Command;
use serde_json::{Value, json};

fn call(table: &mut Table, doc: &mut PadDocument<'_>, tool: &str, args: Value) -> Value {
    table.call(doc, tool, &args).unwrap_or_else(|e| panic!("{tool} {args}: {e:?}"))
}

fn run(table: &mut Table, doc: &mut PadDocument<'_>, row: &str, args: Value) -> Value {
    let at = call(table, doc, "inspect", json!({"what": "sheets"}));
    let sent = json!({"revision": at["revision"], "sheet": at["sheet"], "row": row, "args": args});
    let p = call(table, doc, "propose", sent);
    call(table, doc, "commit", json!({"proposal": p["proposal"]}));
    p["record"].clone()
}

fn post() -> Value {
    json!({
        "name": "Post",
        "text": "A post on a foot.",
        "steps": [
            {"row": "box", "args": {"corners": [[0, 0], [400, 400]], "height": 100, "name": "Foot"}},
            {"row": "box", "args": {"corners": [[100, 100], [300, 300]], "height": 2600, "name": "Post"}},
        ],
        "varies": [{"name": "height", "drawn": 2600.0, "least": 2000.0, "most": 4000.0, "goes": [{"step": 1, "at": "height"}]}],
    })
}

#[test]
fn a_recipe_that_one_agent_kept_is_run_by_the_next() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Plan".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut strong = Table::new(&ludwig_drafting::ARGUMENTS);
    let first = call(&mut strong, &mut doc, "inspect", json!({"what": "sheets"}));
    assert!(first["record"].get("recipes").is_none(), "what is not there takes no room");
    run(&mut strong, &mut doc, "keep_recipe", post());

    let mut small = Table::new(&ludwig_drafting::ARGUMENTS);
    let seen = call(&mut small, &mut doc, "inspect", json!({"what": "sheets"}));
    let values = json!([{"name": "height", "drawn": 2600.0, "least": 2000.0, "most": 4000.0}]);
    assert_eq!(seen["record"]["recipes"], json!([{"name": "Post", "text": "A post on a foot.", "values": values}]));
    let args = json!({"name": "Post", "at": [5000, 0], "values": [{"name": "height", "to": 3000}]});
    run(&mut small, &mut doc, "recipe", args);
    let solids = call(&mut small, &mut doc, "inspect", json!({"what": "solids"}));
    let names: Vec<_> = solids["record"]["rows"].as_array().unwrap().iter().map(|row| row["name"].clone()).collect();
    assert_eq!(names, ["Foot", "Post"]);

    // The run is there to be given another height, and its solids stay the same ones.
    let recipes = |table: &mut Table, doc: &mut PadDocument<'_>| {
        call(table, doc, "inspect", json!({"what": "sheets"}))["record"]["recipes"][0]["runs"].clone()
    };
    let runs = recipes(&mut small, &mut doc);
    assert_eq!(runs[0]["values"], json!({"height": 3000.0}), "{runs}");
    run(&mut small, &mut doc, "recipe", json!({"use": runs[0]["use"], "values": [{"name": "height", "to": 3500}]}));
    let after = call(&mut small, &mut doc, "inspect", json!({"what": "solids"}));
    let ids = |seen: &Value| -> Vec<Value> {
        seen["record"]["rows"].as_array().unwrap().iter().map(|row| row["id"].clone()).collect()
    };
    assert_eq!(
        (ids(&after), recipes(&mut small, &mut doc)[0]["values"].clone()),
        (ids(&solids), json!({"height": 3500.0}))
    );

    // What it reads is the call that keeps it: changed in a word and sent again, it is changed.
    let mut whole =
        call(&mut small, &mut doc, "inspect", json!({"what": "item", "id": "post"}))["record"]["recipe"].clone();
    let sent: Value = post();
    assert_eq!((&whole["steps"], &whole["varies"]), (&sent["steps"], &sent["varies"]));
    whole["text"] = "Ours.".into();
    run(&mut small, &mut doc, "keep_recipe", whole);
    assert_eq!(doc.pad_mut().book().live_recipes().map(|r| &*r.def.text).collect::<Vec<_>>(), ["Ours."]);
}
