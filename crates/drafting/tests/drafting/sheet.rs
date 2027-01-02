//! The sheet by call (X9): hidden, locked, moved and deleted; and its home view by hand.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::json;
use ludwig_book::model::SheetHead;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, args: &str) -> Result<(String, bool), String> {
    let ask = Request { id: "sheet".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let p = r.pad.propose(ask).map_err(|e| e.to_string())?;
    let (id, said) = (p.id.clone(), (p.summary("sheet", "sheet"), p.deletes()));
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(said)
}

fn head(r: &Rig, id: &str) -> SheetHead {
    r.pad.book().sheet(&sid(id)).unwrap().head.clone()
}

fn stack(r: &Rig) -> Vec<String> {
    r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.head.meta.id.clone()).collect()
}

#[test]
fn a_sheet_is_hidden_locked_and_moved_by_call() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let (said, deletes) = call(&mut r, r#"{"hidden":true,"locked":true}"#).unwrap();
    assert!(said.contains("hides the sheet") && said.contains("locks the sheet") && !deletes, "{said}");
    assert!(!said.contains("changes nothing"), "{said}");
    assert!(head(&r, "sill").hidden && head(&r, "sill").locked);
    call(&mut r, r#"{"locked":false}"#).unwrap();
    assert!(head(&r, "sill").hidden && !head(&r, "sill").locked, "what is left out stays");
    let other = stack(&r).into_iter().rfind(|id| id != "sill").unwrap();
    call(&mut r, r#"{"over":""}"#).unwrap();
    assert_eq!(stack(&r)[0], "sill");
    call(&mut r, &format!(r#"{{"over":"{other}"}}"#)).unwrap();
    assert_eq!(stack(&r).last().unwrap(), "sill");
    assert!(call(&mut r, r#"{"over":"sill"}"#).unwrap_err().contains("no other sheet"));
    assert!(call(&mut r, r#"{"hidden":true}"#).unwrap_err().contains("makes nothing"));
}

#[test]
fn a_deleted_sheet_leaves_another_open_and_undo_has_it_back() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let all = stack(&r);
    assert!(call(&mut r, r#"{"remove":true,"hidden":true}"#).unwrap_err().contains("alone"));
    let (said, deletes) = call(&mut r, r#"{"remove":true}"#).unwrap();
    assert!(said.contains("deletes the sheet") && deletes, "{said}");
    assert!(!stack(&r).contains(&"sill".into()));
    assert!(stack(&r).contains(&r.pad.active_sheet().0), "the pad works on a sheet there is");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), all);
}

/// Of the drawing a leaf is made on: the leaf stays when it goes, by call and by hand, and the pad goes on with another one.
#[test]
fn a_drawing_goes_and_the_solids_on_it_stay() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let extrude = Request {
        id: "extrude".into(),
        args: json::parse(r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#).unwrap(),
        checks: vec![],
        layer: None,
    };
    let id = r.pad.propose(extrude).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    let made =
        |r: &Rig| r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect::<Vec<_>>();
    let told = |r: &Rig| r.pad.chrome().sheets.iter().map(|s| (s.id.clone(), s.outlines)).collect::<Vec<_>>();
    let (parts, all) = (made(&r), told(&r));
    let gone = |r: &Rig| {
        assert_eq!(made(r), parts);
        let on = r.pad.active_sheet().0.clone();
        assert!(
            on != "frame" && told(r).iter().all(|(id, outlines)| id != "frame" && !outlines),
            "{on}: {:?}",
            told(r)
        );
        assert_eq!(told(r).len(), all.len() - 1);
    };
    let (said, deletes) = call(&mut r, r#"{"remove":true}"#).unwrap();
    assert!(said.contains("the solids drawn on it stay") && deletes, "{said}");
    gone(&r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(told(&r), all);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"redo"}"#);
    gone(&r);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"delete_sheet","sheet":"frame"}"#);
    gone(&r);

    // It is opened to work on the outline, and told as what it is for so long; it does not go before the solid does.
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    assert!(told(&r).contains(&("frame".into(), true)));
    assert!(call(&mut r, r#"{"remove":true}"#).unwrap_err().contains("goes with the last of them"));
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    gone(&r);
    let leaf = r.pad.book().parts.iter().find(|p| !p.meta.deleted).unwrap().meta.id.clone();
    let ask = Request {
        id: "delete_solid".into(),
        args: json::parse(&format!(r#"{{"part":"{leaf}"}}"#)).unwrap(),
        checks: vec![],
        layer: None,
    };
    let id = r.pad.propose(ask).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    assert!(head(&r, "frame").meta.deleted, "with its last solid it goes too");
}

/// Two presses on a solid in 3D (ON1): the drawing it is made on opens in 2D with its outline chosen, also when that is no
/// drawing any more; what lies on a locked layer is opened and not chosen.
#[test]
fn a_solid_opens_where_its_outline_lies() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let extrude = Request {
        id: "extrude".into(),
        args: json::parse(r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#).unwrap(),
        checks: vec![],
        layer: None,
    };
    let id = r.pad.propose(extrude).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    let leaf = r.pad.book().parts.iter().find(|p| !p.meta.deleted).unwrap().meta.id.clone();
    let open = format!(r#"{{"do":"outline","part":"{leaf}"}}"#);
    for put_away in [false, true] {
        if put_away {
            r.cmd(r#"{"do":"delete_sheet","sheet":"frame"}"#);
        }
        r.cmd(r#"{"do":"select","sheet":"sill"}"#);
        r.in_3d();
        r.cmd(&open);
        assert_eq!((r.pad.chrome().in_space, r.pad.active_sheet().0.as_str()), (false, "frame"));
        assert_eq!(r.pad.chrome().status.selected, 1, "put away: {put_away}");
    }
    // Chosen as it is, it goes to a layer, and that is locked.
    r.cmd(r#"{"do":"new_layer","name":"Kept"}"#);
    let layer = r.pad.book().layers.iter().find(|l| l.def.name == "Kept").unwrap().meta.id.clone();
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{layer}"}}"#));
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{layer}","locked":true}}"#));
    r.in_3d();
    r.cmd(&open);
    assert_eq!((r.pad.chrome().in_space, r.pad.active_sheet().0.as_str()), (false, "frame"));
    assert_eq!(r.pad.chrome().status.selected, 0, "a hand does not take it");
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("locked layer")));
}

#[test]
fn the_home_view_is_kept_and_let_go_by_the_same_command() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_in"}"#);
    let kept = *r.pad.viewport();
    r.cmd(r#"{"do":"run","id":"set_home"}"#);
    assert!(head(&r, "sill").home.is_some());
    r.cmd(r#"{"do":"run","id":"zoom_in"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    let (now, middle) = (r.pad.viewport(), Point2::new(400.0, 300.0));
    assert!(
        (now.px_per_unit - kept.px_per_unit).abs() < 1e-9
            && now.to_sheet(middle).distance(kept.to_sheet(middle)) < 1e-6
    );
    r.cmd(r#"{"do":"run","id":"set_home"}"#);
    assert!(head(&r, "sill").home.is_none(), "at home already: it is let go");
}

#[test]
fn a_sheet_is_filed_by_call_and_comes_out_by_an_empty_name() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let (said, _) = call(&mut r, r#"{"folder":"Details"}"#).unwrap();
    assert!(said.contains("puts the sheet in the folder Details"), "{said}");
    assert_eq!(head(&r, "sill").folder.as_deref(), Some("Details"));
    assert!(call(&mut r, r#"{"folder":"Details"}"#).is_err(), "it lies there already");
    call(&mut r, r#"{"folder":""}"#).unwrap();
    assert_eq!(head(&r, "sill").folder, None);
    assert!(call(&mut r, r#"{"folder":"Details","remove":true}"#).is_err(), "`remove` is given alone");
}
