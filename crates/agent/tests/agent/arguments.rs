//! The drafting catalogue's arguments as the table serves them: one closed `args` of every field, each naming its
//! rows, inside the schema subset; every example taken; a call checked against its own row's fields.

use ludwig_agent::check::{audit, check};
use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, MEASURE, PROPOSE, Table};
use ludwig_drafting::ARGUMENTS;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

/// Every object in `s` is closed: a host that closes open objects on import changes nothing.
fn closed(s: &Value, at: &str) {
    if s["type"] == "object" {
        assert_eq!(s["additionalProperties"], false, "{at}");
    }
    for (key, child) in s.as_object().into_iter().flatten() {
        match child {
            Value::Object(_) => closed(child, &format!("{at}/{key}")),
            Value::Array(forms) => forms.iter().enumerate().for_each(|(i, f)| closed(f, &format!("{at}/{key}/{i}"))),
            _ => {}
        }
    }
}

#[test]
fn every_tool_schema_is_closed_and_inside_the_subset() {
    let table = Table::new(&ARGUMENTS);
    for tool in table.tools() {
        let input = table.input(tool);
        audit(&input).unwrap_or_else(|e| panic!("{} input: {e}", tool.name));
        closed(&input, tool.name);
        if let Some(output) = tool.output {
            audit(&serde_json::from_str(output).unwrap()).unwrap_or_else(|e| panic!("{} output: {e}", tool.name));
        }
    }
}

#[test]
fn the_catalogue_and_its_arguments_name_the_same_rows_and_fields() {
    let mut pad = pad();
    let doc = PadDocument::new(&mut pad);
    let callable: Vec<_> = ludwig_agent::port::Document::rows(&doc).iter().map(|r| r.id).collect();
    let described: Vec<_> = ARGUMENTS.rows.iter().map(|r| r.id).collect();
    assert_eq!(callable, described);
    let mut meanings = BTreeMap::new();
    for (name, schema) in ARGUMENTS.rows.iter().flat_map(|r| r.fields) {
        assert_eq!(meanings.entry(*name).or_insert(schema), &schema, "`{name}` has one meaning");
    }
    let parts: Value = serde_json::from_str(ARGUMENTS.parts).unwrap();
    let kinds: Vec<_> = ludwig_drafting::call::reference_kinds().collect();
    assert_eq!(parts["construction"]["properties"]["on"]["enum"], json!(kinds));
}

/// A command's help tells of itself alone: what holds for some commands names them, and they take the field.
#[test]
fn a_field_that_differs_by_row_says_so_for_each_row_that_takes_it() {
    let schema = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let mut takers: BTreeMap<&str, (Value, Vec<&str>)> = BTreeMap::new();
    for row in ARGUMENTS.rows {
        for (name, text) in row.fields {
            takers.entry(name).or_insert_with(|| (schema(text), Vec::new())).1.push(row.id);
        }
    }
    for (name, (schema, takers)) in &takers {
        let Some(own) = schema["for"].as_object() else { continue };
        let told: Vec<_> = own.keys().flat_map(|rows| rows.split(' ')).collect();
        assert_eq!(told.len(), told.iter().collect::<BTreeSet<_>>().len(), "{name}: a row is told once");
        assert!(told.iter().all(|row| takers.contains(row)), "{name}: {told:?} of {takers:?}");
        let silent: Vec<_> = takers.iter().filter(|row| !told.contains(row)).collect();
        assert!(silent.is_empty() || schema["description"].is_string(), "{name}: nothing is said to {silent:?}");
    }
    let mut pad = pad();
    let mut table = Table::new(&ARGUMENTS);
    let rows = table.call(&mut PadDocument::new(&mut pad), "rows", &json!({"ids": ["layer", "section", "break"]}));
    let rows = rows.unwrap()["rows"].clone();
    assert_eq!(rows[0]["args"]["remove"], "true | false: Remove it; its items stay as they look.");
    assert_eq!(rows[0]["args"]["items"], "[text, ...]: The ids of the items. They are laid on it.");
    assert_eq!(rows[1]["args"]["to"], "point: It only sets the direction: the drawing is as wide as the model.");
    assert_eq!(rows[2]["args"]["item"], "text: The id of the path.");
}

#[test]
fn args_are_closed_over_the_names_of_the_fields() {
    let input = Table::new(&ARGUMENTS).input(&PROPOSE);
    let args = &input["properties"]["args"];
    let names: BTreeSet<_> = ARGUMENTS.rows.iter().flat_map(|r| r.fields).map(|(name, _)| *name).collect();
    let served: BTreeSet<_> = args["properties"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(served, names);
    let measured = &Table::new(&ARGUMENTS).input(&MEASURE)["properties"]["args"]["properties"];
    let of_both = json!({"at": {}, "gap": {}, "items": {}, "part": {}, "place": {}, "positions": {}, "refs": {}});
    assert_eq!(*measured, of_both, "of area and of measure");
    for (row, example) in examples() {
        let call = json!({"revision": 0, "sheet": "sheet-1", "row": row, "args": example});
        check(&input, &call).unwrap_or_else(|e| panic!("{row}: {e}"));
    }
}

fn examples() -> Vec<(&'static str, Value)> {
    let mut pad = pad();
    let doc = PadDocument::new(&mut pad);
    let rows = ludwig_agent::port::Document::rows(&doc);
    rows.iter().map(|r| (r.id, serde_json::from_str(r.example).unwrap())).collect()
}

fn refusal(row: &str, args: Value) -> (&'static str, String) {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut table = Table::new(&ARGUMENTS);
    table.call(&mut doc, "inspect", &json!({"what": "sheets"})).unwrap();
    let call = json!({"revision": 0, "sheet": "sheet-1", "row": row, "args": args});
    match table.call(&mut doc, "propose", &call) {
        Err(CallError::Refused(r)) => (r.code, r.message),
        Ok(answer) => ("", answer.to_string()),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn each_example_passes_its_own_rows_check() {
    for (row, example) in examples() {
        let (_, message) = refusal(row, example);
        assert!(!message.contains("`args"), "{row}: {message}");
    }
}

#[test]
fn a_call_is_held_to_the_fields_its_row_reads() {
    let cases = [
        ("circle", json!({"center": [0, 0], "radious": 5}), "unknown argument `args.radious`"),
        ("line", json!({"refs": [[0, 0], [1, 1]], "radius": 5}), "unknown argument `args.radius`"),
        ("line", json!({"refs": [[0, 0]]}), "`args.refs`: at least 2 entries"),
        ("line", json!({"refs": [[0, 0], [1, "a"]]}), "`args.refs[1][1]`: a number"),
        (
            "line",
            json!({"refs": [[0, 0], {"on": "end", "curve": {"item": "a"}, "t": "x"}]}),
            "`args.refs[1].t`: a number",
        ),
        ("line", json!({"refs": [[0, 0], {"on": "corner"}]}), "`args.refs[1].on`: one of \"end\""),
        ("line", json!({"refs": [[0, 0], {"on": "end", "curve": {"id": "a"}}]}), "`args.refs[1].curve.item`: required"),
        ("polygon", json!({"sides": 2, "vertex": [[0, 0], [1, 0]]}), "`args.sides`: at least 3"),
        ("arc", json!({"through": [[0, 0], [1, 1]]}), "`args.through`: exactly 3 entries"),
        ("arc", json!({"side": "up"}), "`args.side`: one of \"left\", \"right\""),
        ("fillet", json!({"picks": [], "radius": 0}), "`args.picks`: exactly 2 entries"),
        (
            "move",
            json!({"items": ["a"], "base": [0, 0], "target": [1, 0], "copy": true}),
            "unknown argument `args.copy`",
        ),
        ("cut_paper", json!({"refs": [[0, 0], [1e15, 0], [0, 9]]}), "`args.refs[1][0]`: at most 10000000"),
        ("text", json!({"middle": [0, -1e300], "text": "a", "height": 3}), "`args.middle[1]`: at least -10000000"),
        ("extrude", json!({"outline": "a", "depth": 9, "origins": [[0, 1e300, 0]]}), "`args.origins[0][1]`: at most"),
        ("level", json!({"name": "a", "level": -1e300}), "`args.level`: at least -10000000"),
        (
            "place_view",
            json!({"figure": "a", "scale": 50, "middle": [0, 0], "within": [0, 0, 1e300, 9]}),
            "`args.within[2]`: at most",
        ),
    ];
    for (row, args, message) in cases {
        let (code, said) = refusal(row, args.clone());
        assert_eq!(code, "bad_arguments", "{row} {args}: {said}");
        assert!(said.starts_with(message), "{row} {args}: {said}");
    }
}
