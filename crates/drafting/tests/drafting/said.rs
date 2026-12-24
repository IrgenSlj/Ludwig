//! What a tool says once it has done what the drawing in hand does not show (G5): a view made on a sheet of its own, a line
//! parted where nothing is seen, an edge drawn over the lines that make it.

use crate::rig::Rig;
use crate::rig::line::ludwig_with;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    for (row, args) in
        [("rectangle", r#"{"corners":[[200,-200],[320,-60]]}"#), ("line", r#"{"refs":[[200,-230],[320,-230]]}"#)]
    {
        let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap();
        let (base, id) = (made.base, made.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    }
    r
}

/// What is said after these picks with a tool, Tab pressed first as many times as `turns`.
fn said(tool: &str, turns: usize, picks: &[[f64; 2]]) -> String {
    let mut r = rig();
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    done(r, tool, turns, picks)
}

fn done(mut r: Rig, tool: &str, turns: usize, picks: &[[f64; 2]]) -> String {
    for _ in 0..turns {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    let before = r.pad.revision();
    for [x, y] in picks {
        r.pick(Point2::new(*x, *y));
    }
    assert!(r.pad.revision() > before, "{tool} did nothing");
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

#[test]
fn what_the_drawing_does_not_show_is_said() {
    let edge = [260.0, -200.0];
    let house = ludwig_with(Mode::Design, "section");
    let words = done(house, "section", 0, &[[110.0, 1380.0], [110.0, 200.0], [50.0, 800.0]]);
    assert_eq!(words, "Section 1 is made: it is in the list of sheets");
    assert_eq!(said("break", 0, &[[220.0, -230.0], [260.0, -230.0]]), "Two lines now, which meet at that point");
    assert_eq!(said("break", 1, &[edge, [230.0, -200.0], [290.0, -200.0]]), "A piece is taken out");
    assert_eq!(said("equal_parts", 0, &[edge]), "2 even parts now, with a corner where they meet");
    assert_eq!(said("boundary", 0, &[[260.0, -130.0]]), "Its edge is drawn over the lines, as one shape");
    assert_eq!(said("laser", 0, &[edge]), "It is to be cut through");
}

#[test]
fn what_is_plain_to_see_is_not_said() {
    assert_eq!(said("circle", 0, &[[240.0, -130.0], [260.0, -130.0]]), "");
}
