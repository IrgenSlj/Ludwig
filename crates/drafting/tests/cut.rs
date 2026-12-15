mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::edit::{self, Edit, History, Stamp};
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{self, Body, ItemId, Place};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::paint::Geom;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, path};

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn tap(rig: &mut Rig, p: Point2) {
    let at = rig.pad.viewport().to_screen(p);
    rig.ev(Phase::Down, at);
    rig.ev(Phase::Up, at);
    rig.t += 700.0;
    rig.pad.tick(rig.t);
}

fn args(item: &str, span: usize, near: Point2, boundaries: &str) -> json::Value {
    json::parse(&format!(
        r#"{{"pick":{{"curve":{{"item":"{item}","span":{span}}},"near":{}}}{boundaries}}}"#,
        json::to_string(&near)
    ))
    .unwrap()
}

fn place(rig: &mut Rig, action: &str, args: &json::Value) -> ItemId {
    let proposal = rig.pad.call(action, args, vec![]).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    let item = proposal.made().next().unwrap().0.clone();
    rig.pad.commit_proposal(base, &id).unwrap();
    item
}

fn segment(rig: &mut Rig, a: Point2, b: Point2) -> ItemId {
    let args = json::parse(&format!(r#"{{"refs":{}}}"#, json::to_string(&[a, b]))).unwrap();
    place(rig, "line", &args)
}

fn geometry<'a>(rig: &'a Rig, id: &ItemId) -> &'a Path {
    path(rig.sheet().item(id).unwrap())
}

#[test]
fn quick_trim_previews_and_commits_the_same_atomic_split_as_a_typed_call() {
    let fixture = || {
        let mut r = rig();
        let a = segment(&mut r, Point2::new(0.0, -10.0), Point2::new(100.0, -10.0));
        let b = segment(&mut r, Point2::new(25.0, -20.0), Point2::new(25.0, -5.0));
        let c = segment(&mut r, Point2::new(75.0, -20.0), Point2::new(75.0, -5.0));
        (r, a, b, c)
    };
    let (mut hand, target, a, b) = fixture();
    let (mut typed, _, _, _) = fixture();
    let pick = Point2::new(55.0, -10.0);
    let bounds = format!(r#","boundaries":[{{"item":"{}"}},{{"item":"{}"}}]"#, a.0, b.0);
    let proposal = typed.pad.call("trim", &args(&target.0, 0, pick, &bounds), vec![]).unwrap();
    assert_eq!(proposal.changed[0].id, target);
    let second = proposal.made().next().unwrap().0.clone();
    let (base, id) = (proposal.base, proposal.id.clone());
    typed.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(geometry(&typed, &target).end(), Point2::new(25.0, -10.0));
    assert_eq!(geometry(&typed, &second).start(), Point2::new(75.0, -10.0));
    assert_eq!(hand.sheet().live().count(), 6);

    hand.cmd(r#"{"do":"pick","tool":"trim"}"#);
    hand.ev(Phase::Move, hand.pad.viewport().to_screen(pick));
    let preview = hand.pad.take_scene().draft.unwrap();
    assert_eq!(preview.hidden.len(), 1);
    let preview_path = |i: usize| match &preview.parts[i].geom {
        Geom::Path { path, .. } => path,
        _ => panic!("a retained path"),
    };
    tap(&mut hand, pick);
    for (i, id) in [&target, &second].into_iter().enumerate() {
        assert_eq!(geometry(&hand, id), geometry(&typed, id));
        assert_eq!(geometry(&hand, id), preview_path(i));
    }

    let book = hand.pad.book().to_json();
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(geometry(&hand, &target).end(), Point2::new(100.0, -10.0));
    assert!(hand.sheet().item(&second).unwrap().meta.deleted);
    hand.cmd(r#"{"do":"redo"}"#);
    assert_eq!(geometry(&hand, &second), preview_path(1));
    typed.pad.command(Command::Load { book }).unwrap();
    assert_eq!(geometry(&typed, &second), preview_path(1));
}

#[test]
fn trimming_a_closed_path_joins_the_surviving_spans_and_trimming_a_circle_opens_it() {
    let mut r = rig();
    let poly = r#"{"corners":[[150,-40],[250,60]]}"#;
    let rectangle = place(&mut r, "rectangle", &json::parse(poly).unwrap());
    let circle_args = r#"{"center":[400,50],"radius":10}"#;
    let circle = place(&mut r, "circle", &json::parse(circle_args).unwrap());
    segment(&mut r, Point2::new(180.0, -50.0), Point2::new(180.0, -30.0));
    segment(&mut r, Point2::new(210.0, -50.0), Point2::new(210.0, -30.0));
    segment(&mut r, Point2::new(406.0, 30.0), Point2::new(406.0, 80.0));
    for (item, pick) in [(&rectangle, Point2::new(200.0, -40.0)), (&circle, Point2::new(410.0, 50.0))] {
        let proposal = r.pad.call("trim", &args(&item.0, 0, pick, ""), vec![]).unwrap();
        assert_eq!(proposal.changed[0].id, *item);
        assert!(proposal.made().next().is_none());
        let (base, id) = (proposal.base, proposal.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    }
    let open = geometry(&r, &rectangle);
    assert_eq!(open.start(), Point2::new(210.0, -40.0));
    assert_eq!(open.end(), Point2::new(180.0, -40.0));
    assert_eq!(open.curves().len(), 5);
    let open = geometry(&r, &circle);
    assert!(open.circle().is_none());
    let [Curve::Arc(arc)] = open.curves() else { panic!("a single analytic arc") };
    assert!(arc.start().distance(Point2::new(406.0, 58.0)) <= TOL.mm());
    assert!(arc.end().distance(Point2::new(406.0, 42.0)) <= TOL.mm());
}

#[test]
fn a_placed_arc_extends_in_sheet_coordinates_and_undo_restores_its_place() {
    let mut r = rig();
    let arc_args = r#"{"start":[10,0],"center":[0,0],"end":[0,10],"ccw":true}"#;
    let arc = place(&mut r, "arc", &json::parse(arc_args).unwrap());
    let boundary = segment(&mut r, Point2::new(38.0, 50.0), Point2::new(42.0, 50.0));
    let mut book = r.pad.book().clone();
    let original = Place::from([1.0, 0.0, 50.0, 50.0]);
    let edit = Edit::Place { sheet: r.pad.active_sheet().clone(), id: arc.clone(), place: original };
    edit::commit(&mut book, &mut History::default(), vec![edit], Stamp { nonce: 1, at_ms: 2 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    let pick = geometry(&r, &arc).curves()[0].at(0.85);
    let bounds = format!(r#","boundaries":[{{"item":"{}"}}]"#, boundary.0);
    let args = args(&arc.0, 0, original.apply(pick), &bounds);
    let proposal = r.pad.call("extend", &args, vec![]).unwrap();
    assert_eq!(proposal.changed[0].place, Place::IDENTITY);
    let Body::Path(model::Path { path, .. }) = &proposal.changed[0].body else { panic!("an exact path") };
    assert_eq!(path.start(), Point2::new(60.0, 50.0));
    assert_eq!(path.end(), Point2::new(40.0, 50.0));
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(geometry(&r, &arc).end(), Point2::new(40.0, 50.0));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.sheet().item(&arc).unwrap().place, original);
}

#[test]
fn misses_and_bad_boundary_keys_are_read_only() {
    let mut r = rig();
    let stop = segment(&mut r, Point2::new(120.0, -50.0), Point2::new(120.0, -30.0));
    let witness = Point2::new(120.0, -32.0);
    let before = r.pad.book().to_json();
    let revision = r.pad.revision();
    for bounds in ["", r#","boundaries":[]"#, r#","boundaries":[{"item":"missing"}]"#] {
        assert!(r.pad.call("extend", &args(&stop.0, 0, witness, bounds), vec![]).is_err());
    }
    r.cmd(r#"{"do":"pick","tool":"extend"}"#);
    tap(&mut r, witness);
    let notice = r.pad.chrome().notice.expect("the miss has a user-visible cause");
    assert!(notice.text.contains("no usable boundary"), "{}", notice.text);
    assert_eq!(r.pad.book().to_json(), before);
    assert_eq!(r.pad.revision(), revision);
}
