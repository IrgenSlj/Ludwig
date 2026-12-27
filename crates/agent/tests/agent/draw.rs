//! A step in one call (PLAN OC11f): `draw` checks a row, draws it and answers with what stands. It waits for the person where
//! a commit would, and the same call sent again never draws twice.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table};
use ludwig_book::json::{self, Named};
use ludwig_book::media;
use ludwig_book::pen::Pen;
use ludwig_book::view::CSS_PX_PER_MM;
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

/// Each row dresses its own new marks in the call itself (V312), whatever their layer's look, and says what of a look it cannot give.
#[test]
fn a_step_dresses_its_new_marks_at_once() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let mut both = line(0, json!([]));
    both["look"] = json!({"colour": "#16406b", "weight": 50, "dash": "dashed"});
    let band = json!({"colour": "#a9cbe8", "weight": 600, "pen": "marker", "opacity": 0.4});
    both["then"] = json!([
        {"row": "line", "args": {"refs": [[0, 0], [9, 0]]}, "look": band},
        {"row": "layer", "args": {"layer": "Sea", "weight": 25}},
        {"row": "line", "args": {"refs": [[0, 5], [9, 5]]}, "layer": "Sea", "look": {"colour": "#c8102e"}},
        {"row": "text", "args": {"start": [0, 9], "text": "Sea", "height": 5}, "look": {"colour": "#16406b"}}
    ]);
    call(&mut t, &mut doc, "draw", &both);

    let why = |look: Value, row: &str, args: Value| {
        let mut one = step(1, row, args);
        one["look"] = look;
        one
    };
    let across = || json!({"refs": [[0, 0], [5, 0]]});
    let said = |t: &mut Table, doc: &mut PadDocument<'_>, call: Value, words: &str| {
        let (_, why) = refused(t, doc, "draw", &call);
        assert!(why.contains(words), "{words}: {why}");
    };
    said(
        &mut t,
        &mut doc,
        why(json!({"weight": 5000}), "line", across()),
        "is from 0.07 mm to 9.52 mm wide, not 50.00 mm",
    );
    said(&mut t, &mut doc, why(json!({"color": "#ff0000"}), "line", across()), "unknown argument `look.color`");
    said(
        &mut t,
        &mut doc,
        why(json!({"dash": "dotted"}), "text", json!({"start": [0, 0], "text": "a", "height": 5})),
        "makes no line",
    );
    said(&mut t, &mut doc, why(json!({"colour": "#ff0000"}), "layer", json!({"layer": "Sky"})), "makes no new mark");
    let mut inside = across();
    inside["colour"] = json!("#ff0000");
    said(&mut t, &mut doc, step(1, "line", inside), "`colour` stands in `look`, beside `args`");

    let book = pad.book();
    let pens: Vec<_> = book.sheets[0].live().map(|i| book.pen(i)).collect();
    let wide = |p: &Pen| p.size.factor() * media::of(p.medium).nib_px() / CSS_PX_PER_MM;
    let told: Vec<_> = pens
        .iter()
        .map(|p| {
            let colour = p.colour.map(|c| c.to_string()).unwrap_or_default();
            format!("{} {:.2} {colour} {} {}", p.medium.name(), wide(p), p.opacity.fraction(), json::to_string(&p.dash))
        })
        .collect();
    let wanted = [
        r##"pencil 0.50 #16406b 1 "dashed""##,
        r##"marker 6.00 #a9cbe8 0.4 "solid""##,
        r##"pencil 0.25 #c8102e 1 "solid""##,
        r##"pencil 0.60 #16406b 1 "solid""##,
    ];
    assert_eq!(told, wanted, "the third has its layer's width and a colour of its own");
}

/// In a sketch, which has no layers, a look is how a program chooses its pens; it asks for a layer in vain.
#[test]
fn a_sketch_takes_a_look_and_no_layer() {
    let (mut pad, mut t) = (pad(), table());
    pad.command(json::from_str(r#"{"do":"mode","mode":"sketch"}"#).unwrap()).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let mut one = line(0, json!([]));
    one["look"] = json!({"colour": "#b5651d", "pen": "pencil"});
    call(&mut t, &mut doc, "draw", &one);
    let mut on = line(1, json!([]));
    on["layer"] = json!("Sea");
    let (_, why) = refused(&mut t, &mut doc, "draw", &on);
    assert!(why.contains("a sketch has no layers"), "{why}");
}
