//! The points of what is picked (V442): they show where the one thing that is picked has ends, corners, middles and a centre, on
//! a drawing and not in a sketch or in 3D, until it is said otherwise by the key, in words or by a call.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::p;
use ludwig_book::model::Body;
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{OfPicked, Pane};
use ludwig_sketchbook::tool::PointsOn;

/// Ludwig in 2D on the sill, which has nothing on it, with Select in hand.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn row(r: &mut Rig, id: &str, args: &str) {
    let sheet = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"row","id":"{id}","sheet":"{sheet}","args":{args}}}"#));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
}

/// The middles of the squares among these parts, rounded to a mm, from left to right and then upward.
fn points(parts: &[Part]) -> Vec<(i64, i64)> {
    let squares = parts.iter().filter(|part| part.colour == SELECT).filter_map(|part| match &part.geom {
        Geom::Rings(rings) if rings.iter().all(|ring| ring.len() == 4) => Some(rings),
        _ => None,
    });
    let middle = |ring: &Vec<Point2>| ring[0].lerp(ring[2], 0.5);
    let mut all: Vec<_> = squares.flatten().map(middle).map(|m| (m.x.round() as i64, m.y.round() as i64)).collect();
    sort_by(&mut all, Ord::cmp);
    all
}

fn shown(r: &mut Rig) -> Vec<(i64, i64)> {
    points(&r.take_draft().unwrap_or_default())
}

/// A line from (0, 0) to (1000, 0), picked beside its middle.
fn with_line() -> Rig {
    let mut r = rig();
    row(&mut r, "line", r#"{"refs":[[0,0],[1000,0]]}"#);
    r.pick(p(300.0, 0.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    r
}

const LINE: [(i64, i64); 3] = [(0, 0), (500, 0), (1000, 0)];

#[test]
fn each_kind_of_line_shows_the_points_it_has() {
    type Case = (&'static str, &'static str, Point2, &'static [(i64, i64)]);
    let all: [Case; 5] = [
        ("line", r#"{"refs":[[0,0],[1000,0]]}"#, p(300.0, 0.0), &LINE),
        (
            "polyline",
            r#"{"refs":[[0,0],[1000,0],[1000,800]]}"#,
            p(300.0, 0.0),
            &[(0, 0), (500, 0), (1000, 0), (1000, 400), (1000, 800)],
        ),
        ("circle", r#"{"center":[500,500],"radius":400}"#, p(900.0, 500.0), &[(500, 500)]),
        (
            "arc",
            r#"{"center":[0,0],"start":[1000,0],"end":[0,1000],"ccw":true}"#,
            p(1000.0 * 0.6, 1000.0 * 0.8),
            &[(0, 0), (0, 1000), (1000, 0)],
        ),
        ("smooth_curve", r#"{"refs":[[0,0],[500,800],[1000,0]]}"#, p(500.0, 800.0), &[(0, 0), (500, 800), (1000, 0)]),
    ];
    for (id, args, at, want) in all {
        let mut r = rig();
        row(&mut r, id, args);
        assert!(shown(&mut r).is_empty(), "{id}: nothing is picked");
        r.pick(at);
        assert_eq!(r.pad.chrome().status.selected, 1, "{id}");
        assert_eq!(shown(&mut r), want, "{id}");
    }
}

#[test]
fn a_solid_shows_the_corners_that_the_view_sees() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    row(&mut r, "extrude", r#"{"outline":"outline","depth":10,"holes":[],"name":"Leaf"}"#);
    let leaf = r.pad.book().parts.last().unwrap().meta.id.clone();
    r.cmd(&format!(r#"{{"do":"part","part":"{leaf}"}}"#));
    let seen = shown(&mut r);
    for corner in [(0, 0), (0, 1450), (1200, 0), (1200, 1450)] {
        assert!(seen.contains(&corner), "{corner:?} in {seen:?}");
    }
}

#[test]
fn several_things_show_none() {
    let mut r = with_line();
    row(&mut r, "line", r#"{"refs":[[0,600],[1000,600]]}"#);
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    assert_eq!(r.pad.chrome().status.selected, 2);
    assert!(shown(&mut r).is_empty());
    assert_eq!(r.pad.chrome().points.picked, None, "and nothing is asked of them");
}

#[test]
fn points_are_as_large_at_any_zoom_and_keep_clear_of_each_other() {
    let mut r = with_line();
    let wide = |r: &mut Rig| {
        let parts = r.take_draft().unwrap();
        let ring = parts.iter().find_map(|part| match &part.geom {
            Geom::Rings(rings) => Some(rings[0].clone()),
            _ => None,
        });
        ring.map(|ring| ring[0].distance(ring[1]) * r.pad.viewport().px_per_unit)
    };
    let before = wide(&mut r).unwrap();
    r.cmd(r#"{"do":"zoom","k":0.5}"#);
    assert!((wide(&mut r).unwrap() - before).abs() < 1e-9 && (before - 7.0).abs() < 1e-9);
    // Until the line is 12 px long: its middle has no room between its ends.
    let k = 12.0 / 1000.0 / r.pad.viewport().px_per_unit;
    r.cmd(&format!(r#"{{"do":"zoom","k":{k}}}"#));
    assert_eq!(shown(&mut r), [(0, 0), (1000, 0)]);
}

#[test]
fn a_sketch_shows_none_until_it_is_asked() {
    let mut r = with_line();
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(p(300.0, 0.0));
    assert!(shown(&mut r).is_empty());
    r.cmd(r#"{"do":"run","id":"points"}"#);
    assert_eq!(r.pad.chrome().assist.now.points, PointsOn::All, "the key asks for them here");
    assert_eq!(shown(&mut r), LINE);
}

#[test]
fn the_nearest_word_wins_by_the_key_by_a_call_and_typed() {
    let mut r = with_line();
    assert_eq!(shown(&mut r), LINE);
    r.cmd(r#"{"do":"run","id":"points"}"#);
    assert!(shown(&mut r).is_empty(), "the key turns them off");
    r.cmd(r#"{"do":"points","here":true}"#);
    assert_eq!(shown(&mut r), LINE, "but in this view");
    r.cmd(r#"{"do":"points","picked":"never"}"#);
    assert!(shown(&mut r).is_empty(), "but of this line");
    assert_eq!(r.pad.chrome().points.picked, Some(OfPicked::Never));
    r.cmd(r#"{"do":"points","picked":"view"}"#);
    assert_eq!(shown(&mut r), LINE);

    r.cmd(r#"{"do":"line","open":true}"#);
    for (text, all) in [("points here off", false), ("points always", true), ("points as view", false)] {
        r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
        assert_eq!(!shown(&mut r).is_empty(), all, "{text}");
    }
    r.cmd(r#"{"do":"points","all":"flat"}"#);
    assert_eq!(r.pad.chrome().assist.now.points, PointsOn::Flat);
}

#[test]
fn the_key_answers_to_what_the_view_in_hand_shows() {
    let mut r = with_line();
    r.cmd(r#"{"do":"points","here":false}"#);
    assert!(shown(&mut r).is_empty());
    r.cmd(r#"{"do":"run","id":"points"}"#);
    assert_eq!(shown(&mut r), LINE, "one press shows them where they were off");
    r.cmd(r#"{"do":"run","id":"points"}"#);
    assert!(shown(&mut r).is_empty(), "and the next takes them off");
}

#[test]
fn another_view_of_the_drawing_shows_them_at_its_own_zoom() {
    let mut r = with_line();
    let mut other = Pane::default();
    other.resize(300.0, 200.0);
    assert!(other.show(&r.pad, "sill"));
    let parts = other.take_scene(&r.pad).draft.expect("the line is lit").parts;
    assert_eq!(points(&parts), LINE);
    r.cmd(r#"{"do":"run","id":"points"}"#);
    let parts = other.take_scene(&r.pad).draft.expect("it changed").parts;
    assert!(points(&parts).is_empty() && !parts.is_empty(), "the line stays lit");
}

#[test]
fn asking_it_of_nothing_is_refused_and_says_why() {
    let mut r = rig();
    let asked = ludwig_book::json::from_str(r#"{"do":"points","picked":"always"}"#).unwrap();
    let why = r.pad.command(asked).map(|_| ()).expect_err("nothing is picked").to_string();
    assert!(why.contains("Pick one thing first"), "{why}");
}

/// 3D waits until it is asked, by the same three words; a line is told with its points, a solid by its corners (`engine::sight`).
#[test]
fn a_line_shows_its_points_in_3d_once_they_are_asked_for_there() {
    let mut r = with_line();
    let points = |r: &Rig| r.pad.space().expect("the line is lit in 3D").points.len();
    assert_eq!(points(&r), 0);
    r.cmd(r#"{"do":"points","here":true,"space":true}"#);
    assert_eq!(points(&r), 3);
    assert_eq!(shown(&mut r), LINE, "and its drawing as before");
    r.cmd(r#"{"do":"points","here":false,"space":true}"#);
    assert_eq!(points(&r), 0);
    r.cmd(r#"{"do":"points","picked":"always"}"#);
    assert_eq!(points(&r), 3, "of this line, in every view");
    r.cmd(r#"{"do":"points","picked":"view"}"#);
    r.in_3d();
    r.cmd(r#"{"do":"run","id":"points"}"#);
    assert_eq!((points(&r), r.pad.chrome().assist.now.points), (3, PointsOn::All), "the key in 3D asks for it");
}

/// The one line of the sheet, by its corners in whole mm.
fn corners(r: &Rig) -> Vec<(i64, i64)> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).expect("the sheet in hand");
    let item = sheet.live().last().expect("a line");
    let Body::Path(body) = &item.body else { panic!("no path") };
    let round = |p: Point2| {
        let at = item.place.apply(p);
        (at.x.round() as i64, at.y.round() as i64)
    };
    let to = body.path.curves().iter().filter_map(|c| c.ends()).map(|(_, to)| round(to));
    std::iter::once(round(body.path.start())).chain(to).collect()
}

/// Straight up or along, where the aids leave the place as it is.
#[test]
fn a_point_that_shows_is_pulled_as_stretch_pulls_it_in_one_undo() {
    let was = vec![(0, 0), (1000, 0)];
    for (from, to, want) in [
        (p(1000.0, 0.0), p(1000.0, 300.0), vec![(0, 0), (1000, 300)]),
        (p(0.0, 0.0), p(-200.0, 0.0), vec![(-200, 0), (1000, 0)]),
        (p(500.0, 0.0), p(500.0, 400.0), vec![(0, 400), (1000, 400)]),
    ] {
        let mut r = with_line();
        r.drag(from, to);
        assert_eq!(corners(&r), want, "{from:?} to {to:?}");
        assert_eq!(r.pad.chrome().status.selected, 1, "it stays picked");
        assert!(r.pad.chrome().notice.is_none(), "{:?}", r.pad.chrome().notice);
        assert_eq!(shown(&mut r).len(), 3, "with its points where they are now");
        // What Stretch gives for a window about the point.
        if from != p(500.0, 0.0) {
            let mut s = rig();
            row(&mut s, "line", r#"{"refs":[[0,0],[1000,0]]}"#);
            let [x, y] = [from.x, from.y];
            let window = format!("[[{},{}],[{},{}]]", x - 5.0, y - 5.0, x + 5.0, y + 5.0);
            let args = format!(r#"{{"corners":{window},"base":[{x},{y}],"target":[{},{}]}}"#, to.x, to.y);
            row(&mut s, "stretch", &args);
            assert_eq!(corners(&s), want);
        }
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(corners(&r), was, "one undo");
    }
}

#[test]
fn a_middle_takes_its_piece_and_a_centre_its_circle() {
    let mut r = rig();
    row(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,600]]}"#);
    r.pick(p(300.0, 0.0));
    r.drag(p(1000.0, 300.0), p(1300.0, 300.0));
    let mut now = corners(&r);
    sort_by(&mut now, Ord::cmp);
    now.dedup();
    assert_eq!(now, vec![(0, 0), (0, 600), (1300, 0), (1300, 600)], "that side goes, and the two beside it follow");

    let mut r = rig();
    row(&mut r, "circle", r#"{"center":[500,500],"radius":400}"#);
    r.pick(p(900.0, 500.0));
    r.drag(p(500.0, 500.0), p(700.0, 500.0));
    assert_eq!(shown(&mut r), [(700, 500)]);
}

/// Off a point, or where none shows, a drag moves the whole line as it always did; with Escape a point goes back.
#[test]
fn what_is_dragged_elsewhere_moves_whole() {
    let mut r = with_line();
    r.drag(p(300.0, 0.0), p(300.0, 400.0));
    assert_eq!(corners(&r), [(0, 400), (1000, 400)]);

    let mut r = with_line();
    r.cmd(r#"{"do":"points","all":"off"}"#);
    r.drag(p(1000.0, 0.0), p(1200.0, 300.0));
    assert_eq!(corners(&r), [(200, 300), (1200, 300)]);

    let mut r = with_line();
    let [a, b] = [p(1000.0, 0.0), p(1200.0, 300.0)].map(|at| r.pad.viewport().to_screen(at));
    for (phase, at) in [(Phase::Move, a), (Phase::Down, a), (Phase::Move, a.lerp(b, 0.5)), (Phase::Move, b)] {
        r.ev(phase, at);
    }
    r.cmd(r#"{"do":"cancel"}"#);
    r.ev(Phase::Up, b);
    assert_eq!(corners(&r), [(0, 0), (1000, 0)]);
}
