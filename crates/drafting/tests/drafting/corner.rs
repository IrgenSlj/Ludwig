use crate::rig::{Rig, path};
use ludwig_book::json;
use ludwig_book::model::ItemId;
use ludwig_book::paint::Geom;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn args(a: (&ItemId, usize, Point2), b: (&ItemId, usize, Point2), length: &str) -> json::Value {
    let pick = |(id, span, near): (&ItemId, usize, Point2)| {
        format!(r#"{{"curve":{{"item":"{}","span":{span}}},"near":{}}}"#, id.0, json::to_string(&near))
    };
    json::parse(&format!(r#"{{"picks":[{},{}],{length}}}"#, pick(a), pick(b))).unwrap()
}

fn run(rig: &mut Rig, op: &str, data: &str) -> ItemId {
    let proposal = rig.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap();
    let item = proposal.made().next().unwrap().0.clone();
    let (base, proposal_id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &proposal_id).unwrap();
    item
}

fn geometry<'a>(rig: &'a Rig, id: &ItemId) -> &'a Path {
    path(rig.sheet().item(id).unwrap())
}

#[test]
fn closed_path_fillet_preview_typed_commit_and_reopen_match() {
    let setup = |r: &mut Rig| run(r, "rectangle", r#"{"corners":[[40,-85],[110,-25]]}"#);
    let mut typed = rig();
    let mut pointer = rig();
    let id = setup(&mut typed);
    assert_eq!(id, setup(&mut pointer));
    let before = geometry(&typed, &id).clone();
    let a = (&id, 3, p(40.0, -55.0));
    let b = (&id, 0, p(75.0, -85.0));
    let request = args(a, b, r#""radius":15"#);
    let changed = typed.pad.call("fillet", &request, vec![]).unwrap().changed.clone();
    let reverse = typed.pad.call("fillet", &args(b, a, r#""radius":15"#), vec![]).unwrap();
    assert_eq!(changed, reverse.changed);
    assert!(reverse.made().next().is_none());
    let (base, proposal_id) = (reverse.base, reverse.id.clone());
    typed.pad.commit_proposal(base, &proposal_id).unwrap();

    pointer.cmd(r#"{"do":"pick","tool":"fillet"}"#);
    pointer.pick(a.2);
    pointer.cmd(r#"{"do":"text","text":"15"}"#);
    pointer.ev(Phase::Move, pointer.pad.viewport().to_screen(b.2));
    let draft = pointer.pad.take_scene().draft.unwrap();
    let Geom::Path { path: preview, .. } = &draft.parts[0].geom else { panic!("expected path preview") };
    assert_eq!(draft.hidden.len(), 1);
    assert_eq!(preview, geometry(&typed, &id));
    pointer.pick(b.2);
    let result = geometry(&pointer, &id).clone();
    assert_eq!(result, *preview);
    assert!(result.closed());
    assert_eq!(result.curves().len(), 5);
    assert_eq!(&result.curves()[1..3], &before.curves()[1..3]);
    let Curve::Arc(fillet) = result.curves()[4] else { panic!("expected closing fillet") };
    assert_eq!(fillet.radius(), 15.0);
    assert_eq!(fillet.center(), p(55.0, -70.0));
    let book = pointer.pad.book().to_json();
    pointer.cmd(r#"{"do":"undo"}"#);
    assert_eq!(geometry(&pointer, &id), &before);
    pointer.cmd(r#"{"do":"redo"}"#);
    assert_eq!(geometry(&pointer, &id), &result);
    typed.pad.command(Command::Load { book }).unwrap();
    assert_eq!(geometry(&typed, &id), &result);
}

#[test]
fn separate_paths_preserve_ids_and_pen_and_allow_an_exact_end_setback() {
    let mut r = rig();
    let a = run(&mut r, "polyline", r#"{"refs":[[15,-55],[30,-55],[30,-35]]}"#);
    let b = run(&mut r, "line", r#"{"refs":[[30,-35],[55,-35]]}"#);
    let untouched = geometry(&r, &a).curves()[0];
    let pen = r.sheet().item(&a).unwrap().pen();
    let picks = [(&a, 1, p(30.0, -46.0)), (&b, 0, p(43.0, -35.0))];
    let before = r.pad.book().to_json();
    assert!(r.pad.call("chamfer", &args(picks[0], picks[1], r#""setbacks":[21,4]"#), vec![]).is_err());
    assert_eq!(r.pad.book().to_json(), before);
    let allowed = args(picks[0], picks[1], r#""setbacks":[20,4]"#);
    let proposal = r.pad.call("chamfer", &allowed, vec![]).unwrap();
    let connector = proposal.made().next().unwrap().0.clone();
    assert_eq!(proposal.changed.len(), 2);
    let (base, proposal_id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &proposal_id).unwrap();
    assert_eq!(geometry(&r, &a).curves(), &[untouched]);
    assert_eq!(geometry(&r, &b).start(), p(34.0, -35.0));
    assert_eq!(r.sheet().item(&a).unwrap().pen(), pen);
    let path = geometry(&r, &connector);
    assert!([path.start(), path.end()].contains(&p(30.0, -55.0)));
    assert!([path.start(), path.end()].contains(&p(34.0, -35.0)));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(geometry(&r, &a).curves().len(), 2);
    assert_eq!(geometry(&r, &b).start(), p(30.0, -35.0));
    assert!(r.sheet().item(&connector).unwrap().meta.deleted);
}

#[test]
fn consumed_standalone_span_is_deleted_in_the_same_undo_step() {
    let mut r = rig();
    let a = run(&mut r, "line", r#"{"refs":[[30,-55],[30,-35]]}"#);
    let b = run(&mut r, "line", r#"{"refs":[[30,-35],[62,-35]]}"#);
    let data = args((&a, 0, p(30.0, -46.0)), (&b, 0, p(50.0, -35.0)), r#""radius":300"#);
    let proposal = r.pad.call("fillet", &data, vec![]).unwrap();
    assert_eq!(proposal.removed().collect::<Vec<_>>(), [&a]);
    let record = json::parse(&json::to_string(proposal)).unwrap();
    assert_eq!(record.get("removed"), Some(&json::Value::Arr(vec![json::Value::Str(a.0.clone())])));
    let connector = proposal.made().next().unwrap().0.clone();
    let (base, proposal_id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &proposal_id).unwrap();
    assert!(r.sheet().item(&a).unwrap().meta.deleted);
    assert_eq!(geometry(&r, &b).start(), p(50.0, -35.0));
    let Curve::Arc(arc) = geometry(&r, &connector).curves()[0] else { panic!("expected arc") };
    assert!((arc.radius() - 20.0).abs() < TOL.mm());
    r.cmd(r#"{"do":"undo"}"#);
    assert!(!r.sheet().item(&a).unwrap().meta.deleted);
    assert_eq!(geometry(&r, &b).start(), p(30.0, -35.0));
    assert!(r.sheet().item(&connector).unwrap().meta.deleted);
}

/// Two lines that stop short of their corner, or run past it, meet there in one step: sharp, round and cut off.
#[test]
fn separate_lines_run_on_to_their_corner() {
    let corner = p(80.0, -80.0);
    for (level, upright) in [
        ([p(10.0, -80.0), p(60.0, -80.0)], [p(80.0, -60.0), p(80.0, -20.0)]),
        ([p(60.0, -80.0), p(10.0, -80.0)], [p(80.0, -90.0), p(80.0, -20.0)]),
        ([p(10.0, -80.0), p(95.0, -80.0)], [p(80.0, -20.0), p(80.0, -60.0)]),
    ] {
        for (tool, typed) in [("fillet", "0"), ("fillet", "10"), ("chamfer", "10")] {
            let mut r = rig();
            let line = |r: &mut Rig, [a, b]: [Point2; 2]| {
                run(r, "line", &format!(r#"{{"refs":[[{},{}],[{},{}]]}}"#, a.x, a.y, b.x, b.y))
            };
            let (a, b) = (line(&mut r, level), line(&mut r, upright));
            let before = [&a, &b].map(|id| geometry(&r, id).clone());
            r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
            r.cmd(&format!(r#"{{"do":"text","text":"{typed}"}}"#));
            r.tap(p(30.0, -80.0));
            r.tap(p(80.0, -40.0));
            let whole = |at: Point2| p((at.x * 1e6).round() / 1e6, (at.y * 1e6).round() / 1e6);
            let ends: Vec<Point2> = r
                .drawn()
                .iter()
                .flat_map(|i| path(i).curves().to_vec())
                .flat_map(|c| [whole(c.at(0.0)), whole(c.at(1.0))])
                .collect();
            let off = typed.parse::<f64>().unwrap();
            let wanted = [p(10.0, -80.0), p(80.0, -20.0), p(corner.x - off, corner.y), p(corner.x, corner.y + off)];
            for at in wanted {
                assert!(ends.contains(&at), "{tool} {typed}: {at:?} in {ends:?}");
            }
            assert!(ends.iter().all(|at| wanted.contains(at)), "{tool} {typed}: nothing else: {ends:?}");
            r.cmd(r#"{"do":"undo"}"#);
            assert_eq!([&a, &b].map(|id| geometry(&r, id).clone()), before, "one step");
        }
    }
}

/// A radius the corner has no room for is made smaller; the answer says so, or a program takes the one it asked for as drawn.
#[test]
fn a_radius_that_does_not_fit_is_told() {
    let mut r = rig();
    let a = run(&mut r, "polyline", r#"{"refs":[[0,0],[100,0],[100,50]]}"#);
    let picks = [(&a, 0, p(50.0, 0.0)), (&a, 1, p(100.0, 25.0))];
    let notes = |r: &mut Rig, radius: &str| {
        r.pad.call("fillet", &args(picks[0], picks[1], radius), vec![]).unwrap().notes.clone()
    };
    assert_eq!(notes(&mut r, r#""radius":20"#), [""; 0]);
    let said = "a radius of 500.0 does not fit this corner: it is 50.0, the most here";
    assert_eq!(notes(&mut r, r#""radius":500"#), [said]);
}

/// The radii of the arcs of a path, in its order.
fn radii(path: &Path) -> Vec<f64> {
    let of = |c: &Curve| if let Curve::Arc(a) = c { Some((a.radius() * 1e6).round() / 1e6) } else { None };
    path.curves().iter().filter_map(of).collect()
}

fn commit(r: &mut Rig, op: &str, data: &json::Value) {
    let made = r.pad.call(op, data, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

/// The two sides of a rounded corner picked again: its arc takes the new radius, or goes (V245).
#[test]
fn a_rounded_corner_is_rounded_anew() {
    let mut r = rig();
    let id = run(&mut r, "rectangle", r#"{"corners":[[0,0],[100,60]]}"#);
    let sharp = geometry(&r, &id).clone();
    // Each corner in turn, the closing one too; the sides are found by where they are clicked.
    let sides = [p(50.0, 0.0), p(100.0, 30.0), p(50.0, 60.0), p(0.0, 30.0)];
    for i in 0..4 {
        for (typed, wanted) in [("10", vec![10.0]), ("20", vec![20.0]), ("4", vec![4.0]), ("0", vec![])] {
            r.cmd(r#"{"do":"pick","tool":"fillet"}"#);
            r.cmd(&format!(r#"{{"do":"text","text":"{typed}"}}"#));
            r.tap(sides[i]);
            r.tap(sides[(i + 1) % 4]);
            assert_eq!(radii(geometry(&r, &id)), wanted, "corner {i}, {typed}");
        }
        let now = geometry(&r, &id);
        assert_eq!((now.curves().len(), now.closed()), (4, true));
        let corners = |path: &Path| path.curves().iter().map(|c| c.at(0.0)).collect::<Vec<_>>();
        let near = |a: &Point2, b: &Point2| a.distance(*b) < 1e-6;
        assert!(
            corners(now).iter().all(|a| corners(&sharp).iter().any(|b| near(a, b))),
            "corner {i} is sharp as it was"
        );
    }
}

/// Between two separate lines the arc is a thing of its own: it stays the one it is, with its look. One that was only
/// drawn there, or was taken out of a path, is nobody's corner and stays beside the new one.
#[test]
fn the_arc_between_two_lines_takes_the_new_radius() {
    for (drawn, wanted) in [(false, vec![20.0]), (true, vec![10.0, 20.0])] {
        let mut r = rig();
        let long = if drawn { 90.0 } else { 100.0 };
        let a = run(&mut r, "line", &format!(r#"{{"refs":[[0,0],[{long},0]]}}"#));
        let b = run(&mut r, "line", &format!(r#"{{"refs":[[100,{}],[100,80]]}}"#, 100.0 - long));
        if drawn {
            run(&mut r, "arc", r#"{"center":[90,10],"start":[90,0],"end":[100,10],"ccw":true}"#);
        } else {
            commit(&mut r, "fillet", &args((&a, 0, p(30.0, 0.0)), (&b, 0, p(100.0, 60.0)), r#""radius":10"#));
        }
        let arcs = |r: &Rig| -> Vec<(ItemId, f64)> {
            r.drawn().iter().flat_map(|i| radii(path(i)).into_iter().map(|x| (ItemId(i.meta.id.clone()), x))).collect()
        };
        // Closed and opened, the book still knows it.
        let book = r.pad.book().to_json();
        r.pad.command(Command::Load { book }).unwrap();
        let before = arcs(&r);
        assert_eq!(before.iter().map(|a| a.1).collect::<Vec<_>>(), [10.0]);
        let again = args((&a, 0, p(30.0, 0.0)), (&b, 0, p(100.0, 60.0)), r#""radius":20"#);
        commit(&mut r, "fillet", &again);
        let after = arcs(&r);
        assert_eq!(after.iter().map(|a| a.1).collect::<Vec<_>>(), wanted);
        assert_eq!(after[0].0, before[0].0);
        commit(&mut r, "fillet", &args((&a, 0, p(30.0, 0.0)), (&b, 0, p(100.0, 60.0)), r#""radius":0"#));
        assert_eq!(arcs(&r).len(), wanted.len() - 1, "a sharp corner has no arc");
        assert_eq!(geometry(&r, &a).end(), p(100.0, 0.0));
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(arcs(&r), after, "one step");
    }
}
