//! A refusal is read by a model that then tries again: it says the way on, not only what is wrong (PLAN OC11f). Each of these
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

    // Solids and items at once; an item that is not there, by its name.
    let both = json!({"items": [outline], "parts": [solid], "base": [0, 0], "target": [5, 0]});
    said(desk.draw(&figure, "copy", both), &["not both", "solids go by `parts` alone"]);
    let gone = json!({"items": [outline, on_paper], "base": [0, 0], "target": [5, 0]});
    said(desk.draw(&figure, "move", gone), &[&format!("`{on_paper}` is not on this sheet")]);

    // One item looked for by the id of something else.
    let mut look = |id: &str| desk.call("inspect", json!({"what": "item", "id": id, "sheet": figure}));
    said(look(&solid), &["is a solid", "`parts`"]);
    said(look(&on_paper), &["lies on `sheet-1`"]);
    said(look("sheet-1"), &["is a sheet", "`items`"]);
    said(look("7-99"), &["no item `7-99`", "`items`"]);

    // What only solids are asked is no fault beside one item, and elsewhere the way is told.
    let asks = json!({"role": null});
    desk.call("inspect", json!({"what": "item", "id": outline, "asks": asks})).unwrap();
    said(desk.call("inspect", json!({"what": "items", "asks": asks})), &["`asks` finds solids", "`parts`"]);
}
