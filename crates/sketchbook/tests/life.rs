//! The commands' lifecycle through the pad (`docs/COMMANDS.md`): Escape drops what is in progress, then takes the
//! instrument whose turn it is away, then puts the tool down; Enter keeps what is in progress, then hands the turn
//! back to the tool, or repeats the last instrument; a new tool keeps what is in progress; a double tap on an
//! instrument takes it away; the pressed key tapped again puts its tool down. Put down, the pad rests in select.

mod rig;

use ludwig_ops::{Host, table};
use ludwig_sketchbook::model::Body;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Control, Entry, Group, Kind, Plug};
use ludwig_sketchbook::tool::{Freehand, Tool};
use rig::Rig;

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
    assert!(pressed(&r).is_empty() && c.controls.is_empty(), "no key pressed, no value keys");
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
    let refused = r.pad.command(ludwig_sketchbook::json::from_str(r#"{"do":"run","id":"save"}"#).unwrap());
    assert!(refused.is_err(), "the page saves");
    let unknown = r.pad.command(ludwig_sketchbook::json::from_str(r#"{"do":"run","id":"extrude"}"#).unwrap());
    assert!(unknown.is_err(), "not the pad's");
}

#[test]
fn the_pad_hosts_what_the_table_says_it_built() {
    let mut hosted: Vec<_> = ludwig_sketchbook::pad::hosted(&Catalogue::pad()).map(|c| c.id).collect();
    let mut built: Vec<_> = table::all().filter(|c| c.hosts.pad == Host::Built).map(|c| c.id).collect();
    hosted.sort_unstable();
    built.sort_unstable();
    assert_eq!(hosted, built);
}

fn freehand() -> Box<dyn Tool> {
    Box::new(Freehand::new())
}

static HOST: [Entry; 1] = [Entry {
    id: "line",
    cmd: &table::shared::LINE,
    group: Group::Sketch,
    name: "Line",
    kind: Kind::Plug(Plug { id: "host_line", make: freehand, controls: &[Control::Size], call: None }),
    medium: None,
}];

/// A host's entry takes the pad's place: the rail offers it, the session puts its tool in hand, and what the tool
/// keeps is committed like any other.
#[test]
fn a_host_plugs_its_own_tool() {
    let mut r = Rig::with(Catalogue::with(&HOST));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let chrome = r.pad.chrome();
    assert_eq!(chrome.current, "line");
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
    assert_eq!(of("primary+0"), Some(("zoom_fit", false)));
    assert!(keys.iter().all(|k| k.chord != "enter" && k.chord != "escape"));
}

#[test]
fn the_value_keys_sit_under_the_running_tool_and_under_the_last_key_at_rest() {
    let mut r = Rig::new();
    let under = |r: &Rig| r.pad.chrome().values_under.map(|g| ludwig_sketchbook::json::to_string(&g));
    assert_eq!(under(&r).as_deref(), Some(r#""draw""#), "the pencil runs: under the draw key");
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    assert_eq!(under(&r).as_deref(), Some(r#""hatch""#));
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(turn(&r).0, "select");
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.drag((100.0, 200.0), (200.0, 200.0));
    r.cmd(r#"{"do":"cancel"}"#);
    r.drag((60.0, 60.0), (260.0, 260.0));
    assert!(r.pad.chrome().status.selected > 0);
    assert_eq!(under(&r), None, "at rest a selection's keys sit under the last key");
}
