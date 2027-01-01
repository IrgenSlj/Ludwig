//! The views that every project has are refused a new name, another plane and their end in one sentence, by hand, typed and by call
//! (2.35, V434).

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::json;
use ludwig_book::model::{SheetHead, SheetId};
use ludwig_sketchbook::pad::Request;

const SAID: &str = "every project has this view: Front can be hidden, but not renamed, moved, turned or deleted";

fn ask(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let id = r.pad.propose(ask).map_err(|why| why.to_string())?.id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map(drop).map_err(|why| why.to_string())
}

/// The front in hand, and its id.
fn rig() -> (Rig, SheetId) {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    ask(&mut r, "view", r#"{"standing":"front"}"#).unwrap();
    let front = r.pad.book().sheets.iter().find(|s| s.head.stands.is_some()).unwrap().id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, front.0));
    (r, front)
}

fn head(r: &Rig, id: &SheetId) -> SheetHead {
    r.pad.book().sheet(id).unwrap().head.clone()
}

/// What the person reads after this command of the page, whether it is the answer to it or a notice.
fn told(r: &mut Rig, cmd: &str) -> String {
    let answer = r.pad.command(json::from_str(cmd).unwrap());
    answer.err().map(|why| why.to_string()).or_else(|| r.pad.chrome().notice.map(|n| n.text)).unwrap_or_default()
}

#[test]
fn a_fixed_view_says_by_hand_why_it_stays() {
    let (mut r, front) = rig();
    let was = head(&r, &front);
    for cmd in [r#""do":"rename_sheet","name":"Street""#, r#""do":"delete_sheet""#, r#""do":"look","kind":"trace""#] {
        let said = told(&mut r, &format!(r#"{{{cmd},"sheet":"{}"}}"#, front.0));
        assert!(said.ends_with(SAID), "{cmd}: {said}");
        assert_eq!(head(&r, &front), was, "{cmd}");
    }
    r.cmd(r#"{"do":"rename_sheet","sheet":"frame","name":"Street"}"#);
    assert_eq!(head(&r, &sid("frame")).name, "Street");
}

/// Move drawing says so as it is picked, before anyone looks for a plane, and again to what is typed or picked all the same.
#[test]
fn move_drawing_says_it_at_once() {
    let (mut r, front) = rig();
    r.in_3d();
    let was = head(&r, &front);
    r.cmd(r#"{"do":"run","id":"move_drawing"}"#);
    assert_eq!(r.pad.chrome().talk.wants, SAID);
    let said = told(&mut r, r#"{"do":"typed","text":"2800"}"#);
    assert!(said.ends_with(SAID), "{said}");
    assert_eq!(head(&r, &front), was);
}

#[test]
fn a_fixed_view_says_the_same_to_a_call() {
    let (mut r, front) = rig();
    let was = head(&r, &front);
    for (row, args) in [
        ("sheet", r#"{"remove":true}"#),
        ("move_drawing", r#"{"normal":"y","positions":[[0,300,0]]}"#),
        ("move_drawing", r#"{"level":2800}"#),
    ] {
        let said = ask(&mut r, row, args).unwrap_err();
        assert!(said.ends_with(SAID), "{row} {args}: {said}");
        assert_eq!(head(&r, &front), was, "{row} {args}");
    }
    ask(&mut r, "sheet", r#"{"hidden":true}"#).unwrap();
    assert!(head(&r, &front).hidden, "its look is the person's own");
}
