//! All that a run made was taken to another place, and then a value of it is changed (3.16 c): the run has gone along.

use crate::recipe::{BAY, VARIES, keep, lines, rig, send, solids};
use crate::rig::Rig;
use crate::used_anew::{WIDER, called, change, made};
use ludwig_math::sorted::sort_by;

const ALL: &str = r#"["Post","Post copy","Beam"]"#;

/// A Bay run as these arguments say.
fn bay(place: &str) -> Rig {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    send(&mut r, &format!(r#"{{"id":"recipe","args":{{"name":"Bay",{place}}}}}"#)).unwrap();
    r
}

/// Its solids and its lines, to a millionth of a millimetre.
fn lies(r: &Rig) -> Vec<String> {
    let whole = |n: f64| (n * 1e5).round() as i64;
    let solid = |(name, at, how): (String, [f64; 3], String)| format!("{name} {:?} {how}", at.map(whole));
    let line = |(high, to): (Option<f64>, Vec<[f64; 2]>)| {
        let mut to: Vec<_> = to.into_iter().map(|p| p.map(whole)).collect();
        sort_by(&mut to, |a, b| a.cmp(b));
        format!("{:?} {to:?}", high.map(whole))
    };
    let mut all: Vec<String> = solids(r).into_iter().map(solid).chain(lines(r).into_iter().map(line)).collect();
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

#[test]
fn where_all_of_it_was_moved_to_it_changes_there() {
    let mut r = bay(r#""at":[8000,500],"degrees":90"#);
    let ids = made(&r);
    let call = format!(r#"{{"id":"move","args":{{"parts":{ALL},"base":[0,0],"target":[700,-300],"rise":250}}}}"#);
    send(&mut r, &call).unwrap();
    assert_eq!(change(&mut r, &ids[1], WIDER).unwrap(), [""; 0]);
    let there = r#""at":[8700,200],"degrees":90,"rise":250,"values":[{"name":"span","to":5000}]"#;
    assert_eq!((lies(&r), made(&r)), (lies(&bay(there)), ids.clone()));
    // The run is there now, and goes on from there.
    assert_eq!(change(&mut r, &ids[1], r#""values":[{"name":"span","to":2000}]"#).unwrap(), [""; 0]);
    assert_eq!(lies(&r), lies(&bay(&there.replace("5000", "2000"))));
    let used = &r.pad.book().live_uses().next().unwrap().0.def;
    assert_eq!(([used.at.x, used.at.y], used.degrees, used.rise), ([8700.0, 200.0], 90.0, 250.0));
}

#[test]
fn where_all_of_it_was_turned_to_it_changes_there() {
    let mut r = bay(r#""at":[1000,0]"#);
    let of = made(&r)[1].clone();
    send(&mut r, &format!(r#"{{"id":"rotate","args":{{"parts":{ALL},"base":[0,0],"degrees":30}}}}"#)).unwrap();
    assert_eq!(change(&mut r, &of, WIDER).unwrap(), [""; 0]);
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    let there =
        format!(r#""at":[{},{}],"degrees":30,"values":[{{"name":"span","to":5000}}]"#, 1000.0 * cos, 1000.0 * sin);
    assert_eq!(lies(&r), lies(&bay(&there)));
}

#[test]
fn what_else_was_changed_of_what_was_moved_stays_and_is_told() {
    let mut r = bay(r#""at":[0,0]"#);
    let (post, beam) = (called(&r, "Post").remove(0), called(&r, "Beam").remove(0));
    send(&mut r, &format!(r#"{{"id":"move","args":{{"parts":{ALL},"base":[0,0],"target":[0,900]}}}}"#)).unwrap();
    send(&mut r, &format!(r#"{{"id":"extrude","args":{{"part":"{post}","depth":1000}}}}"#)).unwrap();
    let notes = change(&mut r, &beam, r#""values":[{"name":"height","to":2800}]"#).unwrap();
    let why = format!("Post {post}: you changed its `depth`, so that stays; `take` it to have it as the recipe does");
    assert_eq!(notes, [why]);
    change(&mut r, &beam, &format!(r#""take":["{post}"]"#)).unwrap();
    assert_eq!(lies(&r), lies(&bay(r#""at":[0,900],"values":[{"name":"height","to":2800}]"#)));
}

#[test]
fn one_that_was_moved_alone_takes_nothing_along() {
    let mut r = bay(r#""at":[0,0]"#);
    let beam = called(&r, "Beam").remove(0);
    let posts = |r: &Rig| solids(r).into_iter().filter(|(name, ..)| name.starts_with("Post")).collect::<Vec<_>>();
    send(&mut r, r#"{"id":"move","args":{"parts":["Beam"],"base":[0,0],"target":[0,900]}}"#).unwrap();
    let why = format!("Beam {beam}: you changed its `outline`, so that stays; `take` it to have it as the recipe does");
    assert_eq!(change(&mut r, &beam, WIDER).unwrap(), [why]);
    assert_eq!(posts(&r), posts(&bay(r#""at":[0,0],"values":[{"name":"span","to":5000}]"#)));
}

#[test]
fn lines_alone_go_along_as_well() {
    let steps = r#"[
        {"row":"circle","args":{"center":[0,0],"radius":50}},
        {"row":"line","args":{"refs":[[0,0],[100,0]]}},
        {"row":"array","args":{"items":["step:0","step:1"],"columns":3,"rows":1,"spacing":[500,500]}}]"#;
    let apart = r#"[{"name":"apart","least":200,"goes":[{"step":2,"at":"spacing.0"}]}]"#;
    let run = |place: &str| {
        let mut r = rig();
        keep(&mut r, "Row", steps, apart).unwrap();
        send(&mut r, &format!(r#"{{"id":"recipe","args":{{"name":"Row",{place}}}}}"#)).unwrap();
        r
    };
    let mut r = run(r#""at":[0,0]"#);
    let items = made(&r).iter().map(|id| format!("\"{id}\"")).collect::<Vec<_>>().join(",");
    let call = format!(r#"{{"id":"rotate","args":{{"items":[{items}],"base":[2000,0],"degrees":90}}}}"#);
    send(&mut r, &call).unwrap();
    let of = made(&r).remove(0);
    assert_eq!(change(&mut r, &of, r#""values":[{"name":"apart","to":800}]"#).unwrap(), [""; 0]);
    assert_eq!(lies(&r), lies(&run(r#""at":[2000,-2000],"degrees":90,"values":[{"name":"apart","to":800}]"#)));
}
