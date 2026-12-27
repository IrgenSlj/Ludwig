//! Labels (D1): by hand and by call, changed, and issued as the lettering's strokes; what
//! the lettering lacks is refused by call, and kept in the hand's font, with a word to the person, by hand.

use crate::rig::Rig;
use crate::rig::framed::framed as rig;
use ludwig_book::json;
use ludwig_book::model::{Body, CAPITAL, Item, Note};
use ludwig_book::page::{Ink, Page};
use ludwig_book::typed::{HIGH, PITCH};
use ludwig_plane::letter;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn run(rig: &mut Rig, data: &str) -> Result<(), String> {
    let proposal = rig.pad.call("text", &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok(())
}

fn notes(rig: &Rig) -> Vec<Item> {
    rig.sheet().live().filter(|i| matches!(i.body, Body::Note(_))).cloned().collect()
}

fn note(item: &Item) -> &Note {
    let Body::Note(n) = &item.body else { panic!("a note") };
    n
}

fn strokes_of(text: &str) -> usize {
    text.chars().map(|c| letter::glyph(c).unwrap().paths().len()).sum()
}

/// The active sheet as an A4 page, and the box round the centre lines of its strokes `width` wide, y up from the foot.
fn issued(rig: &mut Rig, width: f64) -> (Page, usize, Point2, Point2) {
    let paper = rig
        .pad
        .call("edit_paper", &json::parse(r#"{"format":"A4","scale":null}"#).unwrap(), vec![])
        .unwrap()
        .id
        .clone();
    rig.pad.commit_proposal(rig.pad.revision(), &paper).unwrap();
    let page = Page::of(rig.pad.book(), rig.sheet()).unwrap();
    let (mut n, mut lo, mut hi) = (0, p(f64::INFINITY, f64::INFINITY), p(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for mark in &page.marks {
        let Ink::Stroke { path, width: w, .. } = &mark.ink else { continue };
        if (w - width).abs() > 1e-9 {
            continue;
        }
        n += 1;
        for b in path.curves().iter().map(|c| c.bbox()) {
            (lo, hi) = (p(lo.x.min(b.min.x), lo.y.min(b.min.y)), p(hi.x.max(b.max.x), hi.y.max(b.max.y)));
        }
    }
    (page, n, lo, hi)
}

#[test]
fn a_call_stands_a_label_on_its_first_base_line_and_a_page_issues_its_strokes() {
    let mut r = rig();
    run(&mut r, r#"{"text":"Hall\n12.5 m²","start":[40,60],"height":3.5}"#).unwrap();
    let made = notes(&r);
    let n = note(&made[0]);
    assert!(n.lettered && (n.em * CAPITAL - 3.5).abs() < 1e-12);
    let (page, strokes, lo, hi) = issued(&mut r, 0.35);
    assert_eq!(page.left_out, [], "nothing in a font");
    assert_eq!(strokes, strokes_of("Hall12.5m²"));
    let wide = letter::width("12.5 m²", 3.5).unwrap();
    assert!((hi.x - lo.x - (wide - 0.35)).abs() < 1e-9, "{lo:?} {hi:?}");
    // On the page y runs down: a capital's centre line tops out 3.325 over the first base line, where it was asked for,
    // and the second line, 1.3 em of 5 mm lower, ends half a line width over its own.
    let paper = r.sheet().head.rect.unwrap();
    let want = [40.0 - paper.min.x + 0.175, paper.max.y - 60.0 - 3.325, paper.max.y - 60.0 + 6.5 - 0.175];
    assert!([lo.x, lo.y, hi.y].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{lo:?} {hi:?}, not {want:?}");
}

#[test]
fn the_text_key_types_the_label_the_call_makes() {
    let (mut hand, mut call) = (rig(), rig());
    hand.cmd(r#"{"do":"mode","mode":"design"}"#);
    hand.cmd(r#"{"do":"pick","tool":"text"}"#);
    hand.pick(p(40.0, -60.0));
    assert!(hand.pad.chrome().status.editing.is_some(), "open for typing");
    hand.cmd(r#"{"do":"text","text":"Oak","width":99}"#);
    hand.cmd(r#"{"do":"finish"}"#);
    let typed = notes(&hand);
    let n = note(&typed[0]);
    let base = n.text_at() + ludwig_sketchbook::Vec2::new(0.0, -n.em);
    let args = format!(r#"{{"text":"Oak","start":[{},{}],"height":{}}}"#, base.x, base.y, n.em * CAPITAL);
    run(&mut call, &args).unwrap();
    let called = notes(&call);
    let m = note(&called[0]);
    assert!(n.lettered && m.lettered && n.text == m.text);
    assert!(n.at.distance(m.at) < 1e-9 && (n.extent - m.extent).length() < 1e-9, "{n:?} {m:?}");
    assert!(n.extent.x < 9.0 * n.em, "its box is its lettering's, not what the client measured");

    // The hand's text in Sketch stays in the hand's font.
    hand.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    hand.cmd(r#"{"do":"pick","tool":"text"}"#);
    hand.pick(p(-90.0, 90.0));
    hand.cmd(r#"{"do":"text","text":"oak?","width":2}"#);
    hand.cmd(r#"{"do":"finish"}"#);
    assert_eq!(notes(&hand).iter().map(|i| note(i).lettered).collect::<Vec<_>>(), [true, false]);
}

#[test]
fn a_label_says_something_else_by_hand_and_by_call_and_its_box_follows() {
    let mut r = rig();
    run(&mut r, r#"{"text":"Door","middle":[0,-60],"height":5}"#).unwrap();
    let first = notes(&r)[0].clone();
    let n = note(&first);
    let [a, _, c, _] = n.corners();
    assert!(a.lerp(c, 0.5).distance(p(0.0, -60.0)) < 1e-12, "its box is centred on the point");
    run(&mut r, &format!(r#"{{"item":"{}","text":"Sliding door"}}"#, first.meta.id)).unwrap();
    let longer = note(&notes(&r)[0]).clone();
    assert_eq!((longer.text.as_str(), longer.at, longer.lettered), ("Sliding door", n.at, true));
    assert_eq!(longer, Note::label("Sliding door".into(), n.at, n.em));

    // The pad's own text key opens it too, and it stays a label.
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    r.pick(p(0.0, -60.0));
    r.cmd(r#"{"do":"text","text":"Gate","width":2}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(*note(&notes(&r)[0]), Note::label("Gate".into(), n.at, n.em));
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(notes(&r)[0].body, first.body);
}

#[test]
fn a_label_scaled_has_its_strokes_scaled_with_it() {
    let mut r = rig();
    run(&mut r, r#"{"text":"Oak","start":[40,-60],"height":3.5}"#).unwrap();
    let id = notes(&r)[0].meta.id.clone();
    let args = json::parse(&format!(r#"{{"items":["{id}"],"base":[40,-60],"factor":2}}"#)).unwrap();
    let twice = r.pad.call("scale", &args, vec![]).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &twice).unwrap();
    let (_, strokes, lo, hi) = issued(&mut r, 0.7);
    assert_eq!(strokes, strokes_of("Oak"), "7 mm high, its lines a tenth of that");
    assert!((hi.y - lo.y - 6.3).abs() < 1e-9);
}

/// One figure may show at 1:50 and at 1:10, and text has one height (decision "The project is a book, and a page shows
/// a figure through a placed view"): so a figure is labelled on the page.
#[test]
fn a_figure_s_own_label_stays_on_the_figure() {
    let mut r = rig();
    let page = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    run(&mut r, r#"{"text":"Frame","middle":[600,800],"height":175}"#).unwrap();
    assert_eq!(notes(&r).len(), 1);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{page}"}}"#));
    r.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    r.pick(p(40.0, -60.0));
    // The view's own title is lettered too, so it is off here.
    let view = r.sheet().items.last().unwrap().meta.id.clone();
    let off = json::parse(&format!(r#"{{"view":"{view}","titled":false}}"#)).unwrap();
    let off = r.pad.call("place_view", &off, vec![]).unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &off).unwrap();
    run(&mut r, r#"{"text":"Frame","middle":[40,-90],"height":3.5}"#).unwrap();
    let (page, strokes, lo, hi) = issued(&mut r, 0.35);
    assert_eq!((page.left_out.len(), strokes), (0, strokes_of("Frame")), "the page's own label and no other");
    assert!((hi.y - lo.y - 3.15).abs() < 1e-9, "a capital's centre lines: {lo:?} {hi:?}");
}

#[test]
fn a_label_s_letters_are_made_higher_where_it_stands() {
    let mut r = rig();
    run(&mut r, r#"{"text":"Hall\nNorth","start":[40,-60],"height":5}"#).unwrap();
    let base = |i: &Item| i.place.apply(note(i).text_at() - ludwig_book::Vec2::new(0.0, note(i).em));
    let high = |i: &Item| note(i).em * CAPITAL * i.place.scale();
    let was = notes(&r).pop().unwrap();
    run(&mut r, &format!(r#"{{"item":"{}","height":7.5}}"#, was.meta.id)).unwrap();
    let now = notes(&r).pop().unwrap();
    assert!((high(&now) - 7.5).abs() < 1e-9, "{}", high(&now));
    assert!((base(&now) - base(&was)).length() < 1e-9, "the first letter stays");
    assert_eq!((note(&now).text.as_str(), notes(&r).len()), ("Hall\nNorth", 1));
    for bad in ["0", "-2"] {
        let said = run(&mut r, &format!(r#"{{"item":"{}","height":{bad}}}"#, was.meta.id)).unwrap_err();
        assert!(said.contains("height above zero"), "{said}");
    }
}

#[test]
fn what_cannot_be_lettered_is_refused_by_call_and_kept_and_said_by_hand() {
    let mut r = rig();
    let before = r.pad.book().to_json();
    for (args, why) in [
        (r#"{"text":"Кафе","middle":[0,0],"height":5}"#, "the lettering has no 'К'"),
        (r#"{"text":" \n","middle":[0,0],"height":5}"#, "needs some text"),
        (r#"{"text":"A","middle":[0,0]}"#, "height above zero"),
        (r#"{"text":"A","middle":[0,0],"height":-1}"#, "height above zero"),
        (r#"{"text":"A","height":5}"#, "start or middle"),
        (r#"{"text":"A","middle":[0,0],"start":[0,0],"height":5}"#, "start or middle"),
        (r#"{"text":"A","start":{"on":"end","curve":{"item":"none"},"t":0},"height":5}"#, "start does not resolve"),
        (r#"{"text":"A","item":"wall"}"#, "wall is not a label"),
        (r#"{"text":"A","item":"wall","height":5}"#, "item changes what a label says"),
        (r#"{"middle":[0,0],"height":5}"#, "text"),
    ] {
        let said = run(&mut r, args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
    assert_eq!(r.pad.book().to_json(), before);

    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    r.pick(p(40.0, -60.0));
    r.cmd(r#"{"do":"text","text":"Кафе","width":2}"#);
    r.ev(Phase::Move, p(10.0, 10.0));
    r.cmd(r#"{"do":"finish"}"#);
    let kept = notes(&r);
    assert_eq!(note(&kept[0]).text, "Кафе", "nothing typed is lost");
    assert!(r.pad.chrome().notice.unwrap().text.contains("the lettering lacks a character"));
    let (page, ..) = issued(&mut r, 0.35);
    assert_eq!(page.left_out, [kept[0].meta.id.clone()].map(ludwig_book::model::ItemId));
}

/// A model has no paper of its own: there the letters are as large as on paper of the size it is seen at.
#[test]
fn a_typewriter_strikes_ten_to_the_inch_over_a_model_too() {
    let mut r = rig();
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"typewriter"}"#);
    let c = r.pad.chrome();
    let (x, y) = (r.pad.view()[4], r.pad.view()[5]);
    r.pick(p((300.0 - x) / r.pad.view()[0], (300.0 - y) / r.pad.view()[3]));
    let editing = r.pad.chrome().status.editing.expect("open for typing");
    let cell = editing.em * editing.cell.unwrap() * r.pad.view()[0];
    assert!((cell - 9.6).abs() < 1e-6, "an inch is 96 px: {cell} at {:?}", c.scale);
}

#[test]
fn a_typewriter_strikes_as_it_is_typed_and_its_letters_have_one_size_on_paper() {
    let mut r = rig();
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"typewriter"}"#);
    r.pick(p(40.0, -60.0));
    r.cmd(r#"{"do":"text","text":"Dear Sir","width":2}"#);
    let editing = r.pad.chrome().status.editing.expect("open for typing");
    assert_eq!(editing.cell, Some(PITCH * CAPITAL), "the page's cursor stands in the cells");
    r.cmd(r#"{"do":"text","text":"Dear 漢","width":2}"#);
    assert_eq!(r.pad.chrome().status.editing.unwrap().cell, None, "a letter with no type shows in the field");
    r.cmd(r#"{"do":"text","text":"Dear Sir","width":2}"#);
    r.cmd(r#"{"do":"finish"}"#);
    let by_hand = note(&notes(&r)[0]).clone();
    assert!(by_hand.typed && (by_hand.em * CAPITAL - HIGH).abs() < 1e-12, "{by_hand:?}");
    assert!((by_hand.extent.x - 8.0 * 2.54 - 0.3 * by_hand.em).abs() < 1e-9, "ten to the inch");

    let base = by_hand.text_at() + ludwig_sketchbook::Vec2::new(0.0, -by_hand.em);
    let args = json::parse(&format!(r#"{{"text":"Dear Sir","start":[{},{}]}}"#, base.x, base.y)).unwrap();
    let made = r.pad.call("typewriter", &args, vec![]).unwrap();
    let (rev, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(rev, &id).unwrap();
    let called = note(&notes(&r)[1]).clone();
    assert!(called.at.distance(by_hand.at) < 1e-9 && called.typed, "{called:?}");
}
