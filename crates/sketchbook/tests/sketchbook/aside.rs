//! A quick right click where the hand's media are (B25, V149): as on an exact drawing it keeps what is in progress and puts the
//! tool down, and at rest starts the last one again, with the colour and width it had.

use crate::rig::Rig;

fn hand(r: &Rig) -> &'static str {
    r.pad.chrome().tool
}

fn right(r: &mut Rig) {
    r.secondary(500.0, 400.0);
    r.settle();
}

#[test]
fn it_puts_the_tool_down_and_the_next_starts_it_again() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.settle();
    for tool in ["select", "brush", "select"] {
        right(&mut r);
        assert_eq!((hand(&r), r.pad.chrome().values_at), (tool, None));
    }
    assert_eq!(r.items(), 1, "the clicks draw nothing");
}

#[test]
fn it_keeps_the_line_in_progress() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.click(100.0, 100.0);
    r.settle();
    r.click(200.0, 100.0);
    r.settle();
    right(&mut r);
    assert_eq!((r.items(), hand(&r)), (1, "select"));
}

#[test]
fn the_tool_comes_back_with_the_colour_and_width_it_had() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"style","colour":"#2050c0","opacity":0.5,"size":"bold"}"##);
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.settle();
    let had = r.pad.style().pen;
    right(&mut r);
    r.click(150.0, 100.0);
    r.settle();
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.cmd(r##"{"do":"style","colour":"#c02020"}"##);
    r.cmd(r#"{"do":"style","opacity":1}"#);
    assert_eq!(r.pad.style().pen, had);
    right(&mut r);
    assert_eq!((hand(&r), r.pad.style().pen), ("pencil", had), "what the selection was given stays with the selection");
}

#[test]
fn a_colour_set_with_nothing_selected_is_the_next_tools() {
    let mut r = Rig::new();
    right(&mut r);
    r.cmd(r##"{"do":"style","colour":"#2050c0"}"##);
    let set = r.pad.style().pen.colour;
    assert!(set.is_some());
    right(&mut r);
    assert_eq!((hand(&r), r.pad.style().pen.colour), ("pencil", set));
}
