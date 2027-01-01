//! A step in one call (OC11f): `draw` checks a row, draws it and answers with what stands. It waits for the person where
//! a commit would, and the same call sent again never draws twice.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table};
use ludwig_book::json::{self, Named};
use ludwig_book::media;
use ludwig_book::model::{Body, Book, SheetKind};
use ludwig_book::nib::made_for;
use ludwig_book::pen::{Colour, Medium, Pen};
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_book::views::{From, VIEWS};
use ludwig_sketchbook::pad::{Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};
use std::collections::BTreeSet;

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
    assert_eq!(names(&table().beside_window()), ["rows", "inspect", "measure", "draw", "views", "settings", "talk"]);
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

/// A new drawing is in hand once it is made, as a person's is: the answer names it, and the next step lands on it (3.18).
#[test]
fn a_new_drawing_is_then_in_hand() {
    let work = json!({"name": "Front", "normal": "y", "positions": [[0, 0, 0]]});
    for (row, args) in
        [("work_plane", work), ("new_figure", json!({"name": "Plan"})), ("new_sheet", json!({"name": "Page"}))]
    {
        let (mut pad, mut t) = (pad(), table());
        let mut doc = PadDocument::new(&mut pad);
        call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
        let made = call(&mut t, &mut doc, "draw", &step(0, row, args));
        let id = made["figures"][0]["id"].clone();
        assert!(id.is_string() && made["sheet"] == id, "{row}: {made}");
        assert!(made.get("opens").is_none(), "{row}: said once");
        let mut next = line(1, json!([]));
        next["sheet"] = made["sheet"].clone();
        let drawn = call(&mut t, &mut doc, "draw", &next);
        assert_eq!(drawn["sheet"], id, "{row}");
        assert_eq!(call(&mut t, &mut doc, "inspect", &json!({"what": "items"}))["sheet"], id, "{row}");
    }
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

/// What a program draws on a drawing that is not open has the pen of that drawing's own scale, as if it had been opened first,
/// not that of the page in sight (OC11b).
/// The hand has no pen that a program cannot name.
#[test]
fn a_look_names_every_pen_there_is() {
    let t = table();
    let draw = t.tools().iter().find(|t| t.name == "draw").unwrap();
    let told: Value = serde_json::from_str(draw.input).unwrap();
    let mut pens = BTreeSet::new();
    let mut left = vec![&told];
    while let Some(next) = left.pop() {
        pens.extend(next["pen"]["enum"].as_array().into_iter().flatten().filter_map(Value::as_str));
        left.extend(next.as_object().into_iter().flat_map(|o| o.values()).chain(next.as_array().into_iter().flatten()));
    }
    assert_eq!(pens, Medium::NAMES.iter().copied().collect());
}

#[test]
fn a_drawing_that_is_not_open_has_its_own_pen() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let wall = || json!({"refs": [[0, 0], [9000, 0]]});
    let mut new = step(0, "new_figure", json!({"name": "House"}));
    new["then"] = json!([{"row": "line", "args": wall(), "sheet": "step:0"}]);
    let made = call(&mut t, &mut doc, "draw", &new);
    let empty = call(&mut t, &mut doc, "draw", &step(1, "new_figure", json!({"name": "Shed"})));
    let mut later = step(2, "line", wall());
    later["sheet"] = empty["figures"][0]["id"].clone();
    call(&mut t, &mut doc, "draw", &later);

    let made_at = |book: &Book, sheet: &Value| -> Vec<f64> {
        let sheet = book.sheets.iter().find(|s| *sheet == s.id().0).unwrap();
        let lines =
            sheet.live().filter_map(|i| if let Body::Path(p) = &i.body { Some(made_for(p.scale)) } else { None });
        lines.collect()
    };
    assert_eq!(made_at(pad.book(), &made["figures"][0]["id"]), [50.0], "drawn in the call that makes the drawing");
    assert_eq!(made_at(pad.book(), &empty["figures"][0]["id"]), [50.0], "and on an empty one, while the page is open");
}

/// A program lays a sketch over a drawing and draws on it in the same call (V312). A layer it names is the sketch's own there
/// and the project's on a drawing, whichever of the two is in sight (2.7).
#[test]
fn a_program_lays_a_sketch() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let across = || json!({"refs": [[0, 0], [50, 0]]});
    let mut lay = step(0, "new_sheet", json!({"name": "Site study", "sketch": true}));
    lay["then"] = json!([{"row": "line", "args": across(), "sheet": "step:0", "look": {"colour": "#b5651d"}}]);
    let laid = call(&mut t, &mut doc, "draw", &lay);
    let id = laid["figures"][0]["id"].clone();
    let sketch = |book: &Book| book.sheets.iter().find(|s| id == s.id().0).unwrap().clone();
    assert_eq!((sketch(doc.pad().book()).head.kind, sketch(doc.pad().book()).live().count()), (SheetKind::Trace, 1));

    let mut on = step(1, "line", across());
    on["sheet"] = id.clone();
    on["layer"] = json!("Sea");
    let (_, why) = refused(&mut t, &mut doc, "draw", &on);
    assert!(why.contains("Sea"), "{why}");
    let sized = step(1, "new_sheet", json!({"name": "B", "sketch": true, "format": "A3"}));
    let (_, why) = refused(&mut t, &mut doc, "draw", &sized);
    assert!(why.contains("a sketch has no paper size"), "{why}");

    // The person turns to the sketch, and a layer is still for the drawing.
    pad.command(json::from_str(&format!(r#"{{"do":"select","sheet":{id}}}"#)).unwrap()).unwrap();
    pad.command(json::from_str(r#"{"do":"mode","mode":"sketch"}"#).unwrap()).unwrap();
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "sheets"}));
    let mut drawn = step(1, "layer", json!({"layer": "Walls"}));
    drawn["then"] = json!([{"row": "line", "args": across(), "layer": "Walls"}]);
    call(&mut t, &mut doc, "draw", &drawn);
    assert!(pad.book().sheets[0].live().all(|i| i.on.is_some()));
}

/// The layers a program makes on a sketch are that sketch's, and go by their names there. They give no look, so it is told to send one (2.7).
#[test]
fn a_program_works_with_the_layers_of_a_sketch() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    call(&mut t, &mut doc, "inspect", &json!({"what": "items"}));
    let across = || json!({"refs": [[0, 0], [50, 0]]});
    let mut lay = step(0, "new_sheet", json!({"name": "Site study", "sketch": true}));
    lay["then"] = json!([{"row": "layer", "args": {"layer": "Sea"}}]);
    let laid = call(&mut t, &mut doc, "draw", &lay);
    let id = laid["figures"][0]["id"].clone();
    let mut on = step(1, "layer", json!({"layer": "sea", "colour": "#a9cbe8"}));
    on["sheet"] = id.clone();
    let (_, why) = refused(&mut t, &mut doc, "draw", &on);
    assert!(why.contains("`look`"), "{why}");
    on["args"] = json!({"layer": "sea"});
    on["then"] = json!([
        {"row": "line", "args": across(), "layer": "Sea"},
        {"row": "line", "args": across(), "layer": "Sea", "look": {"colour": "#b5651d"}},
    ]);
    call(&mut t, &mut doc, "draw", &on);
    let listed = call(&mut t, &mut doc, "inspect", &json!({"what": "layers"}));
    let rows: Vec<_> =
        listed["record"]["rows"].as_array().unwrap().iter().map(|l| (&l["name"], &l["sketch"])).collect();
    assert_eq!(rows, [(&json!("Sea"), &Value::Null), (&json!("sea"), &id)], "the one is the project's");

    let sketch = pad.book().sheets.iter().find(|s| id == s.id().0).unwrap();
    let looks: Vec<_> =
        sketch.live().map(|i| (pad.book().layer_of(i).unwrap().def.of.clone(), pad.book().pen(i).colour)).collect();
    let own = Some(sketch.id());
    assert_eq!(looks, [(own.clone(), None), (own, Some(Colour(0xb5_651d)))]);
}

/// A row that finds all as it asks is no fault of the rows beside it, and the program is told.
#[test]
fn a_row_with_nothing_to_change_is_told_in_the_answer() {
    let (mut pad, mut t) = (pad(), table());
    let mut doc = PadDocument::new(&mut pad);
    let now = call(&mut t, &mut doc, "inspect", &json!({"what": "sheets"}))["revision"].as_u64().unwrap();
    let walls = json!({"row": "layer", "args": {"layer": "Walls"}});
    let mut first = step(now, "layer", walls["args"].clone());
    first["then"] = json!([walls, {"row": "line", "args": {"refs": [[0, 0], [40, 0]]}, "layer": "Walls"}]);
    let done = call(&mut t, &mut doc, "draw", &first);
    assert_eq!(done["made"].as_array().unwrap().len(), 1, "{done}");
    assert!(done["notes"].to_string().contains("step 1, layer: nothing to change"), "{done}");
}

/// The places of 3D that `views` takes are those of the one table, by their names there (V425).
#[test]
fn views_lists_the_places_of_the_table() {
    let input = ludwig_agent::tools::VIEWS.input;
    let places = From::ALL.map(|from| VIEWS.iter().find(|v| v.from == from).unwrap().name);
    assert!(input.contains(&format!("({})", places.join(", "))), "{input}");
}
