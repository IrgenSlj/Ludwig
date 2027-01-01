//! The tool table over the real drafting catalogue: each tool, each argument refusal, and each document refusal
//! a model can meet, with every answer checked against the tool's output schema.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table, Tool, version};
use ludwig_book::model::SheetKind;
use ludwig_drafting::ARGUMENTS;
use ludwig_ops::table::CAME;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::{Arguments, Catalogue, Takes};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

fn table() -> Table {
    Table::new(&ludwig_drafting::ARGUMENTS)
}

/// The answer, checked against the tool's output schema where it has one.
fn call(table: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: Value) -> Value {
    let answer = table.call(doc, name, &args).unwrap_or_else(|e| panic!("{name} {args}: {e:?}"));
    let tool = table.tools().iter().find(|t| t.name == name).unwrap();
    if let Some(output) = tool.output {
        conforms(&answer, &schema(output));
    }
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
    ludwig_agent::check::check(schema, value).unwrap_or_else(|e| panic!("{e}: {value}"));
}

fn line() -> Value {
    json!({"refs": [[10.0, 20.0], [40.0, 60.0]]})
}

#[test]
fn the_table_is_five_tools_with_object_schemas_and_three_more_beside_a_window() {
    let names = |t: &Table| t.tools().iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(&table()), ["rows", "inspect", "measure", "propose", "commit"]);
    assert_eq!(names(&table().read_only()), ["rows", "inspect", "measure", "propose"]);
    let beside = table().beside_window();
    assert_eq!(names(&beside), ["rows", "inspect", "measure", "propose", "commit", "views", "settings", "talk"]);
    for tool in beside.tools() {
        let Tool { name, input, output, .. } = *tool;
        assert!(name.bytes().all(|b| b.is_ascii_lowercase()), "{name}");
        for s in [Some(input), output].into_iter().flatten().map(schema) {
            assert_eq!(s["type"], "object", "{name}");
            let properties = s["properties"].as_object().cloned().unwrap_or_default();
            for key in s["required"].as_array().into_iter().flatten() {
                assert!(properties.contains_key(key.as_str().unwrap()), "{name}: {key}");
            }
        }
    }
    assert!(beside.tools().iter().all(|t| t.read_only != ["commit", "settings"].contains(&t.name)));
    // What a model alone reads goes out once, as text: with a schema it would go out as a record too.
    let told: Vec<_> = beside.tools().iter().filter(|t| t.output.is_none()).map(|t| t.name).collect();
    assert_eq!(told, ["rows"]);
}

#[test]
fn rows_lists_every_row_by_what_it_does() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let answer = call(&mut table(), &mut doc, "rows", Value::Null);
    let does: Value = ARGUMENTS.rows.iter().map(|r| (r.id.to_owned(), json!(r.does))).collect::<Map<_, _>>().into();
    assert_eq!(answer, json!({ "does": does, "version": version(&ARGUMENTS) }));
    assert_eq!(does["circle"], "A circle by its radius, points on it or curves it touches.");
}

/// A program that comes back is told which commands came since, and whether the others are as it knew them (V312).
#[test]
fn rows_tells_what_came_since_a_version() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let now = version(&ARGUMENTS);
    let mut since = |known: &str| call(&mut table(), &mut doc, "rows", json!({ "since": known }));
    assert_eq!(since(&now), json!({"version": now, "new": {}, "others": "as they were"}));

    // One that knew all but the last two that a program can call.
    let last = CAME.iter().rposition(|id| ARGUMENTS.rows.iter().any(|r| r.id == *id)).unwrap();
    let before = CAME[..last].iter().rposition(|id| ARGUMENTS.rows.iter().any(|r| r.id == *id)).unwrap();
    let told = since(&format!("{before}-00000000"));
    let new: Vec<_> = told["new"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(BTreeSet::from_iter(new), BTreeSet::from([CAME[before], CAME[last]]));
    assert!(told["others"].as_str().unwrap().starts_with("changed"));

    for wrong in ["", "12", "9999-00000000", "x-00000000", "12-0"] {
        assert_eq!(refused(&mut table(), &mut doc, "rows", json!({ "since": wrong })).0, "bad_arguments", "{wrong}");
    }
    let both = json!({"since": now, "ids": ["line"]});
    assert_eq!(refused(&mut table(), &mut doc, "rows", both).0, "bad_arguments");
}

/// A new row, a new field and other words each change the version by themselves.
#[test]
fn the_version_is_worked_out_from_the_table() {
    let one = Takes { id: "line", does: "A line.", reads: false, fields: &[("refs", "{}")] };
    let of = |rows: Vec<Takes>| version(&Arguments { rows: Vec::leak(rows), ..ARGUMENTS });
    let first = of(vec![one]);
    assert_eq!(first, of(vec![one]));
    for other in [
        vec![one, Takes { id: "arc", ..one }],
        vec![Takes { does: "A straight line.", ..one }],
        vec![Takes { fields: &[("refs", "{}"), ("close", "{}")], ..one }],
        vec![Takes { fields: &[("ref", "s{}")], ..one }],
    ] {
        assert_ne!(first, of(other));
    }
}

#[test]
fn rows_gives_the_rows_named_whole() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let answer = call(&mut table(), &mut doc, "rows", json!({"ids": ["edit_paper", "area"]}));
    let ids: Vec<_> = answer["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["edit_paper", "area"]);
    let paper = &answer["rows"][0];
    assert_eq!((&paper["name"], &paper["tool"]), (&json!("Edit paper"), &json!("propose")));
    assert_eq!(paper["example"], json!({"format": "A4", "scale": null}));
    assert!(paper["args"]["landscape"].as_str().unwrap().starts_with("true | false: Lying or standing."));
    assert!(paper["args"]["scale"].as_str().unwrap().starts_with("number above 0 or null: N in 1:N"));
    assert_eq!(paper["args"].as_object().unwrap().len(), 3);
    assert_eq!(answer["rows"][1]["tool"], "measure");
    assert!(answer["rows"][1]["args"]["at"].as_str().unwrap().starts_with("point: A point inside the region"));
    // How a point is written comes once, and only with a row that takes one.
    assert_eq!(answer["references"], ludwig_drafting::call::REFERENCES);
    let plain = call(&mut table(), &mut doc, "rows", json!({"ids": ["edit_paper"]}));
    assert_eq!(plain.as_object().unwrap().len(), 1);
}

/// Each field is one line: how it is written, then what it means (OC11e). A call is still checked against its schema.
#[test]
fn a_field_is_said_in_one_line_whatever_its_schema() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let all: Vec<_> = ARGUMENTS.rows.iter().map(|r| r.id).collect();
    let answer = call(&mut table(), &mut doc, "rows", json!({"ids": all}));
    let rows = answer["rows"].as_array().unwrap();
    let line = |row: &str, field: &str| {
        let args = &rows.iter().find(|r| r["id"] == row).unwrap()["args"];
        args[field].as_str().unwrap_or_else(|| panic!("{row}.{field}: {args}")).to_owned()
    };
    for (row, field, start) in [
        ("copy", "items", "[text, ...]: The ids of the items"),
        ("copy", "base", "point"),
        ("rectangle", "corners", "[point, point]: Opposite corners"),
        ("polyline", "refs", "[point, point, ...]: The points in order."),
        ("circle", "radius", "number above 0"),
        ("extrude", "origins", "[[number, number, number] or {origin: [number, number, number]"),
        ("offset", "side", "left | right | inside | outside: Seen from"),
        ("layer", "weight", "whole number, 1 to 211: How wide"),
        ("fillet", "picks", "[{curve: curve, near: [x, y]}, {curve: curve, near: [x, y]}]"),
        ("revolve", "axis", "curve"),
    ] {
        assert!(line(row, field).starts_with(start), "{row}.{field}: {}", line(row, field));
    }
    for (row, (field, said)) in rows.iter().flat_map(|r| r["args"].as_object().unwrap().iter().map(move |f| (r, f))) {
        let said = said.as_str().unwrap();
        assert!(!said.is_empty() && !said.contains(['$', '\n', '"']), "{}.{field}: {said}", row["id"]);
    }
}

#[test]
fn rows_finds_by_everyday_words() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let answer = call(&mut table(), &mut doc, "rows", json!({"find": "a window in a wall"}));
    // The likeliest two whole, and what a few more do: one more question, for few.
    let rows = answer["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    let others = answer["others"].as_object().unwrap();
    assert!((1..=4).contains(&others.len()), "{others:?}");
    assert!(rows.iter().any(|r| r["id"] == "subtract"), "{rows:?}");
    assert!(rows.iter().all(|r| !others.contains_key(r["id"].as_str().unwrap())));
    let named = call(&mut table(), &mut doc, "rows", json!({"find": "move a beam"}));
    assert_eq!(named["rows"][0]["id"], "move");
    // Words in a list are after several things: each has its two.
    let several = call(&mut table(), &mut doc, "rows", json!({"find": ["move a beam", "a circle"]}));
    assert!(several["rows"].as_array().unwrap().len() >= 3 && several.get("others").is_none(), "{several}");
    // Nothing found is no dead end: the whole list comes instead.
    let none = call(&mut table(), &mut doc, "rows", json!({"find": "xyzzy"}));
    assert_eq!(none, call(&mut table(), &mut doc, "rows", Value::Null));
    assert_eq!(refused(&mut table(), &mut doc, "rows", json!({"all": true})).0, "bad_arguments");
    assert_eq!(refused(&mut table(), &mut doc, "rows", json!({"ids": ["line"], "find": "line"})).0, "bad_arguments");
    let (code, said) = refused(&mut table(), &mut doc, "rows", json!({"ids": ["bezier"]}));
    assert_eq!(code, "unknown_row");
    assert!(said.contains("smooth_curve"), "{said}");
}

/// It reads the first two whole (30 December: each of these had led it elsewhere).
#[test]
fn an_everyday_request_finds_its_row_among_the_first_two() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    for (asked, id) in [
        ("make a wall with a window in it", "subtract"),
        ("round the edges of a solid", "rim"),
        ("walk through the house", "view"),
        ("save the view", "view"),
        ("change the thickness of a wall", "move_edge"),
        ("colour of a part", "material"),
        ("how much concrete is in it", "measure"),
        ("a list of all doors", "part_list"),
    ] {
        let answer = call(&mut table(), &mut doc, "rows", json!({"find": asked}));
        let found: Vec<_> = answer["rows"].as_array().into_iter().flatten().map(|r| r["id"].clone()).collect();
        assert!(found.contains(&json!(id)), "{asked}: {found:?}, then {}", answer["others"]);
    }
}

/// What a model reads before its first line (X11): the tools, the list and one row. The answers of `rows` go out once, as
/// text; those of the tools with a schema go out as a record too, and some hosts hand their model both.
#[test]
fn an_agent_reads_less_than_20_kb_before_it_draws() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let words =
        |tool: &Tool| tool.description.len() + t.input(tool).to_string().len() + tool.output.map_or(0, str::len);
    let tools: usize = t.tools().iter().map(words).sum();
    let twice = t.tools().iter().any(|tool| tool.name == "rows" && tool.output.is_some());
    let list = call(&mut t, &mut doc, "rows", Value::Null).to_string().len();
    let one = call(&mut t, &mut doc, "rows", json!({"ids": ["rectangle"]})).to_string().len();
    let read = tools + (1 + usize::from(twice)) * (list + one);
    assert!(read < 20_000, "tools {tools}, list {list}, a row {one}: {read} bytes");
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
        (json!({"what": "colours"}), "bad_arguments"),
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

/// `measure` names the scope inspected, as `propose` does, and its arguments meet the row's fields first; the
/// answer is the reading on that scope, and the drawing and the latest proposal stay.
#[test]
fn measure_reads_a_row_on_the_scope_inspected() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let at = json!({"at": [50, 50]});
    let read = |row: &str, args: &Value| json!({"revision": 0, "sheet": "sheet-1", "row": row, "args": args});
    assert_eq!(refused(&mut t, &mut doc, "measure", read("area", &at)).0, "not_inspected");
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let (code, message) = refused(&mut t, &mut doc, "measure", read("area", &json!({"refs": [[0, 0], [1, 0]]})));
    assert_eq!(code, "bad_arguments", "{message}");
    assert_eq!(refused(&mut t, &mut doc, "measure", read("area", &at)).0, "refused", "no region yet");

    let room = json!({"corners": [[0, 0], [200, 100]]});
    let p =
        call(&mut t, &mut doc, "propose", json!({"revision": 0, "sheet": "sheet-1", "row": "rectangle", "args": room}));
    call(&mut t, &mut doc, "commit", json!({"proposal": p["proposal"]}));
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let p =
        call(&mut t, &mut doc, "propose", json!({"revision": 1, "sheet": "sheet-1", "row": "line", "args": line()}));
    let answer =
        call(&mut t, &mut doc, "measure", json!({"revision": 1, "sheet": "sheet-1", "row": "area", "args": at}));
    assert_eq!((answer["revision"].clone(), answer["sheet"].clone()), (json!(1), json!("sheet-1")));
    assert_eq!(
        answer["values"][0],
        json!({"name": "area", "value": 20000.0, "units": "paper_mm^2", "method": "exact"})
    );
    assert_eq!(
        refused(&mut t, &mut doc, "measure", json!({"revision": 1, "sheet": "sheet-1", "row": "line", "args": line()}))
            .0,
        "row_not_reading"
    );
    call(&mut t, &mut doc, "commit", json!({"proposal": p["proposal"]}));
    assert_eq!(doc.pad().revision(), 2);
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

/// A host may let every checked proposal through; one that deletes still waits for the person (V146).
#[test]
fn a_deletion_waits_for_the_person_whatever_the_host_allows() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let on = |revision: u64, row: &str, args: Value| json!({"revision": revision, "sheet": "sheet-1", "row": row, "args": args});
    let made = call(&mut t, &mut doc, "propose", on(0, "line", line()));
    let item = made["record"]["made"][0]["id"].clone();
    assert_eq!(call(&mut t, &mut doc, "commit", json!({"proposal": made["proposal"]}))["revision"], 1);

    let gone = call(&mut t, &mut doc, "propose", on(1, "delete", json!({"items": [item]})));
    assert_eq!((&gone["record"]["removed"], &gone["record"]["deletes"]), (&json!([item]), &json!(true)));
    let id = gone["proposal"].as_str().unwrap().to_owned();
    let Err(CallError::Approve(pending)) = t.call(&mut doc, "commit", &json!({"proposal": id})) else { panic!() };
    assert_eq!(pending.summary, "delete on sheet-1: removes 1 item; no checks.");
    assert_eq!(doc.pad().revision(), 1, "nothing is gone yet");
    assert_eq!(t.approved(&mut doc, &id).unwrap()["revision"], 2);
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
        "line on sheet-1: makes 1 item (length 50); 2 of 3 checks failed: item 0 is 50 long, not 49; no item 3: the call makes 1 item, counted from 0."
    );
}

#[test]
fn a_commit_that_misspells_its_proposal_is_told_the_latest_one() {
    for ask in [true, false] {
        let mut pad = pad();
        let mut doc = PadDocument::new(&mut pad);
        let mut t = if ask { table().asking() } else { table() };
        call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
        let args = json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line(), "checks": []});
        let id = call(&mut t, &mut doc, "propose", args)["proposal"].as_str().unwrap().to_owned();
        let (code, message) = refused(&mut t, &mut doc, "commit", json!({"proposal": id.replacen('4', "", 1)}));
        assert_eq!(code, "superseded");
        assert!(message.contains(&id), "{message}");
        assert_eq!(doc.pad().revision(), 0);
    }
}

#[test]
fn a_figure_is_extruded_and_the_part_read_back() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let mut make = |doc: &mut PadDocument<'_>, row: &str, args: Value| {
        let scope = call(&mut t, doc, "inspect", json!({"what": "parts"}));
        let on = json!({"revision": scope["revision"], "sheet": scope["sheet"], "row": row, "args": args});
        let proposed = call(&mut t, doc, "propose", on);
        call(&mut t, doc, "commit", json!({"proposal": proposed["proposal"]}));
        (proposed, call(&mut t, doc, "inspect", json!({"what": "parts"}))["record"]["rows"].clone())
    };
    let (outline, none) = make(&mut doc, "rectangle", json!({"corners": [[0, 0], [1200, 1450]]}));
    assert_eq!(none, json!([]));
    let (opening, _) = make(&mut doc, "rectangle", json!({"corners": [[110, 200], [1090, 1380]]}));
    let id = |made: &Value| made["record"]["made"][0]["id"].clone();
    let args = json!({"outline": id(&outline), "depth": 90, "origins": [[0, 0, 0], [1350, 0, 0]]});
    let (proposed, rows) = make(&mut doc, "extrude", args);
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["name"], "Part 1");
    assert_eq!((&rows[0]["outline"], &rows[0]["holes"]), (&id(&outline), &json!([id(&opening)])));
    assert_eq!((rows[0]["depth"].as_f64(), rows[0]["places"].as_array().unwrap().len()), (Some(90.0), 2));
    assert_eq!(proposed["record"]["parts"], rows, "what was approved is what the book holds");
    // Beside it the same outline is turned a quarter about its own left side.
    let turned =
        json!({"outline": id(&outline), "axis": {"item": id(&outline), "span": 3}, "degrees": 90, "holes": []});
    let (_, rows) = make(&mut doc, "revolve", turned);
    assert_eq!(rows[1]["name"], "Part 2");
    assert_eq!(rows[1]["turn"], json!({"about": {"item": id(&outline), "span": 3}, "degrees": 90.0}));
    assert_eq!(rows[1].get("depth"), None);
}

/// From a book with one empty page, a program alone makes the figure, draws the frame, makes it solid and shows it.
#[test]
fn a_program_alone_goes_from_an_empty_book_to_a_solid_on_a_page() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let mut make = |doc: &mut PadDocument<'_>, sheet: &str, row: &str, args: Value| {
        let scope = call(&mut t, doc, "inspect", json!({"what": "items", "sheet": sheet}));
        let on = json!({"revision": scope["revision"], "sheet": scope["sheet"], "row": row, "args": args});
        let proposed = call(&mut t, doc, "propose", on);
        call(&mut t, doc, "commit", json!({"proposal": proposed["proposal"]}));
        proposed
    };
    let made = make(&mut doc, "sheet-1", "new_figure", json!({"name": "Frame"}));
    let figure = made["record"]["figures"][0]["id"].as_str().expect("the proposal names the new sheet").to_owned();
    assert_eq!(made["record"]["figures"][0]["name"], "Frame");
    let outline = make(&mut doc, &figure, "rectangle", json!({"corners": [[0, 0], [1200, 1450]]}));
    make(&mut doc, &figure, "rectangle", json!({"corners": [[110, 200], [1090, 1380]]}));
    let outline = &outline["record"]["made"][0]["id"];
    make(&mut doc, &figure, "extrude", json!({"outline": outline, "depth": 90}));
    make(&mut doc, "sheet-1", "place_view", json!({"figure": figure, "scale": 20, "middle": [105, 150]}));
    let book = doc.pad().book();
    assert_eq!((book.parts.len(), book.parts[0].def.of.0.as_str()), (1, figure.as_str()));
    assert_eq!(book.sheets[0].live().count(), 1, "the page shows it");
}

#[test]
fn a_program_alone_opens_the_sheet_it_names_and_stays_there() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let figure = pad.active_sheet().0.clone();
    pad.command(Command::Select { sheet: "sheet-1".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let page = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert_eq!((page["sheet"].as_str(), &page["record"]["active"]["units"]), (Some("sheet-1"), &json!("paper_mm")));
    let on = |sheet: &str| json!({"revision": page["revision"], "sheet": sheet, "row": "line", "args": line()});
    let proposed = call(&mut t, &mut doc, "propose", on("sheet-1"));
    let opened = call(&mut t, &mut doc, "inspect", json!({"what": "items", "sheet": figure}));
    assert_eq!((&opened["sheet"], &opened["record"]["active"]["units"]), (&json!(figure), &json!("model_mm")));
    assert_eq!(opened["revision"], page["revision"], "opening a sheet changes nothing in the book");
    // What was proposed on the page is not committed from the figure, and the page is no longer the one worked on.
    let commit = json!({"proposal": proposed["proposal"]});
    assert_eq!(refused(&mut t, &mut doc, "commit", commit).0, "sheet_changed");
    assert_eq!(refused(&mut t, &mut doc, "propose", on("sheet-1")).0, "sheet_changed");
    let proposed = call(&mut t, &mut doc, "propose", on(&figure));
    call(&mut t, &mut doc, "commit", json!({"proposal": proposed["proposal"]}));
    let after = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert_eq!((&after["sheet"], after["record"]["rows"].as_array().unwrap().len()), (&json!(figure), 1));

    let nowhere = json!({"what": "items", "sheet": "attic"});
    assert_eq!(refused(&mut t, &mut doc, "inspect", nowhere).0, "no_sheet");
    let numbered = json!({"what": "items", "sheet": 1});
    assert_eq!(refused(&mut t, &mut doc, "inspect", numbered).0, "bad_arguments");
    assert_eq!(call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}))["sheet"], json!(figure));
}

/// A lattice of many lengths is many solids: a few are named and all are counted, so that the answer stays short.
/// What is as usual is left out, and only that (LC8): a sheet hidden or locked says so, a plane that stands says how.
#[test]
fn an_answer_leaves_out_what_is_as_usual() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table().in_one();
    let page = call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let first = page["sheet"].clone();
    assert_eq!(page["record"]["rows"], json!([{"anchor": {"on": "page"}, "id": first, "name": "Sheet 1"}]));
    let steps = json!([
        {"row": "rectangle", "sheet": "step:0", "args": {"corners": [[0, 0], [300, 200]]}},
        {"row": "extrude", "sheet": "step:0", "args": {"outline": "step:1", "depth": 20}},
        {"row": "section", "sheet": "step:0", "args": {"from": [0, 100], "to": [300, 100], "name": "A"}},
    ]);
    let figure = json!({"revision": page["revision"], "sheet": first, "row": "new_figure", "args": {"name": "Plan"}, "then": steps});
    let drawn = call(&mut t, &mut doc, "draw", figure);
    let lock = json!({"revision": drawn["revision"], "sheet": first, "row": "sheet", "args": {"locked": true}});
    call(&mut t, &mut doc, "draw", lock);
    let seen = call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let rows = seen["record"]["rows"].as_array().unwrap();
    let named = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap_or_else(|| panic!("{seen}"));
    assert_eq!(named("Plan")["anchor"]["frame"], json!({"origin": [0.0, 0.0, 0.0]}), "it lies level");
    assert!(named("A")["anchor"]["frame"]["u"].is_array(), "it stands: {seen}");
    assert_eq!(rows.iter().filter(|r| r["locked"] == true).count(), 1, "{seen}");
    // A closed outline's length is named for what it is: a beam's read as the beam's own length (bench `beam-lengths`).
    let plan = json!({"what": "items", "sheet": named("Plan")["id"]});
    let items = call(&mut t, &mut doc, "inspect", plan);
    let outline = &items["record"]["rows"][0];
    assert_eq!((&outline["perimeter"], outline.get("length")), (&json!(1000), None), "{items}");
    assert!(!seen.to_string().contains("ludwig.draft") && !seen.to_string().contains("null"), "{seen}");
}

#[test]
fn many_bars_are_one_short_answer() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Tower".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let scope = call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    let climbs: Vec<Value> = (0..100).map(|i| json!([[0, 0, 0], [i, 2 * i, 3000]])).collect();
    let args = json!({"radius": 40, "wall": 4, "name": "Strut", "lines": climbs});
    let ask = json!({"revision": scope["revision"], "sheet": scope["sheet"], "row": "bar", "args": args});
    let made = call(&mut t, &mut doc, "propose", ask);
    let record = &made["record"];
    assert_eq!((record["parts"].as_array().map(Vec::len), &record["part_count"]), (Some(8), &json!(100)));
    let long = made.to_string().len();
    assert!(long < 4_000, "{long} bytes");
    call(&mut t, &mut doc, "commit", json!({"proposal": made["proposal"]}));
    assert_eq!(doc.pad().book().parts.len(), 100);
}

#[test]
fn several_rows_are_one_proposal_and_each_is_checked_against_its_own_fields() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Frame".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let scope = call(&mut t, &mut doc, "inspect", json!({"what": "parts"}));
    let ask = |then: Value| {
        json!({"revision": scope["revision"], "sheet": scope["sheet"], "row": "rectangle",
            "args": {"corners": [[0, 0], [1200, 1450]]}, "then": then})
    };
    let extrude = json!({"row": "extrude", "args": {"outline": "step:0", "depth": 90}});
    let made = call(&mut t, &mut doc, "propose", ask(json!([extrude])));
    assert_eq!(made["record"]["parts"][0]["outline"], made["record"]["made"][0]["id"]);
    call(&mut t, &mut doc, "commit", json!({"proposal": made["proposal"]}));
    for (then, why) in [
        (json!([{"row": "extrude", "args": {"outline": "step:0", "deep": 90}}]), "then[0].args"),
        (json!([extrude, {"row": "extrude"}]), "`then[1].args`"),
        (json!([{"args": {}}]), "`then[0].row`"),
        (json!([{"row": "extrude", "args": {}, "checks": []}]), "then[0]"),
        (json!({}), "`then`: an array"),
    ] {
        let (code, message) = refused(&mut t, &mut doc, "propose", ask(then));
        assert_eq!(code, "bad_arguments");
        assert!(message.contains(why), "{message}");
    }
}
