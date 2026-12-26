//! The building's grid as one thing that is chosen (G7, V231): its properties are told in the window, and what the window sets is
//! the grid's own call. Which of its lines a click takes: `grid_lines`.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::Point2;
use ludwig_book::json::{self, Value};
use ludwig_book::pen::Colour;

/// Lines 1 to 3 and A, B, and one drawn line on line 2, with Select in hand.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    row(&mut r, "grid", r#"{"steps_across":"400 300","steps_up":"500"}"#);
    row(&mut r, "line", r#"{"refs":[[400,100],[400,400]]}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn row(r: &mut Rig, id: &str, args: &str) {
    r.cmd(&format!(r#"{{"do":"row","id":"{id}","sheet":"sill","args":{args}}}"#));
}

fn click(r: &mut Rig, x: f64, y: f64) {
    r.pick(Point2::new(x, y));
}

/// The window's rows as `label: what it says`, a held line with a star; `None` with nothing chosen.
fn told(r: &Rig) -> Option<String> {
    let all = json::parse(&json::to_string(&r.pad.chosen(false, false)?)).unwrap();
    let text = |v: &Value, field: &str| v.get(field).and_then(Value::as_str).unwrap_or_default().to_owned();
    let rows = all.get("rows").and_then(Value::as_array).unwrap();
    let star = |v: &Value| if v.get("held") == Some(&Value::Bool(true)) { "*" } else { "" };
    let rows: Vec<String> =
        rows.iter().map(|v| format!("{}{}: {}", text(v, "label"), star(v), text(v, "said"))).collect();
    Some(format!("{} | {}", text(&all, "title"), rows.join(" | ")))
}

#[test]
fn a_line_of_it_that_is_chosen_tells_of_its_grid() {
    let mut r = rig();
    assert!(r.pad.chrome().status.grid.is_none() && told(&r).is_none());
    click(&mut r, 700.0, 250.0);
    assert!(r.pad.chrome().status.grid.is_some());
    assert_eq!(r.pad.chrome().status.selected, 0);
    assert_eq!(
        told(&r).unwrap(),
        "Grid | Colour: medium | Line: dash_dot | Thickness: 13 | Past the end: 10 | Goes along: roles"
    );

    // Beside it nothing is chosen, and neither is it with something else.
    click(&mut r, 550.0, 250.0);
    assert!(told(&r).is_none());
}

#[test]
fn what_lies_on_a_line_of_it_comes_first_then_that_line_then_the_grid() {
    let mut r = rig();
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("1 line |") && r.pad.chrome().status.grid.is_none());
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("Grid |"));
    let status = r.pad.chrome().status;
    assert_eq!((status.selected, status.grid_lines.len()), (0, 1));
    click(&mut r, 400.0, 250.0);
    assert!(r.pad.chrome().status.grid_lines.is_empty() && told(&r).unwrap().starts_with("Grid |"));
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("1 line |"));
}

#[test]
fn what_the_window_sets_is_one_step_and_the_grid_stays_chosen() {
    let mut r = rig();
    click(&mut r, 700.0, 250.0);
    row(&mut r, "grid", r##"[{"colour":"#c02020"}]"##);
    assert_eq!(r.pad.book().live_grid().unwrap().def.look.colour, Some(Some(Colour(0xc0_2020))));
    row(&mut r, "grid", r#"[{"run_past":15}]"#);
    let said = told(&r).unwrap();
    assert!(said.contains("Colour: #c02020") && said.contains("Past the end: 15"), "{said}");
}

#[test]
fn delete_leaves_the_grid_to_its_window_and_there_one_undo_brings_it_back() {
    let mut r = rig();
    let drawn = r.drawn().len();
    click(&mut r, 700.0, 250.0);
    click(&mut r, 700.0, 250.0);
    r.cmd(r#"{"do":"delete"}"#);
    assert!(
        r.pad.book().live_grid().is_some() && r.pad.chrome().status.grid.is_some(),
        "a key alone does not take it away"
    );
    assert!(r.pad.chrome().notice.unwrap().text.contains("in its window, under Look"));
    row(&mut r, "grid", r#"[{"remove":true}]"#);
    assert!(r.pad.book().live_grid().is_none() && told(&r).is_none() && r.pad.chrome().status.grid.is_none());
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().live_grid().is_some());
    assert_eq!(r.drawn().len(), drawn, "what is drawn on the sheet stays");
}

/// How long its lines and gaps are (V240): told in line widths, set with the dash, and drawn so.
#[test]
fn the_lengths_of_its_line_and_gap_are_told_and_set() {
    let mut r = rig();
    click(&mut r, 700.0, 250.0);
    let lengths = |r: &Rig| {
        let all = json::parse(&json::to_string(&r.pad.chosen(false, false).unwrap())).unwrap();
        let rows = all.get("rows").and_then(Value::as_array).unwrap();
        let line = rows.iter().find(|v| v.get("field").and_then(Value::as_str) == Some("dash")).unwrap();
        let all = line.get("lengths").and_then(Value::as_array)?;
        Some(all.iter().filter_map(Value::as_f64).collect::<Vec<_>>())
    };
    assert_eq!(lengths(&r), Some(vec![8.0, 3.0]));
    row(&mut r, "grid", r#"[{"dash":"dash_dot 16 6"}]"#);
    assert_eq!(lengths(&r), Some(vec![16.0, 6.0]));
    assert!(told(&r).unwrap().contains("Line: dash_dot |"), "it is of the same kind");
    let text = json::to_string(r.pad.book().live_grid().unwrap());
    assert!(text.contains(r#""dash":"dash_dot 16 6""#), "{text}");
    row(&mut r, "grid", r#"[{"dash":"solid"}]"#);
    assert_eq!(lengths(&r), None);
}

#[test]
fn the_window_tells_the_grid_while_its_own_command_is_in_hand() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    assert!(r.pad.chrome().status.grid.is_some() && told(&r).unwrap().starts_with("Grid |"));
    let mut none = framed();
    none.cmd(r#"{"do":"select","sheet":"sill"}"#);
    none.cmd(r#"{"do":"run","id":"grid"}"#);
    assert!(none.pad.chrome().status.grid.is_none());
}

/// The grid's window: its rows as `from-to: how far`, a held line with a star, and what is said of all of it.
fn table(r: &Rig) -> String {
    let all = json::parse(&json::to_string(&r.pad.grid_table(0))).unwrap();
    let texts = |v: &Value, field: &str| -> Vec<String> {
        let list = v.get(field).and_then(Value::as_array).unwrap_or_default();
        list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
    };
    let far = |v: &Value, field: &str| v.get(field).and_then(Value::as_f64).map_or("-".into(), |n| n.to_string());
    let lines = |field: &str| {
        let lines = all.get(field).unwrap();
        let run = |v: &Value| {
            let held = texts(v, "held");
            let names = texts(v, "lines").into_iter().map(|n| if held.contains(&n) { format!("{n}*") } else { n });
            format!("{}: {}", names.collect::<Vec<_>>().join(" "), far(v, "far"))
        };
        let runs = lines.get("runs").and_then(Value::as_array).unwrap().iter().map(run).collect::<Vec<_>>();
        format!("{} [{}]", texts(lines, "ends").join("-"), runs.join(", "))
    };
    let floors = all.get("floors").and_then(Value::as_array).unwrap();
    let floors = floors.iter().map(|v| {
        let name = v.get("name").and_then(Value::as_str).unwrap();
        format!("{} {name} {}", far(v, "number"), far(v, "storey"))
    });
    let is = |field: &str| if all.get(field) == Some(&Value::Bool(true)) { format!(" {field}") } else { String::new() };
    let all = [lines("across"), lines("up"), floors.collect::<Vec<_>>().join(", ")].join(" | ");
    format!("{all}{}{}{}", is("held"), is("hidden"), is("in_order"))
}

/// Lines that stand equally far apart share a row (V249), whichever of them are held.
#[test]
fn its_own_window_lists_equal_steps_in_one_row() {
    let mut r = rig();
    assert_eq!(table(&r), "1-3 [2: 400, 3: 300] | A-B [B: 500] |  in_order");
    row(&mut r, "grid", r#"{"steps_across":"3x400 300 2x400"}"#);
    row(&mut r, "grid", r#"{"grid_line":"3","held":true}"#);
    assert!(table(&r).starts_with("1-7 [2 3* 4: 400, 5: 300, 6 7: 400] |"), "{}", table(&r));
    row(&mut r, "grid", r#"{"held":true}"#);
    assert!(table(&r).ends_with(" held in_order"), "{}", table(&r));
    row(&mut r, "grid", r#"{"held":false}"#);
    // The first has a row where it stands off the corner.
    row(&mut r, "grid", r#"{"grid_line":"1","stands":-100}"#);
    assert!(table(&r).starts_with("1-7 [1: -100, 2: 500, 3 4: 400"), "{}", table(&r));
    row(&mut r, "grid", r#"{"grid_line":"9","row":"across","stands":100}"#);
    row(&mut r, "layer", r#"{"layer":"Grid","hidden":true}"#);
    assert!(table(&r).ends_with(" hidden"), "not named in order: {}", table(&r));
}

/// The floors stand in the same window, the highest first: each with how high it is (V236).
#[test]
fn its_own_window_lists_the_floors() {
    let mut r = rig();
    for (name, at) in [("Cellar", -2500), ("Ground", 0), ("First", 2800), ("Roof", 5600)] {
        row(&mut r, "level", &format!(r#"{{"name":"{name}","level":{at}}}"#));
    }
    let said = table(&r);
    assert!(said.contains("| 2 Roof -, 1 First 2800, 0 Ground 2800, -1 Cellar 2500"), "{said}");
    row(&mut r, "level", r#"{"name":"Ground","storey":3100}"#);
    assert!(table(&r).contains("0 Ground 3100"), "{}", table(&r));
    let next = |r: &Rig| json::to_string(&r.pad.grid_table(0)).contains(r#""next":8700"#);
    assert!(next(&r), "the next one is as high over the roof as that is over the floor under it");
    let mut none = framed();
    none.cmd(r#"{"do":"select","sheet":"sill"}"#);
    assert_eq!(json::to_string(&none.pad.grid_table(0)), r#"{"grids":[],"floors":[],"next":0}"#);
}
