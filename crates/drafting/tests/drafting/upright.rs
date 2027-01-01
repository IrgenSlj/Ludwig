//! Lines that are turned or mirrored out of the plane of their drawing go to another (2.53, V443): to the view of every project that looks
//! that way, else to a drawing of one's own in that plane. By hand in 3D and by call alike, and one Undo brings them back.

use crate::rig::Rig;
use crate::top::{call, new};
use ludwig_book::model::{Body, Item, ItemId, Sheet};
use ludwig_book::{Point3, across, section};
use ludwig_math::sorted::sort_by;

type Corners = Vec<[f64; 3]>;

/// Where the corners of a path are in the model, to a thousandth of a mm.
fn corners(sheet: &Sheet, item: &Item) -> Option<Corners> {
    let Body::Path(path) = &item.body else { return None };
    let plane = section::plane_of(sheet, item)?;
    let at = |p| plane.to_world(item.place.apply(p)).unwrap();
    let all = std::iter::once(path.path.start()).chain(path.path.spans().map(|span| span.to()));
    Some(all.map(at).map(|p: Point3| [p.x, p.y, p.z].map(|n| (n * 1e3).round() / 1e3 + 0.0)).collect())
}

/// Every path of the project: the drawing it lies on, and its corners.
fn lie(r: &Rig) -> Vec<(String, Corners)> {
    let on = |sheet: &Sheet| {
        let own = across::saved(sheet).filter(|i| !i.meta.deleted && !i.meta.id.starts_with("seen/"));
        own.filter_map(|item| Some((sheet.head.name.clone(), corners(sheet, item)?))).collect::<Vec<_>>()
    };
    let mut all: Vec<_> = r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(on).collect();
    sort_by(&mut all, |a, b| a.0.cmp(&b.0));
    all
}

fn on(name: &str, corners: &[[f64; 3]]) -> (String, Corners) {
    (name.to_owned(), corners.to_vec())
}

/// The drawings there are, Top first.
fn names(r: &Rig) -> Vec<&str> {
    let mut all: Vec<&Sheet> = r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).collect();
    sort_by(&mut all, |a, b| (a.head.meta.id != "sheet-1").cmp(&(b.head.meta.id != "sheet-1")));
    all.into_iter().map(|s| &*s.head.name).collect()
}

fn sheet<'a>(r: &'a Rig, name: &str) -> &'a Sheet {
    r.pad.book().sheets.iter().find(|s| !s.head.meta.deleted && s.head.name == name).unwrap()
}

/// The lines of the drawing in hand, as a call names them.
fn ids(r: &Rig) -> Vec<ItemId> {
    across::saved(r.sheet()).filter(|i| !i.meta.deleted).map(|i| ItemId(i.meta.id.clone())).collect()
}

fn listed(ids: &[ItemId]) -> String {
    ids.iter().map(|id| format!("\"{}\"", id.0)).collect::<Vec<_>>().join(",")
}

fn turn(r: &mut Rig, axis: &str, degrees: f64, more: &str) -> Result<(), String> {
    let items = listed(&ids(r));
    call(r, "rotate", &format!(r#"{{"items":[{items}],"axis_points":{axis},"degrees":{degrees}{more}}}"#))
}

fn undo(r: &mut Rig) {
    r.cmd(r#"{"do":"undo"}"#);
}

const ALONG_X: &str = "[[0,0,0],[1000,0,0]]";
/// As it lies on Top, and where a quarter turn about the line along x stands it.
const FLAT: [[f64; 3]; 5] =
    [[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 0.0, 0.0]];
const STANDS: [[f64; 3]; 5] =
    [[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 0.0, 1000.0], [0.0, 0.0, 1000.0], [0.0, 0.0, 0.0]];

fn rectangle() -> Rig {
    let mut r = new();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[2000,1000]]}"#).unwrap();
    r
}

#[test]
fn what_is_turned_upright_by_call_lies_on_the_view_that_looks_that_way() {
    let mut r = rectangle();
    turn(&mut r, ALONG_X, 90.0, "").unwrap();
    assert_eq!(lie(&r), [on("Front", &STANDS)]);
    assert_eq!(names(&r), ["Top", "Front"]);
    undo(&mut r);
    assert_eq!((lie(&r), names(&r)), (vec![on("Top", &FLAT)], vec!["Top"]), "one Undo");
    // The other way round it is seen from behind, and on a Front that is there already it makes none.
    turn(&mut r, ALONG_X, -90.0, "").unwrap();
    assert_eq!(names(&r), ["Top", "Back"]);
    let mut r = rectangle();
    call(&mut r, "view", r#"{"standing":"front"}"#).unwrap();
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    turn(&mut r, ALONG_X, 90.0, "").unwrap();
    assert_eq!((lie(&r), names(&r)), (vec![on("Front", &STANDS)], vec!["Top", "Front"]));
}

/// About a line that is not on the ground it stands behind or before that, as deep as it is, and a line that lay so stays so high.
#[test]
fn a_line_keeps_its_depth_on_the_view_it_goes_to() {
    let mut r = rectangle();
    turn(&mut r, "[[0,500,0],[1000,500,0]]", 90.0, "").unwrap();
    let at = |x: f64, z: f64| [x, 500.0, z];
    let to = [at(0.0, -500.0), at(2000.0, -500.0), at(2000.0, 500.0), at(0.0, 500.0), at(0.0, -500.0)];
    assert_eq!(lie(&r), [on("Front", &to)]);
    assert_eq!(across::saved(sheet(&r, "Front")).next().unwrap().high, Some(-500.0));
    // And back again on Top, where it was.
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, sheet(&r, "Front").head.meta.id));
    turn(&mut r, "[[0,500,0],[1000,500,0]]", -90.0, "").unwrap();
    assert_eq!(lie(&r), [on("Top", &FLAT)]);
}

/// The same by hand in 3D: Tab asks for an axis, for lines alone too, and the line is still in hand after it.
#[test]
fn what_is_turned_upright_by_hand_lies_there_too_and_stays_picked() {
    let mut r = rectangle();
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    r.in_3d();
    r.cmd(r#"{"do":"run","id":"rotate"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    for x in [0, 1000] {
        r.cmd(&format!(
            r#"{{"do":"sight","through":[{x},0,0],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2,"at":[{x},0,0],"take":true}}"#
        ));
    }
    r.cmd(r#"{"do":"typed","text":"90"}"#);
    let now = r.pad.chrome();
    let said = now.notice.as_ref().map(|n| n.text.clone());
    assert_eq!(lie(&r), [on("Front", &STANDS)], "{said:?}");
    assert_eq!(said.as_deref(), Some("the line went to Front"));
    assert_eq!(now.status.selected, 1, "it is still picked");
    // So it goes back in the same way.
    undo(&mut r);
    assert_eq!((lie(&r), names(&r)), (vec![on("Top", &FLAT)], vec!["Top"]), "one Undo");
}

/// No view looks along a slant: two outlines turned together lie on one new drawing, and turned on they lie on the next.
#[test]
fn what_lies_aslant_gets_a_drawing_of_ones_own() {
    let mut r = rectangle();
    call(&mut r, "rectangle", r#"{"corners":[[3000,0],[5000,1000]]}"#).unwrap();
    turn(&mut r, ALONG_X, 30.0, "").unwrap();
    assert_eq!(names(&r), ["Top", "Drawing 1"]);
    let (y, z) = (866.025, 500.0);
    let slant = |x: f64| {
        on("Drawing 1", &[[x, 0.0, 0.0], [x + 2000.0, 0.0, 0.0], [x + 2000.0, y, z], [x, y, z], [x, 0.0, 0.0]])
    };
    assert_eq!(lie(&r), [slant(0.0), slant(3000.0)]);
    assert!(sheet(&r, "Drawing 1").live().all(|i| i.high.is_none()), "in its plane, not over it");
    // What is turned after that into the same plane goes to the same drawing.
    call(&mut r, "rectangle", r#"{"corners":[[6000,0],[8000,1000]]}"#).unwrap();
    turn(&mut r, ALONG_X, 30.0, "").unwrap();
    assert_eq!((names(&r), lie(&r).len()), (vec!["Top", "Drawing 1"], 3));
    assert_eq!(lie(&r)[2], slant(6000.0));
}

/// A straight line lies in many planes: no drawing is made that leans for it alone.
#[test]
fn a_straight_line_goes_on_a_drawing_that_sees_it_whole() {
    for (line, degrees, name, to) in [
        // Along the axis it stays level, only higher: on its own drawing.
        ("[[0,1000],[2000,1000]]", 30.0, "Top", [[0.0, 866.025, 500.0], [2000.0, 866.025, 500.0]]),
        // Across it, it climbs: a view from the side sees it whole.
        ("[[500,0],[500,1000]]", 30.0, "Left", [[500.0, 0.0, 0.0], [500.0, 866.025, 500.0]]),
        ("[[500,0],[500,1000]]", 90.0, "Front", [[500.0, 0.0, 0.0], [500.0, 0.0, 1000.0]]),
    ] {
        let mut r = new();
        call(&mut r, "line", &format!(r#"{{"refs":{line}}}"#)).unwrap();
        turn(&mut r, ALONG_X, degrees, "").unwrap();
        assert_eq!(lie(&r), [on(name, &to)], "{line} by {degrees}");
    }
}

/// What goes together stays together: the group, and the dimension on its line.
#[test]
fn a_group_and_a_dimension_go_along() {
    let mut r = rectangle();
    let wall = ids(&r)[0].0.clone();
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{wall}"}},"t":{t}}}"#);
    call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[500,-300]}}"#, end(0), end(1))).unwrap();
    let all = listed(&ids(&r));
    call(&mut r, "group", &format!(r#"{{"items":[{all}]}}"#)).unwrap();
    let held = |r: &Rig, name: &str| {
        let items: Vec<&Item> = across::saved(sheet(r, name)).filter(|i| !i.meta.deleted).collect();
        assert_eq!(items.len(), 2);
        let on = items.iter().find_map(|i| if let Body::Dimension(d) = &i.body { Some(d.on.clone()) } else { None });
        let path = items.iter().find(|i| matches!(i.body, Body::Path(_))).unwrap();
        let curves: Vec<_> = on.unwrap().iter().flatten().flat_map(|on| on.curves()).cloned().collect();
        assert!(!curves.is_empty() && curves.iter().all(|c| c.item.0 == path.meta.id), "{curves:?}");
        assert!(items[0].tied.is_some() && items[0].tied == items[1].tied);
    };
    held(&r, "Top");
    turn(&mut r, ALONG_X, 90.0, "").unwrap();
    assert_eq!(lie(&r), [on("Front", &STANDS)]);
    held(&r, "Front");
    undo(&mut r);
    held(&r, "Top");
}

#[test]
fn a_copy_that_leaves_the_plane_lies_there_and_the_first_stays() {
    let mut r = rectangle();
    turn(&mut r, ALONG_X, 90.0, r#","copy":true"#).unwrap();
    assert_eq!(lie(&r), [on("Front", &STANDS), on("Top", &FLAT)]);
}

/// The outline of a solid goes with its solid alone, and nothing else with it.
#[test]
fn the_outline_of_a_solid_does_not_leave_it() {
    let mut r = rectangle();
    let outline = listed(&ids(&r));
    call(&mut r, "extrude", &format!(r#"{{"outline":{outline},"depth":500,"name":"Slab"}}"#)).unwrap();
    call(&mut r, "line", r#"{"refs":[[0,2000],[2000,2000]]}"#).unwrap();
    let was = lie(&r);
    let why = turn(&mut r, ALONG_X, 90.0, "").unwrap_err();
    assert!(why.contains("Slab") && why.contains("turn the solid"), "{why}");
    assert_eq!(lie(&r), was);
    // With the solid named too, both turn.
    let items = listed(&ids(&r));
    call(&mut r, "rotate", &format!(r#"{{"items":[{items}],"parts":["Slab"],"axis_points":{ALONG_X},"degrees":90}}"#))
        .unwrap();
    assert!(lie(&r).contains(&on("Front", &[[0.0, 0.0, 2000.0], [2000.0, 0.0, 2000.0]])), "{:?}", lie(&r));
}
