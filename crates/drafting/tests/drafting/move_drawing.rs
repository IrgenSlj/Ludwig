//! Move drawing (V169): a drawing goes to another height or stands upright, by hand and by call, and it and the solids drawn on it
//! go as one.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Part, SheetId, SheetKind};
use ludwig_book::section::Shows;
use ludwig_book::{Point2, Point3, placed};
use ludwig_sketchbook::pad::Request;

fn ask(r: &mut Rig, row: &str, args: &str) -> Result<Vec<String>, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map_err(|why| why.to_string())?;
    let (id, notes) = r.pad.proposal().map(|p| (p.id.clone(), p.notes.clone())).unwrap();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(notes)
}

fn call(r: &mut Rig, args: &str) -> Vec<String> {
    ask(r, "move_drawing", args).unwrap()
}

fn on(r: &mut Rig, sheet: &str) {
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
}

/// A block of these corners on a drawing, from this height over it to that one, by its name.
fn block(r: &mut Rig, sheet: &str, name: &str, [a, b]: [[f64; 2]; 2], [foot, top]: [f64; 2]) {
    on(r, sheet);
    ask(r, "rectangle", &format!(r#"{{"corners":[{a:?},{b:?}]}}"#)).unwrap();
    let line = r.pad.book().sheet(&sid(sheet)).unwrap().live().last().unwrap().meta.id.clone();
    let how = format!(r#""depth":{},"origins":[[0,0,{foot}]]"#, top - foot);
    let args = format!(r#"{{"outline":"{line}","holes":[],{how},"name":"{name}"}}"#);
    ask(r, "extrude", &args).unwrap();
}

fn part<'a>(r: &'a Rig, name: &str) -> &'a Part {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == name).unwrap()
}

fn cut(r: &mut Rig, wall: &str, by: &str) {
    let (wall, by) = (part(r, wall).id().0, part(r, by).id().0);
    ask(r, "subtract", &format!(r#"{{"part":"{wall}","with":["{by}"]}}"#)).unwrap();
}

fn frame(r: &Rig, sheet: &str) -> Frame {
    let Anchor::View { frame, .. } = &r.pad.book().sheet(&sid(sheet)).unwrap().head.anchor else { panic!() };
    *frame
}

fn named(r: &Rig, name: &str) -> String {
    r.pad.book().sheets.iter().find(|s| s.head.name == name).unwrap().id().0
}

/// Three points of a solid's first place, which say where it stands and how it is turned.
fn stands(r: &Rig, name: &str) -> [Point3; 3] {
    let Frame::Plane { origin, u, v } = part(r, name).def.places.first().unwrap().pose.frame else { panic!() };
    [origin, origin + u * 100.0, origin + v * 100.0]
}

/// The same points as they lie to a drawing: on it, and off it.
fn to(r: &Rig, sheet: &str, name: &str) -> [[f64; 3]; 3] {
    let Frame::Plane { origin, u, v } = frame(r, sheet) else { panic!() };
    stands(r, name).map(|p| [u, v, u.cross(v)].map(|axis| (p - origin).dot(axis)))
}

/// Two drawings on the ground. On `frame` a wall with a window, which stands 900 higher, and on `sill` a post.
fn rig() -> Rig {
    let mut r = framed();
    block(&mut r, "sill", "Post", [[5000.0, 0.0], [5200.0, 200.0]], [0.0, 2500.0]);
    block(&mut r, "frame", "Wall", [[2000.0, 0.0], [4000.0, 200.0]], [0.0, 2500.0]);
    block(&mut r, "frame", "Window", [[2500.0, -50.0], [3000.0, 250.0]], [900.0, 1900.0]);
    cut(&mut r, "Wall", "Window");
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r
}

fn told(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn refer(r: &mut Rig, more: &str) {
    r.cmd(&format!(r#"{{"do":"sight","through":[0,0,0],"eye":[0.6,0,0.8],"mm_per_px":2,"take":true{more}}}"#));
}

/// Move drawing by hand, `tabs` ways on from the one it opens in.
fn take(r: &mut Rig, tabs: usize) {
    r.cmd(r#"{"do":"run","id":"move_drawing"}"#);
    (0..tabs).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
}

#[test]
fn a_plan_goes_up_with_its_solids_and_no_other() {
    let mut r = rig();
    let (before, post) = (r.pad.book().clone(), stands(&r, "Post"));
    let was = ["Wall", "Window"].map(|name| stands(&r, name)[0]);
    let notes = call(&mut r, r#"{"level":2800}"#);
    assert_eq!(frame(&r, "frame"), Frame::plan(Point3::new(0.0, 0.0, 2800.0)));
    assert_eq!(frame(&r, "sill"), Frame::plan(Point3::ORIGIN));
    let now = ["Wall", "Window"].map(|name| stands(&r, name)[0]);
    assert_eq!(now, was.map(|p| Point3::new(p.x, p.y, p.z + 2800.0)));
    assert_eq!(stands(&r, "Post"), post);
    assert_eq!(notes, ["takes along Window, Wall"]);
    let lines = |b: &ludwig_book::model::Book| b.sheet(&sid("frame")).unwrap().items.clone();
    assert_eq!(lines(r.pad.book()), lines(&before), "what is drawn keeps its coordinates");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((frame(&r, "frame"), stands(&r, "Wall")[0]), (Frame::plan(Point3::ORIGIN), was[0]));
}

#[test]
fn each_way_by_hand_agrees_with_its_call_to_the_bit() {
    let face = r#"{"kind":"plane","origin":[90,40,30],"u":[0,1,0],"v":[0,0,1]}"#;
    let (a, b, c) = ("[10.1,20,30]", "[10.1,220,30]", "[10.1,60,130.3]");
    let at = |p: &str| format!(r#","at":{p}"#);
    // It opens in the last way, level at a height.
    let ways: [(&str, usize, Vec<String>, String); 6] = [
        ("Z", 0, vec![at(a)], format!(r#""positions":[{a}],"normal":"z""#)),
        ("Face", 1, vec![format!(r#","reference":{face}"#)], format!(r#""frame":{face}"#)),
        ("Edge", 2, vec![format!(r#","reference":[{a},{b}]"#), at(c)], format!(r#""positions":[{a},{b},{c}]"#)),
        ("Points", 3, vec![at(a), at(b), at(c)], format!(r#""positions":[{a},{b},{c}]"#)),
        ("X", 4, vec![at(a)], format!(r#""positions":[{a}],"normal":"x""#)),
        ("Y", 5, vec![at(a)], format!(r#""positions":[{a}],"normal":"y""#)),
    ];
    for (way, tabs, clicks, args) in ways {
        let (mut hand, mut program) = (rig(), rig());
        let was = ["Wall", "Window"].map(|name| to(&hand, "frame", name));
        take(&mut hand, tabs);
        for click in &clicks {
            assert_eq!(frame(&hand, "frame"), Frame::plan(Point3::ORIGIN), "{way}: before its last pick");
            refer(&mut hand, click);
        }
        call(&mut program, &format!("{{{args}}}"));
        assert_ne!(frame(&hand, "frame"), Frame::plan(Point3::ORIGIN), "{way}: {}", told(&hand));
        assert_eq!(frame(&hand, "frame"), frame(&program, "frame"), "{way}");
        for (name, was) in ["Wall", "Window"].into_iter().zip(was) {
            assert_eq!(stands(&hand, name), stands(&program, name), "{way}: {name}");
            let now = to(&hand, "frame", name);
            let far = now.iter().flatten().zip(was.iter().flatten()).map(|(a, b)| (a - b).abs());
            assert!(far.fold(0.0, f64::max) < 1e-9, "{way}: {name} lies on the drawing as it did");
        }
        assert_eq!(told(&hand), "Moved frame; takes along Window, Wall", "{way}");
        assert_eq!(hand.pad.active_sheet().0, "frame", "{way}: the drawing stays in hand");
    }
}

#[test]
fn a_number_typed_is_the_height_or_how_far_along_the_axis() {
    for (tabs, args) in [(0, r#"{"level":2800.5}"#), (4, r#"{"normal":"x","positions":[[2800.5,0,0]]}"#)] {
        let (mut hand, mut program) = (rig(), rig());
        take(&mut hand, tabs);
        hand.cmd(r#"{"do":"typed","text":"2800.5"}"#);
        call(&mut program, args);
        assert_eq!(frame(&hand, "frame"), frame(&program, "frame"), "{args}: {}", told(&hand));
        assert_eq!(stands(&hand, "Wall"), stands(&program, "Wall"), "{args}");
    }
}

/// An elevation seen from the west has its normal along -x. Going further east it is still seen from the west.
/// A height is for what lies level: an elevation would fall over, with its solids. A plane still lays it down.
#[test]
fn a_height_does_not_lay_an_upright_drawing_flat() {
    let mut r = rig();
    call(&mut r, r#"{"normal":"y","positions":[[0,300,0]]}"#);
    let (was, wall) = (frame(&r, "frame"), stands(&r, "Wall"));
    let why = ask(&mut r, "move_drawing", r#"{"level":2800}"#).unwrap_err();
    assert!(why.contains("stands upright"), "{why}");
    take(&mut r, 0);
    r.cmd(r#"{"do":"typed","text":"2800"}"#);
    assert!(told(&r).contains("stands upright"), "{}", told(&r));
    assert_eq!((frame(&r, "frame"), stands(&r, "Wall")), (was, wall));
    call(&mut r, r#"{"normal":"z","positions":[[0,0,2800]]}"#);
    assert!(frame(&r, "frame").is_plan());
}

#[test]
fn a_drawing_that_is_parallel_already_keeps_its_axes() {
    let mut r = rig();
    let west = r#"{"kind":"plane","origin":[0,500,100],"u":[0,-1,0],"v":[0,0,1]}"#;
    call(&mut r, &format!(r#"{{"frame":{west}}}"#));
    let Frame::Plane { u, v, .. } = frame(&r, "frame") else { panic!() };
    call(&mut r, r#"{"normal":"x","positions":[[1200.3,9,9]]}"#);
    assert_eq!(frame(&r, "frame"), Frame::Plane { origin: Point3::new(1200.3, 500.0, 100.0), u, v });
}

#[test]
fn alone_it_leaves_its_solids_by_hand_too() {
    let (mut hand, mut program) = (rig(), rig());
    let was = stands(&hand, "Wall");
    assert_eq!(call(&mut program, r#"{"level":2800,"alone":true}"#), Vec::<String>::new());
    take(&mut hand, 0);
    hand.cmd(r#"{"do":"typed","text":"Leave its solids"}"#);
    assert!(hand.pad.chrome().talk.wants.ends_with("its solids stay"), "{}", hand.pad.chrome().talk.wants);
    hand.cmd(r#"{"do":"typed","text":"2800"}"#);
    for r in [&hand, &program] {
        assert_eq!(frame(r, "frame"), Frame::plan(Point3::new(0.0, 0.0, 2800.0)));
        assert_eq!(stands(r, "Wall"), was);
    }
}

#[test]
fn what_shapes_a_solid_goes_with_that_wherever_it_is_drawn() {
    let mut r = rig();
    block(&mut r, "sill", "Hatch", [[3200.0, -50.0], [3600.0, 250.0]], [0.0, 2000.0]);
    cut(&mut r, "Wall", "Hatch");
    on(&mut r, "frame");
    let (hatch, post) = (stands(&r, "Hatch")[0], stands(&r, "Post"));
    call(&mut r, r#"{"level":2800}"#);
    assert_eq!(stands(&r, "Hatch")[0], Point3::new(hatch.x, hatch.y, 2800.0), "drawn elsewhere, it cuts the wall");
    assert_eq!(stands(&r, "Post"), post);
    on(&mut r, "sill");
    let hatch = stands(&r, "Hatch");
    let notes = call(&mut r, r#"{"level":-500}"#);
    assert_eq!(stands(&r, "Hatch"), hatch, "it stays with the wall it cuts");
    assert_eq!(stands(&r, "Post")[0].z, -500.0);
    assert_eq!(notes, ["takes along Post", "Hatch stays, for it shapes Wall too"]);
}

#[test]
fn the_tracing_paper_over_a_drawing_goes_along() {
    let mut r = rig();
    let anchor = r.pad.book().sheet(&sid("sill")).unwrap().head.anchor.clone();
    let trace =
        |id: &str| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Trace, anchor: anchor.clone() };
    let above = |id: &str, of: &str| Edit::MoveSheet { sheet: sid(id), above: Some(sid(of)) };
    commit(&mut r, vec![trace("low"), trace("high"), above("low", "frame"), above("high", "sill")]);
    let over = |r: &Rig, id: &str| -> Vec<SheetId> {
        placed::stack(r.pad.book(), &sid(id)).unwrap().1.iter().map(|s| s.id()).collect()
    };
    assert_eq!((over(&r, "frame"), over(&r, "sill")), (vec![sid("low")], vec![sid("high")]));
    on(&mut r, "low");
    call(&mut r, r#"{"level":2800}"#);
    let heights = ["frame", "low", "sill", "high"].map(|id| frame(&r, id).to_world(Point2::new(0.0, 0.0)).unwrap().z);
    assert_eq!(heights, [2800.0, 2800.0, 0.0, 0.0], "from the tracing paper too");
}

#[test]
fn a_floor_plan_goes_up_and_does_not_stand_up() {
    let mut r = rig();
    ask(&mut r, "floor_plan", r#"{"name":"Cut","level":1000}"#).unwrap();
    let cut = named(&r, "Cut");
    assert!(r.pad.book().sheet(&sid(&cut)).unwrap().head.shows.is_some_and(|s: Shows| s.beyond));
    on(&mut r, &cut);
    call(&mut r, r#"{"level":1500}"#);
    assert_eq!(frame(&r, &cut), Frame::plan(Point3::new(0.0, 0.0, 1500.0)));
    let why = ask(&mut r, "move_drawing", r#"{"normal":"x","positions":[[0,0,0]]}"#).unwrap_err();
    assert!(why.contains("keeps its direction"), "{why}");
}

#[test]
fn what_stands_nowhere_is_refused_and_says_why() {
    let mut r = rig();
    for (args, says) in [
        ("{}", "level"),
        (r#"{"level":0}"#, "lies there already"),
        (r#"{"level":100,"normal":"z","positions":[[0,0,1]]}"#, "level"),
        (r#"{"normal":"x"}"#, "plane"),
        (r#"{"positions":[[0,0,0],[1000,0,0],[2000,0,0]]}"#, "three distinct points"),
        (r#"{"frame":{"kind":"camera","eye":[0,0,0],"forward":[0,1,0],"up":[0,0,1],"half_height":0.5}}"#, "camera"),
    ] {
        let why = ask(&mut r, "move_drawing", args).unwrap_err();
        assert!(why.contains(says), "{args}: {why}");
    }
    ask(&mut r, "new_sheet", r#"{"name":"Plans","format":"A3"}"#).unwrap();
    let page = named(&r, "Plans");
    on(&mut r, &page);
    assert!(ask(&mut r, "move_drawing", r#"{"level":100}"#).unwrap_err().contains("model mm"));
}
