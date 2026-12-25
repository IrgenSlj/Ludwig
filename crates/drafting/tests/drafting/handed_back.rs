//! A click that ends one command is that command's alone: the tool that comes back begins with the next press.

use crate::rig::Rig;
use crate::rig::line::{ludwig, talk, typed};
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A tool in hand, and Move run over it with one thing picked and its base point given.
fn rig(tool: &str) -> Rig {
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    r.cmd(r#"{"do":"run","id":"move"}"#);
    r.pick(p(150.0, 0.0));
    r.cmd(r#"{"do":"finish"}"#);
    r.pick(p(150.0, 0.0));
    assert_eq!(r.pad.chrome().tool, "move");
    r
}

/// Tools that draw, which stay in hand under a command that runs.
const TOOLS: [&str; 5] = ["line", "rectangle", "circle", "grid", "dimension"];

/// The tool is back, has drawn and changed nothing, and waits for its first pick.
fn waits(r: &Rig, tool: &str, steps: u64) {
    assert_eq!(r.pad.chrome().tool, tool);
    let mut fresh = ludwig(Mode::Design);
    fresh.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    assert_eq!(talk(r).wants, talk(&fresh).wants, "{tool}");
    assert_eq!(r.pad.revision(), steps + 1, "{tool}: Move alone is a step");
}

#[test]
fn the_click_that_ends_move_is_no_pick_of_the_tool_that_comes_back() {
    for tool in TOOLS {
        let mut r = rig(tool);
        let steps = r.pad.revision();
        r.pick(p(170.0, 40.0));
        waits(&r, tool, steps);
    }
}

#[test]
fn nor_does_a_place_that_is_typed() {
    for tool in TOOLS {
        let mut r = rig(tool);
        let steps = r.pad.revision();
        typed(&mut r, "170,40");
        waits(&r, tool, steps);
    }
}
