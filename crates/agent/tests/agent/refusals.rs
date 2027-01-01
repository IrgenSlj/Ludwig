//! A refusal is read by a model that then tries again: it says the way on, not only what is wrong (OC11f). Each of these
//! was met by a model at work.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::tools::{CallError, Table};
use ludwig_sketchbook::pad::{Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

struct Desk<'a> {
    table: Table,
    doc: PadDocument<'a>,
    revision: Value,
}

impl Desk<'_> {
    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        match self.table.call(&mut self.doc, name, &args) {
            Ok(answer) => Ok(answer),
            Err(CallError::Refused(why)) => Err(why.message),
            Err(other) => panic!("{name} {args}: {other:?}"),
        }
    }

    fn draw(&mut self, sheet: &str, row: &str, args: Value) -> Result<Value, String> {
        let answer = self.call("draw", json!({"revision": self.revision, "sheet": sheet, "row": row, "args": args}))?;
        self.revision = answer["revision"].clone();
        Ok(answer)
    }
}

#[test]
fn a_refusal_says_the_way_on() {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    let table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut desk = Desk { table, doc: PadDocument::new(&mut pad), revision: json!(0) };
    desk.call("inspect", json!({"what": "items"})).unwrap();
    let id = |answer: &Value, of: &str| answer[of][0]["id"].as_str().unwrap().to_owned();
    let square = json!({"corners": [[0, 0], [200, 200]]});
    let on_paper = id(&desk.draw("sheet-1", "rectangle", square.clone()).unwrap(), "made");

    let said = |answer: Result<Value, String>, words: &[&str]| {
        let why = answer.unwrap_err();
        words.iter().for_each(|w| assert!(why.contains(w), "{w}: {why}"));
    };
    // A solid asked for on paper: what makes a figure.
    let post = |outline: &str| json!({"outline": outline, "depth": 3000});
    said(desk.draw("sheet-1", "extrude", post(&on_paper)), &["made from a figure", "`new_figure`"]);

    let figure = id(&desk.draw("sheet-1", "new_figure", json!({"name": "Plan"})).unwrap(), "figures");
    let outline = id(&desk.draw(&figure, "rectangle", square).unwrap(), "made");
    let solid = id(&desk.draw(&figure, "extrude", post(&outline)).unwrap(), "parts");

    // A field its row does not take: those it does.
    let by = json!({"items": [outline], "by": [5, 0]});
    said(desk.draw(&figure, "move", by), &["unknown argument `args.by`", "move takes ", "base", "target"]);
    let laid = json!({"refs": [[0, 0], [5, 0]], "layer": "Posts"});
    said(desk.draw(&figure, "line", laid), &["`layer` stands beside `args`, not in it"]);

    // Solids and items go together, but not about an axis in space; an item that is not there, by its name.
    let axis = [[0, 0, 0], [0, 0, 1]];
    let both = json!({"items": [outline], "parts": [solid], "axis_points": axis, "degrees": 90});
    said(desk.draw(&figure, "rotate", both), &["only solids turn about an axis", "leave `items` out"]);
    let gone = json!({"items": [outline, on_paper], "base": [0, 0], "target": [5, 0]});
    said(desk.draw(&figure, "move", gone), &[&format!("`{on_paper}` is not on this sheet")]);

    // One item looked for by the id of something else.
    let mut look = |id: &str| desk.call("inspect", json!({"what": "item", "id": id, "sheet": figure}));
    said(look(&solid), &["is a solid", "`solids`"]);
    said(look(&on_paper), &["lies on `sheet-1`"]);
    said(look("sheet-1"), &["is a sheet", "`items`"]);
    said(look("7-99"), &["no item `7-99`", "`items`"]);

    // What only solids are asked is no fault beside one item, and elsewhere the way is told.
    let asks = json!({"role": null});
    desk.call("inspect", json!({"what": "item", "id": outline, "asks": asks})).unwrap();
    said(desk.call("inspect", json!({"what": "items", "asks": asks})), &["`asks` finds solids", "`solids`"]);
}

/// Met on 30 December, by an agent at the port that had read no guide.
#[test]
fn a_refusal_names_the_choices_and_the_tool_to_use() {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    let table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut desk = Desk { table, doc: PadDocument::new(&mut pad), revision: json!(0) };
    let said = |answer: Result<Value, String>, words: &[&str]| {
        let why = answer.unwrap_err();
        words.iter().for_each(|w| assert!(why.contains(w), "{w}: {why}"));
    };
    said(desk.call("inspect", json!({})), &["`what`: required", "sheets, items, item, solids, layers or levels"]);
    let line = json!({"refs": [[0, 0], [5, 0]]});
    said(desk.call("draw", json!({"sheet": "sheet-1", "row": "line", "args": line})), &["`revision`", "inspect"]);
    said(desk.call("draw", json!({"revision": 0, "row": "line", "args": line})), &["`sheet`", "inspect"]);
    desk.call("inspect", json!({"what": "sheets"})).unwrap();

    // The tool that this table has, not the one of the table in two steps.
    let measured = desk.call("measure", json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": line}));
    said(measured, &["send it with draw"]);
    let area = json!({"at": [5, 5]});
    said(desk.draw("sheet-1", "area", area), &["send it with measure"]);

    // A paper: its scale may be left out and stays; a size that is none is told with those there are.
    desk.draw("sheet-1", "edit_paper", json!({"format": "A3", "scale": 50})).unwrap();
    desk.draw("sheet-1", "edit_paper", json!({"format": "A4"})).unwrap();
    let seen = desk.call("inspect", json!({"what": "items", "sheet": "sheet-1"})).unwrap();
    assert!(seen["record"]["active"].to_string().contains("50"), "{seen}");
    said(desk.draw("sheet-1", "edit_paper", json!({"format": "A9"})), &["no such paper size", "A4", "endless"]);

    // Figures are placed by their id, and told with their names.
    let plan = desk.draw("sheet-1", "new_figure", json!({"name": "Ground"})).unwrap();
    let plan = plan["figures"][0]["id"].as_str().unwrap().to_owned();
    desk.draw("sheet-1", "edit_paper", json!({"format": "A4", "scale": null})).unwrap();
    let placed = json!({"figure": "Ground", "scale": 100, "middle": [100, 100]});
    said(desk.draw("sheet-1", "place_view", placed), &["not a figure", &format!("{plan} (Ground)")]);

    // Said already: that is why nothing comes of it.
}

/// A step whose answer would say only that it is drawn says what it did, and what was kept is found again.
#[test]
fn a_kept_view_and_a_step_taken_back_are_told() {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    let table = Table::new(&ludwig_drafting::ARGUMENTS).in_one();
    let mut desk = Desk { table, doc: PadDocument::new(&mut pad), revision: json!(0) };
    desk.call("inspect", json!({"what": "sheets"})).unwrap();
    let stand = json!({"middle": [0, 0, 1600], "turn": 180, "tilt": 0, "height": 3000, "perspective": true});
    let kept = desk.draw("sheet-1", "view", json!({"kept": "Street", "stand": stand.clone()}));
    let kept = kept.unwrap_or_else(|why| panic!("{why}"));
    assert!(kept["did"].as_str().is_some_and(|did| did.contains("Street")), "{kept}");
    let seen = desk.call("inspect", json!({"what": "sheets"})).unwrap();
    assert_eq!(seen["record"]["views"], json!([{"name": "Street"}]), "{seen}");

    // Said already: that is why nothing comes of it.
    let twice = desk.draw("sheet-1", "view", json!({"kept": "Street", "stand": stand})).unwrap_err();
    assert!(twice.contains("makes nothing") && twice.contains("already"), "{twice}");

    let back = desk.draw("sheet-1", "undo", json!({})).unwrap();
    assert!(back["did"].as_str().is_some_and(|did| did.contains("takes back") && did.contains("Street")), "{back}");
    desk.draw("sheet-1", "line", json!({"refs": [[0, 0], [5, 0]]})).unwrap();
    let back = desk.draw("sheet-1", "undo", json!({})).unwrap();
    assert!(back["did"].as_str().is_some_and(|did| did.contains("line on")), "{back}");
    let seen = desk.call("inspect", json!({"what": "sheets"})).unwrap();
    assert!(seen["record"].get("views").is_none(), "{seen}");
}
