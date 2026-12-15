//! The tool table over the real drafting catalogue: each tool, each argument refusal, and each document refusal
//! a model can meet, with every answer checked against the tool's output schema.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table, Tool};
use ludwig_sketchbook::model::SheetKind;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0 }).unwrap();
    pad
}

fn table() -> Table {
    Table::new(ludwig_drafting::call::REFERENCES)
}

/// The answer, checked against the tool's output schema.
fn call(table: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: Value) -> Value {
    let answer = table.call(doc, name, &args).unwrap_or_else(|e| panic!("{name} {args}: {e:?}"));
    let tool = table.tools().iter().find(|t| t.name == name).unwrap();
    conforms(&answer, &schema(tool.output));
    answer
}

fn refused(table: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: Value) -> (&'static str, String) {
    match table.call(doc, name, &args) {
        Err(CallError::Refused(r)) => (r.code, r.message),
        other => panic!("{name} {args}: expected a refusal, got {other:?}"),
    }
}

fn schema(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The top level of `schema`: an object holding its required keys, each of its declared type.
fn conforms(value: &Value, schema: &Value) {
    assert!(value.is_object(), "{value}");
    for key in schema["required"].as_array().into_iter().flatten() {
        assert!(value.get(key.as_str().unwrap()).is_some(), "{value} lacks {key}");
    }
    for (key, property) in schema["properties"].as_object().into_iter().flatten() {
        let Some(v) = value.get(key) else { continue };
        let ok = match property["type"].as_str() {
            Some("string") => v.is_string(),
            Some("integer") => v.is_u64(),
            Some("number") => v.is_number(),
            Some("boolean") => v.is_boolean(),
            Some("object") => v.is_object(),
            Some("array") => v.is_array(),
            _ => true,
        };
        assert!(ok, "{key} = {v} is not {}", property["type"]);
    }
}

fn line() -> Value {
    json!({"refs": [[10.0, 20.0], [40.0, 60.0]]})
}

#[test]
fn the_table_is_four_tools_with_object_schemas() {
    let names = |t: &Table| t.tools().iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(&table()), ["rows", "inspect", "propose", "commit"]);
    assert_eq!(names(&table().read_only()), ["rows", "inspect", "propose"]);
    for tool in table().tools() {
        let Tool { name, input, output, .. } = *tool;
        assert!(name.bytes().all(|b| b.is_ascii_lowercase()), "{name}");
        for s in [schema(input), schema(output)] {
            assert_eq!(s["type"], "object", "{name}");
            let properties = s["properties"].as_object().cloned().unwrap_or_default();
            for key in s["required"].as_array().into_iter().flatten() {
                assert!(properties.contains_key(key.as_str().unwrap()), "{name}: {key}");
            }
        }
    }
    assert!(table().tools().iter().all(|t| t.read_only != (t.name == "commit")));
}

#[test]
fn rows_lists_the_callable_catalogue_and_the_reference_grammar() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let answer = call(&mut table(), &mut doc, "rows", Value::Null);
    assert_eq!(answer["rows"][0], json!({"id": "line", "name": "Line", "example": {"refs": [[0, 0], [3000, 0]]}}));
    assert_eq!(answer["rows"].as_array().unwrap().len(), 15);
    assert_eq!(answer["references"], ludwig_drafting::call::REFERENCES);
    assert_eq!(refused(&mut table(), &mut doc, "rows", json!({"all": true})).0, "bad_arguments");
}

#[test]
fn inspect_reads_pages_and_items_and_gives_the_scope() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let sheets = call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    assert_eq!((sheets["revision"].as_u64(), sheets["sheet"].as_str()), (Some(0), Some("sheet-1")));
    assert_eq!(sheets["record"]["active"]["units"], "paper_mm");
    let items = call(&mut t, &mut doc, "inspect", json!({"what": "items", "offset": 0}));
    assert_eq!(items["record"]["rows"], json!([]));
    for (args, code) in [
        (json!({"what": "item", "id": "nothing"}), "no_item"),
        (json!({"what": "item"}), "bad_arguments"),
        (json!({"what": "item", "id": ""}), "bad_arguments"),
        (json!({"what": "item", "id": "a", "offset": 1}), "bad_arguments"),
        (json!({"what": "sheets", "id": "a"}), "bad_arguments"),
        (json!({"what": "items", "offset": -1}), "bad_arguments"),
        (json!({"what": "items", "offset": 1.5}), "bad_arguments"),
        (json!({"what": "layers"}), "bad_arguments"),
        (json!({}), "bad_arguments"),
        (json!({"what": "sheets", "page": 2}), "bad_arguments"),
        (json!(["sheets"]), "bad_arguments"),
    ] {
        assert_eq!(refused(&mut t, &mut doc, "inspect", args.clone()).0, code, "{args}");
    }
}

#[test]
fn a_line_is_proposed_dry_then_committed_by_its_id_alone() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let start = doc.pad().book().to_json();
    assert_eq!(
        refused(&mut t, &mut doc, "propose", json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line()}))
            .0,
        "not_inspected"
    );
    call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    let checks = json!([{"item": 0, "length": 50.0}]);
    let p = call(
        &mut t,
        &mut doc,
        "propose",
        json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line(), "checks": checks}),
    );
    assert_eq!((p["ok"].as_bool(), p["revision"].as_u64()), (Some(true), Some(0)));
    assert_eq!(p["record"]["checks"][0]["is"], 50.0);
    assert_eq!(doc.pad().book().to_json(), start);
    let id = p["proposal"].clone();
    let done = call(&mut t, &mut doc, "commit", json!({"proposal": id}));
    assert_eq!(done, json!({"proposal": id, "revision": 1}));
    let made = p["record"]["made"][0]["id"].as_str().unwrap();
    let item = call(&mut t, &mut doc, "inspect", json!({"what": "item", "id": made}));
    assert_eq!(item["record"]["geometry"]["length"], 50.0);
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": id})).0, "nothing_proposed");
}

#[test]
fn propose_refuses_bad_arguments_before_the_document_sees_them() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let base = json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line()});
    let with = |key: &str, v: Value| {
        let mut args = base.clone();
        args[key] = v;
        args
    };
    let without = |key: &str| {
        let mut args = base.clone();
        args.as_object_mut().unwrap().remove(key);
        args
    };
    for args in [
        without("revision"),
        without("sheet"),
        without("row"),
        without("args"),
        with("revision", json!("0")),
        with("args", json!([[0, 0], [1, 0]])),
        with("checks", json!({"item": 0, "length": 1})),
        with("checks", json!([{"item": 0}])),
        with("checks", json!([{"item": -1, "length": 1}])),
        with("checks", json!([{"item": 0, "length": "50"}])),
        with("checks", json!([{"item": 0, "length": 50, "unit": "mm"}])),
        with("scope", json!({})),
    ] {
        assert_eq!(refused(&mut t, &mut doc, "propose", args.clone()).0, "bad_arguments", "{args}");
    }
    let (code, message) = refused(&mut t, &mut doc, "propose", with("checks", json!([1])));
    assert_eq!((code, message.starts_with("`checks[0]`")), ("bad_arguments", true), "{message}");
    assert_eq!(refused(&mut t, &mut doc, "propose", with("row", json!("spline"))).0, "unknown_row");
    assert_eq!(refused(&mut t, &mut doc, "propose", with("revision", json!(3))).0, "stale");
    assert_eq!(refused(&mut t, &mut doc, "propose", with("sheet", json!("sheet-9"))).0, "sheet_changed");
}

#[test]
fn commit_refuses_a_failed_check_a_replaced_proposal_and_a_hand_edit() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let propose = |t: &mut Table, doc: &mut PadDocument<'_>, revision: u64, length: f64| {
        let checks = json!([{"item": 0, "length": length}]);
        let args = json!({"revision": revision, "sheet": "sheet-1", "row": "line", "args": line(), "checks": checks});
        call(t, doc, "propose", args)["proposal"].clone()
    };
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": "p"})).0, "nothing_proposed");
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));

    let failed = propose(&mut t, &mut doc, 0, 49.0);
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": failed})).0, "check_failed");

    let first = propose(&mut t, &mut doc, 0, 50.0);
    let second = propose(&mut t, &mut doc, 0, 50.0);
    assert_ne!(first, second);
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": first})).0, "superseded");
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": "made-up"})).0, "superseded");

    doc.pad_mut().command(Command::NewSheet { name: "Overlay".into(), kind: SheetKind::Trace }).unwrap();
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": second})).0, "stale");
    for args in [json!({}), json!({"proposal": ""}), json!({"proposal": 3}), json!({"proposal": "a", "force": true})] {
        assert_eq!(refused(&mut t, &mut doc, "commit", args.clone()).0, "bad_arguments", "{args}");
    }
}

#[test]
fn a_read_only_table_and_an_unknown_name_serve_no_tool() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table().read_only();
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let p =
        call(&mut t, &mut doc, "propose", json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line()}));
    assert_eq!(t.call(&mut doc, "commit", &json!({"proposal": p["proposal"]})), Err(CallError::UnknownTool));
    assert_eq!(table().call(&mut doc, "draw", &json!({})), Err(CallError::UnknownTool));
    assert_eq!(doc.pad().revision(), 0);
}

#[test]
fn an_asking_table_commits_only_what_the_person_said_yes_to() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table().asking();
    let propose = |t: &mut Table, doc: &mut PadDocument<'_>, revision: u64, length: f64| {
        let checks = json!([{"item": 0, "length": length}]);
        let args = json!({"revision": revision, "sheet": "sheet-1", "row": "line", "args": line(), "checks": checks});
        call(t, doc, "propose", args)["proposal"].as_str().unwrap().to_owned()
    };
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let failed = propose(&mut t, &mut doc, 0, 49.0);
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": failed})).0, "check_failed");

    let id = propose(&mut t, &mut doc, 0, 50.0);
    assert_eq!(refused(&mut t, &mut doc, "commit", json!({"proposal": failed})).0, "superseded");
    let Err(CallError::Approve(pending)) = t.call(&mut doc, "commit", &json!({"proposal": id})) else { panic!() };
    assert_eq!(
        (pending.id.as_str(), pending.summary.as_str()),
        (id.as_str(), "line on sheet-1: makes 1 item (length 50); 1 check passed.")
    );
    assert_eq!(doc.pad().revision(), 0);
    assert_eq!(t.approved(&mut doc, &id).unwrap(), json!({"proposal": id, "revision": 1}));
    assert_eq!(t.approved(&mut doc, &id).unwrap_err().code, "nothing_proposed");

    let id = propose(&mut t, &mut doc, 1, 50.0);
    assert!(matches!(t.call(&mut doc, "commit", &json!({"proposal": id})), Err(CallError::Approve(_))));
    doc.pad_mut().command(Command::NewSheet { name: "Overlay".into(), kind: SheetKind::Trace }).unwrap();
    assert_eq!(t.approved(&mut doc, &id).unwrap_err().code, "stale");
    assert_eq!(table().read_only().approved(&mut doc, &id).unwrap_err().code, "read_only");
}

#[test]
fn a_summary_names_what_a_proposal_does_and_each_failed_check() {
    use ludwig_agent::port::{Document, Scope};
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let session = doc.inspect(ludwig_agent::port::Query::Sheets { offset: 0 }).unwrap().scope.session;
    let scope = Scope { session, revision: 0, sheet: "sheet-1".into() };
    let checks = json!([{"item": 0, "length": 50.0}, {"item": 0, "length": 49.0}, {"item": 3, "length": 1.0}]);
    let p = doc.propose(&scope, &json!({"id": "line", "args": line(), "checks": checks})).unwrap();
    assert_eq!(
        p.summary,
        "line on sheet-1: makes 1 item (length 50); 2 of 3 checks failed: item 0 is 50 long, not 49; item 3 has no length."
    );
}
