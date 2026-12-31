//! How items look and which lies on top, by call as by hand (X9): restyle, match and bring to front.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{Body, Fill, Item, ItemId};
use ludwig_book::pen::{Outline, Pen};
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let p = r.pad.propose(ask).map_err(|e| e.to_string())?;
    assert!(!p.deletes(), "{row} deletes nothing, so it waits for nobody");
    let (id, said) = (p.id.clone(), p.summary(row, "sheet"));
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(said)
}

fn made(r: &mut Rig, row: &str, args: &str) -> String {
    call(r, row, args).unwrap();
    r.drawn().last().unwrap().meta.id.clone()
}

fn item<'a>(r: &'a Rig, id: &str) -> &'a Item {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    sheet.item(&ItemId(id.into())).unwrap()
}

fn pen(r: &Rig, id: &str) -> Pen {
    r.pad.book().pen(item(r, id))
}

/// Two lines and a note, and a layer the first line lies on.
fn rig() -> (Rig, [String; 3]) {
    let mut r = framed();
    let a = made(&mut r, "line", r#"{"refs":[[0,0],[300,0]]}"#);
    let b = made(&mut r, "line", r#"{"refs":[[0,100],[300,100]]}"#);
    let t = made(&mut r, "text", r#"{"text":"Wall","start":[0,200],"height":20}"#);
    call(&mut r, "layer", &format!(r#"{{"layer":"Walls","weight":50,"items":["{a}"]}}"#)).unwrap();
    (r, [a, b, t])
}

#[test]
fn a_restyle_changes_what_it_names_and_leaves_the_rest_to_the_layer() {
    let (mut r, [a, b, t]) = rig();
    let (was, other) = (pen(&r, &a), pen(&r, &b));
    call(&mut r, "restyle", &format!(r##"{{"items":["{a}"],"dash":"dashed","colour":"#a84a2c"}}"##)).unwrap();
    let now = pen(&r, &a);
    assert_eq!(now.size, was.size, "the weight stays the layer's");
    assert!(now.dash != was.dash && now.colour != was.colour);
    let own = item(&r, &a).on.as_ref().unwrap().own;
    assert_eq!((own.weight, own.dash, own.colour), (false, true, true));
    assert_eq!(pen(&r, &b), other);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(pen(&r, &a), was, "one step");
    call(&mut r, "restyle", &format!(r##"{{"items":["{a}","{b}"],"weight":70}}"##)).unwrap();
    assert_eq!(pen(&r, &a).size, pen(&r, &b).size);
    for (args, why) in [
        (format!(r#"{{"items":["{t}"],"weight":70}}"#), "is no line"),
        (format!(r#"{{"items":["{a}"]}}"#), "give `weight`"),
        (r#"{"items":["none"],"weight":70}"#.to_owned(), "none is not on this sheet"),
        (format!(r#"{{"items":["{a}"],"weight":70}}"#), "makes nothing"),
    ] {
        let said = call(&mut r, "restyle", &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
    call(&mut r, "restyle", &format!(r##"{{"items":["{t}"],"colour":"#a84a2c"}}"##)).unwrap();
}

#[test]
fn match_by_call_gives_what_a_tap_gives() {
    let (mut r, [a, b, _]) = rig();
    call(&mut r, "restyle", &format!(r##"{{"items":["{a}"],"colour":"#a84a2c"}}"##)).unwrap();
    call(&mut r, "match", &format!(r#"{{"like":"{a}","items":["{b}"]}}"#)).unwrap();
    assert_eq!(pen(&r, &a), pen(&r, &b));
    assert_eq!(item(&r, &a).on, item(&r, &b).on, "its layer too");
    assert!(
        call(&mut r, "match", &format!(r#"{{"like":"{a}","items":["{b}"]}}"#)).unwrap_err().contains("makes nothing")
    );
    assert!(
        call(&mut r, "match", &format!(r#"{{"like":"no","items":["{b}"]}}"#)).unwrap_err().contains("no is not on")
    );
}

#[test]
fn match_by_call_fills_a_hatch_as_another() {
    let (mut r, _) = rig();
    let hatch = |r: &mut Rig, x: f64, material: &str| {
        let corners = format!(r#"{{"corners":[[{x},1000],[{},1200]]}}"#, x + 200.0);
        made(r, "rectangle", &corners);
        made(r, "hatch", &format!(r#"{{"at":[{},1100],"material":"{material}"}}"#, x + 100.0))
    };
    let (one, two) = (hatch(&mut r, 0.0, "LW-TIMBER"), hatch(&mut r, 1000.0, "LW-CONCRETE"));
    let fill = |r: &Rig, id: &str| match &item(r, id).body {
        Body::Hatch(h) => match &h.fill {
            Fill::Section(s) => s.material.clone(),
            _ => panic!("a section"),
        },
        _ => panic!("a hatch"),
    };
    assert_ne!(fill(&r, &one), fill(&r, &two));
    call(&mut r, "match", &format!(r#"{{"like":"{one}","items":["{two}"]}}"#)).unwrap();
    assert_eq!(fill(&r, &one), fill(&r, &two));
}

#[test]
fn what_is_brought_to_the_front_keeps_its_own_order() {
    let (mut r, [a, b, t]) = rig();
    let order = |r: &Rig| {
        let mut all: Vec<_> = [&a, &b, &t].map(|id| (item(r, id).meta.order.clone(), id.clone())).to_vec();
        ludwig_math::sorted::sort_by(&mut all, |x, y| x.0.cmp(&y.0));
        all.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    call(&mut r, "to_front", &format!(r#"{{"items":["{b}","{a}"]}}"#)).unwrap();
    assert_eq!(order(&r), [&t, &a, &b].map(String::clone));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(order(&r), [&a, &b, &t].map(String::clone));
    // By hand, on what is selected.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(r.at(150.0, 0.0));
    r.cmd(r#"{"do":"run","id":"to_front"}"#);
    assert_eq!(order(&r), [&b, &t, &a].map(String::clone));
}

#[test]
fn what_is_sent_to_the_back_keeps_its_own_order() {
    let (mut r, [a, b, t]) = rig();
    let order = |r: &Rig| {
        let mut all: Vec<_> = [&a, &b, &t].map(|id| (item(r, id).meta.order.clone(), id.clone())).to_vec();
        ludwig_math::sorted::sort_by(&mut all, |x, y| x.0.cmp(&y.0));
        all.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    call(&mut r, "to_back", &format!(r#"{{"items":["{t}","{b}"]}}"#)).unwrap();
    assert_eq!(order(&r), [&b, &t, &a].map(String::clone));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(order(&r), [&a, &b, &t].map(String::clone));
    // By hand, on what is selected.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(r.at(150.0, 0.0));
    r.cmd(r#"{"do":"run","id":"to_front"}"#);
    r.cmd(r#"{"do":"run","id":"to_back"}"#);
    assert_eq!(order(&r), [&a, &b, &t].map(String::clone));
}

#[test]
fn a_program_takes_back_its_own_changes_and_no_others() {
    let (mut r, [a, ..]) = rig();
    let look = |r: &Rig| pen(r, &a).dash;
    let was = look(&r);
    assert!(call(&mut r, "undo", "{}").is_ok(), "the last step was a call");
    r.cmd(r#"{"do":"redo"}"#);
    assert!(call(&mut r, "undo", "{}").unwrap_err().contains("not yours"), "a person has worked since");
    for dash in ["dashed", "dotted"] {
        call(&mut r, "restyle", &format!(r#"{{"items":["{a}"],"dash":"{dash}"}}"#)).unwrap();
    }
    let dotted = look(&r);
    assert!(call(&mut r, "undo", "{}").unwrap().contains("takes back the last change"));
    assert!(look(&r) != dotted && look(&r) != was);
    call(&mut r, "undo", "{}").unwrap();
    assert_eq!(look(&r), was);
    assert!(call(&mut r, "undo", "{}").unwrap_err().contains("not yours"), "no further than its own");
    r.cmd(r#"{"do":"redo"}"#);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(look(&r), dotted, "a person can have them again");
}

#[test]
fn a_hatch_is_left_without_a_colour_by_call_and_a_line_is_not() {
    let (mut r, [a, ..]) = rig();
    made(&mut r, "rectangle", r#"{"corners":[[0,1000],[200,1200]]}"#);
    let h = made(&mut r, "hatch", r#"{"at":[100,1100],"material":"LW-TIMBER"}"#);
    call(&mut r, "restyle", &format!(r#"{{"items":["{h}"],"colour":"none"}}"#)).unwrap();
    assert!(matches!(pen(&r, &h).outline, Outline::Alone(_)));
    let why = call(&mut r, "restyle", &format!(r#"{{"items":["{a}"],"colour":"none"}}"#)).unwrap_err();
    assert!(why.contains("only a hatch can be without a colour"), "{why}");
    let why = call(&mut r, "layer", r#"{"layer":"Walls","colour":"none"}"#).unwrap_err();
    assert!(why.contains("only a hatch can be without a colour"), "{why}");
}

#[test]
fn a_person_is_told_of_a_hatch_made_wider_and_of_another_text() {
    let (mut r, _) = rig();
    made(&mut r, "rectangle", r#"{"corners":[[0,1000],[200,1200]]}"#);
    let hatch = made(&mut r, "hatch", r#"{"at":[100,1100],"material":"LW-TIMBER"}"#);
    let label = made(&mut r, "text", r#"{"text":"Hall","middle":[100,1500],"height":100}"#);
    let said = call(&mut r, "scale", &format!(r#"{{"items":["{hatch}"],"base":[0,0],"factor":[2,1]}}"#)).unwrap();
    assert_eq!(said, "scale on sheet: changes 1 item; no checks.");
    let said = call(&mut r, "text", &format!(r#"{{"item":"{label}","text":"Living room"}}"#)).unwrap();
    assert_eq!(said, "text on sheet: gives 1 item another text; no checks.");
}

#[test]
fn a_line_type_is_kept_by_its_row_and_offered_and_a_line_keeps_its_own() {
    let (mut r, [a, ..]) = rig();
    let kept = |r: &Rig| -> Vec<(String, String)> {
        r.pad.chrome().line_types.iter().map(|l| (l.name.clone(), l.dash.clone())).collect()
    };
    let said = call(&mut r, "line_type", r#"{"name":"Fence","dash":"made 10 -3 6@40 -3"}"#).unwrap();
    assert!(said.contains("keeps the line type Fence"), "{said}");
    assert_eq!(kept(&r), [("Fence".into(), "made 10 -3 6@40 -3".into())]);
    call(&mut r, "restyle", &format!(r#"{{"items":["{a}"],"dash":"made 10 -3 6@40 -3"}}"#)).unwrap();
    let drawn = pen(&r, &a);
    call(&mut r, "line_type", r#"{"name":"fence","dash":"made 4 -2","rename":"Hedge"}"#).unwrap();
    assert_eq!(kept(&r), [("Hedge".into(), "dashed 4 2".into())]);
    assert_eq!(pen(&r, &a), drawn, "what is drawn stays");
    let why = call(&mut r, "line_type", r#"{"name":"Fence"}"#).unwrap_err();
    assert!(why.contains("Hedge (dashed 4 2)"), "{why}");
    let why = call(&mut r, "line_type", r#"{"name":"Plain","dash":"dashed"}"#).unwrap_err();
    assert!(why.contains("there already"), "{why}");

    let ask = Request {
        id: "line_type".into(),
        args: json::parse(r#"{"name":"Hedge","remove":true}"#).unwrap(),
        checks: vec![],
        layer: None,
    };
    let p = r.pad.propose(ask).unwrap();
    assert!(p.deletes(), "a person is asked before it goes");
    assert!(p.summary("line_type", "sheet").contains("removes a line type"));
}
