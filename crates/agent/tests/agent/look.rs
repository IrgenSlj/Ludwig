//! What an agent sees when it looks at a drawing (PLAN OC11a, V207): enough to know a post from a spiral without reading
//! each of them, and never a refusal because there is much to see.

use crate::pad::pad;
use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, GUIDE, Table};
use ludwig_sketchbook::pad::Command;
use serde_json::{Value, json};

fn table() -> Table {
    Table::new(&ludwig_drafting::ARGUMENTS)
}

fn call(t: &mut Table, doc: &mut PadDocument<'_>, name: &str, args: Value) -> Value {
    t.call(doc, name, &args).unwrap_or_else(|e| panic!("{name} {args}: {e:?}"))
}

/// One step, proposed and saved.
fn draw(t: &mut Table, doc: &mut PadDocument<'_>, row: &str, args: Value) {
    let at = call(t, doc, "inspect", json!({"what": "sheets"}));
    let ask = json!({"revision": at["revision"], "sheet": at["sheet"], "row": row, "args": args});
    let made = call(t, doc, "propose", ask);
    assert_eq!(made["ok"], true, "{made}");
    call(t, doc, "commit", json!({"proposal": made["proposal"]}));
}

/// Six posts that lean a little, four beams, and a chain of 32 pieces that climbs round them.
fn tower(t: &mut Table, doc: &mut PadDocument<'_>) {
    let posts: Vec<Value> = (0..6).map(|i| json!([[1000 * i, 0, 0], [1000 * i, 400, 9000]])).collect();
    draw(t, doc, "bar", json!({"radius": 60, "name": "Post", "lines": posts}));
    let beams: Vec<Value> = (0..4).map(|i| json!([[0, 0, 3000 * i], [5000, 0, 3000 * i]])).collect();
    draw(t, doc, "bar", json!({"radius": 40, "name": "Beam", "lines": beams}));
    let round = [[3000, 0], [0, 3000], [-3000, 0], [0, -3000]];
    let climb: Vec<Value> = (0..33).map(|i| json!([round[i % 4][0], round[i % 4][1], 250 * i])).collect();
    draw(t, doc, "bar", json!({"radius": 30, "name": "Spiral", "lines": [climb]}));
}

#[test]
fn a_look_tells_the_solids_alike_ones_in_one_row() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Tower".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    tower(&mut t, &mut doc);
    let look = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    let solids = look["record"]["solids"].as_array().unwrap_or_else(|| panic!("{look}"));
    let short: Vec<_> = solids.iter().map(|s| (&s["name"], &s["count"], &s["stands"], &s["height"])).collect();
    let want = [
        (json!("Post"), json!(6), json!("upright"), json!([0, 9000])),
        (json!("Beam"), json!(4), json!("level"), json!([0, 9000])),
        (json!("Spiral"), json!(32), json!("level"), json!([0, 8000])),
    ];
    // A bar's ends are cut square, so one that leans reaches a little over its points.
    let near = |a: &Value, b: &Value| (0..2).all(|i| (a[i].as_f64().unwrap() - b[i].as_f64().unwrap()).abs() < 61.0);
    assert_eq!(short.len(), 3, "{look}");
    for (got, want) in short.iter().zip(&want) {
        assert_eq!((got.0, got.1, got.2), (&want.0, &want.1, &want.2), "{look}");
        assert!(near(got.3, &want.3), "{look}");
    }
    let ids: Vec<&str> =
        solids.iter().flat_map(|s| s["ids"].as_array().unwrap()).map(|id| id.as_str().unwrap()).collect();
    let all: Vec<&str> = doc.pad().book().parts.iter().map(|p| p.meta.id.as_str()).collect();
    assert_eq!(ids, all, "each by the id a call names it by");
    let long = look.to_string().len();
    assert!(long < 2_500, "{long} bytes for 42 solids");

    // The list of sheets says it for the whole project, without the ids; another sheet says that there are some.
    let sheets = call(&mut t, &mut doc, "inspect", json!({"what": "sheets"}));
    assert_eq!(
        sheets["record"]["solids"][2],
        json!({"name": "Spiral", "count": 32, "stands": "level", "height": [-30, 8030]})
    );
    let first =
        sheets["record"]["rows"].as_array().unwrap().iter().find(|s| s["name"] != "Tower").unwrap()["id"].clone();
    doc.pad_mut().command(Command::Select { sheet: first.as_str().unwrap().into() }).unwrap();
    let other = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert!(other["record"].get("solids").is_none());
    assert_eq!(other["record"]["solids_elsewhere"], 42);
}

#[test]
fn a_look_says_what_each_line_is() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Plan".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let empty = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert!(empty["record"].get("solids").is_none() && empty["record"].get("solids_elsewhere").is_none());
    draw(&mut t, &mut doc, "line", json!({"refs": [[0, 0], [30, 40]]}));
    draw(&mut t, &mut doc, "circle", json!({"center": [100, 0], "radius": 25}));
    draw(&mut t, &mut doc, "rectangle", json!({"corners": [[0, 0], [1200, 1450]]}));
    draw(&mut t, &mut doc, "polyline", json!({"refs": [[0, 0], [10, 0], [10, 20.04]]}));
    draw(&mut t, &mut doc, "text", json!({"text": "Living room", "middle": [5, 5], "height": 3.5}));
    let look = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    let rows = look["record"]["rows"].as_array().unwrap();
    let said = |i: usize| {
        let mut row = rows[i].as_object().unwrap().clone();
        row.remove("id").unwrap();
        Value::Object(row)
    };
    assert_eq!(said(0), json!({"kind": "path", "shape": "line", "from": [0, 0], "to": [30, 40], "length": 50}));
    assert_eq!(said(1), json!({"kind": "path", "shape": "circle", "centre": [100, 0], "radius": 25}));
    assert_eq!(
        said(2),
        json!({"kind": "path", "shape": "closed", "corners": 4, "box": [0, 0, 1200, 1450], "length": 5300})
    );
    // Rounded for reading: item gives it exactly.
    assert_eq!(said(3), json!({"kind": "path", "shape": "open", "corners": 3, "box": [0, 0, 10, 20], "length": 30}));
    assert_eq!((&said(4)["kind"], &said(4)["text"]), (&json!("note"), &json!("Living room")));

    let outline = rows[2]["id"].clone();
    draw(&mut t, &mut doc, "extrude", json!({"outline": outline, "depth": 90}));
    let look = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert_eq!(look["record"]["rows"][2]["makes"], "Part", "the path a solid is made from says so");
}

#[test]
fn a_long_list_comes_in_pieces_and_is_never_refused() {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Tower".into() }).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let struts: Vec<Value> = (0..300).map(|i| json!([[i, 0, 0], [i, i + 1, 9000]])).collect();
    draw(&mut t, &mut doc, "bar", json!({"radius": 40, "name": "Strut", "lines": struts}));
    let (mut offset, mut seen, mut pages) = (json!(0), Vec::new(), 0);
    while !offset.is_null() {
        let page = call(&mut t, &mut doc, "inspect", json!({"what": "parts", "offset": offset}));
        assert!(page.to_string().len() < 16 * 1024);
        seen.extend(page["record"]["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_owned()));
        offset = page["record"]["next_offset"].clone();
        pages += 1;
    }
    let all: Vec<String> = doc.pad().book().parts.iter().map(|p| p.meta.id.clone()).collect();
    assert_eq!(seen, all, "in {pages} pages");
    let look = call(&mut t, &mut doc, "inspect", json!({"what": "items"}));
    assert_eq!(look["record"]["solids"][0]["count"], 300);
    assert!(look.to_string().len() < 6_000, "too many ids to read are left to the list");
}

/// A small model that finds no way on asks the same again; told so, it can do something else.
#[test]
fn the_same_look_again_says_that_nothing_changed() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let mut look = |doc: &mut PadDocument<'_>| call(&mut t, doc, "inspect", json!({"what": "items"}))["record"].clone();
    assert!(look(&mut doc).get("again").is_none());
    assert!(look(&mut doc)["again"].as_str().unwrap().contains("nothing has changed"));
    doc.pad_mut().command(Command::RenameSheet { sheet: "sheet-1".into(), name: "Site".into() }).unwrap();
    assert!(look(&mut doc).get("again").is_none());
}

#[test]
fn words_to_find_may_come_as_a_list_and_the_guide_knows_of_solids() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut t = table();
    let mut found = |find: Value| -> Vec<Value> {
        let answer = call(&mut t, &mut doc, "rows", json!({"find": find}));
        answer["rows"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect()
    };
    let list = found(json!(["rotate", "copy", "delete"]));
    for id in ["rotate", "copy", "delete"] {
        assert!(list.contains(&json!(id)), "{id} in {list:?}");
    }
    assert_eq!(found(json!(["rotate"])), found(json!("rotate")));
    assert!(
        matches!(t.call(&mut doc, "rows", &json!({"find": [1]})), Err(CallError::Refused(r)) if r.code == "bad_arguments")
    );
    assert!(GUIDE.contains("3D") && GUIDE.contains("solids"), "{GUIDE}");
}
