//! The building's grid by call (A3, V228).

use crate::rig::Rig;
use crate::rig::framed::framed as rig;
use ludwig_book::grid::Row;
use ludwig_book::json;
use ludwig_sketchbook::pad::Request;

/// Runs the row and says what it did, or why not.
fn grid(r: &mut Rig, args: &str) -> Result<String, String> {
    let ask = Request { id: "grid".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| (p.id.clone(), p.summary("grid", "frame"))).map_err(|e| e.to_string())?;
    r.pad.commit_proposal(r.pad.revision(), &said.0).map_err(|e| e.to_string())?;
    Ok(said.1)
}

/// Both rows as names and places, a held line with a star.
fn lines(r: &Rig) -> String {
    let Some(grid) = r.pad.book().live_grid() else { return "none".into() };
    let row = |row| {
        let all = grid.def.row(row).iter();
        all.map(|l| format!("{}{}@{}", l.name, if l.held { "*" } else { "" }, l.place)).collect::<Vec<_>>().join(" ")
    };
    format!("{} | {}", row(Row::Across), row(Row::Up))
}

#[test]
fn a_grid_is_laid_by_its_steps_and_changed_line_by_line() {
    let mut r = rig();
    let said =
        grid(&mut r, r#"{"steps_across":"2x6000 4500","steps_up":"5000","corner":[100,200],"turned":15}"#).unwrap();
    assert!(said.contains("4 lines across and 2 up"), "{said}");
    assert_eq!(lines(&r), "1@0 2@6000 3@12000 4@16500 | A@0 B@5000");
    let def = &r.pad.book().live_grid().unwrap().def;
    assert_eq!((def.corner.x, def.corner.y, def.turned), (100.0, 200.0, 15.0));

    grid(&mut r, r#"{"grid_line":"b","stands":5200,"rename":"Rear"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"A1","row":"up","stands":2500,"held":true}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"4","remove":true}"#).unwrap();
    assert_eq!(lines(&r), "1@0 2@6000 3@12000 | A@0 A1*@2500 Rear@5200");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), "1@0 2@6000 3@12000 4@16500 | A@0 A1*@2500 Rear@5200");
    // Another row of steps leaves the other row and the corner.
    grid(&mut r, r#"{"steps_across":"4000"}"#).unwrap();
    assert_eq!(lines(&r), "1@0 2@4000 | A@0 A1*@2500 Rear@5200");
    grid(&mut r, r#"{"remove":true}"#).unwrap();
    assert_eq!(lines(&r), "none");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), "1@0 2@4000 | A@0 A1*@2500 Rear@5200");
}

#[test]
fn a_held_line_does_not_move_until_it_is_let_go() {
    let mut r = rig();
    grid(&mut r, r#"{"steps_across":"6000 6000","steps_up":"5000"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2","held":true}"#).unwrap();
    for args in
        [r#"{"grid_line":"2","stands":6100}"#, r#"{"grid_line":"2","remove":true}"#, r#"{"steps_across":"5000 7000"}"#]
    {
        let why = grid(&mut r, args).unwrap_err();
        assert!(why.contains("line 2 is held"), "{args}: {why}");
    }
    // What leaves it where it is may go on.
    grid(&mut r, r#"{"steps_across":"6000 7000 1000"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2","rename":"2a"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2a","stands":6100,"held":false}"#).unwrap();
    assert_eq!(lines(&r), "1@0 2a@6100 3@13000 4@14000 | A@0 B@5000");
}

#[test]
fn a_grid_says_why_it_cannot_be() {
    let mut r = rig();
    let mut why = |args: &str, part: &str| {
        let said = grid(&mut r, args).unwrap_err();
        assert!(said.contains(part), "{args}: {said}");
    };
    for none in [r#"{}"#, r#"{"turned":5}"#, r#"{"remove":true}"#, r#"{"grid_line":"1","held":true}"#] {
        why(none, "there is no grid yet");
    }
    why(r#"{"steps_across":"6000,6000"}"#, "write steps in mm");
    why(r#"{"stands":5}"#, "name it with `grid_line`");
    grid(&mut r, r#"{"steps_across":"6000","steps_up":"5000"}"#).unwrap();
    let mut why = |args: &str, part: &str| {
        let said = grid(&mut r, args).unwrap_err();
        assert!(said.contains(part), "{args}: {said}");
    };
    why(r#"{"grid_line":"9","stands":5}"#, "no line of the grid is called 9 (lines: 1, 2, A, B)");
    why(r#"{"grid_line":"2","stands":0}"#, "at one place");
    why(r#"{"grid_line":"2","rename":"a"}"#, "has that name");
    why(r#"{"grid_line":"2","steps_across":"5"}"#, "in a call of their own");
    why(r#"{"grid_line":"2","row":"up"}"#, "only for a new one");
    why(r#"{"remove":true,"steps_up":"5"}"#, "given alone");
}

#[test]
fn a_step_is_changed_and_the_lines_behind_it_keep_theirs() {
    let mut r = rig();
    grid(&mut r, r#"{"steps_across":"2x6000 4500","steps_up":"5000"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2","after":7000}"#).unwrap();
    assert_eq!(lines(&r), "1@0 2@7000 3@13000 4@17500 | A@0 B@5000");
    grid(&mut r, r#"{"row":"across","after":3000}"#).unwrap();
    grid(&mut r, r#"{"row":"up","after":2500}"#).unwrap();
    assert_eq!(lines(&r), "1@0 2@7000 3@13000 4@17500 5@20500 | A@0 B@5000 C@7500");

    let first = grid(&mut r, r#"{"grid_line":"1","after":100}"#).unwrap_err();
    assert!(first.contains("`stands`"), "{first}");
    assert!(grid(&mut r, r#"{"grid_line":"2","after":100,"stands":100}"#).is_err());
    assert!(grid(&mut r, r#"{"row":"across","after":0}"#).is_err());
    // A held line stays when one before it moves, and so does all behind it (V255).
    grid(&mut r, r#"{"grid_line":"4","held":true}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2","after":6000}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@6000 3@12000 4*@17500 5@20500"), "{}", lines(&r));
    let reaches = grid(&mut r, r#"{"grid_line":"2","after":12000}"#).unwrap_err();
    assert!(reaches.contains("line 3 would reach line 4"), "{reaches}");
    let held = grid(&mut r, r#"{"grid_line":"4","after":6000}"#).unwrap_err();
    assert!(held.contains("line 4 is held"), "{held}");
}

/// Lines beside each other are said at once (V249): how far apart, how many, held or gone.
#[test]
fn a_run_of_lines_is_changed_as_one() {
    let mut r = rig();
    grid(&mut r, r#"{"steps_across":"3x6000 4500","steps_up":"5000"}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2-4","after":7200}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@7200 3@14400 4@21600 5@26100"), "{}", lines(&r));
    // More of them, and fewer: what stands behind keeps its step.
    grid(&mut r, r#"{"grid_line":"5","after":"3 × 4000","in_order":true}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@7200 3@14400 4@21600 5@25600 6@29600 7@33600"), "{}", lines(&r));
    grid(&mut r, r#"{"grid_line":"2-4","after":"1x7000","in_order":true}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@7000 3@11000 4@15000 5@19000 |"), "{}", lines(&r));
    grid(&mut r, r#"{"grid_line":"3–4","held":true}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@7000 3*@11000 4*@15000 5@19000"), "{}", lines(&r));
    grid(&mut r, r#"{"grid_line":"2-5","after":5000}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@5000 3*@11000 4*@15000 5@20000"), "a held one stays: {}", lines(&r));
    assert!(grid(&mut r, r#"{"grid_line":"2-5","remove":true}"#).unwrap_err().contains("held"));
    grid(&mut r, r#"{"held":false}"#).unwrap();
    grid(&mut r, r#"{"grid_line":"2-3","remove":true,"in_order":true}"#).unwrap();
    assert!(lines(&r).starts_with("1@0 2@15000 3@20000 |"), "{}", lines(&r));
    grid(&mut r, r#"{"held":true}"#).unwrap();
    assert_eq!(lines(&r), "1*@0 2*@15000 3*@20000 | A*@0 B*@5000");
    grid(&mut r, r#"{"held":false}"#).unwrap();
    for (call, why) in [
        (r#"{"grid_line":"2","after":"x7200"}"#, "7x7200"),
        (r#"{"grid_line":"2","after":"0"}"#, "7x7200"),
        (r#"{"grid_line":"1-2","after":7200}"#, "first of its row"),
        (r#"{"grid_line":"2-B","after":7200}"#, "no line"),
        (r#"{"grid_line":"2-3","rename":"x"}"#, "several lines"),
    ] {
        let said = grid(&mut r, call).unwrap_err();
        assert!(said.contains(why), "{call}: {said}");
    }
}
