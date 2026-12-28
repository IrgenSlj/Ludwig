//! Leaders read in (F4): the lines and arrows of both kinds, and the words that the newer kind holds itself.

use crate::common::p;
use crate::dxf_read::{base, counted, file, mm, notes, paths};
use ludwig_book::Point2;
use ludwig_book::dxf::read::{Drawing, read};
use ludwig_book::hatch;
use ludwig_book::model::{Body, Hatch};

const TOLD: &str = " as its lines, which no longer follow what it points at";

fn arrows(d: &Drawing) -> Vec<&Hatch> {
    d.items.iter().filter_map(|i| if let Body::Hatch(h) = &i.body { Some(h) } else { None }).collect()
}

fn near(a: Point2, b: Point2) -> bool {
    a.distance(b) < 1e-9
}

/// An arrow of length 3 is 3 long and 1 wide at its base, its tip on the first point.
#[test]
fn a_leader_comes_in_as_its_line_and_its_arrow() {
    let tables = "0 TABLE 2 DIMSTYLE 0 DIMSTYLE 2 Notes 40 2 41 1.5 0 ENDTAB";
    let line = "10 0 20 0 10 30 20 40 10 50 20 40";
    let styled = |more: &str| {
        let entities = format!("0 LEADER 3 notes 71 1 72 0 {line} {more}");
        read(&file("9 $INSUNITS 70 4 9 $DIMASZ 40 9", tables, &entities), None).unwrap()
    };
    let made = styled("");
    let all = paths(&made);
    assert_eq!((all.len(), all[0].spans().count(), all[0].start(), all[0].end()), (1, 2, p(0.0, 0.0), p(50.0, 40.0)));
    let [head] = arrows(&made)[..] else { panic!("one arrow") };
    assert!((hatch::area(head) - 1.5).abs() < 1e-9 && head.boundary.iter().any(|c| near(*c, p(0.0, 0.0))));
    // Its base lies along the line, which goes 3 across and 4 up.
    let far = head.boundary[1].midpoint(head.boundary[2]);
    assert!(near(far, p(1.8, 2.4)), "{far:?}");
    assert!(made.items.iter().all(|i| i.mark), "a mark, drawn as its lines are");
    assert_eq!((counted(&made.unread), counted(&made.changed)), (vec![], vec![(&*format!("LEADER{TOLD}"), 1)]));

    // What the leader says itself stands before its style, and a file's usual size before nothing.
    let own = styled("1001 ACAD 1000 DSTYLE 1002 { 1070 41 1040 6 1070 40 1040 1 1002 }");
    assert!((hatch::area(arrows(&own)[0]) - 6.0).abs() < 1e-9);
    let bare = mm(&format!("0 LEADER {line}"));
    assert!((hatch::area(arrows(&bare)[0]) - 2.5 * 2.5 / 6.0).abs() < 1e-9);
    // No arrow where it has none, or where its first piece is under two arrows long.
    assert!(arrows(&mm(&format!("0 LEADER 71 0 {line}"))).is_empty());
    assert!(arrows(&mm("0 LEADER 10 0 20 0 10 4 20 0")).is_empty());
    // Bent through its points.
    let bent = mm(&format!("0 LEADER 72 1 {line}"));
    assert!(paths(&bent)[0].spans().all(|s| matches!(s, ludwig_plane::path::Span::Free { .. })));
    assert!(near(paths(&bent)[0].end(), p(50.0, 40.0)));
    assert_eq!(counted(&mm("0 LEADER 10 0 20 0").unread), [("LEADER with a value missing", 1)]);
}

/// Two arrows to one landing, a short level line after it, and words of its own.
fn multi(kind: &str, dogleg: u8, line: u8, words: &str) -> Drawing {
    mm(&format!(
        "0 {kind} 270 2 300 CONTEXT_DATA{{ 40 1 10 62 20 42 41 5 140 3 145 2 290 1 304 {words} 11 0 21 0 31 1 \
         12 62 22 45 13 1 23 0 42 0 43 0 44 0 45 1 170 1 171 1 296 0 110 0 120 0 \
         302 LEADER{{ 290 1 291 1 10 50 20 40 11 1 21 0 40 10 \
         304 LEADER_LINE{{ 10 0 20 0 11 1 21 1 12 2 22 2 91 0 305 }} 304 LEADER_LINE{{ 10 0 20 80 91 1 305 }} 303 }} 301 }} \
         340 1F 170 {line} 291 {dogleg} 172 2 42 99"
    ))
}

#[test]
fn a_leader_of_the_newer_kind_brings_its_words() {
    for kind in ["MULTILEADER", "MLEADER"] {
        let made = multi(kind, 1, 1, "Oak\\Poiled");
        let ends: Vec<_> = paths(&made).iter().map(|q| (q.start(), q.end(), q.spans().count())).collect();
        assert_eq!(ends, [(p(0.0, 0.0), p(60.0, 40.0), 2), (p(0.0, 80.0), p(60.0, 40.0), 2)]);
        assert_eq!(arrows(&made).iter().map(|h| (hatch::area(h) * 1e6).round()).collect::<Vec<_>>(), [1.5e6, 1.5e6]);
        let said: Vec<_> = notes(&made).iter().map(|n| n.0.text.clone()).collect();
        assert_eq!(said, ["Oak", "oiled"]);
        assert!(near(base(notes(&made)[0]), p(62.0, 40.0)), "{:?}", base(notes(&made)[0]));
        assert_eq!(counted(&made.changed), [(&*format!("{kind}{TOLD}"), 1)]);
        assert!(counted(&made.unread).is_empty());
    }
    // Without the level piece it goes straight to where that would end; with no lines there are only the words.
    let straight = multi("MULTILEADER", 0, 1, "Oak");
    assert!(paths(&straight).iter().all(|q| q.spans().count() == 1 && q.end() == p(60.0, 40.0)));
    let none = multi("MULTILEADER", 1, 0, "Oak");
    assert_eq!((none.items.len(), notes(&none).len()), (1, 1));
}

/// One that ends in a block says that the block is not there.
#[test]
fn a_leader_to_a_block_or_with_nothing_says_so() {
    let head = "0 MULTILEADER 300 CONTEXT_DATA{ 41 5 140 3 290 0 296 1 341 2A";
    let line = "302 LEADER{ 10 50 20 40 304 LEADER_LINE{ 10 0 20 0 305 } 303 }";
    let made = mm(&format!("{head} {line} 301 }} 170 1"));
    assert_eq!(made.items.len(), 2);
    let block = "MULTILEADER without the block at its end";
    assert_eq!(counted(&made.changed), [(&*format!("MULTILEADER{TOLD}"), 1), (block, 1)]);
    let empty = mm(&format!("{head} 301 }} 170 1"));
    assert_eq!(counted(&empty.unread), [("MULTILEADER that is empty", 1)]);
}
