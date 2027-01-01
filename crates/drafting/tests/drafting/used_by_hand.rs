//! Another value for what a recipe made, by hand (3.16 c): the fields beside the tool, for what is picked.

use crate::recipe::{BAY, VARIES, keep, rig, send, solids};
use crate::rig::Rig;

/// A Bay and a box of one's own.
fn bay() -> Rig {
    let mut r = rig();
    keep(&mut r, "Bay", BAY, VARIES).unwrap();
    send(&mut r, r#"{"id":"recipe","args":{"name":"Bay","at":[0,0]}}"#).unwrap();
    send(&mut r, r#"{"id":"box","args":{"corners":[[9000,0],[9100,100]],"height":50,"name":"Own"}}"#).unwrap();
    r
}

fn pick(r: &mut Rig, names: &[&str]) -> Vec<String> {
    let of = |name: &&str| r.pad.book().parts.iter().find(|p| p.def.name == **name).unwrap().meta.id.clone();
    let ids: Vec<String> = names.iter().map(of).collect();
    r.cmd(r#"{"do":"part","part":null}"#);
    for (i, id) in ids.iter().enumerate() {
        r.cmd(&format!(r#"{{"do":"part","part":"{id}"{}}}"#, if i == 0 { "" } else { r#","more":true"# }));
    }
    ids
}

fn run(r: &mut Rig, args: &str) {
    r.cmd(&format!(r#"{{"do":"row","id":"recipe","sheet":"frame","args":{{{args}}}}}"#));
}

#[test]
fn what_is_picked_says_which_run_made_it() {
    let mut r = bay();
    assert_eq!(r.pad.chrome().made_by, None);
    let ids = pick(&mut r, &["Post", "Beam"]);
    let by = r.pad.chrome().made_by.unwrap();
    assert_eq!((by.recipe.as_str(), by.values.0.len(), &by.picked), ("Bay", 0, &ids));
    run(&mut r, &format!(r#""use":"{}","values":[{{"name":"height","to":3000}}]"#, ids[0]));
    assert_eq!(r.pad.chrome().made_by.unwrap().values.get("height"), Some(3000.0), "they stay picked");
    pick(&mut r, &["Post", "Own"]);
    assert_eq!(r.pad.chrome().made_by, None, "one of them is the person's own");
}

#[test]
fn what_was_changed_by_hand_is_told_and_taken_back() {
    let mut r = bay();
    let fresh = solids(&r);
    let ids = pick(&mut r, &["Post"]);
    send(&mut r, &format!(r#"{{"id":"extrude","args":{{"part":"{}","depth":1000}}}}"#, ids[0])).unwrap();
    run(&mut r, &format!(r#""use":"{}","values":[{{"name":"height","to":3000}}]"#, ids[0]));
    let said = r.pad.chrome().notice.unwrap();
    assert_eq!(
        (&*said.text, said.refused),
        ("What you changed of it stays as it is. “As the recipe” takes that back.", false)
    );
    run(&mut r, &format!(r#""use":"{0}","values":[{{"name":"height","to":null}}],"take":["{0}"]"#, ids[0]));
    assert_eq!(solids(&r), fresh);
    assert_eq!(r.pad.chrome().notice.unwrap().seq, said.seq, "nothing is left to tell");
}
