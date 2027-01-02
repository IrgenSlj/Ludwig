//! Section (S1b): a line on a figure becomes a figure of its own, the parts cut along it, by hand and by call alike, in the
//! step of each change; and Elevation (K4), the same line that the parts are seen from.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::p;
use ludwig_book::edit::{Edit, follower};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Book, Definition, How, Item, ItemId, PartId, PlaceId, Sheet};
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_book::pen::Dash;
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::{self, Cut, Loop, views};
use ludwig_book::views::VIEWS;
use ludwig_book::{Point3, Vec3};
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Kind;
use std::cell::RefCell;
use std::rc::Rc;

/// The flat frame's figure in hand, and the frame as a part.
pub fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let def = Definition {
        name: "Frame".into(),
        of: sid("frame"),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    r
}

fn call(r: &mut Rig, args: &str) -> Result<(), String> {
    run(r, "section", args)
}

pub fn run(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(drop).map_err(|e| e.to_string())
}

fn made(r: &Rig) -> Vec<(String, Frame)> {
    views(r.pad.book()).map(|(s, frame, _)| (s.head.name.clone(), *frame)).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

#[test]
fn three_picks_and_a_call_make_the_same_section_in_one_step() {
    let mut r = rig();
    let (from, to) = (p(110.0, 200.0), p(110.0, 1380.0));
    r.cmd(r#"{"do":"pick","tool":"section"}"#);
    // Along the left side of the opening, drawn downwards, and looked at to the left of the line as it runs up.
    r.pick(to);
    r.pick(from);
    r.ev(Phase::Move, r.pad.viewport().to_screen(p(50.0, 800.0)));
    let arrows = r.pad.take_scene().draft.unwrap();
    assert!(made(&r).is_empty() && arrows.parts.len() == 1, "the side is asked for");
    r.pick(p(50.0, 800.0));
    let up = section::upright(&Frame::plan(Point3::default()), from, to).unwrap();
    assert_eq!(made(&r), [("Section 1".into(), up)], "{}", notice(&r));
    assert_eq!(r.pad.active_sheet(), &sid("frame"), "the figure stays in hand");
    let first = &r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).min_by_key(|s| s.head.meta.order.clone());
    assert_eq!(seen_as(first.unwrap()), Some(Seen::Section), "under all others");

    let mut typed = rig();
    call(&mut typed, r#"{"from":[110,200],"to":[110,1380]}"#).unwrap();
    assert_eq!(made(&typed), made(&r));
    r.cmd(r#"{"do":"undo"}"#);
    assert!(made(&r).is_empty(), "one undo");

    // From the other side.
    r.cmd(r#"{"do":"pick","tool":"section"}"#);
    for at in [to, from, p(900.0, 700.0)] {
        r.pick(at);
    }
    let down = section::upright(&Frame::plan(Point3::default()), to, from).unwrap();
    assert_eq!(made(&r), [("Section 1".into(), down)]);
    call(&mut r, r#"{"from":[0,700],"to":[1200,700],"name":"Section A"}"#).unwrap();
    call(&mut r, r#"{"from":[0,700],"to":[1200,700]}"#).unwrap();
    let names: Vec<_> = made(&r).into_iter().map(|(name, _)| name).collect();
    assert!(names.contains(&"Section A".into()) && names.contains(&"Section 2".into()), "{names:?}");
}

#[test]
fn what_gives_no_section_is_refused_by_reason() {
    let mut r = rig();
    let refused = |r: &mut Rig, args: &str| call(r, args).unwrap_err();
    assert!(refused(&mut r, r#"{"from":[600,0],"to":[600,0]}"#).contains("two points apart"));
    assert!(refused(&mut r, r#"{"from":[600,0],"to":[600,9],"name":"frame"}"#).contains("a name no sheet has"));
    commit(&mut r, vec![Edit::DeletePart { id: PartId("frame".into()) }]);
    assert!(refused(&mut r, r#"{"from":[600,0],"to":[600,9]}"#).contains("no part to cut"));
    r.cmd(r#"{"do":"pick","tool":"section"}"#);
    r.pick(p(600.0, -100.0));
    assert!(notice(&r).contains("no part to cut"), "told at the first pick: {}", notice(&r));

    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"section"}"#);
    r.pick(p(700.0, -100.0));
    r.pick(p(700.0, -100.0));
    assert!(notice(&r).contains("two points apart"), "{}", notice(&r));
    let paper =
        r.pad.book().sheets.iter().find(|s| matches!(s.head.anchor, Anchor::DrawingSheet { .. } | Anchor::Page { .. }));
    if let Some(id) = paper.map(Sheet::id) {
        r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, id.0));
        assert!(refused(&mut r, r#"{"from":[0,0],"to":[9,9]}"#).contains("line of a figure"));
    }
}

/// A line that is picked in a section is the solid it is of: Move takes the solid along the section's plane, up too, with the lines
/// drawn there by hand, and Delete deletes it. It was refused, after the pointer had carried it (V412).
#[test]
fn what_is_picked_in_a_section_is_the_solid() {
    let mut r = rig();
    r.pad.follow_with(follower(|book, _| Some(cut(book))));
    call(&mut r, r#"{"from":[0,700],"to":[1200,700]}"#).unwrap();
    let section = views(r.pad.book()).next().unwrap().0.id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, section.0));
    run(&mut r, "line", r#"{"refs":[[0,300],[600,300]]}"#).unwrap();
    let starts = |item: &Item| {
        if let Body::Path(path) = &item.body { Some(item.place.apply(path.path.start())) } else { None }
    };
    // Its outline's first corner in the building: along its own figure a solid goes with its lines, and up with its place.
    let stands = |r: &Rig| {
        let part = r.pad.book().part(&PartId("frame".into())).filter(|p| !p.meta.deleted)?;
        let corner = starts(r.pad.book().sheet(&sid("frame"))?.item(&part.def.outline)?)?;
        part.def.places.iter().next()?.pose.frame.to_world(corner)
    };
    let drawn = |r: &Rig| starts(r.pad.book().sheet(&section)?.live().last()?);
    let was = (stands(&r).unwrap(), drawn(&r).unwrap());
    r.pick(p(500.0, 90.0));
    r.cmd(r#"{"do":"run","id":"move"}"#);
    assert_eq!(r.pad.chrome().current, "move", "{}", notice(&r));
    r.pick(p(0.0, 90.0));
    r.hover(p(300.0, 290.0));
    let shown = r.take_draft().unwrap();
    let goes = |part: &Part| match &part.geom {
        Geom::Path { path, place, .. } => Some(place.apply(path.start())),
        _ => None,
    };
    let to: Vec<_> = shown.iter().filter_map(goes).collect();
    assert!(to.iter().any(|at| (*at - p(300.0, 200.0)).length() < 12.0), "it goes along with the pointer: {to:?}");
    r.cmd(r#"{"do":"typed","text":"@300,200"}"#);
    let now = stands(&r).unwrap();
    assert_eq!((now.x - was.0.x, now.y - was.0.y, now.z - was.0.z), (300.0, 0.0, 200.0), "{}", notice(&r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r), Some(was.0));

    r.drag(p(-200.0, 500.0), p(1400.0, -200.0));
    assert_eq!(r.pad.chrome().status.selected, 2, "the window takes both");
    r.cmd(r#"{"do":"run","id":"move"}"#);
    r.pick(p(0.0, 90.0));
    r.cmd(r#"{"do":"typed","text":"@300,200"}"#);
    let (now, line) = (stands(&r).unwrap(), drawn(&r).unwrap());
    assert_eq!((now.x - was.0.x, now.z - was.0.z), (300.0, 200.0), "{}", notice(&r));
    assert_eq!(line - was.1, ludwig_book::Vec2::new(300.0, 200.0), "one Move takes both");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((stands(&r), drawn(&r)), (Some(was.0), Some(was.1)), "and one Undo brings both back");

    r.cmd(r#"{"do":"cancel"}"#);
    r.drag(p(500.0, 90.0), p(800.0, 290.0));
    let now = stands(&r).unwrap();
    assert!(
        (now - was.0 - Vec3::new(300.0, 0.0, 200.0)).length() < 12.0,
        "a drag does as Move: {now:?} {}",
        notice(&r)
    );
    assert_eq!(r.pad.chrome().current, "select");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r), Some(was.0));

    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(p(500.0, 90.0));
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!(stands(&r), None, "{}", notice(&r));
}

/// The rig with a post beside the frame, both cut in one section, which is in hand.
fn cut_in_two() -> Rig {
    let mut r = rig();
    let mut def = r.pad.book().part(&PartId("frame".into())).unwrap().def.clone();
    def.name = "Post".into();
    commit(&mut r, vec![Edit::AddPart { id: PartId("post".into()), def }]);
    r.pad.follow_with(follower(|book, _| {
        let mut all = cut(book);
        for cut in &mut all {
            let square =
                [p(2000.0, 0.0), p(2000.0, 900.0), p(1800.0, 900.0), p(1800.0, 0.0)].map(|to| Span::Line { to });
            let path = Path::new(p(1800.0, 0.0), &square, TOL).unwrap();
            cut.loops.push(Loop { part: PartId("post".into()), place: PlaceId(0), path });
        }
        Some(all)
    }));
    call(&mut r, r#"{"from":[0,700],"to":[1200,700]}"#).unwrap();
    let section = views(r.pad.book()).next().unwrap().0.id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, section.0));
    r
}

/// Every command that changes solids works on one that is picked in a section, and shows it on its way (V398, V412).
#[test]
fn each_command_on_solids_works_in_a_section() {
    for id in ["move", "copy", "rotate", "scale", "mirror", "array"] {
        let mut r = cut_in_two();
        r.pick(p(500.0, 90.0));
        let was = (r.pad.revision(), r.pad.book().parts.clone());
        r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
        r.pick(p(0.0, 0.0));
        r.take_draft();
        r.hover(p(300.0, 200.0));
        let shown = r.take_draft().unwrap_or_default();
        assert!(!shown.is_empty(), "{id} shows where the solid goes");
        r.pick(p(300.0, 200.0));
        r.pick(p(600.0, 500.0));
        assert!(r.pad.revision() > was.0 && r.pad.book().parts != was.1, "{id}: {}", notice(&r));
    }
    let with = |r: &Rig| r.pad.book().part(&PartId("frame".into())).unwrap().def.with.len();
    for id in ["union", "subtract", "intersect"] {
        let mut r = cut_in_two();
        r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
        r.pick(p(500.0, 90.0));
        let marked = |part: &Part| part.colour == SELECT && matches!(part.geom, Geom::Path { .. });
        assert!(r.take_draft().is_some_and(|d| d.iter().any(marked)), "{id} marks the first solid");
        r.pick(p(1800.0, 500.0));
        assert_eq!(with(&r), 1, "{id}: {}", notice(&r));
    }
}

/// An engine that cuts a bar as long as the outline is wide, or says why it cannot.
pub fn cut(book: &Book) -> Vec<Cut> {
    let wide = wide(book);
    let bar = [p(wide, 0.0), p(wide, 90.0), p(0.0, 90.0), p(0.0, 0.0)].map(|to| Span::Line { to });
    let path = Path::new(p(0.0, 0.0), &bar, TOL).unwrap();
    let of = |sheet: &Sheet| match wide > 2000.0 {
        true => Cut { sheet: sheet.id(), frame: None, loops: vec![], lines: vec![], why: Some("too wide".into()) },
        false => Cut {
            sheet: sheet.id(),
            frame: None,
            loops: vec![Loop { part: PartId("frame".into()), place: PlaceId(0), path: path.clone() }],
            lines: vec![],
            why: (wide == 1500.0).then(|| "too far".into()),
        },
    };
    views(book).map(|(sheet, ..)| of(sheet)).collect()
}

fn wide(book: &Book) -> f64 {
    let outline = book.sheet(&sid("frame")).unwrap().item(&ItemId("outline".into())).unwrap();
    let Body::Path(drawn) = &outline.body else { panic!() };
    drawn.path.spans().map(|s| s.to().x).fold(0.0, f64::max)
}

/// Moves the outline's right side, in a step of its own.
pub fn widen(r: &mut Rig, to: f64) {
    let by = to - wide(r.pad.book());
    run(r, "move_edge", &format!(r#"{{"edges":[{{"item":"outline","span":1}}],"by":{by}}}"#)).unwrap();
}

/// How long the bar in the one section is; none when it is empty.
fn bar(r: &Rig) -> Option<f64> {
    let (sheet, ..) = views(r.pad.book()).next().unwrap();
    let item = sheet.live().next()?;
    let Body::Path(path) = &item.body else { panic!() };
    Some(path.path.spans().map(|s| s.to().x).fold(0.0, f64::max))
}

#[test]
fn a_change_and_what_is_cut_anew_are_one_step_and_one_revision() {
    let mut r = rig();
    let asked = Rc::new(RefCell::new((true, 0)));
    let host = asked.clone();
    r.pad.follow_with(follower(move |book, _| {
        host.borrow_mut().1 += 1;
        host.borrow().0.then(|| cut(book))
    }));
    widen(&mut r, 1100.0);
    assert_eq!(asked.borrow().1, 1, "a program's step on a solid is tried, and with no section nothing more is asked");
    call(&mut r, r#"{"from":[0,700],"to":[1200,700]}"#).unwrap();
    assert_eq!(bar(&r), Some(1100.0), "filled as it is made");

    let before = r.pad.revision();
    widen(&mut r, 1300.0);
    assert_eq!((bar(&r), r.pad.revision()), (Some(1300.0), before + 1));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(bar(&r), Some(1100.0));
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(bar(&r), Some(1300.0));

    // Where it cannot be cut it is empty, and the person is told once.
    widen(&mut r, 2500.0);
    assert_eq!((bar(&r), notice(&r)), (None, "Section 1 is empty: too wide".into()));
    let told = r.pad.chrome().notice.unwrap().seq;
    widen(&mut r, 2600.0);
    assert_eq!(r.pad.chrome().notice.unwrap().seq, told);
    widen(&mut r, 1000.0);
    assert_eq!(bar(&r), Some(1000.0));
    widen(&mut r, 1500.0);
    assert_eq!((bar(&r), notice(&r)), (Some(1500.0), "Section 1 shows only its cut: too far".into()));
    widen(&mut r, 1000.0);

    // An engine that comes late: what it finds joins the step that is last, whatever undo does then.
    asked.borrow_mut().0 = false;
    widen(&mut r, 900.0);
    assert_eq!(bar(&r), Some(1000.0), "nobody could cut it");
    asked.borrow_mut().0 = true;
    let book = r.pad.follow().bits() & 16;
    assert_eq!((bar(&r), book), (Some(900.0), 16));
    assert_eq!(r.pad.follow().bits() & 16, 0, "nothing more to do");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(bar(&r), Some(1000.0));

    // It may join a step that has nothing to do with it: with that undone, the section is still right.
    asked.borrow_mut().0 = false;
    widen(&mut r, 900.0);
    run(&mut r, "line", r#"{"refs":[[0,-500],[900,-500]]}"#).unwrap();
    asked.borrow_mut().0 = true;
    r.pad.follow();
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(bar(&r), Some(900.0));

    // A saved book whose section is behind is brought up as it opens.
    asked.borrow_mut().0 = false;
    widen(&mut r, 800.0);
    asked.borrow_mut().0 = true;
    let saved = json::to_string(&r.pad.book().to_json());
    r.cmd(&format!(r#"{{"do":"load","book":{saved}}}"#));
    assert_eq!(bar(&r), Some(800.0));
}

/// The views of a large model take far longer than its solids (X24), and a proposal shows only the solids.
#[test]
fn a_proposal_asks_for_no_views_and_its_yes_asks_once() {
    let mut r = rig();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let host = asked.clone();
    r.pad.follow_with(follower(move |book, points| {
        host.borrow_mut().push(points.is_none());
        Some(cut(book))
    }));
    call(&mut r, r#"{"from":[0,700],"to":[1200,700]}"#).unwrap();
    asked.borrow_mut().clear();
    widen(&mut r, 1100.0);
    assert_eq!(*asked.borrow(), [false, true]);
    assert_eq!(bar(&r), Some(1100.0));
}

#[test]
fn an_elevation_is_the_same_three_picks_and_its_switch_brings_the_layer_of_hidden_lines_once() {
    let mut r = rig();
    let (from, to) = (p(0.0, 0.0), p(1200.0, 0.0));
    r.cmd(r#"{"do":"pick","tool":"elevation"}"#);
    for at in [to, from, p(600.0, 100.0)] {
        r.pick(at);
    }
    let at = section::upright(&Frame::plan(Point3::default()), from, to).unwrap();
    assert_eq!(made(&r), [("Elevation 1".into(), at)], "{}", notice(&r));
    let sheet = views(r.pad.book()).next().unwrap().0;
    assert_eq!(seen_as(sheet), Some(Seen::Elevation));
    let hidden = |r: &Rig| {
        let all: Vec<_> = r.pad.book().live_layers().map(|l| l.def.clone()).collect();
        all.into_iter().filter(|l| l.name == section::HIDDEN_LAYER).collect::<Vec<_>>()
    };
    assert!(hidden(&r).is_empty(), "hidden lines are off until someone wants them");
    let shows = |r: &Rig| views(r.pad.book()).map(|(.., s)| [s.beyond, s.hidden]).collect::<Vec<_>>();
    assert_eq!(shows(&r), [[true, false]]);

    let mut typed = rig();
    run(&mut typed, "elevation", r#"{"from":[0,0],"to":[1200,0]}"#).unwrap();
    assert_eq!((made(&typed), hidden(&typed)), (made(&r), hidden(&r)));
    run(&mut r, "elevation", r#"{"from":[1300,2000],"to":[-100,2000],"name":"North"}"#).unwrap();
    let both: Vec<_> = views(r.pad.book()).map(|(s, ..)| s.id()).collect();
    for id in &both {
        r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, id.0));
        run(&mut r, "view", r#"{"hidden_lines":true}"#).unwrap();
    }
    assert!(
        matches!(&hidden(&r)[..], [l] if l.dash == Dash::Dashed && l.weight == 13),
        "one for both: {:?}",
        hidden(&r)
    );
    assert_eq!(shows(&r), [[true, true]; 2]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(hidden(&r).is_empty() && made(&r).len() == 2, "one undo takes the layer along");
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);

    let why = run(&mut r, "elevation", r#"{"from":[600,0],"to":[600,0]}"#).unwrap_err();
    assert!(why.contains("an elevation needs two points apart"), "{why}");
    commit(&mut r, vec![Edit::DeletePart { id: PartId("frame".into()) }]);
    let why = run(&mut r, "elevation", r#"{"from":[600,0],"to":[600,9]}"#).unwrap_err();
    assert!(why.contains("no part to look at"), "{why}");
}

/// Two quick picks close together are two picks: no drafting tool puts the pen down on a double tap.
#[test]
fn no_drafting_tool_latches_the_pen() {
    let latching = ENTRIES.iter().filter(|e| matches!(&e.kind, Kind::Plug(p) if (p.make)().latching()));
    assert_eq!(latching.map(|e| e.id).collect::<Vec<_>>(), Vec::<&str>::new());
}

/// The views that every project has (V395): each made when it is first asked for, once, and by no hand deleted; one shows all of
/// the solids again when they have grown, until a hand has moved it.
#[test]
fn a_view_that_every_project_has_is_made_once_and_stays_whole() {
    let mut r = rig();
    r.pad.follow_with(follower(|book: &Book, _: Option<&section::Asked>| {
        Some(section::Built { cuts: cut(book), ..Default::default() })
    }));
    r.cmd(r#"{"do":"rename_sheet","sheet":"frame","name":"Section, right"}"#);
    run(&mut r, "view", r#"{"standing":"section_right"}"#).unwrap();
    run(&mut r, "view", r#"{"standing":"back"}"#).unwrap();
    let names = |r: &Rig| made(r).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&r).len(), 2);
    assert!(
        names(&r).contains(&"Section, right (view)".into()) && names(&r).contains(&"Back".into()),
        "{:?}",
        names(&r)
    );
    assert!(run(&mut r, "view", r#"{"standing":"back"}"#).unwrap_err().contains("there already: Back"));
    assert!(run(&mut r, "view", r#"{"standing":"up"}"#).unwrap_err().contains("top, front, back, left, right, "));

    let back = views(r.pad.book()).find(|(s, ..)| s.head.name == "Back").unwrap().0.id();
    let delete = json::from_str(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, back.0)).unwrap();
    assert!(r.pad.command(delete).unwrap_err().to_string().contains("every project has this view"));
    assert_eq!(names(&r).len(), 2);

    // Its middle is that of what it shows, here a bar as long as the outline is wide; the opening is no part of the solid and goes, as it
    // would stand there too.
    commit(&mut r, vec![Edit::Delete { sheet: sid("frame"), id: ItemId("opening".into()) }]);
    let select = |r: &mut Rig, id: &str| r.cmd(&format!(r#"{{"do":"select","sheet":"{id}"}}"#));
    let middle = |r: &Rig| r.pad.viewport().centre.x.round();
    select(&mut r, &back.0);
    assert_eq!(middle(&r), 600.0);
    select(&mut r, "frame");
    widen(&mut r, 1100.0);
    widen(&mut r, 1000.0);
    select(&mut r, &back.0);
    assert_eq!(middle(&r), 500.0, "opened again, it shows what there is now");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((r.pad.active_sheet(), middle(&r)), (&back, 550.0), "and in hand it goes with the model");
    r.pad.wheel(p(10.0, 10.0), p(40.0, 0.0), Default::default(), 0.0);
    let moved = middle(&r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(middle(&r), moved, "a hand has moved it");
}

/// The call names the views that have a drawing by their ids in the one table, in its order (V425).
#[test]
fn a_call_opens_each_view_of_the_table_that_has_a_drawing() {
    let schema =
        ludwig_drafting::ARGUMENTS.rows.iter().flat_map(|r| r.fields).find(|(name, _)| *name == "standing").unwrap().1;
    let ids: Vec<String> = VIEWS.iter().filter(|v| v.stands().is_some()).map(|v| format!("\"{}\"", v.id)).collect();
    assert!(schema.contains(&format!("[{}]", ids.join(","))), "{schema}");
    for view in VIEWS {
        let mut r = rig();
        let made = run(&mut r, "view", &format!(r#"{{"standing":"{}"}}"#, view.id));
        let Some((side, seen)) = view.stands() else {
            assert!(made.is_err(), "{} has no drawing", view.id);
            continue;
        };
        made.unwrap();
        let sheet = r.pad.book().sheets.iter().find(|s| s.head.stands == Some(side)).unwrap();
        assert_eq!((sheet.head.name.as_str(), sheet.head.shows.map(|h| h.seen)), (view.name, Some(seen)));
    }
}
