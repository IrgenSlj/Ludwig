//! Line and polyline called with their references as JSON (decision D5): a proposal, then its commit,
//! makes what the hand's picks make, to the bit, ids and pens included.

use crate::rig::{Rig, bits, on, path, typed};
use ludwig_book::grid::{GridDef, GridId, Row};
use ludwig_book::json::{self, FromJson, Value};
use ludwig_book::model::{Body, Definition, Edge, How, Item, ItemId, PartId, Rect};
use ludwig_book::recipe::RecipeId;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{CurveRef, Ref, TOL};
use ludwig_plane::guide::Guide;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Check, InShort, PadError};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// [`crate::rig::typed`] as a program writes it.
const TYPED: &str = r#"{"on":"end","curve":{"item":"wall"},"t":0},
    {"on":"intersection","a":{"item":"wall"},"b":{"item":"beam","span":0},"t1":0.5,"t2":0.5},
    {"on":"centre","curve":{"item":"arc"}},
    {"on":"end","curve":{"item":"beam"},"t":1}"#;

fn args(text: &str) -> Value {
    json::parse(text).unwrap()
}

/// Calls a row and commits its proposal.
fn call(r: &mut Rig, id: &str, text: &str, checks: Vec<Check>) -> bool {
    let p = r.pad.call(id, &args(text), checks).unwrap();
    let (base, id, ok) = (p.base, p.id.clone(), p.ok());
    r.pad.commit_proposal(base, &id).unwrap();
    ok
}

fn same(hand: &[Item], called: &[Item]) {
    assert_eq!(hand.len(), called.len());
    for (h, c) in hand.iter().zip(called) {
        assert_eq!(h.meta.id, c.meta.id);
        assert_eq!(h.pen(), c.pen());
        assert_eq!(bits(path(h)), bits(path(c)), "{}", h.meta.id);
        let scale = |i: &Item| match &i.body {
            Body::Path(p) => p.scale.to_bits(),
            _ => unreachable!(),
        };
        assert_eq!(scale(h), scale(c));
    }
}

#[test]
fn a_line_called_is_the_hand_to_the_bit() {
    let mut hand = rig();
    let points = ludwig_drafting::refs::points(&hand.curves(), &typed(), TOL).unwrap();
    hand.cmd(r#"{"do":"pick","tool":"line"}"#);
    for &p in points.iter().chain([&points[0]]) {
        hand.pick(p);
    }
    let first = hand.drawn()[0].meta.id.clone();
    let mut called = rig();
    let close = format!(r#",{{"on":"end","curve":{{"item":"{first}"}},"t":0}}"#);
    let wall = points[0].distance(points[1]);
    let checks =
        vec![Check::Length { item: 0, length: wall }, Check::Length { item: 3, length: points[3].distance(points[0]) }];
    assert!(call(&mut called, "line", &format!(r#"{{"refs":[{TYPED}{close}]}}"#), checks));
    same(&hand.drawn(), &called.drawn());
}

#[test]
fn a_polyline_called_is_the_hand_to_the_bit() {
    let mut hand = rig();
    let points = ludwig_drafting::refs::points(&hand.curves(), &typed(), TOL).unwrap();
    hand.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for &p in points.iter().chain([&points[0]]) {
        hand.pick(p);
    }
    let mut called = rig();
    call(&mut called, "polyline", &format!(r#"{{"refs":[{TYPED}],"closed":true}}"#), Vec::new());
    same(&hand.drawn(), &called.drawn());
    assert!(path(&called.drawn()[0]).closed());
}

#[test]
fn each_advertised_example_is_a_successful_dry_call() {
    use ludwig_book::edit::{self, Edit, History, Stamp};
    use ludwig_book::family::{Family, Move, Named, Type, Values};
    use ludwig_book::frame::Frame;
    use ludwig_book::model::{Anchor, ItemId, Path, SheetId, SheetKind};
    use ludwig_plane::path::{Path as PlanePath, Span};
    use ludwig_sketchbook::pad::Command;

    let mut r = rig();
    let mut book = r.pad.book().clone();
    let stop = Edit::Add {
        sheet: r.pad.active_sheet().clone(),
        id: ItemId("stop".into()),
        pen: r.pad.style().pen,
        layer: None,
        body: Body::Path(Path::new(
            ludwig_drafting::refs::segment(r.at(220.0, -20.0), r.at(220.0, 20.0), TOL).unwrap(),
            1.0,
        )),
    };
    // A closed room about the boundary example's point.
    let corners = [(40.0, 40.0), (60.0, 40.0), (60.0, 60.0), (40.0, 60.0), (40.0, 40.0)];
    let spans: Vec<_> = corners[1..].iter().map(|&(x, y)| Span::Line { to: Point2::new(x, y) }).collect();
    let room = Edit::Add {
        sheet: r.pad.active_sheet().clone(),
        id: ItemId("room".into()),
        pen: r.pad.style().pen,
        layer: None,
        body: Body::Path(Path::new(PlanePath::new(Point2::new(40.0, 40.0), &spans, TOL).unwrap(), 1.0)),
    };
    // A line on from the wall, which the join example makes one with it.
    let end = path(r.sheet().item(&ItemId("wall".into())).unwrap()).end();
    let up = Point2::new(end.x, end.y + 50.0);
    let next = Edit::Add {
        sheet: r.pad.active_sheet().clone(),
        id: ItemId("next".into()),
        pen: r.pad.style().pen,
        layer: None,
        body: Body::Path(Path::new(ludwig_drafting::refs::segment(end, up, TOL).unwrap(), 1.0)),
    };
    // A bay over the room's corner, which the combine example makes one with it.
    let side =
        [(80.0, 50.0), (80.0, 80.0), (50.0, 80.0), (50.0, 50.0)].map(|(x, y)| Span::Line { to: Point2::new(x, y) });
    let bay = Edit::Add {
        sheet: r.pad.active_sheet().clone(),
        id: ItemId("bay".into()),
        pen: r.pad.style().pen,
        layer: None,
        body: Body::Path(Path::new(PlanePath::new(Point2::new(50.0, 50.0), &side, TOL).unwrap(), 1.0)),
    };
    // A sheet of paper, which the scissors example parts.
    let paper = Edit::Add {
        sheet: r.pad.active_sheet().clone(),
        id: ItemId("paper".into()),
        pen: r.pad.style().pen,
        layer: None,
        body: Body::Hatch(ludwig_book::collage::piece(
            vec![[(1900.0, 0.0), (2100.0, 0.0), (2100.0, 3000.0)].map(|(x, y)| (Point2::new(x, y), false)).to_vec()],
            Default::default(),
            1.0,
        )),
    };
    // The figure the view example shows, under the page, with a room of its own to extrude.
    let page = r.pad.active_sheet().clone();
    let plan = Edit::AddSheet {
        id: SheetId("plan".into()),
        name: "Plan".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) },
    };
    let Edit::Add { id, pen, layer: None, body, .. } = &room.clone() else { unreachable!() };
    let floor = Edit::Add { sheet: SheetId("plan".into()), id: id.clone(), pen: *pen, layer: None, body: body.clone() };
    let under = Edit::MoveSheet { sheet: SheetId("plan".into()), above: None };
    // The page is a cut sheet, as a title block needs.
    let rect = Some(Rect { min: Point2::new(-200.0, -150.0), max: Point2::new(220.0, 147.0) });
    let cut = Edit::StyleSheet { sheet: page.clone(), paper: None, veil: 0.4, edge: Edge::default(), rect };
    // What the block examples name: two lines to make one of, another block and a copy of it.
    let drawn = |id: &str| Edit::Add {
        sheet: SheetId("plan".into()),
        id: ItemId(id.into()),
        pen: *pen,
        layer: None,
        body: body.clone(),
    };
    let of = SheetId("door-900".into());
    let anchor = ludwig_book::placed::block_anchor(&of, Frame::plan(Default::default()));
    let door = Edit::AddSheet { id: of.clone(), name: "Door 900".into(), kind: SheetKind::Paper, anchor };
    let laid = Edit::Add {
        sheet: SheetId("plan".into()),
        id: ItemId("door".into()),
        pen: *pen,
        layer: None,
        body: Body::View(ludwig_book::model::View::copy(of.clone())),
    };
    let below = Edit::MoveSheet { sheet: of.clone(), above: None };
    // The door is a frame 900 wide, with that width named and one type.
    let sides =
        [(900.0, 0.0), (900.0, 100.0), (0.0, 100.0), (0.0, 0.0)].map(|(x, y)| Span::Line { to: Point2::new(x, y) });
    let frame = Body::Path(Path::new(PlanePath::new(Point2::new(0.0, 0.0), &sides, TOL).unwrap(), 1.0));
    let leaf = Edit::Add { sheet: of.clone(), id: ItemId("frame".into()), pen: *pen, layer: None, body: frame };
    let edge = |span| CurveRef { item: ItemId("frame".into()), span };
    let width = Named {
        name: "width".into(),
        across: vec![edge(3), edge(1)],
        moves: vec![Move::Edge { edge: edge(1), by: 1.0 }],
        least: None,
        most: None,
    };
    let kind = Type { name: "800".into(), values: Values(vec![("width".into(), 810.0)]) };
    let family = Some(Family { values: vec![width], types: vec![kind] });
    let named = Edit::SetFamily { sheet: of, family };
    // What the split example cuts the room along.
    let half = ludwig_drafting::refs::segment(Point2::new(50.0, 30.0), Point2::new(50.0, 70.0), TOL).unwrap();
    let half = Edit::Add {
        sheet: SheetId("plan".into()),
        id: ItemId("line".into()),
        pen: *pen,
        layer: None,
        body: Body::Path(Path::new(half, 1.0)),
    };
    // What the section example cuts.
    let def = Definition {
        name: "Room".into(),
        of: SheetId("plan".into()),
        outline: id.clone(),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Default::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    let other = Edit::AddPart { id: PartId("other".into()), def: def.clone() };
    let part = Edit::AddPart { id: PartId("part".into()), def };
    // What the recipe example runs.
    let text = r#"{"name":"Bay","varies":[{"name":"height","drawn":2500,"goes":[{"step":0,"at":"height"}]}],
        "steps":[{"row":"box","args":{"corners":[[0,0],[300,300]],"height":2500}}]}"#;
    let kept = Edit::AddRecipe { id: RecipeId("bay".into()), def: json::from_str(text).unwrap() };
    let old = GridId("old".into());
    let mut lines = GridDef { name: "Old".into(), ..GridDef::new(Point2::ORIGIN, 0.0) };
    lines.lay(Row::Across, &[0.0, 6000.0]);
    let [grid, gone] = [Edit::AddGrid { id: old.clone(), def: lines }, Edit::DeleteGrid { id: old }];
    edit::commit(
        &mut book,
        &mut History::default(),
        vec![
            stop,
            next,
            bay,
            paper,
            room,
            plan,
            floor,
            under,
            cut,
            drawn("frame"),
            drawn("glass"),
            half,
            door,
            below,
            leaf,
            named,
            laid,
            part,
            other,
            grid,
            gone,
            kept,
        ],
        Stamp { nonce: 1, at_ms: 2 },
    )
    .unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    assert_eq!(r.pad.active_sheet(), &page);
    let before = r.pad.book().to_json();
    let base = r.pad.revision();
    for (entry, call) in ENTRIES.iter().filter_map(|entry| entry.call().map(|call| (entry, call))) {
        let args = json::parse(call.example).unwrap();
        assert!(matches!(args, json::Value::Obj(_)), "{}", entry.id);
        // Each is written for a page, a figure or a block: one of the three takes it.
        let mut why = Vec::new();
        let taken = [&*page.0, "plan", "door-900"].into_iter().any(|sheet| {
            r.pad.command(Command::Select { sheet: sheet.into() }).unwrap();
            let said = if call.reads() {
                r.pad.measure(entry.id, &args).map(|values| assert!(!values.is_empty(), "{}", entry.id))
            } else {
                r.pad.call(entry.id, &args, vec![]).map(|proposal| assert!(proposal.ok() && proposal.base == base))
            };
            said.map_err(|e| why.push(format!("{sheet}: {e}"))).is_ok()
        });
        assert!(taken, "{}: {why:?}", entry.id);
        assert_eq!(r.pad.revision(), base);
        assert_eq!(r.pad.book().to_json(), before);
    }
}

#[test]
fn every_construction_reads_as_the_snap_names_it() {
    let g = |x, deg| Guide { through: Point2::new(x, 2.0), deg };
    let cases = [
        (r#"[1.5,-2]"#, Ref::At(Point2::new(1.5, -2.0))),
        (r#"{"on":"middle","curve":{"item":"wall","span":2}}"#, Ref::On(On::Middle { curve: on("wall", 2) })),
        (
            r#"{"on":"quadrant","curve":{"item":"arc"},"quarter":3}"#,
            Ref::On(On::Quadrant { curve: on("arc", 0), quarter: 3 }),
        ),
        (
            r#"{"on":"perpendicular","curve":{"item":"wall"},"from":[1,2],"t":0.25}"#,
            Ref::On(On::Perpendicular { curve: on("wall", 0), from: Point2::new(1.0, 2.0), t: 0.25 }),
        ),
        (
            r#"{"on":"tangent","curve":{"item":"arc"},"from":[1,2],"t":0.75}"#,
            Ref::On(On::Tangent { curve: on("arc", 0), from: Point2::new(1.0, 2.0), t: 0.75 }),
        ),
        (r#"{"on":"nearest","curve":{"item":"beam"},"t":0.5}"#, Ref::On(On::Nearest { curve: on("beam", 0), t: 0.5 })),
        (
            r#"{"on":"guides","a":{"through":[0,2],"deg":0},"b":{"through":[5,2],"deg":90}}"#,
            Ref::On(On::Guides { a: g(0.0, 0), b: g(5.0, 90) }),
        ),
        (
            r#"{"on":"guide_curve","guide":{"through":[0,2],"deg":45},"curve":{"item":"arc"},"t":0.5}"#,
            Ref::On(On::GuideCurve { guide: g(0.0, 45), curve: on("arc", 0), t: 0.5 }),
        ),
        (
            r#"{"on":"along","guide":{"through":[3,2],"deg":15},"d":12.5}"#,
            Ref::On(On::Along { guide: g(3.0, 15), d: 12.5 }),
        ),
    ];
    let mut exercised = std::collections::BTreeSet::new();
    for (text, want) in cases {
        assert_eq!(json::from_str::<Ref>(text).unwrap(), want, "{text}");
        if let Some(tag) = json::parse(text).unwrap().get("on") {
            exercised.insert(String::read(tag).unwrap());
        }
    }
    let values = json::parse(&format!("[{TYPED}]")).unwrap();
    for v in values.as_array().unwrap() {
        exercised.insert(String::read(v.get("on").unwrap()).unwrap());
    }
    assert_eq!(exercised, ludwig_drafting::call::reference_kinds().map(str::to_owned).collect());
    let typed: Vec<Ref> = json::from_str(&format!("[{TYPED}]")).unwrap();
    assert_eq!(typed, crate::rig::typed());
    for (text, why) in [
        (r#"{"on":"apex","curve":{"item":"arc"}}"#, "no construction `apex`"),
        (r#"{"on":"quadrant","curve":{"item":"arc"},"quarter":4}"#, "a quarter is 0 to 3"),
        (r#"{"on":"end","curve":{"item":"wall"}}"#, "`t`"),
        (r#"{"on":"along","guide":{"through":[3,2]},"d":1}"#, "guide"),
    ] {
        let e = json::from_str::<Ref>(text).unwrap_err().to_string();
        assert!(e.contains(why), "{text}: {e}");
    }
}

#[test]
fn a_call_that_makes_nothing_says_why() {
    let mut r = rig();
    let refused = |r: &mut Rig, id: &str, text: &str| match r.pad.call(id, &args(text), Vec::new()) {
        Err(PadError::Call(why)) => why,
        other => panic!("{text}: {other:?}"),
    };
    let gone = r#"{"refs":[[0,0],{"on":"middle","curve":{"item":"door"}}]}"#;
    assert_eq!(refused(&mut r, "line", gone), "reference 1 does not resolve on the sheet's curves");
    let twice = r#"{"refs":[[1,1],[2,2],[2,2]]}"#;
    assert_eq!(refused(&mut r, "line", twice), "segment 1 is refused: its ends are the same point");
    let two = r#"{"refs":[[1,1],[2,2]],"closed":true}"#;
    assert_eq!(refused(&mut r, "polyline", two), "too few points");
    assert!(refused(&mut r, "line", r#"{"refs":[[1,1],{"on":"end"}]}"#).contains("refs"));
    assert!(refused(&mut r, "polyline", r#"{"points":[]}"#).contains("refs"));
    assert!(r.drawn().is_empty() && r.pad.proposal().is_none());
}

/// A row that only changes items is checked on those: a small model that moved a beam and checked its length was told
/// `"is":null`, and gave up (OC11e).
#[test]
fn a_check_reads_what_a_call_changes_when_it_makes_nothing() {
    let mut r = rig();
    let beam = path(r.sheet().item(&ItemId("beam".into())).unwrap()).curves().iter().map(|c| c.length()).sum::<f64>();
    let by = |item: usize, length: f64| vec![Check::Length { item, length }];
    let moved = args(r#"{"items":["beam"],"base":[0,0],"target":[10,0]}"#);
    let p = r.pad.call("move", &moved, by(0, beam)).unwrap();
    assert!(p.ok(), "{}", json::to_string(p));
    // One that is wrong says what it is, and one of an item that is not there says which there are.
    let p = r.pad.call("move", &moved, by(0, beam + 1.0)).unwrap();
    assert!(!p.ok() && json::to_string(p).contains(r#""ok":false"#) && !json::to_string(p).contains(r#""why""#));
    let p = json::to_string(r.pad.call("move", &moved, by(1, beam)).unwrap());
    assert!(p.contains(r#""why":"no item 1: the call changes 1 item, counted from 0""#), "{p}");
    // A copy is made, so the check is of it and not of what stays.
    let copy = args(r#"{"items":["beam"],"base":[0,0],"target":[10,0]}"#);
    assert!(r.pad.call("copy", &copy, by(0, beam)).unwrap().ok());
    let gone = json::to_string(r.pad.call("delete", &args(r#"{"items":["beam"]}"#), by(0, beam)).unwrap());
    assert!(gone.contains(r#""why":"the call makes and changes no item: leave the check out""#), "{gone}");
}

/// What a call makes is told once and in short, as a look at the sheet tells it, and what it changes with where it was: a
/// model read every point of every path twice for a copy (OC11f).
#[test]
fn a_proposal_tells_what_it_makes_and_changes_in_short() {
    let mut r = rig();
    let corners = args(r#"{"corners":[[0,0],[300,200]]}"#);
    let record = |r: &mut Rig, id: &str, with: &Value| json::to_string(&InShort(r.pad.call(id, with, vec![]).unwrap()));
    let said = record(&mut r, "rectangle", &corners);
    assert!(said.contains(r#""shape":"closed","corners":4,"box":[0,0,300,200],"length":1000.0}]"#), "{said}");
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[300,200]]}"#, vec![]);
    let id = r.drawn()[0].meta.id.clone();
    let by = args(&format!(r#"{{"items":["{id}"],"base":[0,0],"target":[50,0]}}"#));
    let said = record(&mut r, "copy", &by);
    assert!(said.contains(r#""box":[50,0,350,200]"#) && !said.contains("changed") && !said.contains("spans"), "{said}");
    let said = record(&mut r, "move", &by);
    assert!(said.contains(r#""was":[0,0,300,200],"shape":"closed","corners":4,"box":[50,0,350,200]"#), "{said}");
    // Of many, the first are told and the others named.
    let said =
        record(&mut r, "array", &args(&format!(r#"{{"items":["{id}"],"columns":13,"rows":1,"spacing":[400,0]}}"#)));
    assert_eq!((said.matches(r#""box""#).count(), said.matches(r#"{"id""#).count()), (8, 12), "{said}");
}

#[test]
fn move_and_copy_by_hand_match_snapped_calls_and_undo_as_one_edit() {
    for command in ["move", "copy"] {
        let mut hand = rig();
        let mut called = rig();
        let wall = ludwig_book::model::ItemId("wall".into());
        let points = ludwig_drafting::refs::points(&hand.curves(), &typed(), TOL).unwrap();
        let original = hand.pad.book().clone();
        hand.cmd(r#"{"do":"pick","tool":"select"}"#);
        hand.pick(hand.at(-130.0, 0.0));
        assert_eq!(hand.pad.chrome().status.selected, 1);
        hand.cmd(&format!(r#"{{"do":"pick","tool":"{command}"}}"#));
        hand.pick(points[0]);
        hand.ev(ludwig_sketchbook::gesture::Phase::Move, hand.pad.viewport().to_screen(points[3]));
        assert!(hand.take_draft().is_some_and(|p| p.iter().any(|part| part.colour != ludwig_sketchbook::tool::GUIDE)));
        assert_eq!(hand.pad.book(), &original);
        hand.cmd(r#"{"do":"cancel"}"#);
        assert_eq!(hand.pad.book(), &original);
        assert_eq!(hand.pad.chrome().tool, "select");
        hand.cmd(&format!(r#"{{"do":"pick","tool":"{command}"}}"#));
        hand.pick(points[0]);
        hand.pick(points[3]);

        let args = r#"{"items":["wall"],"base":{"on":"end","curve":{"item":"wall"},"t":0},
                      "target":{"on":"end","curve":{"item":"beam"},"t":1}}"#;
        assert!(call(&mut called, command, args, Vec::new()));
        same(&hand.drawn(), &called.drawn());
        let first = |r: &Rig| path(r.sheet().item(&wall).unwrap()).start();
        same(&[hand.sheet().item(&wall).unwrap().clone()], &[called.sheet().item(&wall).unwrap().clone()]);
        if command == "move" {
            assert!(first(&hand).distance(points[3]) < ludwig_math::tol::RESOLUTION);
            assert!(hand.drawn().is_empty());
        } else {
            assert_eq!(first(&hand), points[0]);
            assert!(path(&hand.drawn()[0]).start().distance(points[3]) < ludwig_math::tol::RESOLUTION);
        }
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.drawn().is_empty());
        assert_eq!(first(&hand), points[0]);
    }
}

/// A thing is moved by a drag, and turned by one: the turn starts where the drag does, so nothing jumps at the first move.
#[test]
fn a_drag_moves_and_turns_from_where_it_starts() {
    let wall = ludwig_book::model::ItemId("wall".into());
    let at = |r: &Rig| path(r.sheet().item(&wall).unwrap()).start();
    let dragged = |id: &str, pivot: Option<[f64; 2]>, [from, to]: [[f64; 2]; 2]| {
        let mut r = rig();
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.pick(r.at(-130.0, 0.0));
        r.cmd(&format!(r#"{{"do":"pick","tool":"{id}"}}"#));
        if let Some([x, y]) = pivot {
            r.pick(r.at(x, y));
        }
        let [from, to] = [from, to].map(|[x, y]| r.at(x, y));
        let was = at(&r);
        r.drag(from, to);
        assert_eq!(r.pad.chrome().current, "select", "{id}: one drag does it");
        (was, at(&r))
    };
    let (was, now) = dragged("move", None, [[-130.0, 300.0], [-130.0, 400.0]]);
    assert!((now.y - was.y).abs() > 1.0 && (now.x - was.x).abs() < 1e-6, "{was:?} {now:?}");
    let pivot = [-50.0, 0.0];
    let (was, now) = dragged("rotate", Some(pivot), [[250.0, 300.0], [-350.0, 300.0]]);
    let r = rig();
    let c = r.at(pivot[0], pivot[1]);
    let (a, b) = (was - c, now - c);
    assert!(a.dot(b).abs() < 1e-6 * a.length() * b.length() && a.cross(b) > 0.0, "a quarter turn: {a:?} {b:?}");
}

#[test]
fn a_snapped_quarter_turn_matches_the_numeric_call_and_undoes_in_one_step() {
    let mut hand = rig();
    let mut batch = rig();
    let pivot = hand.at(-50.0, 0.0);
    let north = hand.at(-50.0, 150.0);
    let wall = ludwig_book::model::ItemId("wall".into());
    let original = hand.sheet().item(&wall).unwrap().clone();
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    hand.pick(hand.at(-130.0, 0.0));
    hand.cmd(r#"{"do":"pick","tool":"rotate"}"#);
    hand.pick(pivot);
    hand.pick(hand.at(100.0, 0.0));
    hand.ev(ludwig_sketchbook::gesture::Phase::Move, hand.pad.viewport().to_screen(north));
    assert!(hand.take_draft().is_some_and(|p| p.iter().any(|part| part.colour != ludwig_sketchbook::tool::GUIDE)));
    assert_eq!(hand.sheet().item(&wall), Some(&original));
    hand.pick(north);

    let args = r#"{"items":["wall"],"base":{"on":"intersection","a":{"item":"wall"},"b":{"item":"beam"},"t1":0.5,"t2":0.5},"degrees":90}"#;
    let request = json::parse(args).unwrap();
    let p = batch.pad.call("rotate", &request, Vec::new()).unwrap().clone();
    assert_eq!(p.changed.len(), 1);
    assert_eq!(p.changed[0].id, wall);
    assert_eq!(batch.sheet().item(&wall), Some(&original));
    batch.pad.commit_proposal(p.base, &p.id).unwrap();

    let moved = hand.sheet().item(&wall).unwrap();
    assert_ne!(path(moved), path(&original));
    assert_eq!(path(moved).start().x, path(moved).end().x);
    assert_eq!(bits(path(moved)), bits(path(batch.sheet().item(&wall).unwrap())));
    assert_eq!(moved.body, p.changed[0].body);
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(path(hand.sheet().item(&wall).unwrap()), path(&original));
    let zero = args.replace("90", "360");
    assert!(batch.pad.call("rotate", &json::parse(&zero).unwrap(), Vec::new()).is_err());
}

#[test]
fn mirror_replaces_or_copies_on_the_same_axis_by_hand_and_call() {
    for copy in [false, true] {
        let mut hand = rig();
        let mut batch = rig();
        let id = on("wall", 0).item;
        let original = hand.sheet().item(&id).unwrap().clone();
        hand.cmd(r#"{"do":"pick","tool":"select"}"#);
        hand.pick(hand.at(-130.0, 0.0));
        hand.cmd(r#"{"do":"pick","tool":"mirror"}"#);
        if copy {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        let base = hand.at(-50.0, -150.0);
        let target = hand.at(-50.0, 150.0);
        hand.pick(base);
        hand.ev(ludwig_sketchbook::gesture::Phase::Move, hand.pad.viewport().to_screen(target));
        let scene = hand.pad.take_scene().draft.unwrap();
        assert_eq!(scene.hidden.is_empty(), copy);
        assert_eq!(hand.sheet().item(&id), Some(&original));
        hand.pick(target);

        let json = format!(
            r#"{{"items":["wall"],"base":{{"on":"end","curve":{{"item":"beam"}},"t":0}},
                "target":{{"on":"end","curve":{{"item":"beam"}},"t":1}},"copy":{copy}}}"#
        );
        let p = batch.pad.call("mirror", &args(&json), Vec::new()).unwrap().clone();
        assert_eq!((p.made().count(), p.changed.len()), if copy { (1, 0) } else { (0, 1) });
        batch.pad.commit_proposal(p.base, &p.id).unwrap();

        let result_id = if copy { p.made().next().unwrap().0 } else { &id };
        let result = hand.sheet().item(result_id).unwrap();
        same(std::slice::from_ref(result), std::slice::from_ref(batch.sheet().item(result_id).unwrap()));
        assert!(path(result).start().distance(path(&original).end()) < TOL.mm());
        assert!(path(result).end().distance(path(&original).start()) < TOL.mm());
        hand.cmd(r#"{"do":"undo"}"#);
        assert_eq!(path(hand.sheet().item(&id).unwrap()), path(&original));
        assert!(hand.drawn().is_empty());
    }
}

#[test]
fn mirror_reverses_arc_winding_and_refuses_a_mixed_batch_atomically() {
    let mut r = rig();
    let arc = on("arc", 0).item;
    let original = r.sheet().item(&arc).unwrap().clone();
    let request = r#"{"items":["arc"],"base":[0,0],"target":[10,0]}"#;
    call(&mut r, "mirror", request, Vec::new());
    let reflected = path(r.sheet().item(&arc).unwrap());
    assert_eq!(reflected.start(), path(&original).start());
    let span = reflected.spans().next().unwrap();
    assert!(matches!(span, ludwig_plane::path::Span::Arc { ccw: false, .. }));

    // A pencil's stroke goes along, there and back.
    r.cmd(r#"{"do":"pick","tool":"free"}"#);
    r.drag(r.at(-250.0, -180.0), r.at(-220.0, -120.0));
    let ink = r.drawn().pop().unwrap();
    let ends = |item: &Item| {
        let Body::Stroke(s) = &item.body else { panic!("a stroke") };
        [&s.samples[0], &s.samples[s.samples.len() - 1]].map(|s| item.place.apply(s.at))
    };
    let both = request.replace(r#""arc""#, &format!(r#""arc","{}""#, ink.meta.id));
    call(&mut r, "mirror", &both, Vec::new());
    let there = r.sheet().item(&ItemId(ink.meta.id.clone())).unwrap().clone();
    for (was, now) in ends(&ink).into_iter().zip(ends(&there)) {
        assert!(now.distance(Point2::new(was.x, -was.y)) < 1e-9, "{was:?} {now:?}");
    }
    call(&mut r, "mirror", &both, Vec::new());
    let back = r.sheet().item(&ItemId(ink.meta.id.clone())).unwrap();
    assert!((back.body == ink.body) && ends(back)[1].distance(ends(&ink)[1]) < 1e-9);

    // What is read has a side: with it, nothing is mirrored.
    call(&mut r, "text", r#"{"start":[-250,-180],"text":"Hall","height":10}"#, Vec::new());
    let note = r.drawn().pop().unwrap();
    assert!(matches!(note.body, Body::Note(_)));
    let book = r.pad.book().clone();
    let mixed = request.replace(r#""arc""#, &format!(r#""arc","{}""#, note.meta.id));
    assert!(matches!(
        r.pad.call("mirror", &args(&mixed), Vec::new()),
        Err(PadError::Call(why)) if why.contains("item 1")
    ));
    for invalid in [request.replace("[10,0]", "[0,0]"), request.replace("[10,0]", "[1e200,0]")] {
        assert!(matches!(
            r.pad.call("mirror", &args(&invalid), Vec::new()),
            Err(PadError::Call(why)) if why.contains("mirror axis")
        ));
    }
    assert_eq!(r.pad.book(), &book);
    assert!(r.pad.proposal().is_none());
}

#[test]
fn scale_by_picked_lengths_matches_a_numeric_factor_and_its_preview() {
    let mut hand = rig();
    let mut batch = rig();
    let id = on("wall", 0).item;
    let original = hand.sheet().item(&id).unwrap().clone();
    let pivot = path(&original).start();
    let last = path(&original).end();
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    hand.pick(hand.at(-130.0, 0.0));
    hand.cmd(r#"{"do":"pick","tool":"scale"}"#);
    hand.pick(pivot);
    hand.cmd(r#"{"do":"run","id":"reference"}"#);
    hand.pick(hand.at(-50.0, 0.0));
    hand.ev(ludwig_sketchbook::gesture::Phase::Move, hand.pad.viewport().to_screen(last));
    let draft = hand.pad.take_scene().draft.unwrap();
    assert_eq!(draft.hidden.len(), 1);
    assert_eq!(hand.sheet().item(&id), Some(&original));
    hand.pick(last);

    let json = r#"{"items":["wall"],"base":{"on":"end","curve":{"item":"wall"},"t":0},"factor":2}"#;
    call(&mut batch, "scale", json, Vec::new());
    let scaled = hand.sheet().item(&id).unwrap();
    same(std::slice::from_ref(scaled), std::slice::from_ref(batch.sheet().item(&id).unwrap()));
    assert_eq!(path(scaled).start(), pivot);
    assert_eq!(path(scaled).end(), pivot + (last - pivot) * 2.0);
    let mut parts = draft.parts;
    parts.retain(|p| p.colour != ludwig_sketchbook::tool::GUIDE);
    assert_eq!(parts, ludwig_book::cache::Derived::of(hand.pad.book(), scaled).parts);
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(path(hand.sheet().item(&id).unwrap()), path(&original));

    let book = batch.pad.book().clone();
    for bad in ["0", "-2", "1", "[1,2,3]", "[1,1]", "[2,-1]", r#"2,"factor_y":3"#, "1e-12", "1e12"] {
        let request = args(&json.replace(r#""factor":2"#, &format!(r#""factor":{bad}"#)));
        assert!(batch.pad.call("scale", &request, Vec::new()).is_err(), "{bad}");
    }
    assert_eq!(batch.pad.book(), &book);
    assert!(batch.pad.proposal().is_none());
}

#[test]
fn the_reference_guide_names_every_construction() {
    for kind in ludwig_drafting::call::reference_kinds() {
        assert!(ludwig_drafting::call::REFERENCES.contains(kind), "{kind}");
    }
}
