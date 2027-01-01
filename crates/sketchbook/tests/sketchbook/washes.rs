//! Washes on the pad (7.4): what the brush left does not change while the hand goes on, no touch comes after its time, and the page's paint module
//! gets the very numbers that the book has.

use crate::rig::Rig;
use crate::sticks::{dry, kept, sent};
use ludwig_book::dry::Tool;
use ludwig_book::model::Body;
use ludwig_paint::ask::Runs;
use ludwig_paint::grain::Grain;
use ludwig_paint::wash::Washes;
use ludwig_sketchbook::taps::Pointer;

fn brush(tool: &str) -> Rig {
    let mut r = Rig::new();
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    r
}

#[test]
fn a_draft_of_a_wash_only_grows_and_becomes_the_stroke() {
    for (pointer, stabilized) in
        [Pointer::Mouse, Pointer::Pen, Pointer::Touch].into_iter().flat_map(|p| [(p, 0), (p, 60)])
    {
        let mut r = brush("ink_wash");
        r.cmd(&format!(r#"{{"do":"stabilization","percent":{stabilized}}}"#));
        r.pointer = pointer;
        let (mut so_far, mut began) = (Vec::new(), None);
        r.down(200.0, 300.0);
        for i in 1..=40 {
            let t = f64::from(i) * 0.15;
            r.mv(200.0 + 60.0 * t, 300.0 + 50.0 * t.sin());
            let mut wash = dry(&r.pad.take_scene().draft.expect("a wash shows while it is drawn").parts).0;
            assert_eq!(*began.get_or_insert(wash.tool), wash.tool);
            let way = wash.ways.remove(0);
            assert!(way.starts_with(&so_far), "{pointer:?}: what lies there stays");
            so_far = way;
        }
        r.up(600.0, 300.0);
        r.settle();
        let [(wash, _)] = &kept(&r)[..] else { panic!("one wash") };
        assert_eq!(Some(wash.tool), began);
        let way = &wash.ways[0];
        assert!(way.starts_with(&so_far), "{pointer:?} {stabilized}: and the wash is the draft and its end");
        assert!(way.windows(2).all(|n| n[0].t <= n[1].t));
    }
}

/// The water went on while the hand rested: the end of the wash has the time when the hand left the paper, not when it last moved.
#[test]
fn a_hand_that_rests_leaves_the_paper_at_its_own_time() {
    let mut r = brush("coffee");
    r.pointer = Pointer::Pen;
    r.down(200.0, 300.0);
    for i in 1..=10 {
        r.mv(200.0 + 20.0 * f64::from(i), 300.0);
    }
    r.mv(400.4, 300.0);
    r.wait(900.0);
    r.up(400.4, 300.0);
    r.settle();
    let book = r.pad.book();
    let item = book.sheet(r.pad.active_sheet()).unwrap().live().next().unwrap();
    let Body::Stroke(stroke) = &item.body else { panic!("{item:?}") };
    let began = stroke.began.expect("a wet brush says when it came down");
    let [(wash, _)] = &kept(&r)[..] else { panic!("one wash") };
    assert_eq!(wash.tool, Tool::Wet(began));
    let end = wash.ways[0].last().unwrap();
    // Eleven moves of 16 ms, and the rest.
    assert!(end.t >= 11.0 * 16.0 + 900.0, "{}", end.t);
}

#[test]
fn the_page_gets_the_washes_of_the_book_to_the_bit() {
    let mut r = brush("ink_wash");
    r.pointer = Pointer::Pen;
    r.drag((200.0, 300.0), (500.0, 320.0));
    r.cmd(r#"{"do":"pick","tool":"coffee"}"#);
    r.drag((300.0, 200.0), (350.0, 450.0));
    r.settle();
    let all = kept(&r);
    let paper = Grain::ALL.iter().position(|g| *g == Grain::FINE).unwrap() as u32;
    let mut question: Vec<u8> = [1, paper, 0, 2].into_iter().flat_map(u32::to_le_bytes).collect();
    all.iter().for_each(|(d, colour)| question.extend(sent(d, *colour)));
    let mut page = Runs::default();
    page.wet(&question).expect("the module reads what the painter hands on");
    assert_eq!(page.flow(1, f64::INFINITY, u32::MAX).unwrap()[..8], [0; 8], "all played, and dry");
    let washes: Vec<_> = all
        .iter()
        .map(|(d, colour)| match d.tool {
            Tool::Wet(began) => d.wash(began, *colour),
            tool => panic!("{tool:?}"),
        })
        .collect();
    let mut own = Washes::new(Grain::FINE);
    own.show(0, &washes);
    own.go(u64::MAX, u32::MAX);
    let tiles: Vec<_> = own.changed().into_iter().filter(|(_, there)| *there).collect();
    assert!(tiles.len() > 10);
    for (at, _) in tiles {
        assert!(page.tile(1, at).unwrap() == own.picture(at), "{at:?}");
    }
}
