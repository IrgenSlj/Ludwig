//! What is picked of a line in a view that shows it from another side is the line (2.36, V413, V437): it lights in every view, and what is
//! done to it there is done to it on the drawing where it lies.

use crate::rig::framed::{commit, sid};
use crate::rig::{Rig, p, path};
use ludwig_book::across::line_of;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Book, Item, SheetKind};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::{Point2, Point3};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::pad::Pane;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn call(r: &mut Rig, row: &str, args: &str) {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn open(r: &mut Rig, sheet: &str) {
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
}

/// The id of the drawing with this name.
fn named(r: &Rig, name: &str) -> String {
    r.pad.book().sheets.iter().find(|s| s.head.name == name).unwrap().head.meta.id.clone()
}

/// A plan with two lines, and the views of it from the front, from the back and from the left. The front is in hand.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"points","all":"off"}"#); // `points.rs` has those of what is picked
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::default()) };
    commit(&mut r, vec![Edit::AddSheet { id: sid("plan"), name: "Plan".into(), kind: SheetKind::Paper, anchor }]);
    r.in_2d();
    open(&mut r, "plan");
    call(&mut r, "line", r#"{"refs":[[0,0],[1000,400]]}"#);
    call(&mut r, "line", r#"{"refs":[[2000,0],[3000,0]]}"#);
    for view in ["front", "back", "left"] {
        call(&mut r, "view", &format!(r#"{{"standing":"{view}"}}"#));
    }
    let front = named(&r, "Front");
    open(&mut r, &front);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

/// The plan's lines, in order.
fn lines(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(&sid("plan")).unwrap().live().cloned().collect()
}

/// How many lines of other drawings stand on a view.
fn standing(r: &Rig, name: &str) -> usize {
    let on = r.pad.book().sheets.iter().find(|s| s.head.name == name).unwrap();
    on.live().filter(|i| line_of(on, &i.meta.id).is_some()).count()
}

fn pane(r: &Rig, name: &str) -> Pane {
    let mut pane = Pane::default();
    pane.resize(300.0, 200.0);
    assert!(pane.show(&r.pad, &named(r, name)));
    pane
}

fn drawn(parts: &[Part]) -> usize {
    parts.iter().filter(|p| !matches!(p.geom, Geom::Lit(_))).count()
}

/// How many lines a view of the window shows as picked.
fn lit(r: &Rig, pane: &mut Pane) -> usize {
    pane.take_scene(&r.pad).draft.map_or(0, |d| drawn(&d.parts))
}

fn selected(r: &Rig) -> usize {
    r.pad.chrome().status.selected
}

/// On the first line as the front has it, and on the second.
const FIRST: Point2 = Point2::new(500.0, 0.0);
const SECOND: Point2 = Point2::new(2500.0, 0.0);

#[test]
fn a_line_that_is_picked_on_one_view_is_lit_in_all_of_them() {
    let mut r = rig();
    assert_eq!(["Front", "Back", "Left"].map(|name| standing(&r, name)), [2, 2, 1], "one is seen from its end");
    let mut others = ["Plan", "Back", "Left"].map(|name| pane(&r, name));
    others.iter_mut().for_each(|pane| drop(pane.take_scene(&r.pad)));
    r.tap(FIRST);
    assert_eq!(selected(&r), 1);
    assert_eq!(drawn(&r.take_draft().unwrap()), 1, "the view in hand");
    assert_eq!(others.each_mut().map(|pane| lit(&r, pane)), [1; 3]);
    let edges = r.pad.space().unwrap().edges;
    assert_eq!(edges.len(), 1, "and 3D");
    // On its own drawing it is picked as if it had been picked there, and the other way round.
    open(&mut r, "plan");
    assert_eq!(selected(&r), 1);
    r.tap(p(2500.0, 0.0));
    assert_eq!(others[1..].iter_mut().map(|pane| lit(&r, pane)).collect::<Vec<_>>(), [1, 0]);
    let front = named(&r, "Front");
    open(&mut r, &front);
    assert_eq!((selected(&r), drawn(&r.take_draft().unwrap())), (1, 1));
    r.tap(SECOND);
    assert_eq!(selected(&r), 1, "it is the one that was picked");
}

#[test]
fn a_line_is_deleted_and_undone_from_a_view() {
    let mut r = rig();
    r.tap(FIRST);
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!((lines(&r).len(), standing(&r, "Front"), standing(&r, "Back")), (1, 1, 1));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((lines(&r).len(), standing(&r, "Front"), standing(&r, "Back")), (2, 2, 2));
}

/// On the front a drag goes along and up: the line goes along its drawing, and lies as much higher over it.
#[test]
fn a_line_is_dragged_on_a_view_and_a_copy_of_it_with_alt() {
    for copy in [false, true] {
        let mut r = rig();
        r.mods = Mods { alt: copy, ..Mods::default() };
        r.drag(FIRST, p(800.0, 300.0));
        let all = lines(&r);
        assert_eq!(all.len(), 2 + usize::from(copy));
        let gone = all.iter().find(|i| i.high.is_some_and(|h| h > 0.0)).expect("it lies higher");
        let high = gone.high.unwrap();
        assert!((high - 300.0).abs() < 5.0, "{high}");
        let start = gone.place.apply(path(gone).start());
        assert!((start.x - 300.0).abs() < 5.0 && start.y == 0.0, "{start:?}");
        assert_eq!(standing(&r, "Back"), all.len());
    }
}

#[test]
fn a_pen_that_is_changed_with_a_line_picked_on_a_view_is_the_lines_own() {
    let mut r = rig();
    r.tap(FIRST);
    let was = lines(&r);
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    let other: Vec<bool> = lines(&r).iter().zip(&was).map(|(now, was)| now.pen() != was.pen()).collect();
    assert_eq!(other, [true, false]);
}

/// A group is of the drawing where its things lie; a click on one of them in a view takes it whole, and a second click that one alone.
#[test]
fn a_group_is_picked_whole_by_one_of_its_lines() {
    let mut r = rig();
    let ids: Vec<String> = lines(&r).iter().map(|i| format!("\"{}\"", i.meta.id)).collect();
    open(&mut r, "plan");
    call(&mut r, "group", &format!(r#"{{"items":[{}]}}"#, ids.join(",")));
    let front = named(&r, "Front");
    open(&mut r, &front);
    r.tap(FIRST);
    assert_eq!(selected(&r), 2);
    r.tap(FIRST);
    assert_eq!(selected(&r), 1);
}

#[test]
fn what_changes_a_line_by_its_shape_says_to_do_it_where_it_is_drawn() {
    let mut r = rig();
    call(&mut r, "line", r#"{"refs":[[300,-500],[300,500]]}"#);
    let was = lines(&r);
    r.cmd(r#"{"do":"pick","tool":"trim"}"#);
    r.tap(FIRST);
    assert_eq!(lines(&r), was);
    let said = r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert!(said.contains("is drawn on Plan"), "{said}");
}

/// What Properties tells of what is picked, as the page reads it.
fn told(r: &Rig, field: &str) -> Option<String> {
    let all = json::parse(&json::to_string(&r.pad.chosen(false, false))).unwrap();
    Some(all.get(field)?.as_str()?.to_owned())
}

/// Properties says on which drawing the picked line lies, where that is not the one in hand, and a change of a field goes there.
#[test]
fn the_properties_of_a_line_picked_on_a_view_are_those_of_the_line() {
    let mut r = rig();
    r.tap(FIRST);
    assert_eq!((told(&r, "title"), told(&r, "on")), (Some("1 line".into()), Some("plan".into())));
    let was = lines(&r);
    let args = format!(r##"{{"items":["{}"],"colour":"#a84a2c"}}"##, was[0].meta.id);
    r.cmd(&format!(r#"{{"do":"row","id":"restyle","sheet":"plan","args":{args}}}"#));
    assert_ne!(lines(&r)[0].pen(), was[0].pen());
    open(&mut r, "plan");
    assert_eq!((told(&r, "title"), told(&r, "on")), (Some("1 line".into()), None), "the drawing in hand needs no name");
}

/// All there is on a view is chosen with the lines that stand there, and the steps narrow it.
#[test]
fn what_stands_on_a_view_is_chosen_with_all_there_is() {
    let mut r = rig();
    let first = lines(&r)[0].meta.id.clone();
    open(&mut r, "plan");
    call(&mut r, "restyle", &format!(r##"{{"items":["{first}"],"colour":"#a84a2c"}}"##));
    let front = named(&r, "Front");
    open(&mut r, &front);
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    assert_eq!(selected(&r), 2);
    r.cmd(r##"{"do":"sift","steps":{"colour":"#a84a2c"}}"##);
    assert_eq!(selected(&r), 1);
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert!(lines(&r).iter().all(|i| i.meta.id != first));
}

/// A group of lines that are picked on a view is one on their own drawing.
#[test]
fn lines_picked_on_a_view_are_grouped_where_they_lie() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    r.cmd(r#"{"do":"run","id":"group"}"#);
    let all = lines(&r);
    assert!(all[0].tied.is_some() && all[0].tied == all[1].tied, "{:?}", r.pad.chrome().notice);
    assert_eq!(selected(&r), 2);
    r.cmd(r#"{"do":"run","id":"ungroup"}"#);
    assert!(lines(&r).iter().all(|i| i.tied.is_none()));
}

#[test]
fn zoom_to_selection_on_a_view_goes_to_the_line_that_is_picked_there() {
    let mut r = rig();
    let whole = r.pad.view()[0];
    r.tap(SECOND);
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    let near = r.pad.view()[0];
    assert!(near > 1.5 * whole, "{near} after {whole}");
}

/// What is drawn on a parallel plane stands inside an outline on the view, and is no hole in it.
#[test]
fn what_stands_inside_an_outline_is_no_hole_in_its_solid() {
    let mut r = rig();
    let back = named(&r, "Back");
    open(&mut r, &back);
    call(&mut r, "rectangle", r#"{"corners":[[-800,200],[-200,600]]}"#);
    let front = named(&r, "Front");
    open(&mut r, &front);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[1000,1000]]}"#);
    let outline = r.pad.book().sheet(r.pad.active_sheet()).unwrap().own().next().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":500,"name":"Wall"}}"#));
    let part = r.pad.book().parts.first().unwrap();
    assert!(part.def.holes.is_empty(), "{:?}", part.def.holes);
}

/// Rubbing over a view takes what was drawn on that view alone.
#[test]
fn the_eraser_leaves_what_stands_on_a_view() {
    let mut r = rig();
    call(&mut r, "line", r#"{"refs":[[500,-300],[500,300]]}"#);
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.drag(p(400.0, 0.0), p(600.0, 0.0));
    let front = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    assert_eq!((front.own().count(), lines(&r).len(), standing(&r, "Front")), (0, 2, 2), "{:?}", r.pad.chrome().notice);
}

/// The look of a thing goes to a line that is pointed at on a view: with the tool, and from Properties to the line that is picked.
#[test]
fn a_line_on_a_view_takes_the_look_of_another() {
    for tool in [true, false] {
        let mut r = rig();
        let (first, second) = (lines(&r)[0].clone(), lines(&r)[1].meta.id.clone());
        open(&mut r, "plan");
        call(&mut r, "restyle", &format!(r##"{{"items":["{second}"],"colour":"#a84a2c"}}"##));
        let front = named(&r, "Front");
        open(&mut r, &front);
        if tool {
            r.cmd(r#"{"do":"pick","tool":"match"}"#);
            r.tap(SECOND);
            r.tap(FIRST);
        } else {
            r.tap(FIRST);
            r.cmd(r#"{"do":"like","on":true}"#);
            r.tap(SECOND);
        }
        let now = lines(&r);
        assert!(now[0].pen() != first.pen(), "{tool}: {:?}", r.pad.chrome().notice);
        assert_eq!(now[0].pen().colour, now[1].pen().colour);
    }
}

/// A dimension on a view holds on to the line that stands there: it goes where the line goes, and is read back so.
#[test]
fn a_dimension_on_a_view_follows_the_line_that_stands_there() {
    let mut r = rig();
    let first = lines(&r)[0].meta.id.clone();
    let front = named(&r, "Front");
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"line/0/plan/{first}"}},"t":{t}}}"#);
    call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[500,-300]}}"#, end(0), end(1)));
    let text = |r: &Rig| {
        let on = r.pad.book().sheet(&sid(&front)).unwrap();
        on.own()
            .find_map(|i| if let Body::Dimension(d) = &i.body { Some((d.text.clone(), d.on.clone())) } else { None })
    };
    let was = text(&r).unwrap();
    assert!(was.0.contains("1000") && was.1[0].is_some() && was.1[1].is_some(), "{was:?}");
    open(&mut r, "plan");
    call(&mut r, "scale", &format!(r#"{{"items":["{first}"],"base":[0,0],"factor":2}}"#));
    let now = text(&r).unwrap();
    assert!(now.0.contains("2000"), "{now:?}");
    let read = Book::from_json(&r.pad.book().to_json()).unwrap();
    assert_eq!(read, *r.pad.book());
    let plain = Book::without_views(&r.pad.book().to_json()).unwrap();
    assert_eq!(plain.sheets.iter().flat_map(|s| s.items.iter()).filter(|i| i.meta.id.starts_with("line/")).count(), 0);
}
