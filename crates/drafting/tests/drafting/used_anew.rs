//! A value of a run is changed, and what the recipe made changes in place (3.16, V489): what is as it came takes the new, what a person
//! changed stays and is told.

use crate::recipe::{BAY, VARIES, keep, lines, propose, rig, send, solids};
use crate::rig::Rig;

/// A Bay at a place, so wide.
fn bay(span: f64) -> Rig {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    let run = format!(
        r#"{{"id":"recipe","args":{{"name":"Bay","at":[8000,500],"degrees":90,"values":[{{"name":"span","to":{span}}}]}}}}"#
    );
    send(&mut r, &run).unwrap();
    r
}

pub fn made(r: &Rig) -> Vec<String> {
    r.pad.book().live_uses().next().unwrap().0.def.made.clone()
}

/// The ids of its solids of this name, in the order in which they came.
pub fn called(r: &Rig, name: &str) -> Vec<String> {
    let book = r.pad.book();
    let of = |id: &String| book.parts.iter().any(|p| p.meta.id == *id && !p.meta.deleted && p.def.name == name);
    made(r).into_iter().filter(of).collect()
}

/// The call that gives the run with this thing in it other values, and the notes it is proposed with.
pub fn change(r: &mut Rig, of: &str, more: &str) -> Result<Vec<String>, String> {
    let call = format!(r#"{{"id":"recipe","args":{{"use":"{of}",{more}}}}}"#);
    propose(r, &call)?;
    let notes = r.pad.proposal().unwrap().notes.clone();
    send(r, &call).map(|()| notes)
}

pub const WIDER: &str = r#""values":[{"name":"span","to":5000}]"#;

#[test]
fn a_changed_value_gives_what_a_run_at_it_gives_and_every_thing_keeps_its_id() {
    let (mut r, wanted) = (bay(4000.0), bay(5000.0));
    let (was, solid) = ((solids(&r), lines(&r)), made(&r));
    // Any thing of it names the run.
    assert_eq!(change(&mut r, &solid[1], WIDER).unwrap(), [""; 0]);
    assert_eq!((solids(&r), lines(&r), made(&r)), (solids(&wanted), lines(&wanted), solid));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((solids(&r), lines(&r)), was, "one step");
    r.cmd(r#"{"do":"redo"}"#);
    // And back: as it is drawn.
    let id = made(&r)[0].clone();
    change(&mut r, &id, r#""values":[{"name":"span","to":null}]"#).unwrap();
    assert_eq!((solids(&r), lines(&r)), (solids(&bay(3000.0)), lines(&bay(3000.0))));
}

#[test]
fn what_a_person_changed_stays_and_is_told_where_the_recipe_would_change_it_as_well() {
    let mut r = bay(4000.0);
    let (posts, beam) = (called(&r, "Post"), called(&r, "Beam").remove(0));
    send(&mut r, &format!(r#"{{"id":"extrude","args":{{"part":"{}","depth":1000}}}}"#, posts[0])).unwrap();
    send(&mut r, &format!(r#"{{"id":"describe","args":{{"parts":["{beam}"],"name":"Lintel"}}}}"#)).unwrap();
    // The span is no height of a post and no name of a beam.
    assert_eq!(change(&mut r, &beam, WIDER).unwrap(), [""; 0]);
    let heights = |r: &Rig| solids(r).into_iter().map(|(name, _, how)| (name, how)).collect::<Vec<_>>();
    let all = |one: &str, other: &str, beam: &str| {
        [("Lintel", beam), ("Post copy", other), ("Post", one)].map(|(n, h)| (n.to_owned(), format!("Depth({h}.0)")))
    };
    assert_eq!(heights(&r), all("1000", "2500", "200"));
    let higher = r#""values":[{"name":"height","to":2800}]"#;
    let why =
        format!("Post {}: you changed its `depth`, so that stays; `take` it to have it as the recipe does", posts[0]);
    assert_eq!(change(&mut r, &beam, higher).unwrap(), [why]);
    assert_eq!(heights(&r), all("1000", "2800", "200"));
    // Taken, it is the recipe's again, and only that.
    change(&mut r, &beam, &format!(r#""take":["{}"]"#, posts[0])).unwrap();
    assert_eq!(heights(&r), all("2800", "2800", "200"));
    assert_eq!(change(&mut r, &beam, r#""values":[{"name":"height","to":2900}]"#).unwrap(), [""; 0]);
    assert_eq!(heights(&r), all("2900", "2900", "200"));
}

/// Posts in a row, each a solid of its own, and a slab with holes at as many places.
const ROW: &str = r#"[
    {"row":"rectangle","args":{"corners":[[0,0],[100,100]]}},
    {"row":"array","args":{"items":["step:0"],"columns":3,"rows":1,"spacing":[500,500]}},
    {"row":"box","args":{"corners":[[0,1000],[100,1100]],"height":50,"name":"Foot"}},
    {"row":"array","args":{"part":"step:2.1","columns":3,"rows":1,"spacing":[500,500]}}]"#;
const MANY: &str =
    r#"[{"name":"many","least":2,"most":9,"goes":[{"step":1,"at":"columns"},{"step":3,"at":"columns"}]}]"#;

#[test]
fn more_of_them_are_added_and_fewer_go_but_for_one_that_a_person_changed() {
    let mut r = rig();
    let empty = lines(&r).len();
    keep(&mut r, "Row", ROW, MANY).unwrap();
    send(&mut r, r#"{"id":"recipe","args":{"name":"Row"}}"#).unwrap();
    let first = made(&r);
    let count = |r: &Rig| (lines(r).len() - empty, solids(r).len());
    assert_eq!(count(&r), (4, 3));
    let many = |n: usize| format!(r#""values":[{{"name":"many","to":{n}}}]"#);
    change(&mut r, &first[0], &many(5)).unwrap();
    assert_eq!(count(&r), (6, 5));
    let now = made(&r);
    assert!(first.iter().all(|id| now.contains(id)) && now.len() == first.len() + 2, "{first:?} {now:?}");
    // The last of the row is moved by hand.
    let sheet = r.sheet();
    let right = |id: &&String| sheet.live().any(|i| i.meta.id == **id && lies_at(i) > 1900.0);
    let last = now.iter().find(right).unwrap().clone();
    send(&mut r, &format!(r#"{{"id":"move","args":{{"items":["{last}"],"base":[0,0],"target":[0,700]}}}}"#)).unwrap();
    let why = format!("closed shape {last}: you changed it, so it stays; the recipe makes it no more");
    assert_eq!(change(&mut r, &first[0], &many(2)).unwrap(), [why]);
    assert_eq!(count(&r), (4, 2));
    assert!(!made(&r).contains(&last), "it is the person's now");
}

fn lies_at(item: &ludwig_book::model::Item) -> f64 {
    match &item.body {
        ludwig_book::model::Body::Path(p) => p.path.start().x,
        _ => 0.0,
    }
}

#[test]
fn what_a_person_took_away_stays_away_unless_it_is_taken() {
    let mut r = bay(4000.0);
    let beam = called(&r, "Beam").remove(0);
    let post = called(&r, "Post").remove(0);
    send(&mut r, &format!(r#"{{"id":"delete_solid","args":{{"part":"{beam}"}}}}"#)).unwrap();
    let notes = change(&mut r, &post, WIDER).unwrap();
    assert_eq!(notes, [format!("Beam {beam}: you took it away, so it stays away; `take` it to have it again")]);
    assert_eq!(solids(&r).len(), 2);
    change(&mut r, &post, &format!(r#""take":["{beam}"]"#)).unwrap();
    assert_eq!(solids(&r), solids(&bay(5000.0)));
}

#[test]
fn a_run_says_what_it_can_not_be_asked() {
    let mut r = bay(4000.0);
    let id = made(&r)[0].clone();
    for (args, why) in [
        (r#""use":"nothing","values":[]"#.to_owned(), "no recipe made `nothing`"),
        (format!(r#""use":"{id}","at":[0,0]"#), "a run stays where it is: give `values`, or `take`"),
        (
            format!(r#""use":"{id}","values":[{{"name":"depth","to":1}}]"#),
            "Bay has no value `depth`: it has span, height",
        ),
        (format!(r#""use":"{id}","take":["nothing"]"#), "`nothing` is none of what Bay made"),
    ] {
        let said = propose(&mut r, &format!(r#"{{"id":"recipe","args":{{{args}}}}}"#)).unwrap_err();
        assert_eq!(said, format!("the call makes nothing: {why}"));
    }
    // At the values it has there is nothing to change.
    let same = format!(r#"{{"id":"recipe","args":{{"use":"{id}","values":[{{"name":"span","to":4000}}]}}}}"#);
    assert!(propose(&mut r, &same).is_err());
}
