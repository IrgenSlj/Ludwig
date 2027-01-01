//! The answer of a step leaves out nothing that it did to solids (3.21 b).

use crate::pad::pad;
use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::Document;
use ludwig_agent::tools::Table;
use ludwig_sketchbook::pad::Command;
use serde_json::{Value, json};

struct Agent<'a> {
    doc: PadDocument<'a>,
    table: Table,
    at: Value,
}

impl Agent<'_> {
    fn draw(&mut self, row: &str, args: Value) -> Value {
        let call = json!({"revision": self.at, "sheet": self.doc.sheet(), "row": row, "args": args});
        let answer = self.table.call(&mut self.doc, "draw", &call).unwrap_or_else(|e| panic!("{row}: {e:?}"));
        self.at = answer["revision"].clone();
        answer
    }

    /// A box, by its id.
    fn block(&mut self, name: &str, corners: [[i32; 2]; 2]) -> String {
        let answer = self.draw("box", json!({"corners": corners, "height": 3000, "name": name}));
        answer["parts"][0]["id"].as_str().unwrap_or_else(|| panic!("{answer}")).to_owned()
    }
}

fn on_a_plan(test: impl FnOnce(Agent)) {
    let mut pad = pad();
    pad.command(Command::NewFigure { name: "Plan".into() }).unwrap();
    let mut agent = Agent {
        doc: PadDocument::new(&mut pad),
        table: Table::new(&ludwig_drafting::ARGUMENTS).in_one(),
        at: Value::Null,
    };
    agent.at = agent.table.call(&mut agent.doc, "inspect", &json!({"what": "items"})).unwrap()["revision"].clone();
    test(agent);
}

#[test]
fn a_cut_says_what_went_out_of_sight_and_what_is_seen_again() {
    on_a_plan(|mut a| {
        let beam = a.block("Beam", [[0, 0], [4000, 300]]);
        let column = a.block("Column", [[1000, -100], [1300, 400]]);
        let said = json!([format!("{column} (Column)")]);
        let cut = a.draw("subtract", json!({"part": beam, "with": [column]}));
        assert_eq!((&cut["out_of_sight"], &cut["seen_again"]), (&said, &Value::Null), "{cut}");

        // What it is cut with goes along, though the call names the beam alone.
        let moved = a.draw("move", json!({"parts": [beam], "base": [0, 0], "target": [25, 0]}));
        assert_eq!((&moved["went_along"], &moved["out_of_sight"]), (&said, &Value::Null), "{moved}");

        let kept = a.draw("subtract", json!({"part": beam, "with": [column], "stays": true}));
        assert_eq!((&kept["seen_again"], &kept["out_of_sight"]), (&said, &Value::Null), "{kept}");
        let moved = a.draw("move", json!({"parts": [beam], "base": [0, 0], "target": [25, 0]}));
        assert_eq!(moved["went_along"], Value::Null, "{moved}");
    });
}

#[test]
fn a_step_that_makes_many_solids_names_each() {
    on_a_plan(|mut a| {
        let call = json!({"revision": a.at, "sheet": a.doc.sheet(), "row": "box",
            "args": {"corners": [[0, 0], [100, 100]], "height": 100, "name": "Foot"},
            "then": (1..12).map(|n| json!({"row": "box",
                "args": {"corners": [[200 * n, 0], [200 * n + 100, 100]], "height": 100, "name": "Foot"}})).collect::<Vec<_>>()});
        let answer = a.table.call(&mut a.doc, "draw", &call).unwrap();
        assert_eq!(answer["parts"].as_array().map(Vec::len), Some(8), "eight are told in full: {answer}");
        assert_eq!(answer["all_parts"].as_array().map(Vec::len), Some(12), "{answer}");
    });
}
