//! Place view (L3): the pick and the call put one figure on the page at the same bits, the middle of what it shows
//! where it was put, and every view follows the figure.

use crate::rig::Rig;
use crate::rig::framed::framed as rig;
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId, Rect};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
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

/// A new view writes its name and scale under it, by hand and by call; a call for a placed one switches that alone.
#[test]
fn a_new_view_has_its_title_until_it_is_switched_off() {
    let titled = |r: &Rig| match &views(r)[..] {
        [Item { body: Body::View(view), .. }] => (view.titled, view.within),
        other => panic!("{other:?}"),
    };
    let mut r = rig();
    run(&mut r, r#"{"figure":"frame","scale":50,"middle":[100,80],"titled":false}"#).unwrap();
    assert_eq!(titled(&r), (false, None));
    let id = views(&r)[0].meta.id.clone();
    run(&mut r, &format!(r#"{{"view":"{id}","within":[0,0,600,1450]}}"#)).unwrap();
    run(&mut r, &format!(r#"{{"view":"{id}","titled":true}}"#)).unwrap();
    assert_eq!(titled(&r), (true, Some(Rect::from([0.0, 0.0, 600.0, 1450.0]))), "the part it shows stays");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(!titled(&r).0, "one step");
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

/// The part of the figure the first view shows.
fn within(rig: &Rig) -> Option<Rect> {
    let Body::View(view) = &views(rig)[0].body else { panic!("a view") };
    view.within
}

#[test]
fn a_call_places_a_part_by_its_own_middle_and_changes_it_later() {
    let mut r = rig();
    run(&mut r, r#"{"figure":"frame","scale":50,"middle":[100,80],"within":[0,0,600,1450]}"#).unwrap();
    assert_eq!(within(&r), Some(Rect::from([0.0, 0.0, 600.0, 1450.0])));
    let (_, _, low, high) = seen(&views(&r)[0]);
    assert_eq!((low, high), (p(94.0, 65.5), p(118.0, 94.5)), "the left half is about (100, 80)");
    let id = views(&r)[0].meta.id.clone();
    run(&mut r, &format!(r#"{{"view":"{id}","within":[600,0,1200,1450]}}"#)).unwrap();
    assert_eq!(within(&r), Some(Rect::from([600.0, 0.0, 1200.0, 1450.0])));
    assert_eq!(seen(&views(&r)[0]).2, low, "what it shows stays where it lies");
    run(&mut r, &format!(r#"{{"view":"{id}","within":null}}"#)).unwrap();
    assert_eq!(within(&r), None);
    for (args, why) in [
        (format!(r#"{{"view":"{id}","scale":20,"within":null}}"#), "alone with `within`"),
        (format!(r#"{{"view":"{id}","within":[600,0,0,1450]}}"#), "a box in model mm"),
        (r#"{"view":"wall","within":[0,0,1,1]}"#.into(), "a box in model mm"),
        (r#"{"view":"none","within":[0,0,1,1]}"#.into(), "none"),
    ] {
        let got = run(&mut r, &args).unwrap_err();
        assert!(got.contains(why), "{args}: {got}");
    }
}

#[test]
fn a_box_dragged_over_a_placed_view_leaves_that_part_of_it() {
    let mut r = rig();
    run(&mut r, r#"{"figure":"frame","scale":10,"middle":[100,80]}"#).unwrap();
    // At 1:10 the figure lies from (40, 7.5) to (160, 152.5).
    r.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    let screen = |r: &Rig, x, y| r.pad.viewport().to_screen(p(x, y));
    let (from, to) = (screen(&r, 50.0, 20.0), screen(&r, 90.0, 140.0));
    r.ev(Phase::Down, from);
    r.ev(Phase::Move, from.lerp(to, 0.5));
    r.ev(Phase::Move, to);
    let draft = r.pad.take_scene().draft.unwrap();
    assert_eq!(draft.hidden.len(), 1, "the view itself steps back");
    let all = draft.parts.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count();
    assert_eq!(all, 2, "and all of its figure shows under the box");
    r.ev(Phase::Up, to);
    let part = within(&r).expect("a part");
    let want = Rect::from([100.0, 125.0, 500.0, 1325.0]);
    assert!((part.min - want.min).length() < 1e-6 && (part.max - want.max).length() < 1e-6, "{part:?}");
    assert_eq!(views(&r).len(), 1, "no second view is placed");
    // A box may begin where the figure is no longer seen, so a part grows as well as shrinks.
    let (from, to) = (screen(&r, 150.0, 150.0), screen(&r, 45.0, 10.0));
    r.ev(Phase::Down, from);
    r.ev(Phase::Move, to);
    let draft = r.pad.take_scene().draft.unwrap();
    assert!(!draft.parts.iter().any(|p| matches!(p.geom, Geom::Clip(_))), "all of it shows, not the part from before");
    r.ev(Phase::Up, to);
    let part = within(&r).expect("a part");
    assert!((part.max - p(1100.0, 1425.0)).length() < 1e-6 && (part.min - p(50.0, 25.0)).length() < 1e-6, "{part:?}");
    r.cmd(r#"{"do":"undo"}"#);
    assert!((within(&r).unwrap().min - want.min).length() < 1e-6, "one step each");
    // A tap there places another, as before.
    r.pick(p(100.0, 80.0));
    assert_eq!(views(&r).len(), 2);
}

#[test]
fn the_example_of_the_paper_row_leads_to_a_page_that_takes_a_view() {
    let mut r = rig();
    let paper = |r: &mut Rig, args: &str| {
        let made = r.pad.call("edit_paper", &json::parse(args).unwrap(), vec![]).unwrap();
        let (base, id) = (made.base, made.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    };
    let view = |at: [i32; 2]| format!(r#"{{"figure":"frame","scale":20,"middle":[{},{}]}}"#, at[0], at[1]);
    // A page drawn at a scale of its own takes none, and the refusal says the way out.
    paper(&mut r, r#"{"format":"A4","scale":50}"#);
    let why = run(&mut r, &view([0, 0])).unwrap_err();
    assert!(why.contains("edit_paper with the scale null"), "{why}");
    let example = Catalogue::with(&ENTRIES).find("edit_paper").unwrap().call().unwrap().example;
    paper(&mut r, example);
    run(&mut r, &view([0, 0])).unwrap();
    assert_eq!(views(&r).len(), 1);

    // The frame at 1:20 is 60 by 72.5 on a page of 210 by 297 about the origin.
    let mut told = |at| r.pad.call("place_view", &json::parse(&view(at)).unwrap(), vec![]).unwrap().notes.clone();
    assert!(told([0, 0]).is_empty() && told([75, 112]).is_empty());
    assert_eq!(
        told([100, 0]),
        [
            "the view lies partly off the page: it takes [70, -36.25, 130, 36.25] and the page is [-105, -148.5, 105, 148.5]"
        ]
    );
    assert!(told([400, 0])[0].starts_with("the view lies off the page"));
}
