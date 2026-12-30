//! A lost opening leaves a valid wall. Name the lost contact once, even when undo loses it.
use super::{Client, EMPTY, book};
use serde_json::{Value, json};

fn wall(case: &str, operation: &str) {
    let path = book(case, EMPTY);
    let mut client = Client::start(&path, &["--steps", "one"]);
    let mut sheet = "sheet-1".to_string();
    let mut draw = |row: &str, args: Value| {
        let read = client.call("inspect", json!({"sheet": sheet, "what": "items"})).unwrap();
        let reply = client
            .call("draw", json!({"sheet": sheet, "revision": read["revision"], "row": row, "args": args}))
            .unwrap();
        if row == "new_figure" {
            sheet = reply["figures"][0]["id"].as_str().unwrap().into();
        }
        assert!(reply.to_string().len() < 20_000);
        reply
    };
    draw("new_figure", json!({"name": "Contact"}));
    let mut block = |name: &str, corners: Value, depth: i32, z: i32| {
        let path = draw("rectangle", json!({"corners": corners}))["made"][0]["id"].clone();
        let part = draw(
            "extrude",
            json!({"outline": path, "holes": [], "name": name, "depth": depth, "origins": [[0, 0, z]]}),
        );
        (path, part["parts"][0]["id"].clone())
    };
    let (outline, wall) = block("Wall", json!([[0, 0], [4000, 200]]), 3000, 0);
    let (cut, tool) = block("Window", json!([[1000, -50], [2000, 250]]), 1200, 900);
    let joined = draw(operation, json!({"part": wall, "with": [tool]}));
    let volume = |v: &Value| v["solids"][0]["volume"].as_f64().unwrap();
    if operation == "subtract" {
        assert_eq!(volume(&joined), 2_160_000_000.0);
    }
    let shift = |y| json!({"items": [cut], "base": [0, 0], "target": [0, y]});
    let moved = draw("move", json!({"parts": [wall], "base": [0, 0], "target": [0, 1000]}));
    assert_eq!(volume(&moved), volume(&joined));
    assert!(moved["notes"] == json!(["moves 1 solid: Wall"]), "{moved}");
    draw("undo", json!({}));
    let along = draw("move", json!({"items": [outline], "base": [0, 0], "target": [0, 1000]}));
    assert_eq!(volume(&along), volume(&joined));
    assert!(along["notes"] == json!(["takes along Window"]), "{along}");
    draw("undo", json!({}));
    let lost = match case {
        "shorten" => draw("extrude", json!({"part": wall, "depth": 800})),
        "edge" => draw("move_edge", json!({"edges": [{"item": outline, "span": 1}], "by": -3200})),
        "stretch" => {
            draw("stretch", json!({"corners": [[3900, -10], [4100, 210]], "base": [4000, 0], "target": [800, 0]}))
        }
        "back" => {
            draw("move", shift(1000));
            let restored = draw("move", shift(-1000));
            assert!(restored.get("notes").is_none(), "{restored}");
            draw("undo", json!({}))
        }
        _ => draw("move", shift(1000)),
    };
    if case == "outline" {
        assert_eq!(volume(&lost), 2_400_000_000.0);
    }
    let again = draw("move", shift(10));
    assert!(again.get("notes").is_none(), "{again}");
    client.close();
    let notes = lost["notes"].as_array().unwrap_or_else(|| panic!("{lost}"));
    assert_eq!(notes.len(), 1);
    let said = notes[0].as_str().unwrap();
    assert!(["Wall", "Window", "no longer touches"].iter().all(|word| said.contains(word)), "{said}");
}

#[test]
fn outline() {
    wall("outline", "subtract")
}
#[test]
fn stretch() {
    wall("stretch", "subtract")
}
#[test]
fn edge() {
    wall("edge", "subtract")
}
#[test]
fn depth() {
    wall("shorten", "subtract")
}
#[test]
fn undo() {
    wall("back", "subtract")
}
#[test]
fn join() {
    wall("join", "union")
}

#[test]
fn the_proposal_names_every_cutter_even_when_their_labels_match() {
    let path = book("ten_windows", EMPTY);
    let mut client = Client::start(&path, &[]);
    let figure = client.draw("new_figure", json!({"name": "Elevation"}));
    let on = json!({"sheet": figure["figures"][0]["id"], "what": "items"});
    let mut draw = |row: &str, args: Value| client.draw_on(on.clone(), row, args);
    let outline = draw("rectangle", json!({"corners": [[0, 0], [4000, 200]]}))["made"][0]["id"].clone();
    let wall = draw("extrude", json!({"name": "Wall", "outline": outline, "depth": 3000}))["parts"][0]["id"].clone();
    let mut cuts = Vec::new();
    let tools = std::array::from_fn::<_, 10, _>(|i| {
        let x = 50 + i * 400;
        let path = draw("rectangle", json!({"corners": [[x, -50], [x+300, 250]]}))["made"][0]["id"].clone();
        cuts.push(path.clone());
        draw(
            "extrude",
            json!({"name": "Window", "outline": path, "holes": [], "depth": 1200, "origins": [[0, 0, 900]]}),
        )["parts"][0]["id"]
            .clone()
    });
    draw("subtract", json!({"part": wall, "with": tools}));
    let read = client.call("inspect", on).unwrap();
    let request = json!({
        "sheet": read["sheet"], "revision": read["revision"], "row": "move",
        "args": {"items": cuts, "base": [0, 0], "target": [0, 1000]}
    });
    let proposal = client.call("propose", request).unwrap();
    assert!(proposal.to_string().len() < 20_000);
    let notes = proposal["record"]["notes"].as_array().unwrap_or_else(|| panic!("{proposal}"));
    assert_eq!(notes.len(), tools.len());
    for (note, tool) in notes.iter().zip(tools) {
        let said = note.as_str().unwrap();
        assert!(said.contains(tool.as_str().unwrap()) && said.contains(wall.as_str().unwrap()), "{said}");
    }
    assert_eq!(client.call("inspect", json!({"what": "items"})).unwrap()["revision"], read["revision"]);
    client.close();
}

/// A drawing derives its lines from the solids: their ids are none that a call takes, and a large house has hundreds.
#[test]
fn an_undo_tells_no_line_that_a_drawing_derives() {
    let path = book("derived", EMPTY);
    let mut client = Client::start(&path, &["--steps", "one"]);
    let mut sheet = "sheet-1".to_string();
    let mut draw = |row: &str, args: Value| {
        let read = client.call("inspect", json!({"sheet": sheet, "what": "items"})).unwrap();
        let reply = client
            .call("draw", json!({"sheet": sheet, "revision": read["revision"], "row": row, "args": args}))
            .unwrap();
        if row == "new_figure" {
            sheet = reply["figures"][0]["id"].as_str().unwrap().into();
        }
        reply
    };
    draw("new_figure", json!({"name": "Plan"}));
    let outline = draw("rectangle", json!({"corners": [[0, 0], [200, 200]]}))["made"][0]["id"].clone();
    let post = draw("extrude", json!({"outline": outline, "depth": 3000}))["parts"][0]["id"].clone();
    draw("elevation", json!({"from": [-1000, -1000], "to": [1000, -1000], "name": "South"}));
    draw("section", json!({"from": [-1000, 100], "to": [1000, 100], "name": "Section A"}));
    draw("move", json!({"parts": [post], "base": [0, 0], "target": [50, 0]}));
    let back = draw("undo", json!({}));
    client.close();
    let edges = back["reach"]["edges"].as_array().into_iter().flatten();
    let derived: Vec<_> = edges.filter_map(|e| e["item"].as_str()).filter(|id| id.contains('/')).collect();
    assert!(derived.is_empty(), "{derived:?}");
    assert!(back["reach"]["parts"].to_string().contains(post.as_str().unwrap()), "{back}");
    assert!(back["did"].as_str().is_some_and(|did| did.contains("takes back the last change")), "{back}");
}
