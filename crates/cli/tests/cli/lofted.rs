//! Loft, Panel and a Sweep that climbs (1.5), by hand and by call: each volume by its formula. A ramp of three turns is cut by
//! a plan, a glazed roof has flat panes, and corners off one plane are told, with how far.

use crate::bench::{act, call, click, pad};
use crate::simple::{built, close, last, parts};
use ludwig_book::json;
use ludwig_book::loft::{Loft, Top};
use ludwig_book::model::{Body, How};
use ludwig_engine::solids::Solids;
use ludwig_geometry::kernel::SectionPlane;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Pad, Request};

/// Calls a row and gives the id of the newest item of the figure.
pub fn drawn(pad: &mut Pad, row: &str, args: &str) -> String {
    call(pad, row, args);
    pad.book().sheet(pad.active_sheet()).unwrap().live().last().unwrap().meta.id.clone()
}

pub fn refused(pad: &mut Pad, row: &str, args: &str) -> String {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    pad.propose(ask).map(|_| ()).unwrap_err().to_string()
}

fn notice(pad: &Pad) -> String {
    pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn volume(pad: &Pad) -> f64 {
    built(pad.book()).iter().map(|s| s.volume).sum()
}

fn picks(pad: &mut Pad, tool: &str, text: &str, at: &[(f64, f64)]) {
    act(pad, &format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    if !text.is_empty() {
        act(pad, &format!(r#"{{"do":"text","text":"{text}"}}"#));
    }
    for (x, y) in at {
        click(pad, Point2::new(*x, *y));
    }
}

/// A foot of 4000 by 2000 and in it a top of 2000 by 1000, its middle over that of the foot.
fn two() -> (Pad, [String; 2]) {
    let mut pad = pad(true);
    let foot = drawn(&mut pad, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#);
    let top = drawn(&mut pad, "rectangle", r#"{"corners":[[1000,500],[3000,1500]]}"#);
    (pad, [foot, top])
}

const FRUSTUM: f64 = 3000.0 / 3.0 * (8.0e6 + 2.0e6 + 4.0e6);
const PYRAMID: f64 = 8.0e6 * 3000.0 / 3.0;
/// Of sides that lean in by 45 degrees up to 500 mm.
const LEANING: f64 = 500.0 / 6.0 * (8.0e6 + 3000.0 * 1000.0 + 4.0 * 3500.0 * 1500.0);

/// The same, but for the rounding of a click.
fn alike(a: &How, b: &How) -> bool {
    match (a, b) {
        (How::Loft(Loft { top: Top::Point(p), height: a }), How::Loft(Loft { top: Top::Point(q), height: b })) => {
            a == b && p.distance(*q) < 1e-9
        }
        _ => a == b,
    }
}

#[test]
fn a_loft_goes_to_an_outline_a_point_or_leaning_by_hand_and_by_call() {
    for (args, tab, text, at, holds) in [
        (r#""height":3000,"item":"TOP""#, 0, "3000", vec![(0.0, 1000.0), (1000.0, 1000.0)], FRUSTUM),
        (r#""height":3000,"at":[2000,1000]"#, 1, "3000", vec![(0.0, 1000.0), (2000.0, 1000.0)], PYRAMID),
        (r#""height":500,"lean":45,"holes":[]"#, 2, "[500,45]", vec![(0.0, 1000.0)], LEANING),
    ] {
        let (mut called, [foot, top]) = two();
        call(&mut called, "loft", &format!(r#"{{"outline":"{foot}",{}}}"#, args.replace("TOP", &top)));
        close(volume(&called), holds);
        let (mut by_hand, [_, top]) = two();
        if tab == 2 {
            // What lies in an outline is a hole of a solid that has the same outline all the way up.
            call(&mut by_hand, "delete", &format!(r#"{{"items":["{top}"]}}"#));
        }
        act(&mut by_hand, r#"{"do":"pick","tool":"loft"}"#);
        (0..tab).for_each(|_| act(&mut by_hand, r#"{"do":"cycle"}"#));
        act(&mut by_hand, &format!(r#"{{"do":"text","text":"{text}"}}"#));
        at.iter().for_each(|(x, y)| click(&mut by_hand, Point2::new(*x, *y)));
        assert_eq!(parts(&by_hand).len(), 1, "{args}: {}", notice(&by_hand));
        close(volume(&by_hand), holds);
        assert!(alike(&parts(&by_hand)[0].def.how, &parts(&called)[0].def.how));
        act(&mut by_hand, r#"{"do":"undo"}"#);
        assert!(parts(&by_hand).is_empty());
    }
}

#[test]
fn the_height_is_typed_or_pulled_once_both_ends_are_picked() {
    let (mut pad, _) = two();
    picks(&mut pad, "loft", "", &[(0.0, 1000.0), (1000.0, 1000.0)]);
    assert!(parts(&pad).is_empty(), "how high is still to say");
    assert!(!pad.space().unwrap().edges.is_empty());
    click(&mut pad, Point2::new(4000.0, 1000.0));
    close(volume(&pad), FRUSTUM);
}

#[test]
fn a_loft_that_is_there_is_changed() {
    let (mut pad, [foot, top]) = two();
    call(&mut pad, "loft", &format!(r#"{{"outline":"{foot}","height":3000,"item":"{top}"}}"#));
    let id = last(&pad).0;
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","height":6000}}"#));
    close(volume(&pad), 2.0 * FRUSTUM);
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","at":[2000,1000]}}"#));
    close(volume(&pad), 2.0 * PYRAMID);
    let said = refused(&mut pad, "extrude", &format!(r#"{{"part":"{id}","depth":5}}"#));
    assert!(said.contains("`loft` changes it"), "{said}");
    // Once it leans it has the holes that one made anew has.
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","height":500,"lean":5}}"#));
    let (mut anew, [foot, _]) = two();
    call(&mut anew, "loft", &format!(r#"{{"outline":"{foot}","height":500,"lean":5}}"#));
    assert_eq!(parts(&pad)[0].def.holes.len(), 1);
    close(volume(&pad), volume(&anew));
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","height":6000,"at":[2000,1000]}}"#));
    // It goes along with its outline, point and all.
    call(&mut pad, "move", &format!(r#"{{"items":["{foot}"],"base":[0,0],"target":[10000,0]}}"#));
    close(volume(&pad), 2.0 * PYRAMID);
    let How::Loft(loft) = &parts(&pad)[0].def.how else { panic!("a loft") };
    assert_eq!(loft.top, Top::Point(Point2::new(12000.0, 1000.0)));
}

#[test]
fn another_outline_is_matched_anew_with_the_path_it_goes_up_to() {
    let (mut pad, [foot, top]) = two();
    // The same foot from another corner and the other way round, and one with a corner less.
    let other = drawn(&mut pad, "polyline", r#"{"refs":[[4000,2000],[4000,0],[0,0],[0,2000]],"closed":true}"#);
    let three = drawn(&mut pad, "polyline", r#"{"refs":[[0,0],[4000,0],[0,2000]],"closed":true}"#);
    call(&mut pad, "loft", &format!(r#"{{"outline":"{foot}","height":3000,"item":"{top}"}}"#));
    let id = last(&pad).0;
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","outline":"{other}"}}"#));
    close(volume(&pad), FRUSTUM);
    // Three corners under four: each side goes up to the side or the corner that looks its way. How wide it is halfway up is by the
    // mixed area of the two, 4.0e6.
    call(&mut pad, "loft", &format!(r#"{{"part":"{id}","outline":"{three}"}}"#));
    close(volume(&pad), 3000.0 / 3.0 * (4.0e6 + 4.0e6 + 2.0e6));
}

#[test]
fn a_loft_that_cannot_be_says_why_before_it_is_made() {
    let (mut pad, [foot, top]) = two();
    let bent =
        drawn(&mut pad, "polyline", r#"{"refs":[[100,100],[500,100],[300,200],[300,400],[200,300]],"closed":true}"#);
    let round = drawn(&mut pad, "circle", r#"{"center":[2000,1000],"radius":200}"#);
    let aslant =
        drawn(&mut pad, "polyline", r#"{"refs":[[2000,600],[2400,1000],[2000,1400],[1600,1000]],"closed":true}"#);
    for (args, why) in [
        (format!(r#""item":"{bent}""#), "inward or a straight one"),
        (format!(r#""item":"{round}""#), "of lines alone"),
        (format!(r#""item":"{aslant}""#), "twisted"),
        (format!(r#""item":"{top}","shift":1"#), "twisted"),
        // Each side beside the one across from it, but the other way.
        (format!(r#""item":"{top}","shift":2"#), "twisted"),
        // A round hole can't lean; without one the short sides run out at 1000.
        (format!(r#""lean":5,"holes":["{round}"]"#), "of lines alone"),
        (r#""lean":45,"holes":[]"#.into(), "used up before the top"),
        (format!(r#""item":"{top}","at":[0,0]"#), "one of `item`, `at` and `lean`"),
        (r#""lean":0"#.into(), "not by zero"),
        (String::from(r#""name":"Roof""#), "one of `item`, `at` and `lean`"),
    ] {
        let said = refused(&mut pad, "loft", &format!(r#"{{"outline":"{foot}","height":3000,{args}}}"#));
        assert!(said.contains(why), "{args}: {said}");
    }
    let said = refused(&mut pad, "loft", &format!(r#"{{"outline":"{foot}","item":"{top}"}}"#));
    assert!(said.contains("`height`"), "{said}");
}

/// Three turns round from 5 m out to 2 m, and a slab of 800 by 200 beside it.
fn ramp(climb: &str) -> Pad {
    let mut pad = pad(true);
    let way = drawn(&mut pad, "spiral", r#"{"center":[0,0],"from":[5000,0],"radius":2000,"turns":3}"#);
    let slab = drawn(&mut pad, "rectangle", r#"{"corners":[[7000,0],[7800,200]]}"#);
    call(&mut pad, "sweep", &format!(r#"{{"outline":"{slab}","item":"{way}"{climb}}}"#));
    pad
}

#[test]
fn a_ramp_of_three_turns_is_cut_by_a_plan() {
    let mut pad = ramp(r#","climb":9000"#);
    let sheet = pad.book().sheet(pad.active_sheet()).unwrap();
    let long: f64 = sheet
        .live()
        .filter_map(|i| if let Body::Path(p) = &i.body { Some(p) } else { None })
        .filter(|p| !p.path.closed())
        .flat_map(|p| p.path.curves())
        .map(|c| c.length())
        .sum();
    close(volume(&pad), 800.0 * 200.0 * long);
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(pad.book());
    for level in [1000.0, 4500.0, 8000.0] {
        let cut = solids.section(&SectionPlane { origin: [0.0, 0.0, level], normal: [0.0, 0.0, 1.0] }).unwrap();
        assert!(cut.exact && cut.loops.len() == 1 && cut.loops[0].closed, "one piece of one turn");
        let points: Vec<[f64; 3]> = cut.loops[0].edges.iter().flat_map(|e| e.points.clone()).collect();
        let next = points.iter().cycle().skip(1);
        let cut = 0.5 * points.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>().abs();
        // It is as long as the way on which the ramp climbs its own thickness.
        let holds = 800.0 * 200.0 * long / 9000.0;
        assert!((cut - holds).abs() < 1e-3 * holds, "{cut} for {holds} at {level}");
    }
    call(&mut pad, "floor_plan", r#"{"level":4500,"name":"Half way"}"#);
    let plan = pad.book().sheets.iter().rfind(|s| s.head.name == "Half way").unwrap();
    assert!(
        plan.live().any(|i| matches!(&i.body, Body::Path(p) if p.path.closed())),
        "what is cut is drawn as an area"
    );
    // It has another climb by the same command, and one that goes down.
    let id = last(&pad).0;
    call(&mut pad, "sweep", &format!(r#"{{"part":"{id}","climb":-4500}}"#));
    close(volume(&pad), 800.0 * 200.0 * long);
    assert!((built(pad.book())[0].room.unwrap()[2] + 4500.0).abs() < 1e-6);
}

#[test]
fn a_sweep_climbs_by_hand_and_says_where_it_cannot() {
    let mut pad = pad(true);
    drawn(&mut pad, "line", r#"{"refs":[[0,0],[0,1000]]}"#);
    drawn(&mut pad, "rectangle", r#"{"corners":[[500,0],[600,50]]}"#);
    picks(&mut pad, "sweep", "[0,300]", &[(500.0, 25.0), (0.0, 500.0)]);
    close(volume(&pad), 100.0 * 50.0 * 1000.0);
    assert!((built(pad.book())[0].room.unwrap()[5] - 350.0).abs() < 1e-9);
    let ring = drawn(&mut pad, "rectangle", r#"{"corners":[[1000,0],[2000,1000]]}"#);
    let bent = drawn(&mut pad, "polyline", r#"{"refs":[[3000,0],[3500,0],[3500,500]]}"#);
    let outline = parts(&pad)[0].def.outline.0.clone();
    for (way, why) in [(ring, "it cannot climb"), (bent, "round them first")] {
        let said = refused(&mut pad, "sweep", &format!(r#"{{"outline":"{outline}","item":"{way}","climb":300}}"#));
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn a_glazed_roof_is_of_flat_panes() {
    // Over 6 m by 4 m, its ridge 2 m long and 1.5 m up: two sides of four corners, and two of three.
    let mut pad = pad(true);
    let sheets = pad.book().sheets.len();
    for corners in [
        "[0,0,0],[6000,0,0],[4000,2000,1500],[2000,2000,1500]",
        "[6000,0,0],[6000,4000,0],[4000,2000,1500]",
        "[6000,4000,0],[0,4000,0],[2000,2000,1500],[4000,2000,1500]",
        "[0,4000,0],[0,0,0],[2000,2000,1500]",
    ] {
        call(&mut pad, "panel", &format!(r#"{{"xyz":[{corners}],"thick":24}}"#));
    }
    let slope = 0.5 * (6000.0 + 2000.0) * 2500.0;
    let holds = [slope, 0.5 * 4000.0 * 2500.0, slope, 0.5 * 4000.0 * 2500.0];
    let panes = built(pad.book());
    for (pane, area) in panes.iter().zip(holds) {
        close(pane.volume, 24.0 * area);
        let room = pane.room.unwrap();
        // Thick outwards, and so up: its under side is on the corners.
        assert!(room[2].abs() < 1e-9 && room[5] > 1500.0 + 10.0, "{room:?}");
    }
    assert_eq!(panes.len(), 4);
    assert_eq!(parts(&pad)[3].def.name, "Panel 4");
    // One sheet holds all their outlines, and no list shows it.
    let hidden = pad.book().sheets.iter().filter(|s| ludwig_book::placed::is_outlines(s)).count();
    assert_eq!((pad.book().sheets.len(), hidden), (sheets + 1, 1));
    // A pane is a usual solid: another thickness is another depth of it.
    let id = last(&pad).0;
    call(&mut pad, "extrude", &format!(r#"{{"part":"{id}","depth":12}}"#));
    close(built(pad.book())[3].volume, 12.0 * holds[3]);
}

#[test]
fn corners_off_one_plane_are_told_with_how_far() {
    let mut pad = pad(true);
    for (corners, why) in [
        ("[0,0,0],[1000,0,0],[1000,1000,50],[0,1000,0]", "mm off it"),
        ("[0,0,0],[1000,0,0],[2000,0,0]", "not on one line"),
        ("[0,0,0],[1000,0,0],[100,1000,0],[900,1200,0]", "crosses or touches itself"),
    ] {
        let said = refused(&mut pad, "panel", &format!(r#"{{"xyz":[{corners}],"thick":24}}"#));
        assert!(said.contains(why), "{said}");
    }
    // One corner of a square lifted by 50: the plane between leaves each 12.49 off, square to it.
    let said = refused(&mut pad, "panel", r#"{"xyz":[[0,0,0],[1000,0,0],[1000,1000,50],[0,1000,0]],"thick":24}"#);
    assert!(said.contains("is 12.49 mm off it"), "{said}");
    assert!(refused(&mut pad, "panel", r#"{"xyz":[[0,0,0],[1,0,0],[0,1,0]]}"#).contains("how thick"));
    assert!(parts(&pad).is_empty());
}
