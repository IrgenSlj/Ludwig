//! Shell and Rim (K5a, K5b): one pick or one call hollows a part out or eases the edges round an end.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{End, Finish, PartId, Rim, Shell};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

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
    r.pad.book().sheet(&crate::rig::framed::sid("frame")).unwrap().live().last().unwrap().meta.id.clone()
}

fn finish(r: &Rig, id: &str) -> Finish {
    r.pad.book().part(&PartId(id.into())).unwrap().def.finish.clone()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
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
    for (row, args, why) in [
        ("rim", format!(r#""part":"{leaf}","face":"front","round":5"#), "Leaf: a round cannot turn a sharp corner"),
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
    assert!(notice(&r).contains("sharp corner"), "{}", notice(&r));
    r.pick(p(2300.0, 0.0));
    assert_eq!(finish(&r, &post).front, Some(Rim::Round(5.0)), "{}", notice(&r));
    r.cmd(r#"{"do":"cycle"}"#);
    r.cmd(r#"{"do":"text","text":"8"}"#);
    r.pick(p(1200.0, 700.0));
    r.pick(p(2300.0, 0.0));
    assert_eq!((finish(&r, &leaf).front, finish(&r, &post).front), (Some(Rim::Cut(8.0)), Some(Rim::Cut(8.0))));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((finish(&r, &leaf).front, finish(&r, &post).front), (Some(Rim::Cut(8.0)), Some(Rim::Round(5.0))));
    r.cmd(r#"{"do":"text","text":""}"#);
    r.pick(p(1200.0, 700.0));
    assert!(notice(&r).contains("type a size"), "{}", notice(&r));
    // By a face in 3D, and the last way: closed all round.
    r.cmd(r#"{"do":"pick","tool":"shell"}"#);
    for _ in 0..3 {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    r.cmd(&format!(r#"{{"do":"part","part":"{leaf}"}}"#));
    assert_eq!(finish(&r, &leaf).shell, Some(Shell { thick: 20.0, open: vec![] }), "{}", notice(&r));
}
