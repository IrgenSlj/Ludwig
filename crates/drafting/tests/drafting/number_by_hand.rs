//! A dimension's number changed where it stands (2.6): with the dimension selected, a press on its number opens it.

use crate::rig::Rig;
use crate::rig::framed::commit;
use ludwig_book::dimension;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Body, Dimension, Number};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn call(r: &mut Rig, id: &str, data: &str) {
    let made = r.pad.call(id, &json::parse(data).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

/// A wall of 4 m with its dimension 500 mm beside it, seen whole.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    for (id, data) in [
        ("line", r#"{"refs":[[0,0],[4000,0]]}"#),
        ("dimension", r#"{"a":[0,0],"b":[4000,0],"line":[2000,500]}"#),
    ] {
        call(&mut r, id, data);
    }
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn dim(r: &Rig) -> Dimension {
    let mut all = r.sheet().live().filter_map(|i| match &i.body {
        Body::Dimension(d) => Some(d.placed(&i.place)),
        _ => None,
    });
    all.next().unwrap()
}

/// The middle of its number.
fn number(r: &Rig) -> Point2 {
    let [a, _, c, _] = dimension::slot(&dim(r)).corners;
    a + (c - a) * 0.5
}

fn open(r: &Rig) -> Option<String> {
    r.pad.chrome().status.editing.map(|e| e.text)
}

#[test]
fn a_second_press_on_a_number_changes_it_in_one_step() {
    let mut r = rig();
    let (was, at) = (dim(&r), number(&r));
    r.pick(at);
    assert_eq!((r.pad.chrome().status.selected, open(&r)), (1, None), "the first press selects");
    r.pick(at);
    assert_eq!(open(&r), Some(was.text.clone()), "the second opens it");
    r.cmd(r#"{"do":"text","text":"approx. 4 m"}"#);
    assert_eq!(dim(&r), was, "not yet in the book");
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((dim(&r).text.as_str(), dim(&r).number), ("approx. 4 m", Number::Typed));
    assert_eq!((r.pad.chrome().status.selected, open(&r)), (1, None), "it stays selected");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(dim(&r), was, "one undo");
}

#[test]
fn escape_leaves_the_number_and_a_press_away_keeps_what_was_typed() {
    let mut r = rig();
    let (was, at) = (dim(&r), number(&r));
    r.pick(at);
    r.pick(at);
    r.cmd(r#"{"do":"text","text":"5"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((dim(&r), open(&r), r.pad.chrome().status.selected), (was.clone(), None, 1));
    r.pick(at);
    r.cmd(r#"{"do":"text","text":"5"}"#);
    r.pick(Point2::new(2000.0, 0.0));
    assert_eq!((dim(&r).text.as_str(), open(&r)), ("5", None));
    assert_eq!(r.sheet().live().count(), 2, "and nothing else was done");
}

#[test]
fn only_the_number_opens_and_not_that_of_a_locked_layer() {
    let mut r = rig();
    let was = dim(&r);
    let line = Point2::new(400.0, 500.0);
    r.pick(line);
    r.pick(line);
    assert_eq!((r.pad.chrome().status.selected, open(&r)), (1, None), "on its line it stays selected");
    let id = r.sheet().live().nth(1).unwrap().meta.id.clone();
    call(&mut r, "layer", &format!(r#"{{"layer":"Sizes","kind":"dimension","items":["{id}"]}}"#));
    let sizes = r.pad.book().live_layers().next().unwrap();
    let (id, def) = (LayerId(sizes.meta.id.clone()), LayerDef { locked: true, ..sizes.def.clone() });
    commit(&mut r, vec![Edit::SetLayer { id, def }]);
    let at = number(&r);
    r.pick(at);
    r.pick(at);
    assert_eq!((dim(&r), open(&r)), (was, None));
}
