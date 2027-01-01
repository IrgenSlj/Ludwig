//! Chalk on the pad (7.1): what a stick left does not change while the hand goes on, and the page's paint module gets the very numbers that
//! the book has.

use crate::rig::Rig;
use ludwig_book::cache::Derived;
use ludwig_book::dry::{Dry, Tool};
use ludwig_book::outline::Node;
use ludwig_book::paint::{Geom, Part, Rgba};
use ludwig_paint::ask::Runs;
use ludwig_paint::grain::Grain;
use ludwig_paint::run::Run;
use ludwig_paint::stick::Kind;
use ludwig_sketchbook::scene::{Delta, Upsert};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::wire;

fn chalk() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"chalk"}"#);
    r
}

pub fn dry(parts: &[Part]) -> (Dry, Rgba) {
    let [Part { geom: Geom::Dry(d), colour }] = parts else { panic!("{parts:?}") };
    (d.clone(), *colour)
}

pub fn kept(r: &Rig) -> Vec<(Dry, Rgba)> {
    let book = r.pad.book();
    book.sheet(r.pad.active_sheet()).unwrap().live().map(|i| dry(&Derived::of(book, i).parts)).collect()
}

#[test]
fn a_draft_in_chalk_only_grows_and_becomes_the_stroke() {
    for pointer in [Pointer::Mouse, Pointer::Pen, Pointer::Touch] {
        let mut r = chalk();
        r.pointer = pointer;
        let mut so_far: Vec<Node> = Vec::new();
        r.down(200.0, 300.0);
        for i in 1..=40 {
            let t = f64::from(i) * 0.15;
            r.mv(200.0 + 60.0 * t, 300.0 + 50.0 * t.sin());
            let draft = r.pad.take_scene().draft.expect("a stroke shows while it is drawn");
            let way = dry(&draft.parts).0.ways.remove(0);
            assert!(way.starts_with(&so_far), "{pointer:?}: what lies there stays");
            so_far = way;
        }
        r.up(600.0, 300.0);
        r.settle();
        let all = kept(&r);
        assert_eq!(all.len(), 1);
        assert!(all[0].0.ways[0].starts_with(&so_far), "{pointer:?}: and the stroke is the draft and its end");
    }
}

#[test]
fn what_is_picked_shows_its_outline_and_no_paint() {
    let mut r = chalk();
    r.drag((200.0, 300.0), (500.0, 320.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pad.take_scene();
    r.click(350.0, 310.0);
    r.settle();
    let draft = r.pad.take_scene().draft.expect("the selection");
    assert!(!draft.parts.is_empty() && draft.parts.iter().all(|p| !matches!(p.geom, Geom::Dry(_))), "{draft:?}");
}

/// What the painter hands on, after `handle, sheet, origin, n`: `kind, rgba, width, cell, cut, layer, bytes` and the mark.
pub fn sent(d: &Dry, colour: Rgba) -> Vec<u8> {
    let up = Upsert { handle: 2, sheet: 1, parts: vec![Part { geom: Geom::Dry(d.clone()), colour }], hatch: false };
    let mut b = Vec::new();
    wire::encode(&Delta { upserts: vec![up], ..Delta::default() }, &mut b);
    let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let part = 8 + 8 + 16 + 4;
    let kind = if let Tool::Wet(_) = d.tool { 16 } else { 15 };
    assert_eq!((word(part), word(part + 4)), (kind, colour.0));
    assert_eq!(f64::from_le_bytes(b[part + 12..part + 20].try_into().unwrap()), d.cell);
    let (long, mark) = (word(part + 28) as usize, part + 32);
    assert_eq!(mark + long + 4, b.len(), "and whether it is a hatch");
    b[mark..mark + long].to_vec()
}

#[test]
fn the_page_gets_the_numbers_of_the_book_to_the_bit() {
    let mut r = chalk();
    r.pointer = Pointer::Pen;
    r.drag((200.0, 300.0), (500.0, 320.0));
    r.cmd(r##"{"do":"style","colour":"#3266c4"}"##);
    r.drag((300.0, 200.0), (350.0, 450.0));
    r.settle();
    let all = kept(&r);
    assert_eq!(all.len(), 2);
    let paper = Grain::ALL.iter().position(|g| *g == Grain::FINE).unwrap() as u32;
    let mut question: Vec<u8> = [1, paper, 0, 2].into_iter().flat_map(u32::to_le_bytes).collect();
    all.iter().for_each(|(d, colour)| question.extend(sent(d, *colour)));
    let mut page = Runs::default();
    page.show(&question).expect("the module reads what the painter hands on");
    let mut own = Run::new(Grain::FINE);
    own.show(0, &all.iter().map(|(d, colour)| d.mark(Kind::Chalk, *colour)).collect::<Vec<_>>());
    assert!(own.surface().places().count() > 10);
    for at in own.surface().places() {
        assert!(page.tile(1, at).unwrap() == own.surface().picture(at), "{at:?}");
    }
}
