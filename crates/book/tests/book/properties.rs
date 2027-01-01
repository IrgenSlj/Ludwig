//! The sketchbook contract: edits, undo as new versions, merge convergence, the file format, eraser and lasso.

use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, redo, undo};
use ludwig_book::hit::{Shape, Take, Window, lasso};
use ludwig_book::model::{
    Anchor, Body, Book, Guide, ItemId, Medium, Note, Pen, Place, Pressure, Sample, SheetId, SheetKind, Size, Sticky,
    Stroke,
};
use ludwig_book::outline::{outline, trace};
use ludwig_book::{Point2, Vec2};
use proptest::prelude::*;

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

fn sheet() -> SheetId {
    SheetId("s".into())
}

fn id(s: &str) -> ItemId {
    ItemId(s.into())
}

/// A straight pen stroke from `a` to `b`.
fn stroke(a: Point2, b: Point2) -> Body {
    let samples = (0..=20)
        .map(|i| {
            let t = i as f64 / 20.0;
            Sample { at: a.lerp(b, t), pressure: 0.6, tilt_deg: 0.0, t_ms: i as f64 * 8.0, toward_deg: 0.0 }
        })
        .collect();
    Body::Stroke(Stroke {
        pressure: Pressure::Device,
        scale: 1.0,
        samples,
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: None,
        kept: Vec::new(),
    })
}

fn add(i: &str, body: Body) -> Edit {
    Edit::Add { sheet: sheet(), id: id(i), pen: Pen::default(), layer: None, body }
}

fn base() -> (Book, History) {
    let mut book = Book::new("Frame detail");
    let mut h = History::default();
    let mut edits = vec![Edit::AddSheet {
        id: sheet(),
        name: "Plan markup".into(),
        kind: SheetKind::Trace,
        anchor: Anchor::View { view: "plan-1".into(), frame: ludwig_book::frame::Frame::plan(Default::default()) },
    }];
    for k in 0..5 {
        let y = k as f64 * 20.0;
        edits.push(add(&format!("i{k}"), stroke(Point2::new(0.0, y), Point2::new(100.0, y))));
    }
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

#[test]
fn undo_and_redo_are_new_versions() {
    let (mut book, mut h) = base();
    commit(&mut book, &mut h, vec![Edit::Delete { sheet: sheet(), id: id("i2") }], st(2)).unwrap();
    let s = book.sheet(&sheet()).unwrap();
    assert_eq!(s.live().count(), 4);
    assert_eq!(s.item(&id("i2")).unwrap().meta.version, 2);

    assert!(undo(&mut book, &mut h, st(3)));
    let i2 = book.sheet(&sheet()).unwrap().item(&id("i2")).unwrap().clone();
    assert!(!i2.meta.deleted);
    assert_eq!((i2.meta.version, i2.meta.nonce), (3, 3));

    assert!(redo(&mut book, &mut h, st(4)));
    let i2 = book.sheet(&sheet()).unwrap().item(&id("i2")).unwrap();
    assert!(i2.meta.deleted && i2.meta.version == 4);

    // Undo past the first commit removes the sheet and its strokes as tombstones.
    assert!(undo(&mut book, &mut h, st(5)) && undo(&mut book, &mut h, st(6)));
    assert!(!undo(&mut book, &mut h, st(7)));
    let s = book.sheet(&sheet()).unwrap();
    assert!(s.head.meta.deleted && s.live().count() == 0);
}

#[test]
fn the_last_200_steps_undo_and_an_undone_branch_never_lends_its_ids() {
    let (mut book, mut h) = base();
    let dot = |i: u32| stroke(Point2::new(f64::from(i), 0.0), Point2::new(f64::from(i), 1.0));
    let mut stamp = (2..).map(st);
    for i in 0..205 {
        commit(&mut book, &mut h, vec![add(&format!("n{i}"), dot(i))], stamp.next().unwrap()).unwrap();
    }
    let live = |book: &Book| book.sheet(&sheet()).unwrap().live().count();
    let full = live(&book);
    let undone = (0..).take_while(|_| undo(&mut book, &mut h, stamp.next().unwrap())).count();
    assert_eq!((undone, live(&book)), (200, full - 200), "the five oldest steps and the base stay");
    let redone = (0..).take_while(|_| redo(&mut book, &mut h, stamp.next().unwrap())).count();
    assert_eq!((redone, live(&book)), (200, full));
    // A new step after an undo ends the old branch. Its id names what it named, for a peer may have it.
    assert!(undo(&mut book, &mut h, stamp.next().unwrap()));
    commit(&mut book, &mut h, vec![add("other", dot(0))], stamp.next().unwrap()).unwrap();
    assert!(!redo(&mut book, &mut h, stamp.next().unwrap()));
    let again = commit(&mut book, &mut h, vec![add("n204", dot(1))], stamp.next().unwrap());
    assert_eq!(again, Err(EditError::Exists("n204".into())));
}

#[test]
fn a_refused_batch_changes_nothing() {
    let (mut book, mut h) = base();
    let before = book.clone();
    let err = commit(
        &mut book,
        &mut h,
        vec![
            Edit::Delete { sheet: sheet(), id: id("i0") },
            add("i9", stroke(Point2::new(0.0, 0.0), Point2::new(1.0, 1.0))),
            add("i1", stroke(Point2::new(0.0, 0.0), Point2::new(1.0, 1.0))),
        ],
        st(2),
    );
    assert_eq!(err, Err(EditError::Exists("i1".into())));
    assert_eq!(book, before);
    assert!(undo(&mut book, &mut h, st(3)), "the refused batch left no step behind the base one");
}

#[test]
fn an_undo_reaches_a_peer_that_already_has_the_stroke() {
    let (mut a, mut ha) = base();
    commit(&mut a, &mut ha, vec![add("new", stroke(Point2::new(0.0, 0.0), Point2::new(5.0, 5.0)))], st(10)).unwrap();
    let mut b = a.clone();
    undo(&mut a, &mut ha, st(11));
    assert_eq!(merge(&mut b, &a), 1);
    assert!(b.sheet(&sheet()).unwrap().item(&id("new")).unwrap().meta.deleted);
}

#[test]
fn file_round_trip_is_byte_stable() {
    let (mut book, mut h) = base();
    let note = Body::Note(Note {
        text: "kitchen needs\nthe morning light".into(),
        at: Point2::new(10.0, 30.0),
        em: 18.0,
        extent: Vec2::new(150.0, 45.0),
        sticky: Some(Sticky::Mint),
        lettered: false,
        typed: false,
    });
    commit(&mut book, &mut h, vec![add("n", note)], st(2)).unwrap();
    commit(
        &mut book,
        &mut h,
        vec![Edit::Place { sheet: sheet(), id: id("n"), place: Place::translate(Vec2::new(5.0, 0.0)) }],
        st(3),
    )
    .unwrap();
    let text = book.to_json();
    assert!(text.starts_with(r#"{"format":"ludwig.sketch/1","project":"Frame detail""#));
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back, book);
    assert_eq!(back.to_json(), text);
    assert!(Book::from_json(&text.replace("ludwig.sketch/1", "ludwig.sketch/2")).is_err());
    assert!(Book::from_json(&text.replace(r#""order":"W""#, r#""order":"W0""#)).is_err());
}

#[test]
fn eraser_and_lasso() {
    let (book, _) = base();
    let s = book.sheet(&sheet()).unwrap();
    let shapes: Vec<_> = s.live().map(|i| (i.meta.id.clone(), Shape::of(&book, i))).collect();
    // A short vertical swipe at x = 50 between y = 15 and y = 25 touches only the line at y = 20.
    let hit: Vec<_> = shapes
        .iter()
        .filter(|(_, sh)| sh.erased_by(Point2::new(50.0, 15.0), Point2::new(50.0, 25.0), 0.5))
        .map(|(i, _)| i.as_str())
        .collect();
    assert_eq!(hit, ["i1"]);
    // A swipe 3 units beside a line (ink half-width about 1.3) misses at tolerance 0.5 and hits at 2.
    let beside = |tol| shapes[0].1.erased_by(Point2::new(40.0, -3.0), Point2::new(60.0, -3.0), tol);
    assert!(!beside(0.5) && beside(2.0));

    let loop_ =
        [Point2::new(-10.0, -10.0), Point2::new(110.0, -10.0), Point2::new(110.0, 30.0), Point2::new(-10.0, 30.0)];
    let ids = |mode| lasso(&book, s, &loop_, mode).iter().map(|i| i.meta.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(Take::Inside), ["i0", "i1"]);
    let cut = [Point2::new(50.0, -10.0), Point2::new(150.0, -10.0), Point2::new(150.0, 50.0), Point2::new(50.0, 50.0)];
    assert!(lasso(&book, s, &cut, Take::Inside).is_empty());
    assert_eq!(lasso(&book, s, &cut, Take::Touch).len(), 3);
    // The same boxes as windows: dragged right takes what is inside, dragged left what it touches.
    let w = |a: Point2, b: Point2| Window { from: a, to: b }.items(&book, s).len();
    assert_eq!(w(loop_[0], loop_[2]), 2);
    assert_eq!(w(cut[2], cut[0]), 3);
    assert_eq!(w(cut[0], cut[2]), 0);
}

/// Bits of a fixed outline: identical on every target (run on wasm too).
#[test]
fn outline_is_deterministic() {
    let Body::Stroke(s) = stroke(Point2::new(0.0, 0.0), Point2::new(37.0, 11.0)) else { unreachable!() };
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for m in Medium::ALL {
        for p in outline(&trace(m, Size::BOLD, &s)) {
            for b in [p.x.to_bits(), p.y.to_bits()] {
                h = (h ^ b).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    assert_eq!(h, OUTLINE_BITS, "outline bits changed: {h:#x}");
}

const OUTLINE_BITS: u64 = 0xe034_cea3_010e_4f89;

#[derive(Clone, Debug)]
enum Op {
    Add(u8),
    Delete(u8),
    Move(u8, i8),
    Restyle(u8),
    Raise(u8),
    Undo,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0u8..8).prop_map(Op::Add),
        (0u8..8).prop_map(Op::Delete),
        (0u8..8, any::<i8>()).prop_map(|(k, d)| Op::Move(k, d)),
        (0u8..8).prop_map(Op::Restyle),
        (0u8..8).prop_map(Op::Raise),
        Just(Op::Undo),
    ]
}

fn run(book: &mut Book, h: &mut History, peer: &str, ops: &[(Op, u32)]) {
    for (n, (op, nonce)) in ops.iter().enumerate() {
        let item = |k: u8| if k < 5 { id(&format!("i{k}")) } else { id(&format!("{peer}{k}")) };
        let edit = match op {
            Op::Add(k) => add(&format!("{peer}{k}"), stroke(Point2::new(*k as f64, 0.0), Point2::new(9.0, n as f64))),
            Op::Delete(k) => Edit::Delete { sheet: sheet(), id: item(*k) },
            Op::Move(k, d) => {
                Edit::Place { sheet: sheet(), id: item(*k), place: Place::translate(Vec2::new(*d as f64, 1.0)) }
            }
            Op::Restyle(k) => Edit::Restyle {
                sheet: sheet(),
                id: item(*k),
                pen: Pen { medium: Medium::Marker, size: Size::FINE, ..Pen::default() },
            },
            Op::Raise(k) => Edit::Raise { sheet: sheet(), id: item(*k) },
            Op::Undo => {
                undo(book, h, st(*nonce));
                continue;
            }
        };
        let _ = commit(book, h, vec![edit], st(*nonce));
    }
}

proptest! {
    #[test]
    fn merge_converges(
        a_ops in prop::collection::vec((op(), any::<u32>()), 0..24),
        b_ops in prop::collection::vec((op(), any::<u32>()), 0..24),
    ) {
        let (base, _) = base();
        let (mut a, mut b) = (base.clone(), base.clone());
        run(&mut a, &mut History::default(), "a", &a_ops);
        run(&mut b, &mut History::default(), "b", &b_ops);
        let mut ab = a.clone();
        merge(&mut ab, &b);
        let mut ba = b.clone();
        merge(&mut ba, &a);
        prop_assert_eq!(&ab.sheets, &ba.sheets);
        prop_assert_eq!(merge(&mut ab, &a), 0);
        prop_assert_eq!(merge(&mut ab, &b), 0);
    }
}

proptest! {
    /// Every finite sample value survives save and reload bit for bit, so a reloaded book replays and merges the
    /// same as the one saved.
    #[test]
    fn samples_round_trip_exactly(
        pts in prop::collection::vec((-1.0e7f64..1.0e7, -1.0e7f64..1.0e7, 0.0f64..1.0, 0.0f64..90.0), 2..40),
    ) {
        let (mut book, mut h) = base();
        let samples = pts
            .iter()
            .enumerate()
            .map(|(i, &(x, y, pressure, tilt_deg))| Sample { at: Point2::new(x, y), pressure, tilt_deg, t_ms: i as f64 * 7.3, toward_deg: 0.0 })
            .collect();
        let body = Body::Stroke(Stroke { pressure: Pressure::Device, scale: 0.264_583_3, samples, guide: Guide::Hand, turns: Vec::new(), edge_ink: None, stabilization: None, began: None, kept: Vec::new() });
        commit(&mut book, &mut h, vec![add("p", body)], st(9)).unwrap();
        let back = Book::from_json(&book.to_json()).unwrap();
        prop_assert_eq!(back, book);
    }
}
