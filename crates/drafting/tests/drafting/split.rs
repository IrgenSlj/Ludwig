//! Split (K2f): a line of the figure makes two parts of one, by hand and by call alike.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::typed;
use crate::rig::p;
use ludwig_book::json;
use ludwig_book::model::{Definition, PartId};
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

fn parts(r: &Rig) -> Vec<(PartId, Definition)> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| (p.id(), p.def.clone())).collect()
}

/// Each part's name, and for each line that splits it whether the left is kept.
fn halves(r: &Rig) -> Vec<(String, Vec<bool>)> {
    parts(r).into_iter().map(|(_, d)| (d.name, d.halves.iter().map(|h| h.left).collect())).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// A line drawn upwards at `x`, and its id.
fn line(r: &mut Rig, x: f64) -> String {
    call(r, "line", &format!(r#"{{"refs":[[{x},-200],[{x},2000]]}}"#));
    r.pad.book().sheet(&crate::rig::framed::sid("frame")).unwrap().live().last().unwrap().meta.id.clone()
}

/// A leaf, the outline of the figure, about 0 to 1200 wide.
fn rig() -> (Rig, String) {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    let leaf = parts(&r)[0].0.0.clone();
    (r, leaf)
}

fn both(left: &str, right: &str) -> Vec<(String, Vec<bool>)> {
    vec![(left.into(), vec![true]), (right.into(), vec![false])]
}

#[test]
fn the_side_that_is_picked_keeps_the_name_and_one_undo_makes_it_whole() {
    let (mut r, leaf) = rig();
    line(&mut r, 600.0);
    let whole = halves(&r);
    r.cmd(r#"{"do":"pick","tool":"split"}"#);
    r.pick(p(1200.0, 700.0));
    assert_eq!(r.pad.chrome().status.choice.map(|c| c[0]), Some(1));
    // Beside every line it is the first of two places, which undo lets go: the part stays in hand.
    r.pick(p(1200.0, 400.0));
    assert_eq!(halves(&r), whole);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.chrome().status.choice.map(|c| c[0]), Some(1));
    r.pick(p(600.0, 700.0));
    let made = vec![("Leaf".to_owned(), vec![false]), ("Leaf 2".to_owned(), vec![true])];
    assert_eq!(halves(&r), made, "{}", notice(&r));
    assert_eq!(parts(&r)[0].0.0, leaf);
    assert!(notice(&r).contains("Leaf 2 is made"), "{}", notice(&r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(halves(&r), whole);
}

/// Two places cut as a line through them does, and draw that line, which both halves follow (V440, V444).
#[test]
fn two_places_cut_as_a_line_through_them_does() {
    let mut by_line = rig();
    let id = line(&mut by_line.0, 600.0);
    call(&mut by_line.0, "split", &format!(r#"{{"part":"{}","by_line":"{id}","keep":"right"}}"#, by_line.1));
    let cut = |(r, _): &(Rig, String)| {
        let sheet = r.pad.book().sheet(&crate::rig::framed::sid("frame")).unwrap();
        let of = |id| ludwig_book::json::to_string(&sheet.item(id).unwrap().body);
        parts(r).iter().map(|(_, d)| (d.name.clone(), d.halves[0].left, of(&d.halves[0].line))).collect::<Vec<_>>()
    };
    let (mut clicked, mut told, mut called) = (rig(), rig(), rig());
    let (whole, lines) = (halves(&clicked.0), clicked.0.sheet().live().count());
    for r in [&mut clicked.0, &mut told.0] {
        r.cmd(r#"{"do":"pick","tool":"split"}"#);
        r.pick(p(1200.0, 700.0));
    }
    clicked.0.pick(p(600.0, -200.0));
    assert_eq!(halves(&clicked.0), whole, "one place is no line");
    clicked.0.pick(p(600.0, 2000.0));
    typed(&mut told.0, "600,-200");
    typed(&mut told.0, "600,2000");
    let places = format!(r#"{{"part":"{}","through":[[600,-200],[600,2000]],"keep":"right"}}"#, called.1);
    call(&mut called.0, "split", &places);
    // A click lands on a whole pixel, so only what is typed and called gives the same bits.
    assert_eq!(halves(&clicked.0), halves(&by_line.0), "{}", notice(&clicked.0));
    for (r, how) in [(&told, "typed"), (&called, "called")] {
        assert_eq!(cut(r), cut(&by_line), "{how}: {}", notice(&r.0));
    }
    clicked.0.cmd(r#"{"do":"undo"}"#);
    assert_eq!((halves(&clicked.0), clicked.0.sheet().live().count()), (whole, lines), "one undo takes the line too");
}

#[test]
fn places_that_cut_nothing_are_refused_and_draw_no_line() {
    let (mut r, leaf) = rig();
    let id = line(&mut r, 600.0);
    let had = r.sheet().live().count();
    for (more, why) in [
        (r#""through":[[5000,0],[5000,900]]"#.to_owned(), "does not run through"),
        (r#""through":[[600,0],[600,0]]"#.to_owned(), "two places"),
        (format!(r#""through":[[600,0],[600,900]],"by_line":"{id}""#), "`by_line` or `through`"),
        (r#""name":"Other""#.to_owned(), "`by_line` or `through`"),
    ] {
        let said = propose(&mut r, "split", &format!(r#"{{"part":"{leaf}",{more}}}"#)).unwrap_err();
        assert!(said.contains(why), "{more}: {said}");
    }
    r.cmd(r#"{"do":"pick","tool":"split"}"#);
    r.pick(p(1200.0, 700.0));
    r.pick(p(5000.0, 0.0));
    r.pick(p(5000.0, 900.0));
    assert!(notice(&r).contains("does not run through"), "{}", notice(&r));
    assert_eq!(r.sheet().live().count(), had);
    r.pick(p(300.0, -200.0));
    r.pick(p(300.0, 2000.0));
    assert_eq!(parts(&r).len(), 2, "the part is still in hand: {}", notice(&r));
}

/// Both halves have the whole outline; the one on the side of the pick is meant.
#[test]
fn a_half_is_picked_on_its_own_side_and_split_again() {
    let (mut r, leaf) = rig();
    let [first, second] = [600.0, 300.0].map(|x| line(&mut r, x));
    let said = call(&mut r, "split", &format!(r#"{{"part":"{leaf}","by_line":"{first}","name":"Right leaf"}}"#));
    assert!(said.contains("splits Leaf in two: Right leaf is the half on the right"), "{said}");
    assert_eq!(halves(&r), both("Leaf", "Right leaf"));
    r.cmd(r#"{"do":"pick","tool":"subtract"}"#);
    r.pick(p(0.0, 700.0));
    r.pick(p(1200.0, 700.0));
    let with: Vec<usize> = parts(&r).iter().map(|(_, d)| d.with.len()).collect();
    assert_eq!(with, [1, 0], "left is changed by right: {}", notice(&r));
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "split", &format!(r#"{{"part":"{leaf}","by_line":"{second}","keep":"right"}}"#));
    let left = |r: &Rig| halves(r).into_iter().map(|(n, h)| format!("{n} {h:?}")).collect::<Vec<_>>();
    assert_eq!(left(&r), ["Leaf [true, false]", "Right leaf [false]", "Leaf 2 [true, true]"]);
}

#[test]
fn what_cannot_be_split_is_refused() {
    let (mut r, leaf) = rig();
    let [through, clear] = [600.0, 5000.0].map(|x| line(&mut r, x));
    let ask = |line: &str, more: &str| format!(r#"{{"part":"{leaf}","by_line":"{line}"{more}}}"#);
    for (args, why) in [
        (ask(&clear, ""), "Leaf: the line does not run through"),
        (ask("outline", ""), "no straight line"),
        (ask("none", ""), "no straight line"),
        (ask(&through, r#","keep":"up""#), "left or right"),
    ] {
        let said = propose(&mut r, "split", &args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    call(&mut r, "split", &ask(&through, ""));
    let twice = propose(&mut r, "split", &ask(&through, "")).unwrap_err();
    assert!(twice.contains("already"), "{twice}");
    let other = parts(&r)[1].0.0.clone();
    call(&mut r, "union", &format!(r#"{{"part":"{other}","with":["{leaf}"]}}"#));
    let used = propose(&mut r, "split", &ask(&through, "")).unwrap_err();
    assert!(used.contains("made with this one"), "{used}");
}
