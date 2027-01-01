//! Strokes that cross papers. Each gesture is drawn twice, over papers and with those papers out of sight: the pieces
//! must be the one stroke, node for node, however it was held, smoothed or pressed.

use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::ground;
use ludwig_book::model::{Body, ItemId, Medium, SheetId, Size, Stroke};
use ludwig_book::outline::{Node, stretch, stretches, trace};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::Pen;
use ludwig_book::route::{Lands, Papers, Reach};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::taps::Pointer;

use crate::rig::Rig;

/// An endless sheet, selected, under a torn A3 and a torn A4: in this view the A3 spans about x 221 to 579 px and the
/// A4 about 281 to 519, both past y 300.
fn papers(shown: bool) -> Rig {
    let mut r = Rig::new();
    for (name, format) in [("Middle", "A3"), ("Top", "A4")] {
        r.cmd(&format!(r#"{{"do":"new_sheet","kind":"paper","name":"{name}"}}"#));
        let id = r.pad.active_sheet().0.clone();
        r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","format":"{format}","edge":"torn"}}"#));
        r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{id}","hidden":{}}}"#, !shown));
    }
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.cmd(r#"{"do":"zoom","k":0.3}"#);
    r
}

/// The strokes of the book, bottom sheet first, each with its sheet's place in the stack, its medium and its size.
fn strokes(r: &Rig) -> Vec<(usize, Stroke, Medium, Size)> {
    let mut out = Vec::new();
    for (i, sheet) in r.pad.book().sheets.iter().enumerate() {
        for item in sheet.live() {
            let Body::Stroke(s) = &item.body else { continue };
            out.push((i, s.clone(), item.medium, item.size));
        }
    }
    out
}

/// Every stretch kept, in drawing order, with its sheet and its ink.
fn stretched(strokes: &[(usize, Stroke, Medium, Size)]) -> Vec<(usize, [f64; 2], Vec<Node>)> {
    let mut out = Vec::new();
    for (sheet, s, medium, size) in strokes {
        out.extend(
            s.kept
                .iter()
                .copied()
                .zip(stretches(&trace(*medium, *size, s), &s.kept))
                .map(|(k, ink)| (*sheet, k, ink.nodes)),
        );
    }
    ludwig_math::sorted::sort_by(&mut out, |a, b| a.1[0].total_cmp(&b.1[0]));
    out
}

/// The topmost sheet whose painted outline holds `p`, by its place in the stack: counted here by the edges a ray to
/// the right meets. An endless sheet has no outline and holds everything.
fn seen(r: &Rig, p: Point2) -> usize {
    let holds = |ring: &[Point2]| {
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        let met =
            edges.filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x));
        ring.is_empty() || met.count() % 2 == 1
    };
    r.pad.book().sheets.iter().rposition(|s| holds(&ground::of(&s.head).shape)).unwrap()
}

/// Draws by `hand` over the papers and without them, checks that the stretches are the uncut stroke, and returns
/// where they lie.
fn crossed(hand: impl Fn(&mut Rig)) -> Vec<usize> {
    let (mut cut, mut plain) = (papers(true), papers(false));
    hand(&mut cut);
    hand(&mut plain);
    let [(0, uncut, medium, size)] = &strokes(&plain)[..] else { panic!("one stroke on the selected sheet") };
    assert!(uncut.kept.is_empty());
    let nodes = trace(*medium, *size, uncut);

    let kept = strokes(&cut);
    assert!(kept.windows(2).all(|w| w[0].0 < w[1].0), "one item a sheet");
    for (_, s, _, _) in &kept {
        assert_eq!(Stroke { kept: Vec::new(), ..s.clone() }, *uncut, "each keeps the whole hand movement");
    }
    let mut all: Vec<Node> = Vec::new();
    let mut place = 0.0;
    let stretches = stretched(&kept);
    for (sheet, [from, to], ink) in &stretches {
        assert_eq!(*from, place, "it goes on where the last one ended");
        place = *to;
        for w in ink.windows(2) {
            assert_eq!(seen(&cut, w[0].at.midpoint(w[1].at)), *sheet, "on the paper one sees there");
        }
        if let Some(last) = all.pop() {
            assert_eq!(last, ink[0], "the same place and width on both sides of the cut");
            // The cut itself is a node of the stroke only where it falls on one.
            all.extend((from.fract() == 0.0).then_some(last));
        }
        all.extend(ink.iter().skip(usize::from(*from > 0.0)));
    }
    assert_eq!(all, nodes, "together they are the uncut stroke");

    let text = cut.pad.book().to_json();
    cut.cmd(r#"{"do":"undo"}"#);
    assert!(strokes(&cut).is_empty(), "one undo takes it all");
    let mut again = Rig::new();
    again.pad.command(Command::Load { book: text }).unwrap();
    assert_eq!(strokes(&again), kept, "and reopened it is the same");
    stretches.iter().map(|s| s.0).collect()
}

/// A wavering drag across all the papers.
fn waver(r: &mut Rig) {
    r.down(150.0, 300.0);
    for i in 1..=100 {
        let k = f64::from(i);
        r.mv(150.0 + 5.0 * k, 300.0 + 9.0 * f64::from(i % 7 - 3));
    }
    r.up(650.0, 300.0);
}

#[test]
fn a_free_stroke_crosses_three_papers_without_a_jump() {
    assert_eq!(crossed(waver), [0, 1, 2, 1, 0]);
    let pen = |r: &mut Rig| {
        r.pointer = Pointer::Pen;
        r.cmd(r#"{"do":"pick","tool":"brush"}"#);
        waver(r);
    };
    assert_eq!(crossed(pen), [0, 1, 2, 1, 0], "with a pen's own pressure, in a brush");
}

#[test]
fn a_stabilized_stroke_crosses_three_papers_without_a_jump() {
    let hand = |r: &mut Rig| {
        r.cmd(r#"{"do":"run","id":"free"}"#);
        r.cmd(r#"{"do":"stabilization","percent":80}"#);
        waver(r);
        let s = &strokes(r)[0].1;
        assert_eq!(s.stabilization, Some(80));
    };
    assert_eq!(crossed(hand), [0, 1, 2, 1, 0]);
}

#[test]
fn a_stroke_along_the_rule_crosses_three_papers_without_a_jump() {
    let hand = |r: &mut Rig| {
        r.cmd(r#"{"do":"pick","tool":"rule"}"#);
        r.drag((205.0, 232.0), (590.0, 214.0));
        assert!(strokes(r)[0].1.edge_ink.is_some(), "held to the rule");
    };
    assert_eq!(crossed(hand), [0, 1, 2, 1, 0]);
}

#[test]
fn a_compass_arc_goes_on_over_the_papers_it_meets() {
    let hand = |r: &mut Rig| {
        r.cmd(r#"{"do":"pick","tool":"compass"}"#);
        r.drag((150.0, 300.0), (350.0, 300.0));
        r.down(150.0, 500.0);
        for (x, y) in [(250.0, 473.0), (320.0, 405.0), (350.0, 300.0)] {
            r.mv(x, y);
        }
        r.up(350.0, 300.0);
    };
    assert_eq!(crossed(hand), [0, 1, 2]);
}

/// How many stretches each part draws. The stretches of one part are one fill, so see-through ink is no darker where
/// they cross.
fn rings(parts: &[Part]) -> Vec<usize> {
    let count = |p: &Part| if let Geom::Stretches { rings, .. } = &p.geom { rings.len() } else { 0 };
    parts.iter().map(count).collect()
}

/// While the pen is down each paper shows its own stretches, and what is kept is what was shown.
#[test]
fn a_stroke_is_shown_on_each_paper_while_it_is_drawn() {
    let mut r = papers(true);
    let sheets: Vec<u32> = r.pad.take_scene().layers.unwrap().iter().map(|l| l.sheet).collect();
    let each = [(sheets[0], vec![2]), (sheets[1], vec![2]), (sheets[2], vec![1])];
    r.down(150.0, 300.0);
    for i in 1..=100 {
        r.mv(150.0 + 5.0 * f64::from(i), 300.0);
    }
    let sent = r.pad.take_scene();
    let draft = sent.draft.unwrap();
    let shown = std::iter::once((draft.sheet, rings(&draft.parts)));
    assert_eq!(shown.chain(sent.aside.iter().map(|(h, p)| (*h, rings(p)))).collect::<Vec<_>>(), each);
    r.up(650.0, 300.0);
    let sent = r.pad.take_scene();
    assert!(sent.draft.is_some_and(|d| d.parts.is_empty()) && sent.aside.is_empty());
    let mut kept: Vec<_> = sent.upserts.iter().map(|u| (u.sheet, rings(&u.parts))).collect();
    ludwig_math::sorted::sort_by(&mut kept, |a, b| a.0.cmp(&b.0));
    assert_eq!(kept, each, "one item a sheet, all its stretches inked");
}

/// For each stroke shown, whether its ink is cut at its paper's edge.
fn cuts<'a>(parts: impl Iterator<Item = &'a Part>) -> Vec<bool> {
    parts.map(|p| matches!(p.geom, Geom::Stretches { cut: true, .. })).collect()
}

/// Ink on a paper stops at that paper's edge, while drawn and kept; on endless paper there is no edge to stop at.
#[test]
fn ink_is_cut_at_the_edge_of_the_paper_it_lies_on() {
    let mut r = papers(true);
    let top = r.pad.book().sheets[2].id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{top}"}}"#));
    let sheets: Vec<u32> = r.pad.take_scene().layers.unwrap().iter().map(|l| l.sheet).collect();
    // From the top paper, selected, down over the other's edge to the endless sheet.
    r.down(400.0, 300.0);
    for i in 1..=50 {
        r.mv(400.0 + 5.0 * f64::from(i), 300.0);
    }
    let sent = r.pad.take_scene();
    assert_eq!(cuts(sent.draft.unwrap().parts.iter()), [true]);
    let aside: Vec<_> = sent.aside.iter().map(|(sheet, parts)| (*sheet, cuts(parts.iter()))).collect();
    assert_eq!(aside, [(sheets[0], vec![false]), (sheets[1], vec![true])], "the lowest has no edge");
    r.up(650.0, 300.0);
    let kept = |r: &mut Rig| {
        let mut kept: Vec<_> = r.pad.take_scene().upserts.iter().map(|u| (u.sheet, cuts(u.parts.iter()))).collect();
        ludwig_math::sorted::sort_by(&mut kept, |a, b| a.0.cmp(&b.0));
        kept
    };
    assert_eq!(kept(&mut r), [(sheets[0], vec![false]), (sheets[1], vec![true]), (sheets[2], vec![true])]);

    // A paper cut smaller than its ink hides none of it: the ink is sent again, whole.
    let middle = r.pad.book().sheets[1].id().0;
    r.cmd(&format!(r#"{{"do":"look","sheet":"{middle}","format":"A4"}}"#));
    assert_eq!(kept(&mut r), [(sheets[1], vec![false])]);

    // Nor does a paper hide a stroke that is moved off it.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(450.0, 300.0);
    r.pad.take_scene();
    r.drag((450.0, 300.0), (550.0, 300.0));
    assert_eq!(kept(&mut r), [(sheets[2], vec![false])]);
}

/// A broken line keeps its rhythm over the papers, while drawn and kept: its dots are where they are on one sheet.
#[test]
fn a_dash_goes_on_over_a_cut() {
    fn dots<'a>(parts: impl Iterator<Item = &'a Part>) -> Vec<Point2> {
        let at = parts.filter_map(|p| if let Geom::Dots { at, .. } = &p.geom { Some(at.clone()) } else { None });
        let mut all: Vec<Point2> = at.flatten().collect();
        ludwig_math::sorted::sort_by(&mut all, |a, b| a.x.total_cmp(&b.x));
        all
    }
    let drawn = |shown| {
        let mut r = papers(shown);
        r.cmd(r#"{"do":"style","dash":"dash_dot"}"#);
        r.pad.take_scene();
        r.down(150.0, 300.0);
        for i in 1..=100 {
            r.mv(150.0 + 5.0 * f64::from(i), 300.0);
        }
        let live = r.pad.take_scene();
        let live = dots(live.draft.unwrap().parts.iter().chain(live.aside.iter().flat_map(|(_, parts)| parts)));
        r.up(650.0, 300.0);
        (live, dots(r.pad.take_scene().upserts.iter().flat_map(|u| &u.parts)))
    };
    let (cut, whole) = (drawn(true), drawn(false));
    assert!(whole.0.len() > 10 && whole.1.len() > 10, "{} and {} dots", whole.0.len(), whole.1.len());
    for (cut, whole) in [(cut.0, whole.0), (cut.1, whole.1)] {
        assert_eq!(cut.len(), whole.len());
        assert!(cut.iter().zip(&whole).all(|(a, b)| a.distance(*b) < 1e-9));
    }
}

/// On the bare desk the ink stays with the selected sheet, and what lies there is not cut away.
#[test]
fn ink_that_goes_on_over_the_desk_is_not_cut() {
    let mut r = papers(true);
    r.cmd(r#"{"do":"sheet_state","sheet":"sheet-1","hidden":true}"#);
    let top = r.pad.book().sheets[2].id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{top}"}}"#));
    r.pad.take_scene();
    r.down(400.0, 300.0);
    for i in 1..=50 {
        r.mv(400.0 + 5.0 * f64::from(i), 300.0);
    }
    let sent = r.pad.take_scene();
    assert_eq!(cuts(sent.draft.unwrap().parts.iter()), [false], "on the top paper, and past the middle one");
    r.up(650.0, 300.0);
    let sent = r.pad.take_scene();
    let shown: Vec<_> = sent.upserts.iter().map(|u| cuts(u.parts.iter())).collect();
    assert!(shown.contains(&vec![true]) && shown.contains(&vec![false]), "{shown:?}");
}

/// A locked paper keeps its stretch out, and a stroke still begins only where the selected sheet shows, also while a
/// tap before it waits to become a dot.
#[test]
fn a_locked_paper_leaves_a_gap_and_no_stroke_begins_on_a_covering_one() {
    let mut r = papers(true);
    let top = r.pad.book().sheets[2].id().0;
    r.click(150.0, 200.0);
    r.drag((400.0, 300.0), (150.0, 300.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(strokes(&r).iter().map(|s| s.0).collect::<Vec<_>>(), [0], "the dot alone");
    assert_eq!(r.pad.chrome().notice.unwrap().text, "Sheet 1 is under Top");
    r.cmd(r#"{"do":"undo"}"#);

    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{top}","locked":true}}"#));
    r.drag((150.0, 300.0), (650.0, 300.0));
    let pieces = stretched(&strokes(&r));
    assert_eq!(pieces.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 1, 1, 0]);
    let kept: Vec<_> = pieces.iter().map(|p| p.1).collect();
    assert!(kept[0][1] == kept[1][0] && kept[1][1] < kept[2][0] && kept[2][1] == kept[3][0], "{kept:?}");
}

/// Shading to and fro over a paper's edge keeps the hand movement once a sheet, however often it crosses.
#[test]
fn a_scribble_over_an_edge_is_one_item_a_sheet() {
    let mut r = papers(true);
    r.down(200.0, 60.0);
    for i in 1..=60 {
        r.mv(if i % 2 == 1 { 250.0 } else { 200.0 }, 60.0 + 8.0 * f64::from(i));
    }
    r.up(200.0, 540.0);
    let all = strokes(&r);
    assert_eq!(all.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1]);
    assert!(all.iter().all(|s| s.1.kept.len() >= 30), "{} and {}", all[0].1.kept.len(), all[1].1.kept.len());
}

/// A window dragged to the left takes what it touches: ink, not the gap where a stroke was away on another paper.
#[test]
fn a_window_across_the_gap_between_two_stretches_takes_nothing() {
    let mut r = papers(true);
    r.down(200.0, 100.0);
    for (x, y) in [(260.0, 100.0), (260.0, 500.0), (200.0, 500.0)] {
        r.mv(x, y);
    }
    r.up(200.0, 500.0);
    assert_eq!(strokes(&r)[0].1.kept.len(), 2);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    // Begun in the clear, right of the papers.
    r.drag((620.0, 320.0), (205.0, 280.0));
    assert_eq!(r.pad.chrome().status.selected, 0);
    r.drag((620.0, 120.0), (205.0, 80.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
}

/// Erased across, a stretch leaves shorter stretches of the same stroke: the ink that stays does not move or thin.
#[test]
fn an_erased_stretch_leaves_its_ink_as_it_was() {
    let mut r = papers(true);
    waver(&mut r);
    let top = strokes(&r)[2].clone();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, r.pad.book().sheets[2].id().0));
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.drag((400.0, 200.0), (400.0, 400.0));
    let left = strokes(&r).pop().unwrap();
    assert_eq!((left.0, &left.1.samples), (2, &top.1.samples));
    let ([k0, k1], [[a0, a1], [b0, b1]]) = (top.1.kept[0], left.1.kept[..].try_into().expect("two stretches left"));
    assert!(k0 == a0 && a0 < a1 && a1 < b0 && b0 < b1 && b1 == k1, "{k0} {a0} {a1} {b0} {b1} {k1}");
    let whole = trace(top.2, top.3, &top.1);
    for (_, kept, ink) in stretched(std::slice::from_ref(&left)) {
        assert_eq!(ink, stretch(&whole, kept).into_iter().map(|(_, n)| n).collect::<Vec<_>>());
    }
    // Erased whole, the item goes.
    r.drag((270.0, 300.0), (530.0, 300.0));
    r.cmd(r#"{"do":"style","radius":4}"#);
    r.drag((270.0, 300.0), (530.0, 300.0));
    assert_eq!(strokes(&r).iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1]);
}

/// A stroke's stretches follow each other along it; anything else is refused.
#[test]
fn stretches_out_of_order_are_refused() {
    let mut r = papers(true);
    waver(&mut r);
    let (_, stroke, _, _) = strokes(&r).remove(0);
    let add = |kept: Vec<[f64; 2]>| {
        let sheet = SheetId("sheet-1".into());
        let edit = Edit::Add {
            sheet,
            id: ItemId("x".into()),
            pen: Pen::default(),
            layer: None,
            body: Body::Stroke(Stroke { kept, ..stroke.clone() }),
        };
        let mut book = r.pad.book().clone();
        commit(&mut book, &mut History::default(), vec![edit], Stamp { at_ms: 1, nonce: 1 }).is_ok()
    };
    assert!(add(vec![[0.0, 2.5], [2.5, 4.0], [7.0, 9.0]]));
    for bad in [
        vec![[3.0, 2.0]],
        vec![[0.0, 4.0], [3.0, 5.0]],
        vec![[-1.0, 2.0]],
        vec![[0.0, f64::INFINITY]],
        vec![[f64::NAN, 2.0]],
    ] {
        assert!(!add(bad.clone()), "{bad:?}");
    }
}

/// Followed as it grows, a stroke falls where it does when followed at once, on the paper the rule names.
#[test]
fn a_centreline_followed_as_it_grows_falls_where_it_does_at_once() {
    let r = papers(true);
    let (papers, _) = Papers::of(r.pad.book(), &SheetId("sheet-1".into())).unwrap();
    // A walk that turns by whole steps, wide enough to cross both torn edges many times.
    let (mut at, mut seed) = (Point2::new(-120.0, 90.0), 7_u32);
    let nodes: Vec<Node> = (0..4000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let step = |bits: u32| f64::from(bits % 401) / 20.0 - 10.0;
            at = Point2::new(
                (at.x + step(seed >> 8)).clamp(-200.0, 200.0),
                (at.y + step(seed >> 19)).clamp(-260.0, 260.0),
            );
            Node { at, r: 1.0, press: 0.5, t: 0.0 }
        })
        .collect();
    let mut once = Vec::new();
    papers.follow(&nodes, &mut once);
    let mut grown: Vec<Reach> = Vec::new();
    for n in 1..=nodes.len() {
        papers.follow(&nodes[..n], &mut grown);
    }
    assert_eq!(grown, once);
    assert!(once.len() > 100, "{} stretches", once.len());
    assert!(once.windows(2).all(|w| w[0].to == w[1].from && w[0].on != w[1].on));
    assert_eq!((once[0].from, once[once.len() - 1].to), (0.0, 3999.0));
    for reach in &once {
        for w in stretch(&nodes, [reach.from, reach.to]).windows(2) {
            assert_eq!(Lands::On(seen(&r, w[0].1.at.midpoint(w[1].1.at))), reach.on);
        }
    }
}
