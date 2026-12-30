//! Bar (OC15a): a profile drawn up along the line between two points in space, by hand and by call alike.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, ToJson};
use ludwig_book::model::{Body, Definition, How};
use ludwig_book::{Point3, Vec3};
use ludwig_sketchbook::Point2;

/// How far a corner may lie from where it is known to be, mm: the arithmetic's last digits.
const EXACT: f64 = 1e-9;

/// The flat frame's figure, worked on, the empty one that lies over it hidden.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn call(r: &mut Rig, args: &str) -> Result<String, String> {
    let made = r.pad.call("bar", &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, said) = (made.base, made.id.clone(), made.summary("bar", "frame"));
    r.pad.commit_proposal(base, &id).map_err(|e| e.to_string())?;
    Ok(said)
}

fn parts(r: &Rig) -> Vec<Definition> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// The middle of the profile a part names, on its figure.
fn middle(r: &Rig, def: &Definition) -> Point2 {
    let item = r.pad.book().sheet(&def.of).unwrap().item(&def.outline).unwrap();
    let Body::Path(p) = &item.body else { panic!("a path") };
    let boxes: Vec<_> = p.path.curves().iter().map(|c| c.bbox()).collect();
    let low = |f: fn(Point2) -> f64| boxes.iter().map(|b| f(b.min)).fold(f64::INFINITY, f64::min);
    let high = |f: fn(Point2) -> f64| boxes.iter().map(|b| f(b.max)).fold(f64::NEG_INFINITY, f64::max);
    Point2::new((low(|p| p.x) + high(|p| p.x)) / 2.0, (low(|p| p.y) + high(|p| p.y)) / 2.0)
}

/// Where the line in the middle of each piece starts and ends, and the way the profile's top faces.
fn pieces(r: &Rig) -> Vec<[Vec3; 3]> {
    let vec = |p: Point3| Vec3::new(p.x, p.y, p.z);
    let mut all = Vec::new();
    for def in parts(r) {
        let How::Depth(depth) = def.how else { panic!("a straight piece") };
        for place in def.places.iter() {
            let Frame::Plane { u, v, .. } = place.frame else { panic!("a plane") };
            let foot = place.frame.to_world(middle(r, &def)).unwrap();
            all.push([vec(foot), vec(foot + u.cross(v) * depth), v]);
        }
    }
    all
}

fn near(got: Vec3, want: [f64; 3]) {
    let off = (got - Vec3::new(want[0], want[1], want[2])).length();
    assert!(off <= EXACT, "{got:?} is {off} from {want:?}");
}

#[test]
fn a_bar_runs_from_point_to_point_at_any_slant_and_stands_as_upright_as_it_can() {
    let mut r = rig();
    call(&mut r, r#"{"radius":40,"lines":[[[0,0,0],[1000,2000,3000]]],"name":"Strut"}"#).unwrap();
    let [strut] = &parts(&r)[..] else { panic!("one part") };
    assert_eq!((strut.name.as_str(), strut.holes.len(), &strut.of), ("Strut", 0, &sid("frame")));
    let [[from, to, up]] = pieces(&r)[..] else { panic!("one piece") };
    near(from, [0.0, 0.0, 0.0]);
    near(to, [1000.0, 2000.0, 3000.0]);
    // Square to the bar, and in the upright plane through it: it leans back as the bar leans on.
    let way = to - from;
    assert!(up.dot(way).abs() <= EXACT && up.z > 0.0 && way.cross(Vec3::new(0.0, 0.0, 1.0)).dot(up).abs() <= EXACT);

    // One that lies has its profile upright; one that stands, as the plan shows it, whichever way it runs.
    for (to, up) in [
        ([500.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 500.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -500.0], [0.0, 1.0, 0.0]),
    ] {
        let mut r = rig();
        call(&mut r, &format!(r#"{{"radius":40,"lines":[[[0,0,0],{to:?}]]}}"#)).unwrap();
        let [from, end, top] = pieces(&r)[0];
        near(from, [0.0, 0.0, 0.0]);
        near(end, to);
        near(top, up);
    }
    // A book keeps no zero below zero.
    assert!(!r.pad.book().to_json().contains("-0.0"));
}

#[test]
fn its_profile_is_round_a_tube_or_an_outline_with_its_holes() {
    let mut r = rig();
    call(&mut r, r#"{"radius":40,"wall":5,"lines":[[[300,200,0],[300,200,900]]]}"#).unwrap();
    let tube = &parts(&r)[0];
    let item = |id: &str| r.pad.book().sheet(&sid("frame")).unwrap().items.iter().find(|i| i.meta.id == id).unwrap();
    let widths = [&tube.outline.0, &tube.holes[0].0].map(|id| {
        let Body::Path(p) = &item(id).body else { panic!("a path") };
        p.path.curves().iter().map(|c| c.bbox().max.x).fold(0.0, f64::max) - 300.0
    });
    // Drawn where the bar starts, so the plan shows its foot.
    assert_eq!((tube.holes.len(), widths), (1, [40.0, 35.0]));

    // An outline is taken by the middle of its box, with the closed paths in it.
    let mut r = rig();
    call(&mut r, r#"{"outline":"outline","lines":[[[0,0,500],[4000,0,500]]]}"#).unwrap();
    assert_eq!((parts(&r)[0].outline.0.as_str(), parts(&r)[0].holes.len()), ("outline", 1));
    near(pieces(&r)[0][0], [0.0, 0.0, 500.0]);
    call(&mut r, r#"{"outline":"outline","holes":[],"up":[1,0,0],"lines":[[[0,0,0],[0,0,4000]]]}"#).unwrap();
    assert_eq!(parts(&r)[1].holes.len(), 0);
    near(pieces(&r)[1][2], [1.0, 0.0, 0.0]);
}

/// Bars of one length are one part in many places, so a part list counts them.
#[test]
fn a_lattice_is_one_call_and_bars_of_one_length_are_one_part() {
    let mut r = rig();
    let said = call(
        &mut r,
        r#"{"radius":20,"name":"Lattice","lines":[[[0,0,0],[300,0,400],[600,0,0]],[[0,500,0],[0,500,500]],[[0,0,0],[0,0,700]]]}"#,
    )
    .unwrap();
    let made: Vec<(String, How, usize)> = parts(&r).into_iter().map(|p| (p.name, p.how, p.places.len())).collect();
    assert_eq!(made, [("Lattice 1".into(), How::Depth(500.0), 3), ("Lattice 2".into(), How::Depth(700.0), 1)]);
    assert_eq!(pieces(&r).len(), 4);
    near(pieces(&r)[1][0], [300.0, 0.0, 400.0]);
    near(pieces(&r)[1][1], [600.0, 0.0, 0.0]);
    assert!(said.contains("Lattice 1") && said.contains("in 3 places"), "{said}");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((parts(&r), pieces(&r).len()), (vec![], 0), "one step takes all of it back");

    // Many lengths are said in one breath.
    let mut r = rig();
    let points: Vec<[f64; 3]> = (0..30).map(|i| [0.0, 0.0, f64::from(i * i)]).collect();
    let said = call(&mut r, &format!(r#"{{"radius":20,"name":"Mast","lines":[{points:?}]}}"#)).unwrap();
    assert_eq!(
        said,
        "bar on frame: makes 1 item (length 125.664; 40 × 40 mm at -20, -20), makes 29 solids, Mast 1 to Mast 29, in 29 places; no checks."
    );
}

#[test]
fn the_hand_makes_it_by_two_clicks_and_two_heights() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"bar"}"#);
    for word in ["Radius 30", "Wall 4", "Start height 0", "End height 2500"] {
        r.cmd(&format!(r#"{{"do":"typed","text":"{word}"}}"#));
    }
    r.cmd(r#"{"do":"typed","text":"2000,300"}"#);
    assert_eq!(parts(&r), []);
    r.cmd(r#"{"do":"typed","text":"@600,0"}"#);
    let mut typed = rig();
    call(&mut typed, r#"{"radius":30,"wall":4,"lines":[[[2000,300,0],[2600,300,2500]]]}"#).unwrap();
    assert_eq!(pieces(&r), pieces(&typed), "{}", notice(&r));
    assert_eq!(parts(&r)[0].how, parts(&typed)[0].how);
    assert_eq!(parts(&r)[0].holes.len(), 1);
    // The next one is two clicks more, and twice at one place makes it stand.
    r.cmd(r#"{"do":"typed","text":"3000,300"}"#);
    r.cmd(r#"{"do":"typed","text":"3000,300"}"#);
    near(pieces(&r)[1][0], [3000.0, 300.0, 0.0]);
    near(pieces(&r)[1][1], [3000.0, 300.0, 2500.0]);

    // The other way takes an outline that is drawn, then the two points.
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"bar"}"#);
    r.cmd(r#"{"do":"typed","text":"Outline"}"#);
    r.cmd(r#"{"do":"typed","text":"Start height -200"}"#);
    r.cmd(r#"{"do":"typed","text":"End height -200"}"#);
    r.pick(Point2::new(1200.0, 700.0));
    r.cmd(r#"{"do":"typed","text":"2000,0"}"#);
    r.cmd(r#"{"do":"typed","text":"2000,5000"}"#);
    assert_eq!(parts(&r).len(), 1, "{}", notice(&r));
    assert_eq!((parts(&r)[0].outline.0.as_str(), parts(&r)[0].holes.len()), ("outline", 1));
    near(pieces(&r)[0][0], [2000.0, 0.0, -200.0]);
    near(pieces(&r)[0][1], [2000.0, 5000.0, -200.0]);
}

#[test]
fn what_makes_no_bar_is_refused_by_reason() {
    let line = r#""lines":[[[0,0,0],[0,0,900]]]"#;
    for (args, why) in [
        (format!(r#"{{{line}}}"#), "`outline` or `radius`"),
        (format!(r#"{{"outline":"outline","radius":4,{line}}}"#), "`outline` or `radius`"),
        (format!(r#"{{"outline":"outline","wall":4,{line}}}"#), "`wall`"),
        (format!(r#"{{"radius":4,"holes":["opening"],{line}}}"#), "`holes`"),
        (r#"{"outline":"none","lines":[[[0,0,0],[0,0,900]]]}"#.to_string(), "no closed path"),
        (format!(r#"{{"radius":0,{line}}}"#), "above zero"),
        (format!(r#"{{"radius":40,"wall":40,{line}}}"#), "thinner"),
        (format!(r#"{{"radius":40,"up":[0,0,-2],{line}}}"#), "`up`"),
        (r#"{"radius":40,"lines":[]}"#.into(), "two points"),
        (r#"{"radius":40,"lines":[[[0,0,0]]]}"#.into(), "two points"),
        (r#"{"radius":40,"lines":[[[0,0,0],[0,0,0]]]}"#.into(), "one place"),
        (r#"{"radius":40,"lines":[[[0,0,0],[1e300,0,1e300]]]}"#.into(), "model space"),
    ] {
        let mut r = rig();
        let said = call(&mut r, &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
        assert_eq!(parts(&r), []);
    }
    let mut page = framed();
    assert!(call(&mut page, &format!(r#"{{"radius":4,{line}}}"#)).unwrap_err().contains("made from a figure"));
    let long: Vec<[f64; 3]> = (0..1002).map(|i| [0.0, 0.0, f64::from(i)]).collect();
    let said = call(&mut rig(), &format!(r#"{{"radius":4,"lines":[{long:?}]}}"#)).unwrap_err();
    assert!(said.contains("1000"), "{said}");
}

/// What the page paints of a book is written with the frames in it, so a proposal can be read back.
#[test]
fn a_proposal_of_bars_reads_as_any_other() {
    let mut r = rig();
    let args = json::parse(r#"{"radius":40,"lines":[[[0,0,0],[0,300,400]]]}"#).unwrap();
    let made = r.pad.call("bar", &args, vec![]).unwrap();
    let text = json::to_string(&made as &dyn ToJson);
    assert!(text.contains(r#""depth":500"#), "{text}");
}
