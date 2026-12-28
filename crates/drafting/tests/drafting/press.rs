//! Screen print by hand and by call (A5): the squeegee across a shape, a tone along the pull, a tap, a line drawn round.

use crate::paper::drag;
use crate::pieces::{call, rig};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::hatch::area;
use ludwig_book::model::{Body, Fill, Hatch, Item};
use ludwig_book::pen::Colour;
use ludwig_book::screen::Pulled;

fn prints(r: &Rig) -> Vec<(Item, Hatch, Pulled)> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let of = |i: &Item| match &i.body {
        Body::Hatch(h) => match h.fill {
            Fill::Screen(pulled) => Some((i.clone(), h.clone(), pulled)),
            _ => None,
        },
        _ => None,
    };
    sheet.live().filter_map(of).collect()
}

#[test]
fn a_pull_prints_the_shape_and_in_dots_its_tone_runs_along_the_pull() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"screen_print"}"#);
    drag(&mut r, &[p(10.0, 25.0), p(70.0, 25.0)]);
    let all = prints(&r);
    assert_eq!((all.len(), all[0].2.tone), (1, None), "an even film");
    assert!((area(&all[0].1) - 4_000.0).abs() < 1e-6, "all of the shape, however far the pull went");

    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    drag(&mut r, &[p(10.0, 25.0), p(70.0, 25.0)]);
    let [from, to] = prints(&r)[1].2.tone.expect("in dots");
    assert!(from.distance(p(10.0, 25.0)) < 0.5 && to.distance(p(70.0, 25.0)) < 0.5, "{from:?} {to:?}");
}

#[test]
fn a_tap_prints_too_and_a_line_round_is_a_stencil() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"screen_print"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(p(40.0, 25.0));
    let all = prints(&r);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].2.tone, Some([p(0.0, 50.0), p(0.0, 0.0)]), "from the head to the foot");
    drag(&mut r, &[p(-60.0, 0.0), p(-20.0, 0.0), p(-20.0, 40.0), p(-60.0, 40.0), p(-60.0, 1.0)]);
    let drawn = area(&prints(&r)[1].1);
    assert!((1_400.0..1_650.0).contains(&drawn), "{drawn}");
    // Nothing closed under a tap says what to do instead.
    r.pick(p(-90.0, -60.0));
    assert_eq!(prints(&r).len(), 2);
    assert!(r.pad.chrome().notice.unwrap().text.starts_with("pull across a closed shape"));
}

/// Comments P6 and P7: a pull had to start inside the shape, and a straight one on bare paper left a sliver.
#[test]
fn a_pull_may_start_beside_the_shape_and_on_bare_paper_leaves_nothing() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"screen_print"}"#);
    drag(&mut r, &[p(-40.0, 25.0), p(-20.0, 25.5), p(20.0, 25.0), p(60.0, 25.0)]);
    assert_eq!(prints(&r).len(), 1);
    assert!((area(&prints(&r)[0].1) - 4_000.0).abs() < 1e-6);
    // Quick, with no point of it in the shape.
    drag(&mut r, &[p(-40.0, 25.0), p(110.0, 25.0)]);
    assert_eq!(prints(&r).len(), 2);
    drag(&mut r, &[p(-60.0, -60.0), p(-20.0, -59.5), p(20.0, -60.0), p(60.0, -60.0)]);
    assert_eq!(prints(&r).len(), 2, "nothing there to print");
    assert!(r.pad.chrome().notice.unwrap().text.starts_with("pull across a closed shape"));

    r.cmd(r#"{"do":"pick","tool":"cut_paper"}"#);
    let before = r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().count();
    drag(&mut r, &[p(-60.0, -60.0), p(-20.0, -59.5), p(20.0, -60.0), p(60.0, -60.0)]);
    assert_eq!(r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().count(), before, "no sliver of paper either");
}

#[test]
fn a_call_prints_a_stencil_in_its_ink() {
    let mut r = rig();
    let corners = r#""refs":[[0,0],[60,0],[60,40]]"#;
    call(&mut r, "screen_print", &format!(r##"{{{corners},"colour":"#2f62ab","tone":[[0,0],[60,0]]}}"##)).unwrap();
    let all = prints(&r);
    assert_eq!((area(&all[0].1), all[0].2.tone), (1_200.0, Some([p(0.0, 0.0), p(60.0, 0.0)])));
    assert_eq!(r.pad.book().pen(&all[0].0).colour, Some(Colour(0x2f_62ab)));
    let why = call(&mut r, "screen_print", &format!(r#"{{{corners},"tone":[[0,0],[0,0]]}}"#)).unwrap_err();
    assert!(why.contains("a tone runs from one point to another"), "{why}");
    let why = call(&mut r, "screen_print", r#"{"at":[-80,-80]}"#).unwrap_err();
    assert!(why.contains("no closed shape"), "{why}");
}
