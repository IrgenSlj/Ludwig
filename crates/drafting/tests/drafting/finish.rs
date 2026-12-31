//! Shell and Rim (K5a, K5b): one pick or one call hollows a part out or eases the edges round an end.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, End, Finish, PartId, Rim, SheetKind, Shell};
use ludwig_book::{Point3, Vec3};
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|p| p.summary(row, "frame")).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let said = propose(r, row, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn last_item(r: &Rig) -> String {
    r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone()
}

fn finish(r: &Rig, id: &str) -> Finish {
    r.pad.book().part(&PartId(id.into())).unwrap().def.finish.clone()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// A part of 200 mm on half a disc about (4000, 0): its two corners are sharp and beside an arc.
fn half_round(r: &mut Rig) -> String {
    let before = r.pad.book().parts.len();
    call(r, "arc", r#"{"start":[4300,0],"center":[4000,0],"end":[3700,0],"ccw":true}"#);
    let arc = last_item(r);
    call(r, "line", r#"{"refs":[[3700,0],[4300,0]]}"#);
    let line = last_item(r);
    call(r, "join", &format!(r#"{{"items":["{arc}","{line}"]}}"#));
    call(r, "extrude", &format!(r#"{{"outline":"{arc}","depth":200,"name":"Half"}}"#));
    assert_eq!(r.pad.book().parts.len(), before + 1);
    r.pad.book().parts.last().unwrap().meta.id.clone()
}

/// A leaf with sharp corners, 0 to 1200 wide, and a round post beside it, 300 mm about (2000, 0).
fn rig() -> (Rig, String, String) {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    call(&mut r, "circle", r#"{"center":[2000,0],"radius":300}"#);
    let round = last_item(&r);
    call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"name":"Post"}}"#));
    let ids: Vec<String> = r.pad.book().parts.iter().map(|p| p.meta.id.clone()).collect();
    let [leaf, post] = &ids[ids.len() - 2..] else { panic!("two parts") };
    (r, leaf.clone(), post.clone())
}

#[test]
fn a_call_hollows_a_part_and_eases_its_rims_and_zero_takes_it_away() {
    let (mut r, leaf, post) = rig();
    let said = call(&mut r, "shell", &format!(r#"{{"part":"{leaf}","thick":12.5,"open":["front","back"]}}"#));
    assert!(said.contains("hollows Leaf out to a wall of 12.5 mm, open at the front and back"), "{said}");
    assert_eq!(finish(&r, &leaf).shell, Some(Shell { thick: 12.5, open: vec![End::Front, End::Back] }));
    let said = call(&mut r, "shell", &format!(r#"{{"part":"{leaf}","thick":10}}"#));
    assert!(said.contains("closed all round"), "{said}");
    let said = call(&mut r, "rim", &format!(r#"{{"part":"{leaf}","face":"back","cut":3}}"#));
    assert!(said.contains("cuts the back rim of Leaf off by 3 mm"), "{said}");
    let shell = Some(Shell { thick: 10.0, open: vec![] });
    assert_eq!(finish(&r, &leaf), Finish { shell, front: None, back: Some(Rim::Cut(3.0)) });
    let said = call(&mut r, "rim", &format!(r#"{{"part":"{post}","face":"front","round":25}}"#));
    assert!(said.contains("rounds the front rim of Post by 25 mm"), "{said}");
    assert_eq!(finish(&r, &post).front, Some(Rim::Round(25.0)));
    let said = call(&mut r, "shell", &format!(r#"{{"part":"{leaf}","thick":0}}"#));
    assert!(said.contains("makes Leaf solid again"), "{said}");
    call(&mut r, "rim", &format!(r#"{{"part":"{leaf}","face":"back","round":0}}"#));
    assert_eq!(finish(&r, &leaf), Finish::default());
}

#[test]
fn what_cannot_be_done_is_said_before_anything_is_made() {
    let (mut r, leaf, post) = rig();
    call(&mut r, "line", r#"{"refs":[[3000,-400],[3000,400]]}"#);
    let axis = last_item(&r);
    let round = r.pad.book().part(&PartId(post.clone())).unwrap().def.outline.0.clone();
    call(&mut r, "revolve", &format!(r#"{{"outline":"{round}","axis":{{"item":"{axis}","span":0}},"name":"Ring"}}"#));
    let ring = r.pad.book().parts.last().unwrap().meta.id.clone();
    let half = half_round(&mut r);
    for (row, args, why) in [
        (
            "rim",
            format!(r#""part":"{half}","face":"front","round":5"#),
            "Half: a round cannot turn a sharp corner beside an arc",
        ),
        ("rim", format!(r#""part":"{ring}","face":"front","cut":5"#), "Ring: a turned part has no rim"),
        ("rim", format!(r#""part":"{leaf}","face":"front""#), "one of the two"),
        ("rim", format!(r#""part":"{leaf}","face":"front","cut":5,"round":5"#), "one of the two"),
        ("rim", format!(r#""part":"{leaf}","face":"top","cut":5"#), "front or back"),
        ("rim", format!(r#""part":"{leaf}","face":"front","cut":-5"#), "`cut` is a length"),
        ("rim", format!(r#""part":"{leaf}","face":"front","cut":0"#), "it is so already"),
        ("shell", format!(r#""part":"{leaf}","thick":0"#), "it is so already"),
        ("shell", format!(r#""part":"{leaf}","thick":-1"#), "`thick` is a length"),
        ("shell", format!(r#""part":"{leaf}","thick":5,"open":["side"]"#), "front, back or both"),
        ("shell", format!(r#""part":"{ring}","thick":5,"open":["front"]"#), "Ring: a part turned all the way round"),
        ("shell", r#""part":"none","thick":5"#.to_owned(), "no part none"),
    ] {
        let said = propose(&mut r, row, &format!("{{{args}}}")).unwrap_err();
        assert!(said.contains(why), "{row} {args}: {said}");
    }
    call(&mut r, "shell", &format!(r#"{{"part":"{ring}","thick":5}}"#));
}

#[test]
fn by_hand_the_number_and_the_way_hold_for_every_part_that_is_picked() {
    let (mut r, leaf, post) = rig();
    r.cmd(r#"{"do":"pick","tool":"rim"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 4]));
    r.pick(p(1200.0, 700.0));
    assert_eq!(finish(&r, &leaf).front, Some(Rim::Round(2.5)), "sharp corners are mitred: {}", notice(&r));
    r.pick(p(2300.0, 0.0));
    assert_eq!(finish(&r, &post).front, Some(Rim::Round(2.5)), "{}", notice(&r));
    r.cmd(r#"{"do":"cycle"}"#);
    r.cmd(r#"{"do":"text","text":"8"}"#);
    r.pick(p(1200.0, 700.0));
    r.pick(p(2300.0, 0.0));
    assert_eq!((finish(&r, &leaf).front, finish(&r, &post).front), (Some(Rim::Cut(8.0)), Some(Rim::Cut(8.0))));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((finish(&r, &leaf).front, finish(&r, &post).front), (Some(Rim::Cut(8.0)), Some(Rim::Round(2.5))));
    r.cmd(r#"{"do":"text","text":""}"#);
    r.pick(p(1200.0, 700.0));
    assert!(notice(&r).contains("type a size"), "{}", notice(&r));
    // By a face in 3D, and the last way: closed all round.
    r.cmd(r#"{"do":"pick","tool":"shell"}"#);
    for _ in 0..3 {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    r.cmd(&format!(r#"{{"do":"part","part":"{leaf}"}}"#));
    assert_eq!(finish(&r, &leaf).shell, Some(Shell { thick: 5.0, open: vec![] }), "{}", notice(&r));
}

/// The ends are called as they are seen: what a plan draws has a top and a bottom, what an elevation draws a front and a back.
#[test]
fn the_ends_are_called_as_they_are_seen() {
    let (mut r, leaf, _) = rig();
    let anchor = |v: Vec3| {
        let u = Vec3::new(1.0, 0.0, 0.0);
        Anchor::View { view: "elevation".into(), frame: Frame::Plane { origin: Point3::default(), u, v } }
    };
    for (id, v) in [("wall", Vec3::new(0.0, 0.0, 1.0)), ("ceiling", Vec3::new(0.0, -1.0, 0.0))] {
        let (id, name, anchor) = (sid(id), id.to_string(), anchor(v));
        commit(&mut r, vec![Edit::AddSheet { id, name, kind: SheetKind::Paper, anchor }]);
    }
    let says = |r: &mut Rig, tool: &str| {
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        format!("{:?}", r.pad.chrome().talk)
    };
    for (sheet, shell, rim) in [
        ("frame", "\"Top open\", \"Bottom open\"", "\"Round top\""),
        ("wall", "\"Front open\", \"Back open\"", "\"Round front\""),
        ("ceiling", "\"Bottom open\", \"Top open\"", "\"Round bottom\""),
    ] {
        r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
        let (open, eased) = (says(&mut r, "shell"), says(&mut r, "rim"));
        assert!(open.contains(shell) && eased.contains(rim), "{sheet}: {open} {eased}");
    }
    // In 3D a part of any figure is picked: one word for all where they lie alike, both where they do not.
    r.cmd(r#"{"do":"select","sheet":"wall"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    assert!(says(&mut r, "shell").contains("\"Top open\""));
    let mut def = r.pad.book().part(&PartId(leaf.clone())).unwrap().def.clone();
    let Anchor::View { frame, .. } = anchor(Vec3::new(0.0, 0.0, 1.0)) else { unreachable!() };
    def.places = vec![frame].into();
    commit(&mut r, vec![Edit::SetPart { id: PartId(leaf), def }]);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    let mixed = says(&mut r, "shell");
    assert!(mixed.contains("\"Top or front open\""), "{mixed}");
}
