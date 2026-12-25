//! The building's grid as one thing that is chosen (G7, V231): a click on a line of it takes it all, its properties are told in the
//! window, and what the window sets is the grid's own call.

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
fn a_click_on_a_line_of_it_takes_all_of_the_grid() {
    let mut r = rig();
    assert!(r.pad.chrome().status.grid.is_none() && told(&r).is_none());
    click(&mut r, 700.0, 250.0);
    assert!(r.pad.chrome().status.grid.is_some());
    assert_eq!(r.pad.chrome().status.selected, 0);
    let said = told(&r).unwrap();
    assert!(said.starts_with("Grid | Colour: medium | Line: dash_dot | Thickness: 13 | Text size: 3.5"), "{said}");
    let lines =
        "Corner: 0, 0 | Turned: 0 | Across: 3 lines, 700 mm | 1: 0 | 2: 400 | 3: 300 | Add:  | Up: 2 lines, 500 mm";
    assert!(
        said.contains(lines) && said.contains("A: 0 | B: 500 | Add:  | Goes along: roles | Floors: none"),
        "{said}"
    );

    // Beside it nothing is chosen, and neither is it with something else.
    click(&mut r, 550.0, 250.0);
    assert!(told(&r).is_none());
}

#[test]
fn what_lies_on_a_line_of_it_comes_first_and_a_second_click_takes_the_grid() {
    let mut r = rig();
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("Line |") && r.pad.chrome().status.grid.is_none());
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("Grid |"));
    assert_eq!(r.pad.chrome().status.selected, 0);
    click(&mut r, 400.0, 250.0);
    assert!(told(&r).unwrap().starts_with("Line |"));
}

#[test]
fn what_the_window_sets_is_one_step_and_the_grid_stays_chosen() {
    let mut r = rig();
    click(&mut r, 700.0, 250.0);
    row(&mut r, "grid", r##"[{"colour":"#c02020"}]"##);
    assert_eq!(r.pad.book().live_grid().unwrap().def.look.colour, Some(Some(Colour(0xc0_2020))));
    row(&mut r, "grid", r#"[{"grid_line":"2","after":500}]"#);
    row(&mut r, "grid", r#"[{"grid_line":"3","held":true}]"#);
    row(&mut r, "grid", r#"[{"name_height":5}]"#);
    let said = told(&r).unwrap();
    assert!(said.contains("Colour: #c02020") && said.contains("Text size: 5"), "{said}");
    assert!(said.contains("1: 0 | 2: 500 | 3*: 300 | Add"), "{said}");
}

#[test]
fn delete_leaves_the_grid_to_its_window_and_there_one_undo_brings_it_back() {
    let mut r = rig();
    let drawn = r.drawn().len();
    click(&mut r, 700.0, 250.0);
    r.cmd(r#"{"do":"delete"}"#);
    assert!(
        r.pad.book().live_grid().is_some() && r.pad.chrome().status.grid.is_some(),
        "a key alone does not take it away"
    );
    assert!(r.pad.chrome().notice.unwrap().text.contains("foot of its window"));
    row(&mut r, "grid", r#"[{"remove":true}]"#);
    assert!(r.pad.book().live_grid().is_none() && told(&r).is_none() && r.pad.chrome().status.grid.is_none());
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().live_grid().is_some());
    assert_eq!(r.drawn().len(), drawn, "what is drawn on the sheet stays");
}

#[test]
fn the_foot_of_its_window_hides_it_lengthens_it_and_names_its_lines_in_order() {
    let mut r = rig();
    click(&mut r, 700.0, 250.0);
    let foot = |r: &Rig| {
        let all = r.pad.chosen(false, false).map(|c| ludwig_book::json::to_string(&c)).unwrap();
        all.split_once(r#""grid":"#).unwrap().1.trim_end_matches('}').to_owned()
    };
    assert_eq!(foot(&r), r#"{"hidden":false,"in_order":true,"past":10.0"#);
    row(&mut r, "grid", r#"[{"run_past":15}]"#);
    // One more between two takes the next name that is free, until they are named anew.
    row(&mut r, "grid", r#"[{"grid_line":"4","row":"across","stands":100}]"#);
    let names =
        |r: &Rig| r.pad.book().live_grid().unwrap().def.across.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&r), ["1", "4", "2", "3"]);
    assert_eq!(foot(&r), r#"{"hidden":false,"in_order":false,"past":15.0"#);
    row(&mut r, "grid", r#"[{"in_order":true}]"#);
    assert_eq!(names(&r), ["1", "2", "3", "4"]);
    row(&mut r, "layer", r#"[{"layer":"Grid","hidden":true}]"#);
    assert_eq!(foot(&r), r#"{"hidden":true,"in_order":true,"past":15.0"#, "its window stays, to show it again");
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

/// The floors stand in the same window, the highest first: each with how high it is, the highest with where it lies (V236).
#[test]
fn the_grids_window_lists_the_floors_and_sets_them() {
    let mut r = rig();
    for (name, at) in [("Ground", 0), ("First", 2800), ("Roof", 5600)] {
        row(&mut r, "level", &format!(r#"{{"name":"{name}","level":{at}}}"#));
    }
    click(&mut r, 700.0, 250.0);
    let said = told(&r).unwrap();
    assert!(said.ends_with("Floors: 3 floors | Roof: 5600 | First: 2800 | Ground: 2800 | Add floor: "), "{said}");
    let all = json::to_string(&r.pad.chosen(false, false).unwrap());
    assert!(
        all.contains(r#""field":"storey","label":"Ground""#) && all.contains(r#""to":[{"name":"Floor 3"}]"#),
        "{all}"
    );
    row(&mut r, "level", r#"{"name":"Ground","storey":3100}"#);
    row(&mut r, "grid", r#"{"binds":"all"}"#);
    let said = told(&r).unwrap();
    assert!(said.contains("Goes along: all") && said.contains("Roof: 5900 | First: 2800 | Ground: 3100"), "{said}");
}
