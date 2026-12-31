//! How deep a line lies that is drawn on a flat view (2.37, V438): on what its first place is drawn to, else on the plane through 0,0,0;
//! by hand, typed and by a call.

use crate::rig::framed::commit;
use crate::rig::line::said;
use crate::rig::{Rig, p, path};
use ludwig_book::Point2;
use ludwig_book::edit::{Edit, follower};
use ludwig_book::json;
use ludwig_book::model::{Item, PartId, PlaceId, SheetId};
use ludwig_book::placed::Seen;
use ludwig_book::section::{self, Cut, Line, Shows, Side};
use ludwig_drafting::ENTRIES;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point3;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// How far before 0 the view stands.
const BEFORE: f64 = 1000.0;

/// A line of a solid seen from there, so far behind 0; none, that it goes away from the eye.
fn seen(name: &str, ends: [[f64; 2]; 2], behind: Option<f64>) -> Line {
    let [a, b] = ends.map(|[x, y]| p(x, y));
    let path = Path::new(a, &[Span::Line { to: b }], Tol::RESOLUTION).unwrap();
    let (part, faces) = (PartId("wall".into()), vec![name.to_owned()]);
    Line { part, place: PlaceId(0), faces, hidden: false, depth: behind.map(|behind| -BEFORE - behind), path }
}

/// The front that every project has. It shows a wall 600 behind 0, from 1000 to 3000 and 2500 high; a line that goes back from its upper
/// right corner; and a post 4000 behind 0 whose left edge is seen over the wall's right one.
fn front() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let id = SheetId("front".into());
    let frame = Side::Front.plane(Seen::Elevation, [Point3::ORIGIN; 2]);
    commit(
        &mut r,
        vec![
            Edit::AddView { id: id.clone(), name: "Front".into(), frame, shows: Shows::new(Seen::Elevation) },
            Edit::StandView { sheet: id.clone(), side: Side::Front },
        ],
    );
    assert_eq!(section::zero(r.pad.book().sheet(&id).unwrap()), section::level(&frame, -BEFORE));
    r.pad.follow_with(follower(move |_, _| {
        let lines = vec![
            seen("foot", [[1000.0, 0.0], [3000.0, 0.0]], Some(600.0)),
            seen("left", [[1000.0, 0.0], [1000.0, 2500.0]], Some(600.0)),
            seen("top", [[1000.0, 2500.0], [3000.0, 2500.0]], Some(600.0)),
            seen("right", [[3000.0, 0.0], [3000.0, 2500.0]], Some(600.0)),
            seen("away", [[3000.0, 2500.0], [4000.0, 3000.0]], None),
            seen("post", [[3000.0, 0.0], [3000.0, 4000.0]], Some(4000.0)),
        ];
        Some(vec![Cut { sheet: SheetId("front".into()), frame: Some(frame), loops: vec![], lines, why: None }])
    }));
    r.pad.follow();
    r.cmd(r#"{"do":"select","sheet":"front"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert_eq!(r.sheet().live().count(), 6, "the solids' lines are there");
    r
}

/// What was drawn there, with how far behind 0 each lies.
fn drawn(r: &Rig) -> Vec<(Item, f64)> {
    let on = r.sheet();
    let own = on.live().filter(|i| section::solid_of(on, i).is_none());
    own.map(|i| (i.clone(), -section::height(on, i).unwrap() + 0.0)).collect()
}

fn depths(r: &Rig) -> Vec<f64> {
    drawn(r).into_iter().map(|d| d.1).collect()
}

fn call(r: &mut Rig, id: &str, args: &str) {
    let made = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string()).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn pick(r: &mut Rig, tool: &str) {
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
}

/// A place 4 px beside another, on the screen.
fn beside(r: &Rig, at: [f64; 2]) -> Point2 {
    let px = r.at(1.0, 0.0).x - r.at(0.0, 0.0).x;
    p(at[0] + 4.0 * px, at[1] + 4.0 * px)
}

#[test]
fn by_hand_a_line_begun_on_a_solid_lies_on_it_and_one_beside_it_at_0() {
    let mut r = front();
    pick(&mut r, "line");
    let corner = beside(&r, [1000.0, 0.0]);
    r.hover(corner);
    assert_eq!(r.pad.values(), "600 behind", "before the click");
    r.tap(corner);
    r.hover(p(2000.0, 1000.0));
    assert!(r.pad.values().ends_with("°  600 behind"), "on its way: {}", r.pad.values());
    // On past the solid, and to a corner of what is farther back.
    r.tap(p(500.0, 3300.0));
    let far = beside(&r, [3000.0, 4000.0]);
    r.tap(far);
    r.cmd(r#"{"do":"finish"}"#);
    let line = drawn(&r);
    assert_eq!(path(&line[0].0).start(), p(1000.0, 0.0));
    assert_eq!(depths(&r), [600.0, 600.0], "all of it lies where it began");

    let free = p(500.0, 1500.0);
    r.hover(free);
    assert_eq!(r.pad.values(), "", "0 is not said");
    r.tap(free);
    let corner = beside(&r, [1000.0, 2500.0]);
    r.tap(corner);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(depths(&r), [600.0, 600.0, 0.0]);
}

#[test]
fn a_typed_place_and_a_call_do_as_the_hand_does() {
    let mut r = front();
    pick(&mut r, "line");
    for (first, behind) in [("1000,0", 600.0), ("500,0", 0.0), ("1000,300", 600.0), ("500,0,-200", 200.0)] {
        assert_eq!(said(&mut r, first), "", "{first}");
        assert_eq!(said(&mut r, "500,3300"), "", "{first}");
        r.cmd(r#"{"do":"finish"}"#);
        assert_eq!(depths(&r).last(), Some(&behind), "{first}");
    }
    let mut r = front();
    let on = r#"{"on":"end","curve":{"item":"seen/wall/0/left/0"},"t":0}"#;
    for (first, behind) in [("[1000,0]", 600.0), (on, 600.0), ("[500,0]", 0.0)] {
        call(&mut r, "line", &format!(r#"{{"refs":[{first},[500,3300]]}}"#));
        assert_eq!(depths(&r).last(), Some(&behind), "{first}");
    }
}

/// Of two that are seen in one place it is the nearer, and what goes away from the eye says no depth.
#[test]
fn it_lies_on_the_nearest_that_is_seen_there() {
    let mut r = front();
    for (first, behind) in [([3000, 0], 600.0), ([3000, 4000], 4000.0), ([3000, 2500], 600.0), ([4000, 3000], 0.0)] {
        call(&mut r, "line", &format!(r#"{{"refs":[{first:?},[500,3300]]}}"#));
        assert_eq!(depths(&r).last(), Some(&behind), "{first:?}");
    }
    // A line that was drawn there is one of them, and so is the middle of a circle.
    call(&mut r, "circle", r#"{"center":[1000,1000],"radius":200}"#);
    assert_eq!(depths(&r).last(), Some(&600.0));
    call(&mut r, "line", r#"{"refs":[[1200,1000],[500,3300]]}"#);
    assert_eq!(depths(&r).last(), Some(&600.0), "on the circle");
    call(&mut r, "circle", r#"{"center":[4000,1000],"radius":200}"#);
    assert_eq!(depths(&r).last(), Some(&0.0));
}

/// By the first place of each: a call of a drawing command notes it as the hand does.
#[test]
fn each_drawing_command_lies_where_it_begins() {
    let calls = [
        ("polyline", r#"{"refs":[[1000,0],[500,500],[0,500]]}"#),
        ("smooth_curve", r#"{"refs":[[1000,0],[500,500],[0,500]]}"#),
        ("arc", r#"{"through":[[1000,0],[500,500],[0,0]]}"#),
        ("circle", r#"{"diameter":[[1000,0],[500,0]]}"#),
        ("ellipse", r#"{"center":[1000,0],"axis_ends":[[1800,0]],"half_width":500}"#),
        ("spiral", r#"{"center":[1000,0],"from":[1500,0],"radius":2000,"turns":3}"#),
        ("rectangle", r#"{"corners":[[1000,0],[4000,3000]]}"#),
        ("polygon", r#"{"sides":6,"vertex":[[1000,0],[500,0]]}"#),
        ("construction_line", r#"{"from":[1000,0],"degrees":30}"#),
        ("dimension", r#"{"a":[1000,0],"b":[500,0],"line":[500,-300]}"#),
        ("leader", r#"{"a":[1000,0],"at":[500,300],"text":"here"}"#),
    ];
    for (id, args) in calls {
        let mut r = front();
        call(&mut r, id, args);
        let made = depths(&r);
        assert!(!made.is_empty() && made.iter().all(|d| *d == 600.0), "{id}: {made:?}");
    }
}

/// Only what is drawn has a depth of its own: what is moved from a corner of a solid stays as deep as it was.
#[test]
fn a_line_that_is_moved_by_a_corner_of_a_solid_stays_as_deep() {
    let mut r = front();
    call(&mut r, "line", r#"{"refs":[[500,0],[500,1000]]}"#);
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    let id = drawn(&r)[0].0.meta.id.clone();
    pick(&mut r, "select");
    r.tap(p(500.0, 500.0));
    pick(&mut r, "move");
    let corner = beside(&r, [1000.0, 0.0]);
    r.tap(corner);
    assert_eq!(said(&mut r, "@500,0"), "");
    let line = drawn(&r).into_iter().find(|d| d.0.meta.id == id).unwrap();
    assert_eq!((line.0.place.apply(path(&line.0).start()), line.1), (p(1000.0, 0.0), 0.0));
}
