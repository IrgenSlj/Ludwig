//! Place view (L3): the pick and the call put one figure on the page at the same bits, the middle of what it shows
//! where it was put, and every view follows the figure.

use crate::rig::Rig;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Item, ItemId, Path, SheetId, SheetKind};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

/// A rectangle from its lower left corner to its upper right.
fn rectangle(a: Point2, b: Point2) -> Body {
    let spans = [p(b.x, a.y), b, p(a.x, b.y), a].map(|to| Span::Line { to });
    Body::Path(Path::new(PlanePath::new(a, &spans, TOL).unwrap(), 1.0))
}

/// The rig's page over two figures: the flat frame, and a sill with nothing on it yet.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    let mut edits = Vec::new();
    for id in ["frame", "sill"] {
        let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
        edits.push(Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor });
    }
    for id in ["sill", "frame"] {
        edits.push(Edit::MoveSheet { sheet: sid(id), above: None });
    }
    let pen = r.pad.style().pen;
    for (id, body) in [
        ("outline", rectangle(p(0.0, 0.0), p(1200.0, 1450.0))),
        ("opening", rectangle(p(110.0, 200.0), p(1090.0, 1380.0))),
    ] {
        edits.push(Edit::Add { sheet: sid("frame"), id: ItemId(id.into()), pen, body });
    }
    edit::commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 2 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r
}

fn run(rig: &mut Rig, data: &str) -> Result<(), String> {
    let proposal = rig.pad.call("place_view", &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok(())
}

fn views(rig: &Rig) -> Vec<Item> {
    rig.sheet().live().filter(|i| matches!(i.body, Body::View(_))).cloned().collect()
}

/// What a view shows of: the figure's sheet, N, and where the figure's lower left and upper right lie on the page.
fn seen(item: &Item) -> (String, f64, Point2, Point2) {
    let Body::View(view) = &item.body else { panic!("a view") };
    let onto = placed::onto(item).unwrap();
    (view.of.0.clone(), view.scale, onto.apply(p(0.0, 0.0)), onto.apply(p(1200.0, 1450.0)))
}

#[test]
fn the_pick_and_the_call_place_one_view_at_the_same_bits() {
    let (mut typed, mut hand) = (rig(), rig());
    hand.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    let at = hand.pad.viewport().to_screen(p(40.0, -60.0));
    hand.ev(Phase::Move, at);
    let draft = hand.pad.take_scene().draft.unwrap();
    assert_eq!(draft.parts.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count(), 2, "the figure's two paths");
    // The rig picks two pixels off, and nothing is there to snap to.
    hand.pick(p(40.0, -60.0));
    let [laid] = &views(&hand)[..] else { panic!("one view") };
    let (of, scale, low, high) = seen(laid);
    assert_eq!((of.as_str(), scale), ("frame", 50.0));
    let middle = low.lerp(high, 0.5);
    assert!((high - low).x == 24.0 && (high - low).y == 29.0, "{low:?} {high:?}");
    run(&mut typed, &format!(r#"{{"figure":"frame","scale":50,"middle":[{},{}]}}"#, middle.x, middle.y)).unwrap();
    assert_eq!(views(&typed)[0].body, laid.body);
    let (a, b) = (views(&typed)[0].place, laid.place);
    assert!((a.t - b.t).length() < 1e-12 && (a.a, a.b) == (b.a, b.b), "{a:?} {b:?}");

    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(views(&hand), [], "one undo takes the view and its place");
}

#[test]
fn a_view_put_on_a_corner_is_equal_to_the_bit_by_hand_and_by_call() {
    let (mut typed, mut hand) = (rig(), rig());
    // The wall's start: the pick snaps to it, and the call names it.
    let start = crate::rig::path(typed.sheet().item(&ItemId("wall".into())).unwrap()).start();
    hand.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    hand.cmd(r#"{"do":"text","text":"10"}"#);
    hand.pick(start);
    run(&mut typed, r#"{"figure":"frame","scale":10,"middle":{"on":"end","curve":{"item":"wall"},"t":0}}"#).unwrap();
    let (a, b) = (views(&typed), views(&hand));
    assert_eq!((a.len(), &a[0].body, a[0].place), (1, &b[0].body, b[0].place));
}

#[test]
fn tab_takes_the_next_figure_and_an_empty_one_has_its_origin_there() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    r.ev(Phase::Move, p(300.0, 400.0));
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]));
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([1, 2]));
    let frames = r.pad.take_scene().draft.unwrap().parts;
    assert!(matches!(&frames[..], [part] if matches!(part.geom, Geom::Frame(_))), "an empty view shows its mark");
    r.pick(p(40.0, -60.0));
    let (of, _, origin, _) = seen(&views(&r)[0]);
    assert!(of == "sill" && origin.distance(p(40.0, -60.0)) < 2.0, "{of} {origin:?}");
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]), "round again");
}

#[test]
fn a_refusal_says_what_is_missing_and_leaves_the_book() {
    let mut r = rig();
    let before = r.pad.book().to_json();
    for (args, why) in [
        (r#"{"figure":"wall","scale":50,"middle":[0,0]}"#, "wall is not a figure; one of frame, sill"),
        (r#"{"figure":"frame","scale":0,"middle":[0,0]}"#, "the N of 1:N, above zero"),
        (r#"{"figure":"frame","scale":50}"#, "middle"),
        (r#"{"figure":"frame","scale":50,"middle":{"on":"end","curve":{"item":"none"},"t":0}}"#, "does not resolve"),
    ] {
        let got = run(&mut r, args).unwrap_err();
        assert!(got.contains(why), "{args}: {got}");
    }
    // On a figure itself there is no paper to put a view on.
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let got = run(&mut r, r#"{"figure":"sill","scale":50,"middle":[0,0]}"#).unwrap_err();
    assert!(got.contains("lies on paper"), "{got}");
    assert_eq!(r.pad.book().to_json(), before);

    let mut bare = Rig::new(Catalogue::with(&ENTRIES));
    let got = run(&mut bare, r#"{"figure":"frame","scale":50,"middle":[0,0]}"#).unwrap_err();
    assert!(got.contains("no figure yet"), "{got}");
}
