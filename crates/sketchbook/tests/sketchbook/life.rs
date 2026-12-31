//! The commands' lifecycle through the pad (`docs/COMMANDS.md`): Escape drops what is in progress, then takes the
//! instrument whose turn it is away, then puts the tool down; Enter keeps what is in progress, then hands the turn
//! back to the tool, or repeats the last instrument; a new tool keeps what is in progress; a double tap on an
//! instrument takes it away; the pressed key tapped again puts its tool down. Put down, the pad rests in select.
#![allow(clippy::disallowed_methods)] // tests never reach the page modules: the standard sorts are fine here

use crate::rig::Rig;
use ludwig_book::model::Body;
use ludwig_ops::table;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Control, Entry, Kind, Plug};
use ludwig_sketchbook::tool::{Freehand, Tool};

fn turn(r: &Rig) -> (&'static str, &'static str, Vec<&'static str>) {
    let c = r.pad.chrome();
    (c.tool, c.current, c.desk)
}

fn lines(r: &Rig) -> usize {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    sheet.live().filter(|i| matches!(i.body, Body::Line(_))).count()
}

fn vertex(r: &mut Rig, x: f64, y: f64) {
    r.click(x, y);
    r.settle();
}

#[test]
fn escape_takes_the_instrument_away_and_enter_keeps_it() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    assert_eq!(turn(&r), ("pencil", "rule", vec!["rule"]));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(turn(&r), ("pencil", "pencil", vec!["rule"]), "Enter: the rule stays, the pencil has the turn");
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(turn(&r), ("pencil", "rule", vec!["rule"]), "Enter at rest: the rule again, not a second one");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r), ("pencil", "pencil", vec![]), "Escape: the rule goes");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r), ("select", "select", vec![]), "then the pencil is put down");
}

fn pressed(r: &Rig) -> Vec<&'static str> {
    r.pad.chrome().groups.iter().filter(|g| g.on).map(|g| g.last).collect()
}

#[test]
fn a_tool_put_down_rests_in_select_and_the_rail_shows_no_values() {
    let mut r = Rig::new();
    assert_eq!((pressed(&r), r.pad.chrome().controls.len()), (vec!["pencil"], 4));
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    assert_eq!(turn(&r).0, "select", "the pressed key tapped again puts the pencil down");
    let c = r.pad.chrome();
    assert!(pressed(&r) == ["select"] && c.controls.is_empty(), "only Select's key pressed, no value keys");
    assert_eq!(c.groups.iter().find(|g| g.last == "pencil").map(|g| g.on), Some(false));
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    assert_eq!(turn(&r).0, "pencil", "and the group's key picks it up again");

    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    vertex(&mut r, 200.0, 100.0);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    assert_eq!((turn(&r).0, lines(&r)), ("select", 1), "put down by its key, the line is kept");

    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    assert_eq!((turn(&r).0, pressed(&r)), ("select", vec!["select"]), "select picked is select pressed");
}

#[test]
fn a_selection_brings_opacity_and_colour_and_a_pick_restyles_it_as_one_edit() {
    let mut r = Rig::new();
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.drag((100.0, 200.0), (200.0, 200.0));
    r.settle();
    r.cmd(r#"{"do":"cancel"}"#);
    let red = r##"{"do":"style","colour":"#b33a2b"}"##;
    r.cmd(red);
    assert_eq!(r.items(), 2, "at rest with nothing selected, a pick changes no mark");
    r.drag((60.0, 60.0), (260.0, 260.0));
    assert_eq!(r.pad.chrome().status.selected, 2);
    use ludwig_sketchbook::tool::catalogue::Control;
    assert_eq!(r.pad.chrome().controls, [Control::Opacity, Control::Colour]);
    r.cmd(r##"{"do":"style","colour":"#2b4c8c"}"##);
    let blue = |r: &Rig| {
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        sheet.live().filter(|i| i.colour.map(|c| c.0) == Some(0x2b_4c8c)).count()
    };
    assert_eq!(blue(&r), 2);
    r.cmd(r#"{"do":"style","opacity":0.4}"#);
    let faded = |r: &Rig| {
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        sheet.live().filter(|i| i.opacity.fraction() == 0.4 && i.colour.map(|c| c.0) == Some(0x2b_4c8c)).count()
    };
    assert_eq!(faded(&r), 2, "the opacity keeps the colour");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((faded(&r), blue(&r)), (0, 2), "one undo step each");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(blue(&r), 0);
}

/// The values are those of the thing that is picked, and a change of them is its own: the pen keeps what it had, after an undo too.
#[test]
fn a_picked_thing_shows_its_own_values_and_they_change_it_alone() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"style","colour":"#b33a2b","opacity":0.3}"##);
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.cmd(r##"{"do":"style","colour":"#2b4c8c","opacity":0.5}"##);
    r.drag((100.0, 300.0), (200.0, 300.0));
    r.settle();
    r.cmd(r#"{"do":"cancel"}"#);
    let shown = |r: &Rig| {
        let pen = r.pad.chrome().style.pen;
        (pen.colour.map(|c| c.0), pen.opacity.fraction())
    };
    let (red, blue) = ((Some(0xb3_3a2b), 0.3), (Some(0x2b_4c8c), 0.5));
    let pen = r.pad.style().pen;
    assert_eq!(shown(&r), blue, "with nothing picked, the pen's");
    r.click(150.0, 100.0);
    r.settle();
    assert_eq!(shown(&r), red);
    // From one to another as many are picked, yet the page hears of it.
    r.click(150.0, 300.0);
    r.settle();
    assert_eq!(shown(&r), blue);
    r.click(150.0, 100.0);
    r.settle();
    r.cmd(r#"{"do":"style","opacity":0.8}"#);
    assert_eq!((shown(&r), r.pad.style().pen), ((red.0, 0.8), pen), "the pen keeps its own");
    // The next tenth goes from what is shown.
    r.cmd(r#"{"do":"run","id":"stronger"}"#);
    assert_eq!((shown(&r).1, r.pad.style().pen), (0.9, pen));
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((shown(&r), r.pad.style().pen), (red, pen), "an undo gives it its own look back, and it stays picked");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((shown(&r), r.pad.style().pen), (blue, pen), "let go, the pen is as it was");
    r.click(150.0, 100.0);
    r.settle();
    assert_eq!(shown(&r), red);
}

#[test]
fn escape_keeps_a_line_that_is_whole_before_it_takes_the_instrument() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    vertex(&mut r, 300.0, 100.0);
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((turn(&r), lines(&r)), (("line", "rule", vec!["rule"]), 1), "the line ends and stays");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((turn(&r), lines(&r)), (("line", "line", vec![]), 1), "then the rule goes");
}

#[test]
fn escape_drops_the_line_in_progress_before_the_instrument() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    assert_eq!(turn(&r), ("line", "rule", vec!["rule"]), "the line stays open under the rule");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((turn(&r), lines(&r)), (("line", "rule", vec!["rule"]), 0), "first the open line goes");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r), ("line", "line", vec![]), "then the rule");
}

#[test]
fn a_new_tool_keeps_the_line_in_progress_and_the_instrument() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    vertex(&mut r, 200.0, 100.0);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    assert_eq!((turn(&r), lines(&r)), (("pen", "pen", vec!["rule"]), 1));
}

#[test]
fn a_double_tap_on_an_instrument_takes_it_away() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    r.drag((400.0, 300.0), (420.0, 300.0));
    r.click(420.0, 300.0);
    assert_eq!(turn(&r).2, vec!["rule"], "a drag then a tap is no double tap");
    r.settle();
    r.click(420.0, 300.0);
    r.click(420.0, 300.0);
    assert_eq!(turn(&r), ("pencil", "pencil", vec![]));
}

#[test]
fn run_starts_a_command_by_its_id() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"run","id":"pen"}"#);
    assert_eq!(turn(&r).0, "pen");
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.cmd(r#"{"do":"run","id":"ink"}"#);
    r.cmd(r#"{"do":"run","id":"eraser"}"#);
    assert_eq!(turn(&r).0, "circle_eraser", "a command with variants runs as the one last picked");
    r.cmd(r#"{"do":"run","id":"zoom_in"}"#);
    assert!(r.pad.chrome().zoom > 1.0);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert!((r.pad.chrome().zoom - 1.0).abs() < 1e-9);
    let refused = r.pad.command(ludwig_book::json::from_str(r#"{"do":"run","id":"save"}"#).unwrap());
    assert!(refused.is_err(), "the page saves");
    let unknown = r.pad.command(ludwig_book::json::from_str(r#"{"do":"run","id":"extrude"}"#).unwrap());
    assert!(unknown.is_err(), "not the pad's");
}

/// What the pad runs follows from what it binds. A row of its own that it doesn't bind stands here; binding one, or
/// losing one, fails until this list says so.
#[test]
fn the_pad_binds_its_rows_but_these() {
    let hosted: Vec<_> = ludwig_sketchbook::pad::hosted(&Catalogue::pad()).map(|c| c.id).collect();
    let rows = table::shared::ROWS.iter().chain(table::pad::ROWS).map(|c| c.id);
    let waiting: Vec<_> = rows.filter(|id| !hosted.contains(id)).collect();
    assert_eq!(waiting, ["import", "print", "ask", "watercolour", "tape"]);
}

fn freehand() -> Box<dyn Tool> {
    Box::new(Freehand::new())
}

static HOST: [Entry; 1] = [Entry {
    id: "line",
    cmd: &table::shared::LINE,
    name: "Line",
    kind: Kind::Plug(Plug { id: "host_line", make: freehand, controls: &[Control::Size], makes: None, call: None }),
    medium: None,
}];

/// A host's entry takes the pad's place: the rail offers it, the session puts its tool in hand, and what the tool
/// keeps is committed like any other.
#[test]
fn a_host_plugs_its_own_tool() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    let chrome = r.pad.chrome();
    assert_eq!(chrome.current, "line", "a hosted pad starts in Design with the host's line");
    assert_eq!(chrome.controls, &[Control::Size]);
    r.drag((100.0, 100.0), (300.0, 160.0));
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).expect("the active sheet");
    let kept = sheet.live().last().expect("the plugged tool kept its stroke");
    assert!(matches!(kept.body, Body::Stroke(_)));
}

#[test]
fn the_chrome_sends_the_keys_of_what_the_pad_hosts() {
    let keys = Rig::new().pad.chrome().keys;
    let of = |chord: &str| keys.iter().find(|k| k.chord == chord).map(|k| (k.id, k.canvas));
    assert_eq!(of("primary+z"), Some(("undo", false)));
    assert_eq!(of("primary+shift+z"), Some(("redo", false)));
    assert_eq!(of("tab"), Some(("cycle", true)));
    assert_eq!(of("f"), Some(("full_screen", true)));
    assert_eq!(of("shift+f"), Some(("present", true)));
    assert_eq!(of("primary+0"), Some(("zoom_fit", false)));
    assert!(keys.iter().all(|k| k.chord != "enter" && k.chord != "escape"));
}
