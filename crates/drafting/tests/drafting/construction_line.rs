//! Construction line (F1): two picks or a call, both ways or one, snapped to by the next tool, and carried by every transform.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_book::model::{Body, Construction};
use ludwig_book::{Point2, Vec2};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn call(r: &mut Rig, id: &str, args: &str) -> Result<(), String> {
    let made = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(|_| ()).map_err(|e| e.to_string())
}

fn lines(r: &Rig) -> Vec<(String, Construction)> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let of = |i: &ludwig_book::model::Item| match &i.body {
        Body::Construction(c) => Some((i.meta.id.clone(), c.placed(&i.place))),
        _ => None,
    };
    sheet.live().filter_map(of).collect()
}

fn near(c: &Construction, at: Point2, along: Vec2) -> bool {
    c.at.distance(at) < 1e-6 && (c.along - along).length() < 1e-9
}

#[test]
fn two_picks_make_one_and_tab_makes_it_run_one_way() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"pick","tool":"construction_line"}"#);
    r.pick(p(20.0, 20.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(p(60.0, 20.0)));
    assert!(lines(&r).is_empty() && !r.pad.take_scene().draft.unwrap().parts.is_empty(), "seen before it is made");
    r.pick(p(60.0, 20.0));
    let [(_, first)] = &lines(&r)[..] else { panic!("one line") };
    assert!(first.both && near(first, first.at, Vec2::new(1.0, 0.0)), "{first:?}");
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    r.pick(p(30.0, 50.0));
    r.pick(p(30.0, 80.0));
    let made = lines(&r);
    assert!(made.len() == 2 && !made[1].1.both && near(&made[1].1, made[1].1.at, Vec2::new(0.0, 1.0)), "{made:?}");
}

#[test]
fn the_next_tool_snaps_where_two_cross() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    call(&mut r, "construction_line", r#"{"from":[40,0],"degrees":90}"#).unwrap();
    call(&mut r, "construction_line", r#"{"from":[0,50],"to":[7,50]}"#).unwrap();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.pick(p(40.4, 50.3));
    r.pick(p(80.0, 80.0));
    r.cmd(r#"{"do":"cancel"}"#);
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let start = sheet.live().rev().find_map(|i| match &i.body {
        Body::Path(path) => Some(path.path.start()),
        _ => None,
    });
    assert!(start.unwrap().distance(p(40.0, 50.0)) < 1e-6, "{start:?}");
}

#[test]
fn every_transform_carries_it_a_mirror_too() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    call(&mut r, "construction_line", r#"{"from":[10,0],"to":[13,4],"one_way":true}"#).unwrap();
    let id = lines(&r)[0].0.clone();
    let mut run = |row: &str, args: &str| {
        call(&mut r, row, &args.replace("ID", &id)).unwrap_or_else(|why| panic!("{row}: {why}"));
        lines(&r).last().unwrap().1
    };
    let moved = run("move", r#"{"items":["ID"],"base":[0,0],"target":[5,5]}"#);
    assert!(near(&moved, p(15.0, 5.0), Vec2::new(0.6, 0.8)), "{moved:?}");
    let mirrored = run("mirror", r#"{"items":["ID"],"base":[0,0],"target":[0,1]}"#);
    assert!(near(&mirrored, p(-15.0, 5.0), Vec2::new(-0.6, 0.8)) && !mirrored.both, "{mirrored:?}");
    let scaled = run("scale", r#"{"items":["ID"],"base":[0,0],"factor":2}"#);
    assert!(near(&scaled, p(-30.0, 10.0), Vec2::new(-0.6, 0.8)), "{scaled:?}");
}

#[test]
fn a_call_that_names_no_direction_is_refused_in_words() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    for (args, why) in [
        (r#"{"from":[0,0]}"#, "give to, or degrees"),
        (r#"{"from":[0,0],"to":[1,0],"degrees":3}"#, "give to, or degrees"),
        (r#"{"from":[0,0],"to":[0,0]}"#, "two points apart"),
    ] {
        let said = call(&mut r, "construction_line", args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn a_line_is_trimmed_where_it_crosses_one_and_it_is_no_line_to_trim() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    call(&mut r, "line", r#"{"refs":[[0,200],[100,200]]}"#).unwrap();
    let drawn = |r: &Rig| {
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        let all = sheet.live().filter_map(|i| match &i.body {
            Body::Path(path) if path.path.start().y == 200.0 => {
                Some((i.meta.id.clone(), path.path.start(), path.path.end()))
            }
            _ => None,
        });
        all.collect::<Vec<_>>()
    };
    call(&mut r, "construction_line", r#"{"from":[60,0],"degrees":90}"#).unwrap();
    let (wall, axis) = (drawn(&r)[0].0.clone(), lines(&r)[0].0.clone());
    call(&mut r, "trim", &format!(r#"{{"pick":{{"curve":{{"item":"{wall}"}},"near":[80,200]}}}}"#)).unwrap();
    let left = drawn(&r);
    assert!(left.len() == 1 && left[0].2.distance(p(60.0, 200.0)) < 1e-6, "{left:?}");
    assert!(call(&mut r, "trim", &format!(r#"{{"pick":{{"curve":{{"item":"{axis}"}},"near":[60,300]}}}}"#)).is_err());
}

#[test]
fn it_splits_no_region() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    call(&mut r, "rectangle", r#"{"corners":[[500,500],[600,550]]}"#).unwrap();
    call(&mut r, "construction_line", r#"{"from":[550,0],"degrees":90}"#).unwrap();
    let paths = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().count();
    let before = paths(&r);
    call(&mut r, "boundary", r#"{"at":[520,520]}"#).unwrap();
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let Body::Path(made) = &sheet.live().next_back().unwrap().body else { panic!("a path") };
    assert_eq!(paths(&r), before + 1);
    let around: f64 = made.path.curves().iter().map(|c| c.length()).sum();
    assert!((around - 300.0).abs() < 1e-9, "the whole rectangle, not half: {around}");
}
