//! Picks through a placed view (L3): a pick in the 1:50 or the 1:10 view names the figure's own curve, so a dimension
//! and Move edge give the same, to the bit, whichever view is picked in and as the call does.

use crate::rig::framed::{commit, framed, sid};
use crate::rig::{Rig, on, path};
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::model::{Body, Dimension, Item, ItemId, Path, Place, View};
use ludwig_book::paint::Geom;
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_plane::snap::On;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

/// Where the views put the frame: far at 1:50, near at 1:10.
const FAR: Vec2 = Vec2 { x: -95.0, y: -60.0 };
const NEAR: Vec2 = Vec2 { x: -40.0, y: -72.0 };

/// The flat frame with a round hole, at 1:50 and at 1:10 on one page.
pub fn rig() -> Rig {
    let mut r = framed();
    let hole = PlanePath::new(p(800.0, 1000.0), &[half(p(400.0, 1000.0)), half(p(800.0, 1000.0))], TOL).unwrap();
    let pen = r.pad.style().pen;
    let page = r.pad.active_sheet().clone();
    let mut edits = vec![Edit::Add {
        sheet: sid("frame"),
        id: iid("hole"),
        pen,
        layer: None,
        body: Body::Path(Path::new(hole, 1.0)),
    }];
    for (id, scale, at) in [("far", 50.0, FAR), ("near", 10.0, NEAR)] {
        let body = Body::View(View::whole(sid("frame"), scale));
        edits.push(Edit::Add { sheet: page.clone(), id: iid(id), pen, layer: None, body });
        edits.push(Edit::Place { sheet: page.clone(), id: iid(id), place: Place::translate(at) });
    }
    commit(&mut r, edits);
    r
}

fn half(to: Point2) -> Span {
    Span::Arc { center: p(600.0, 1000.0), to, ccw: true }
}

/// A point of the figure where a view shows it.
pub fn far(x: f64, y: f64) -> Point2 {
    p(x / 50.0, y / 50.0) + FAR
}

fn near(x: f64, y: f64) -> Point2 {
    p(x / 10.0, y / 10.0) + NEAR
}

pub fn call(r: &mut Rig, row: &str, data: &str) -> Result<(), String> {
    let proposal = r.pad.call(row, &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn dimensions(r: &Rig) -> Vec<Dimension> {
    let of = |i: &Item| if let Body::Dimension(d) = &i.body { Some(d.clone()) } else { None };
    r.sheet().live().filter_map(of).collect()
}

fn opening(r: &Rig) -> PlanePath {
    path(r.pad.book().sheet(&sid("frame")).unwrap().item(&iid("opening")).unwrap()).clone()
}

pub fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// The opening's width by hand, picked in a view, its line under the view.
fn width(r: &mut Rig, at: fn(f64, f64) -> Point2) {
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(at(110.0, 200.0));
    r.pick(at(1090.0, 200.0));
    r.pick(at(600.0, 0.0) - Vec2::new(0.0, 5.0));
}

#[test]
fn a_pick_in_either_view_names_the_same_jamb() {
    let mut r = rig();
    width(&mut r, far);
    width(&mut r, near);
    let [a, b] = &dimensions(&r)[..] else { panic!("two dimensions: {}", notice(&r)) };
    assert_eq!((a.text.as_str(), b.text.as_str()), ("980", "980"));
    assert_eq!((a.through.clone(), b.through.clone()), (Some(iid("far")), Some(iid("near"))));
    assert_eq!(a.on, b.on, "the same curves of the figure, at the same places");
    assert_eq!(a.on[0], Some(On::End { curve: on("opening", 0), t: 0.0 }));
    assert_eq!((a.a, a.b), (far(110.0, 200.0), far(1090.0, 200.0)));

    // The call names what the hand picked, and lays the same.
    let mut typed = rig();
    for (view, d) in [("far", a), ("near", b)] {
        let at = d.at.unwrap();
        let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"opening"}},"t":{t}}}"#);
        let args = format!(r#"{{"view":"{view}","a":{},"b":{},"line":[{},{}],"along":0}}"#, end(0), end(1), at.x, at.y);
        call(&mut typed, "dimension", &args).unwrap();
    }
    assert_eq!(dimensions(&typed), dimensions(&r));
    // A point of the figure in its own millimetres, on no curve.
    call(&mut typed, "dimension", r#"{"view":"far","a":[0,0],"b":[0,725],"line":[-100,-50]}"#).unwrap();
    let free = dimensions(&typed).pop().unwrap();
    assert_eq!((free.text.as_str(), free.b), ("725", far(0.0, 725.0)));
    // A proposal says the figure's number before anything is kept.
    let args = json::parse(r#"{"view":"near","a":[0,0],"b":[0,1450],"line":[-50,0]}"#).unwrap();
    let proposal = typed.pad.call("dimension", &args, vec![]).unwrap();
    let texts: Vec<_> =
        proposal.made().map(|(_, body, ..)| if let Body::Dimension(d) = body { &*d.text } else { "" }).collect();
    assert_eq!(texts, ["1450"]);
}

/// One pick on a line of the figure and one on the page, on open ground or on a line drawn there: the whole line.
#[test]
fn a_line_picked_in_a_view_is_measured_whole() {
    let mut r = rig();
    let place = far(600.0, 0.0) - Vec2::new(0.0, 5.0);
    for on_a_line in [false, true] {
        if on_a_line {
            let args = format!(r#"{{"refs":[[{},{}],[{},{}]]}}"#, place.x - 30.0, place.y, place.x + 30.0, place.y);
            call(&mut r, "line", &args).unwrap();
        }
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
        r.pick(far(400.0, 200.0));
        r.pick(place);
        let d = dimensions(&r).pop().unwrap_or_else(|| panic!("a dimension: {}", notice(&r)));
        assert_eq!((d.text.as_str(), d.through.clone()), ("980", Some(iid("far"))));
        assert_eq!((d.a, d.b), (far(110.0, 200.0), far(1090.0, 200.0)));
        r.cmd(r#"{"do":"undo"}"#);
    }
}

#[test]
fn a_line_on_the_page_close_to_a_view_does_not_take_its_picks() {
    let mut r = rig();
    // One mm to the left of the opening's right jamb where the 1:10 view shows it; the picks fall half a mm to its right.
    let (foot, head) = (near(1090.0, 200.0) - Vec2::new(1.0, 0.0), near(1090.0, 1380.0) - Vec2::new(1.0, 0.0));
    let beside = Body::Path(Path::new(PlanePath::new(foot, &[Span::Line { to: head }], TOL).unwrap(), 1.0));
    let (pen, page) = (r.pad.style().pen, r.pad.active_sheet().clone());
    commit(&mut r, vec![Edit::Add { sheet: page, id: iid("beside"), pen, layer: None, body: beside }]);
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    for at in [near(1090.0, 200.0), near(110.0, 200.0), near(600.0, -50.0)] {
        r.pick(at);
    }
    assert_eq!(
        dimensions(&r).iter().map(|d| (&*d.text, d.through.clone())).collect::<Vec<_>>(),
        [("980", Some(iid("near")))]
    );
    r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
    r.cmd(r#"{"do":"text","text":"10"}"#);
    r.pick(near(1090.0, 1100.0));
    r.pick(near(1400.0, 1100.0));
    assert_eq!(opening(&r).spans().next().unwrap().to(), p(1100.0, 200.0), "{}", notice(&r));
}

#[test]
fn a_round_curve_is_measured_through_a_view() {
    let mut r = rig();
    // The hole's upper left, between its quadrants.
    let k = 200.0 * std::f64::consts::FRAC_1_SQRT_2;
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(near(600.0 - k, 1000.0 + k));
    r.pick(near(300.0, 1200.0));
    let [d] = &dimensions(&r)[..] else { panic!("one dimension: {}", notice(&r)) };
    assert!(d.text.contains("200") && d.through == Some(iid("near")), "{d:?}");
    assert_eq!(d.on[0], Some(On::Centre { curve: on("hole", 0) }));
}

#[test]
fn a_dimension_is_picked_in_one_view_alone() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(far(110.0, 200.0));
    r.pick(near(1090.0, 200.0));
    assert!(notice(&r).contains("not in this view"), "{}", notice(&r));
    // The first pick stands: the same jamb in its own view completes it.
    r.pick(far(1090.0, 200.0));
    r.pick(far(600.0, -250.0));
    assert_eq!(dimensions(&r).iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["980"]);
    // Begun on the page's own wall, it stays on the page.
    let start = path(r.sheet().item(&iid("wall")).unwrap()).start();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(start);
    r.pick(near(1090.0, 200.0));
    assert!(notice(&r).contains("not in this view"), "{}", notice(&r));
    assert_eq!(dimensions(&r).len(), 1);
}

#[test]
fn an_edge_moved_through_a_view_moves_in_the_figure_and_in_every_view() {
    let mut own = rig();
    own.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let edges = r#""edges":[{"item":"opening","span":1},{"item":"opening","span":3}],"by":10"#;
    call(&mut own, "move_edge", &format!("{{{edges}}}")).unwrap();
    let moved = opening(&own);
    assert_eq!((moved.start(), moved.end()), (p(100.0, 200.0), p(100.0, 200.0)));

    let mut typed = rig();
    call(&mut typed, "move_edge", &format!(r#"{{{edges},"view":"near"}}"#)).unwrap();
    assert_eq!(opening(&typed), moved);

    for (view, at) in [("far", far as fn(f64, f64) -> Point2), ("near", near)] {
        let mut r = rig();
        width(&mut r, far);
        width(&mut r, near);
        r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
        r.cmd(r#"{"do":"cycle"}"#);
        r.cmd(r#"{"do":"text","text":"10"}"#);
        r.pick(at(1090.0, 1000.0));
        r.ev(Phase::Move, r.pad.viewport().to_screen(at(1400.0, 1000.0)));
        let draft = r.pad.take_scene().draft.unwrap();
        let shown = draft.parts.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count();
        assert_eq!((shown, draft.hidden.len()), (3, 1), "the view as it would be, in place of the view as it is");
        r.pick(at(1400.0, 1000.0));
        assert_eq!(opening(&r), moved, "through {view}");
        assert_eq!(dimensions(&r).iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["1000", "1000"]);
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(dimensions(&r).iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["980", "980"], "one undo");
        assert_eq!(opening(&r), opening(&rig()));
    }
}

#[test]
fn what_a_view_cannot_give_is_refused_by_reason() {
    let mut r = rig();
    let by = |view: &str| format!(r#"{{"edges":[{{"item":"opening","span":1}}],"by":10,"view":"{view}"}}"#);
    assert!(call(&mut r, "move_edge", &by("wall")).unwrap_err().contains("no placed view of that id"));
    assert!(call(&mut r, "move_edge", &by("none")).unwrap_err().contains("no placed view of that id"));
    // A program beside the hand changes the sheet it works on, and no other.
    let beside = |args: &str| json::from_str::<Request>(&format!(r#"{{"id":"move_edge","args":{args}}}"#)).unwrap();
    assert!(r.pad.propose(beside(&by("far"))).is_err());
    assert_eq!(opening(&r), opening(&rig()));

    // A figure hidden on screen still shows, and moves; a locked one does not.
    r.cmd(r#"{"do":"sheet_state","sheet":"frame","hidden":true}"#);
    call(&mut r, "move_edge", &by("far")).unwrap();
    r.cmd(r#"{"do":"sheet_state","sheet":"frame","locked":true}"#);
    assert!(call(&mut r, "move_edge", &by("far")).unwrap_err().contains("the figure's sheet is locked"));
    r.cmd(r#"{"do":"sheet_state","sheet":"frame","locked":false}"#);
    r.cmd(r#"{"do":"delete_sheet","sheet":"frame"}"#);
    assert!(call(&mut r, "move_edge", &by("far")).unwrap_err().contains("figure this view showed is gone"));
}
