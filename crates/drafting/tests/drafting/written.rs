//! What is drawn, kept as a recipe (3.3): by name alone, and it makes the same lines and solids again.

use crate::recipe::{lines, propose, rig, send, solids};
use crate::rig::Rig;
use ludwig_book::json::{self, Value};

fn done(r: &mut Rig, calls: &[&str]) {
    for call in calls {
        send(r, call).unwrap_or_else(|why| panic!("{call}: {why}"));
    }
}

/// The id of the live solid of this name.
fn part(r: &Rig, name: &str) -> String {
    let part = r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == name);
    part.unwrap_or_else(|| panic!("no {name}")).meta.id.clone()
}

/// The ids of the lines of the drawing in hand.
fn drawn(r: &Rig) -> Vec<String> {
    r.sheet().live().map(|i| i.meta.id.clone()).collect()
}

fn listed(ids: &[String]) -> String {
    ids.iter().map(|id| format!("{id:?}")).collect::<Vec<_>>().join(",")
}

/// The rows of the recipe that was kept last.
fn rows(r: &Rig) -> Vec<String> {
    let recipe = r.pad.book().live_recipes().last().unwrap();
    let named = |step: &Value| step.get("row").and_then(Value::as_str).unwrap().to_owned();
    recipe.def.steps.iter().map(named).collect()
}

/// A plate with a round hole, on the arc of a bay, with a post through it: what hands and agents draw most.
const PLATE: &[&str] = &[
    r#"{"id":"polyline","args":{"refs":[[0,0],[3000,0],[3000,2000],[0,2000]],"closed":true,"arc_ends":[{"end":2,"through":[4000,1000]}]}}"#,
    r#"{"id":"circle","args":{"center":[1000,1000],"radius":150}}"#,
    r#"{"id":"rectangle","args":{"corners":[[2000,500],[2400,900]]}}"#,
    r#"{"id":"line","args":{"refs":[[0,-500],[3000,-500]]}}"#,
];

/// The drawing in hand with nothing on it.
fn bare() -> Rig {
    let mut r = rig();
    let all = listed(&drawn(&r));
    done(&mut r, &[&format!(r#"{{"id":"delete","args":{{"items":[{all}]}}}}"#)]);
    r
}

fn plate() -> Rig {
    let mut r = bare();
    done(&mut r, PLATE);
    let ids = drawn(&r);
    let (plate, hole, post) = (&ids[0], &ids[1], &ids[2]);
    let plate = format!(
        r#"{{"id":"extrude","args":{{"outline":"{plate}","holes":["{hole}"],"depth":200,"name":"Plate","shifts":[[0,0,0],[0,0,3000]]}}}}"#
    );
    let post = format!(r#"{{"id":"extrude","args":{{"outline":"{post}","depth":2500,"name":"Post"}}}}"#);
    done(&mut r, &[&plate, &post]);
    r
}

#[test]
fn what_is_picked_is_kept_as_the_rows_that_make_it_again() {
    let mut r = plate();
    let (was, paths) = (solids(&r), lines(&r));
    let (items, parts) = (listed(&drawn(&r)), listed(&[part(&r, "Plate"), part(&r, "Post")]));
    done(&mut r, &[&format!(r#"{{"id":"keep_recipe","args":{{"name":"Bay","items":[{items}],"parts":[{parts}]}}}}"#)]);
    assert_eq!(rows(&r), ["polyline", "circle", "rectangle", "line", "extrude", "extrude"]);
    assert_eq!(solids(&r), was, "what was picked stays as it is");

    done(&mut r, &[&format!(r#"{{"id":"delete_solid","args":{{"parts":[{parts}]}}}}"#)]);
    let left = listed(&drawn(&r));
    done(&mut r, &[&format!(r#"{{"id":"delete","args":{{"items":[{left}]}}}}"#)]);
    assert!(solids(&r).is_empty() && lines(&r).is_empty());
    done(&mut r, &[r#"{"id":"recipe","args":{"name":"Bay"}}"#]);
    assert_eq!(solids(&r), was);
    assert_eq!(lines(&r), paths);
}

/// A solid brings what it is drawn from, and what it is made with, without being told.
#[test]
fn a_solid_brings_its_lines_and_what_it_is_made_with() {
    let mut r = plate();
    let (plate, post) = (part(&r, "Plate"), part(&r, "Post"));
    done(&mut r, &[&format!(r#"{{"id":"subtract","args":{{"part":"{plate}","with":["{post}"]}}}}"#)]);
    done(&mut r, &[&format!(r#"{{"id":"keep_recipe","args":{{"name":"Bay","parts":["{plate}"]}}}}"#)]);
    assert_eq!(rows(&r), ["polyline", "circle", "rectangle", "extrude", "extrude", "subtract"]);
}

/// A line that lies high is drawn and then lifted, and the solid on it stands there.
#[test]
fn what_lies_high_is_written_as_high() {
    let mut r = bare();
    done(
        &mut r,
        &[
            r#"{"id":"rectangle","args":{"corners":[[0,0],[1000,1000]]},"then":[{"id":"move","args":{"items":["step:0"],"rise":3000}},{"id":"extrude","args":{"outline":"step:0","depth":100,"name":"Cap"}}]}"#,
        ],
    );
    let (was, paths, cap) = (solids(&r), lines(&r), part(&r, "Cap"));
    assert_eq!(was[0].1[2], 3000.0);
    done(&mut r, &[&format!(r#"{{"id":"keep_recipe","args":{{"name":"Cap","parts":["{cap}"]}}}}"#)]);
    assert_eq!(rows(&r), ["rectangle", "move", "extrude"]);
    done(&mut r, &[r#"{"id":"recipe","args":{"name":"Cap","at":[5000,0]}}"#]);
    let (now, moved) = (solids(&r), lines(&r));
    assert_eq!((now.len(), now[1].1[2]), (2, 3000.0));
    assert_eq!((moved[1].0, moved[1].1[0]), (paths[0].0, [6000.0, 0.0]));
}

/// What cannot be written is refused by name, and what a row does not say is told: nothing goes missing in silence.
#[test]
fn what_the_rows_leave_out_is_told_by_name() {
    let mut r = plate();
    let post = part(&r, "Post");
    let outline = &drawn(&r)[2];
    done(&mut r, &[&format!(r#"{{"id":"laser","args":{{"item":"{outline}","job":"score"}}}}"#)]);
    propose(&mut r, &format!(r#"{{"id":"keep_recipe","args":{{"name":"Post","parts":["{post}"]}}}}"#)).unwrap();
    let told = r.pad.proposal().unwrap().notes.join("; ");
    assert!(told.contains(&format!("closed shape {outline}: its `burn` is not in the recipe")), "{told}");

    done(&mut r, &[r#"{"id":"smooth_curve","args":{"refs":[[0,0],[500,800],[1000,0]]}}"#]);
    let curve = drawn(&r).pop().unwrap();
    let why = send(&mut r, &format!(r#"{{"id":"keep_recipe","args":{{"name":"Wave","items":["{curve}"]}}}}"#));
    let why = why.unwrap_err();
    assert!(why.contains("a smooth curve has no row yet"), "{why}");
    let why = send(&mut r, r#"{"id":"keep_recipe","args":{"name":"Wave","items":["nothing"]}}"#);
    assert!(why.unwrap_err().contains("nothing"));
}

/// Keeps all the solids, takes them and their lines away and runs the recipe: they stand as they did. Gives the rows.
fn comes_back(r: &mut Rig) -> Vec<String> {
    let was = records(r);
    let live = r.pad.book().parts.iter().filter(|p| !p.meta.deleted);
    let ids = listed(&live.map(|p| p.meta.id.clone()).collect::<Vec<_>>());
    propose(r, &format!(r#"{{"id":"keep_recipe","args":{{"name":"Kept","parts":[{ids}]}}}}"#)).unwrap();
    assert_eq!(r.pad.proposal().unwrap().notes, [""; 0], "nothing is left out");
    done(r, &[&format!(r#"{{"id":"keep_recipe","args":{{"name":"Kept","parts":[{ids}]}}}}"#)]);
    done(r, &[&format!(r#"{{"id":"delete_solid","args":{{"parts":[{ids}]}}}}"#)]);
    assert_eq!(records(r), Vec::<String>::new());
    done(r, &[r#"{"id":"recipe","args":{"name":"Kept"}}"#]);
    assert_eq!(records(r), was);
    rows(r)
}

/// How each live solid stands, what is done to it and what is said of it.
fn records(r: &Rig) -> Vec<String> {
    let live = r.pad.book().parts.iter().filter(|p| !p.meta.deleted);
    live.map(|part| {
        let d = &part.def;
        let places: Vec<_> = d.places.iter().map(|p| (p.pose, p.about.clone())).collect();
        let all = format!("{} {:?} {:?} {:?} {places:?}", d.name, d.how, d.finish, d.about);
        all.replace("-0.0,", "0.0,").replace("-0.0 ", "0.0 ")
    })
    .collect()
}

#[test]
fn what_is_said_of_solids_and_done_to_them_is_kept() {
    let mut r = plate();
    let (plate, post) = (part(&r, "Plate"), part(&r, "Post"));
    done(
        &mut r,
        &[
            &format!(
                r#"{{"id":"describe","args":{{"parts":["{plate}","{post}"],"role":"slab","material":"LW-CONCRETE"}}}}"#
            ),
            &format!(
                r##"{{"id":"describe","args":{{"part":"{post}","number":"P1","colour":"#aa4422","about":[{{"name":"Fire rating","to":"30 min"}}]}}}}"##
            ),
            &format!(r#"{{"id":"describe","args":{{"part":"{plate}","place":1,"number":"S2","layer":"Upstairs"}}}}"#),
            &format!(r#"{{"id":"shell","args":{{"part":"{post}","thick":20,"open":["front"]}}}}"#),
            &format!(r#"{{"id":"rim","args":{{"part":"{plate}","face":"front","cut":15}}}}"#),
        ],
    );
    let rows = comes_back(&mut r);
    assert_eq!(rows[3..], ["extrude", "rim", "extrude", "shell", "describe", "describe", "describe"]);
}

/// Turned, mirrored and leaning places have no numbers of their own in `origins`.
#[test]
fn a_solid_that_is_turned_or_mirrored_comes_back_as_it_stands() {
    let mut r = plate();
    let (post, plate) = (part(&r, "Post"), part(&r, "Plate"));
    done(
        &mut r,
        &[
            &format!(r#"{{"id":"delete_solid","args":{{"parts":["{plate}"],"place":0}}}}"#),
            &format!(r#"{{"id":"rotate","args":{{"parts":["{post}"],"base":[0,0],"degrees":30,"copy":true}}}}"#),
            &format!(
                r#"{{"id":"mirror","args":{{"parts":["{post}"],"base":[5000,0],"target":[5000,100],"copy":true}}}}"#
            ),
        ],
    );
    comes_back(&mut r);
}

/// What is drawn on other drawings is written on those: on a view that every project has by its name, on one's own by its plane.
#[test]
fn solids_of_other_drawings_are_written_on_those() {
    let mut r = plate();
    done(
        &mut r,
        &[
            r#"{"id":"line","args":{"refs":[[0,-900],[3000,-900]]},"then":[{"id":"rectangle","args":{"corners":[[0,0],[400,400]]},"sheet":"front"},{"id":"extrude","args":{"outline":"step:1","depth":900,"name":"Sign"},"sheet":"front"}]}"#,
            r#"{"id":"work_plane","args":{"name":"Slope","frame":{"kind":"plane","origin":[0,0,500],"u":[1,0,0],"v":[0,0.8,0.6]}},"then":[{"id":"circle","args":{"center":[700,700],"radius":300},"sheet":"step:0"},{"id":"extrude","args":{"outline":"step:1","depth":50,"name":"Disc"},"sheet":"step:0"}]}"#,
        ],
    );
    let rows = comes_back(&mut r);
    let front = ["rectangle", "move"]; // Front stands before all that is there, and what is drawn on it lies behind that.
    let lines = [&["polyline", "circle", "rectangle"][..], &front, &["work_plane", "circle"]].concat();
    assert_eq!(rows, [&lines[..], &["extrude"; 4]].concat());
}

/// A value is shown, not written: the thing is made as it would be, and what changed goes along.
#[test]
fn a_value_is_shown_by_changing_the_thing() {
    let mut r = bare();
    done(
        &mut r,
        &[
            r#"{"id":"rectangle","args":{"corners":[[0,0],[3000,200]]},"then":[{"id":"rectangle","args":{"corners":[[1400,0],[1600,200]]}},{"id":"extrude","args":{"outline":"step:0","holes":[],"depth":300,"name":"Beam"}},{"id":"extrude","args":{"outline":"step:1","depth":2500,"name":"Post"}}]}"#,
            r#"{"id":"keep_recipe","args":{"name":"Frame","parts":["Beam","Post"]}}"#,
        ],
    );
    let show = |shown: &str| {
        format!(
            r#"{{"id":"keep_recipe","args":{{"name":"Frame","parts":["Beam","Post"],"varies":[{{"name":"span",{shown}}}]}}}}"#
        )
    };
    assert!(send(&mut r, &show(r#""drawn":3000,"shown":4000"#)).unwrap_err().contains("is another size"));
    assert!(send(&mut r, &show(r#""shown":4000"#)).unwrap_err().contains("is `drawn` at"));

    let ids = drawn(&r);
    let moved = [
        format!(r#"{{"id":"rectangle","args":{{"item":"{}","wide":4000}}}}"#, ids[0]),
        // It grows both ways: back to where it began, and the post stays in the middle.
        format!(r#"{{"id":"move","args":{{"items":[{}],"base":[0,0],"target":[500,0]}}}}"#, listed(&ids)),
    ];
    done(&mut r, &[&moved[0], &moved[1]]);
    let was = solids(&r);
    done(&mut r, &[&show(r#""drawn":3000,"shown":4000,"most":9000"#)]);
    let def = &r.pad.book().live_recipes().last().unwrap().def;
    let goes: Vec<_> = def.varies[0].goes.iter().map(|g| (g.step, &*g.at, g.by)).collect();
    assert_eq!(goes, [(0, "corners.1.0", 1.0), (1, "corners.0.0", 0.5), (1, "corners.1.0", 0.5)]);
    let first = json::to_string(&def.steps[0]);
    assert!(first.contains("[[0.0,0.0],[3000.0,200.0]]"), "it stays as it was drawn: {first}");

    done(&mut r, &[r#"{"id":"recipe","args":{"name":"Frame","at":[0,5000],"values":[{"name":"span","to":6000}]}}"#]);
    assert_eq!(solids(&r).len(), was.len() + 2);
    let wide = lines(&r).iter().map(|(_, c)| c.iter().fold(0.0, |most, p| f64::max(most, p[0]))).collect::<Vec<_>>();
    assert_eq!(wide, [4000.0, 2100.0, 6000.0, 3100.0]);
}

/// In a view that every project has one picks what lies on another drawing: the rows draw on that one.
#[test]
fn a_recipe_is_kept_from_any_view() {
    let mut r = plate();
    let (was, paths, on) = (solids(&r), lines(&r), r.pad.active_sheet().clone());
    let all = listed(&[part(&r, "Plate"), part(&r, "Post")]);
    done(&mut r, &[r#"{"id":"view","args":{"standing":"front"}}"#]);
    let front = r.pad.book().sheets.iter().find(|s| s.head.name == "Front").unwrap().id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, front.0));
    assert_ne!(*r.pad.active_sheet(), on);
    let seen = r.sheet().live().map(|i| i.meta.id.clone()).find(|id| id.starts_with("line/")).unwrap();
    let keep = format!(r#"{{"id":"keep_recipe","args":{{"name":"Bay","items":["{seen}"],"parts":[{all}]}}}}"#);
    propose(&mut r, &keep).unwrap();
    assert_eq!(r.pad.proposal().unwrap().notes, [""; 0]);
    done(&mut r, &[&keep]);
    assert_eq!(rows(&r), ["polyline", "circle", "rectangle", "line", "extrude", "extrude"]);

    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, on.0));
    done(&mut r, &[r#"{"id":"recipe","args":{"name":"Bay"}}"#]);
    assert_eq!((solids(&r).len(), lines(&r).len()), (2 * was.len(), 2 * paths.len()));
    let now = solids(&r);
    assert!(was.iter().all(|solid| now.iter().filter(|other| *other == solid).count() == 2), "{now:?}");
}

/// Lines that are a group are one again, and one line of a group alone is none.
#[test]
fn a_group_is_kept_as_one() {
    let mut r = plate();
    let ids = drawn(&r);
    done(&mut r, &[&format!(r#"{{"id":"group","args":{{"items":[{}]}}}}"#, listed(&ids[1..4]))]);
    for (items, rows_there) in [(&ids[2..], vec!["rectangle", "line", "group"]), (&ids[3..], vec!["line"])] {
        let keep = format!(r#"{{"id":"keep_recipe","args":{{"name":"Lines","items":[{}]}}}}"#, listed(items));
        propose(&mut r, &keep).unwrap();
        assert_eq!(r.pad.proposal().unwrap().notes, [""; 0]);
        done(&mut r, &[&keep]);
        assert_eq!(rows(&r), rows_there);
    }
}

/// Solids outlive the drawing they were made on. A run leaves no more drawings in the list than there were.
#[test]
fn a_drawing_that_was_put_away_is_put_away_again() {
    let mut r = plate();
    let slope = r#"{"id":"work_plane","args":{"name":"Slope","frame":{"kind":"plane","origin":[0,0,500],"u":[1,0,0],"v":[0,0.8,0.6]}},"then":[{"id":"circle","args":{"center":[700,700],"radius":300},"sheet":"step:0"},{"id":"extrude","args":{"outline":"step:1","depth":50,"name":"Disc"},"sheet":"step:0"}]}"#;
    done(&mut r, &[slope]);
    let on = r.pad.active_sheet().clone();
    let put_away = r.pad.book().sheets.iter().find(|s| s.head.name == "Slope").unwrap().id();
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, put_away.0));
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, on.0));
    let listed = |r: &Rig| r.pad.book().sheets.iter().filter(|s| ludwig_book::placed::listed(s)).count();
    let before = listed(&r);
    let rows = comes_back(&mut r);
    assert!(rows.contains(&"sheet".to_owned()));
    assert_eq!(listed(&r), before);
    propose(&mut r, r#"{"id":"recipe","args":{"name":"Kept"}}"#).unwrap();
    let said = r.pad.proposal().unwrap().summary("recipe", "frame");
    assert!(!said.contains("Slope"), "{said}");
}
