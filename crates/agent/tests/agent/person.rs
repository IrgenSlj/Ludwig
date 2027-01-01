//! What an agent is told of the person beside it (OC17a): what they have selected, the solid they picked in 3D, and the
//! command in their hand. "Turn this round" then needs no question back.

use crate::pad::{Desk, Open, pad, scope};
use ludwig_agent::page::PageDocument;
use ludwig_agent::port::Query;
use ludwig_sketchbook::gesture::{Button, Mods, Phase, PointerInput, Resting};
use ludwig_sketchbook::pad::{By, Command};
use ludwig_sketchbook::{Point2, taps::Pointer};
use serde_json::{Value, json};

fn draw(doc: &mut dyn Desk, row: &str, args: Value) -> Value {
    let base = scope(doc);
    let made = doc.propose(&base, &json!({"id": row, "args": args})).unwrap();
    doc.commit(&made.scope, &made.id).unwrap();
    made.record
}

/// A click of the mouse on a place of the sheet.
fn click(doc: &mut dyn Desk, [x, y]: [f64; 2], t_ms: f64) {
    let [a, b, c, d, e, f] = doc.pad().view();
    let at = Point2::new(a * x + c * y + e, b * x + d * y + f);
    for phase in [Phase::Down, Phase::Up] {
        doc.pad().handle(&PointerInput {
            phase,
            pointer: Pointer::Mouse,
            id: 1,
            button: Button::Primary,
            at,
            pressure: 0.5,
            tilt_deg: 0.0,
            toward_deg: 0.0,
            t_ms,
            mods: Mods::default(),
            clicks: 0,
            resting: Resting::Clear,
        });
    }
}

fn person(doc: &mut dyn Desk) -> Value {
    doc.inspect(Query::Items { offset: 0 }).unwrap().record["person"].take()
}

#[test]
fn an_agent_is_told_what_the_person_has_selected() {
    let doc: &mut dyn Desk = &mut PageDocument::new(Open(pad()), pad());
    let line = draw(doc, "line", json!({"refs": [[0, 0], [50, 0]]}))["made"][0]["id"].take();
    draw(doc, "line", json!({"refs": [[0, 30], [50, 30]]}));
    doc.pad().command(Command::Pick { tool: "select".into() }).unwrap();
    assert_eq!(person(doc), Value::Null, "nothing is told of a hand that holds nothing");
    click(doc, [20.0, 0.0], 1000.0);
    let row = json!({"id": line, "kind": "path", "shape": "line", "from": [0, 0], "to": [50, 0], "length": 50});
    assert_eq!(person(doc), json!({"selected": [row]}));
    // Taken away again it is no longer "this".
    click(doc, [20.0, 15.0], 3000.0);
    assert_eq!(person(doc), Value::Null);
    doc.pad().command(Command::Pick { tool: "circle".into() }).unwrap();
    assert_eq!(person(doc), json!({"holds": "circle"}));
}

#[test]
fn an_agent_is_told_which_solid_the_person_picked() {
    let doc: &mut dyn Desk = &mut PageDocument::new(Open(pad()), pad());
    doc.pad().command(Command::NewFigure { name: "Plan".into() }).unwrap();
    doc.pad().command(Command::Pick { tool: "select".into() }).unwrap();
    let outline = draw(doc, "rectangle", json!({"corners": [[0, 0], [300, 300]]}))["made"][0]["id"].take();
    let origins = json!([[0, 0, 0], [900, 0, 0]]);
    let post = draw(doc, "extrude", json!({"outline": outline, "depth": 2500, "name": "Post", "origins": origins}));
    let id = post["parts"][0]["id"].as_str().unwrap().to_owned();
    let pick = |part: Option<&String>, place| Command::Part {
        part: part.cloned(),
        place: Some(place),
        by: By::default(),
        seen: None,
    };
    doc.pad().command(pick(Some(&id), 1)).unwrap();
    let figure = scope(doc).sheet;
    assert_eq!(person(doc), json!({"solid": {"id": id, "name": "Post", "sheet": figure, "place": 1, "places": 2}}));
    doc.pad().command(pick(None, 0)).unwrap();
    assert_eq!(person(doc), Value::Null);
    // One that is gone is not told of.
    doc.pad().command(pick(Some(&id), 0)).unwrap();
    doc.pad().command(Command::Undo).unwrap();
    assert_eq!(person(doc), Value::Null);
}
