//! Elevations as figures of the book (K4): parts seen from a line of the plan, what is hidden behind them, on a page, and
//! following the drawing.

use crate::linked::{Rig, add, iid, p, pid, polyline, sid};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{
    Anchor, Body, Book, Definition, Dimension, How, Item, Number, Pen, Place, PlaceId, Rect, SheetKind, View,
};
use ludwig_book::off::{Act, Chosen};
use ludwig_book::pen::Dash;
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::refs::CurveRef;
use ludwig_book::section::{self, Cut, Shows, upright};
use ludwig_book::{Point2, Point3, Vec2, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

const ALL: Shows = Shows { seen: Seen::Elevation, beyond: true, hidden: true };
const PLAN: Frame =
    Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) };

fn facade(id: &str, from: Point2, to: Point2) -> Edit {
    Edit::AddView { id: sid(id), name: id.into(), frame: upright(&PLAN, from, to).unwrap(), shows: ALL }
}

fn part(name: &str, outline: &str, depth: f64) -> Edit {
    let def = Definition {
        name: name.into(),
        of: sid("plan"),
        outline: iid(outline),
        holes: vec![],
        how: How::Depth(depth),
        places: vec![PLAN].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    Edit::AddPart { id: pid(name), def }
}

fn rectangle(a: [f64; 2], b: [f64; 2]) -> path::Path {
    polyline(&[p(a[0], a[1]), p(b[0], a[1]), p(b[0], b[1]), p(a[0], b[1]), p(a[0], a[1])])
}

/// A low wall, 1 m high, before a house of 4 by 3 m that is 2.5 m high, seen from the front with the line's left end at 0.
fn rig() -> Rig {
    let mut r = Rig::new();
    r.edit(vec![Edit::DeletePart { id: pid("frame") }]);
    r.edit(vec![
        add("house", rectangle([1000.0, 2000.0], [5000.0, 5000.0])),
        add("wall", rectangle([0.0, 1000.0], [3000.0, 1200.0])),
        part("house", "house", 2500.0),
        part("wall", "wall", 1000.0),
        facade("a", p(0.0, 0.0), p(6000.0, 0.0)),
    ]);
    assert!(r.recut());
    r
}

/// Every line an engine made on a sheet, by its id, with its ends.
fn lines(book: &Book, sheet: &str) -> Vec<(String, [f64; 4])> {
    let ends = |i: &Item| match &i.body {
        Body::Path(p) => {
            let (a, b) = (p.path.start(), p.path.spans().last().unwrap().to());
            [a.x, a.y, b.x, b.y]
        }
        other => panic!("{other:?}"),
    };
    let live = book.sheet(&sid(sheet)).unwrap().live().filter(|i| i.meta.id.contains('/'));
    let mut all: Vec<_> = live.map(|i| (i.meta.id.clone(), ends(i))).collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| a.0.cmp(&b.0));
    all
}

fn line(book: &Book, id: &str) -> [f64; 4] {
    let all = lines(book, "a");
    all.iter().find(|l| l.0 == id).unwrap_or_else(|| panic!("no {id} in {all:?}")).1
}

/// What stands behind a part of glass is seen through it. The material alone tells, so the wall and the house stay the
/// solids they were, and the view follows.
#[test]
fn what_stands_behind_glass_is_seen() {
    let mut r = rig();
    let hidden = |r: &Rig| {
        let sheet = r.book.sheet(&sid("a")).unwrap();
        sheet.live().filter(|i| i.meta.id.starts_with("hidden/house/")).count()
    };
    let before = hidden(&r);
    assert!(before > 0);
    let def = r.book.part(&pid("wall")).unwrap().def.clone();
    let glass = Definition { about: crate::hatched::of_a("LW-GLASS"), ..def.clone() };
    r.edit(vec![Edit::SetPart { id: pid("wall"), def: glass }]);
    assert!(r.recut());
    assert_eq!(hidden(&r), 0);
    r.edit(vec![Edit::SetPart { id: pid("wall"), def }]);
    assert!(r.recut());
    assert_eq!(hidden(&r), before);
}

#[test]
fn a_line_on_the_plan_shows_what_is_seen_and_what_is_hidden_by_the_names_of_the_faces() {
    let r = rig();
    // The outlines run along the bottom, the right, the top and the left: spans 0 to 3; `start` lies on the ground.
    let must = [
        ("hidden/house/0/house.0+house.3/0", [1000.0, 0.0, 1000.0, 1000.0]),
        ("hidden/house/0/house.0+start/0", [1000.0, 0.0, 3000.0, 0.0]),
        ("seen/house/0/end+house.0/0", [1000.0, 2500.0, 5000.0, 2500.0]),
        ("seen/house/0/house.0+house.1/0", [5000.0, 0.0, 5000.0, 2500.0]),
        ("seen/house/0/house.0+house.3/0", [1000.0, 1000.0, 1000.0, 2500.0]),
        ("seen/house/0/house.0+start/0", [3000.0, 0.0, 5000.0, 0.0]),
        ("seen/wall/0/end+wall.0/0", [0.0, 1000.0, 3000.0, 1000.0]),
        ("seen/wall/0/start+wall.0/0", [0.0, 0.0, 3000.0, 0.0]),
        ("seen/wall/0/wall.0+wall.1/0", [3000.0, 0.0, 3000.0, 1000.0]),
        ("seen/wall/0/wall.0+wall.3/0", [0.0, 0.0, 0.0, 1000.0]),
    ];
    // The house's foot lies on the wall's and behind it, so there the wall's is the one drawn.
    let must: Vec<_> = must.iter().filter(|m| m.0 != "hidden/house/0/house.0+start/0").collect();
    let is = lines(&r.book, "a");
    assert_eq!(is.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), must.iter().map(|m| m.0).collect::<Vec<_>>());
    for (l, m) in is.iter().zip(must) {
        assert!(l.1.iter().zip(m.1).all(|(a, b)| (a - b).abs() < 1e-9), "{l:?} is not {m:?}");
    }
    let sheet = r.book.sheet(&sid("a")).unwrap();
    assert_eq!(seen_as(sheet), Some(Seen::Elevation));
    let look = |id: &str| r.book.pen(sheet.item(&iid(id)).unwrap());
    let (seen, hidden) = (look("seen/wall/0/end+wall.0/0"), look("hidden/house/0/house.0+house.3/0"));
    assert!(seen.dash == Dash::Solid && hidden.dash == Dash::Dashed && hidden.size < seen.size);

    // From behind the house hides the wall, and what is on the right is on the left.
    let mut r = r;
    r.edit(vec![facade("back", p(6000.0, 6000.0), p(0.0, 6000.0))]);
    assert!(r.recut());
    let back = lines(&r.book, "back");
    let of = |id: &str| back.iter().find(|l| l.0 == id).map(|l| l.1);
    assert_eq!(of("seen/house/0/end+house.2/0"), Some([1000.0, 2500.0, 5000.0, 2500.0]));
    assert_eq!(of("hidden/wall/0/end+wall.2/0"), Some([3000.0, 1000.0, 5000.0, 1000.0]), "{back:?}");
    assert_eq!(of("seen/wall/0/end+wall.2/0"), Some([5000.0, 1000.0, 6000.0, 1000.0]));
}

#[test]
fn it_follows_the_drawing_in_the_same_step_and_keeps_what_is_measured_on_it() {
    let mut r = rig();
    let (a, b) = (p(5000.0, 0.0), p(5000.0, 2500.0));
    let end = |t| On::End { curve: CurveRef { item: iid("seen/house/0/house.0+house.1/0"), span: 0 }, t };
    let on = Box::new([Some(end(0.0)), Some(end(1.0)), None]);
    let body = Dimension { on, number: Number::Plain, ..Dimension::new(a, b, String::new(), 60.0, 1.0) };
    r.edit(vec![Edit::Add {
        sheet: sid("a"),
        id: iid("d"),
        pen: Pen::default(),
        layer: None,
        body: Body::Dimension(body),
    }]);
    let was = lines(&r.book, "a");
    assert!(!r.recut(), "what is right already changes nothing");
    let higher = |depth| match part("house", "house", depth) {
        Edit::AddPart { id, def } => Edit::SetPart { id, def },
        _ => unreachable!(),
    };
    r.edit(vec![higher(3100.0)]);
    assert!(r.recut());
    let Body::Dimension(d) = &r.book.sheet(&sid("a")).unwrap().item(&iid("d")).unwrap().body else { panic!() };
    assert!(!d.unresolved && d.text == "3100", "{d:?}");
    let now = lines(&r.book, "a");
    assert_eq!(lines(&Book::from_json(&r.book.to_json()).unwrap(), "a"), now, "kept in the file");
    r.undo();
    assert_eq!(lines(&r.book, "a"), was, "one undo takes the part and its elevation back");
    assert!(!r.recut());

    // Ink elsewhere asks nothing of the kernel; a part that is moved does.
    r.edit(vec![add("ink", polyline(&[p(0.0, 0.0), p(5.0, 5.0)]))]);
    assert!(!r.recut());
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("wall"), place: Place::translate(Vec2::new(500.0, 0.0)) }]);
    assert!(r.recut());
    assert_eq!(line(&r.book, "seen/wall/0/end+wall.0/0"), [500.0, 1000.0, 3500.0, 1000.0]);
    // A line of an elevation is no more moved by hand than one of a section.
    let why = r.refused(Edit::Delete { sheet: sid("a"), id: iid("seen/wall/0/end+wall.0/0") });
    assert!(why.contains("change the drawing"), "{why}");
}

#[test]
fn hidden_lines_go_on_their_layer_when_the_book_has_it() {
    let mut r = Rig::new();
    let def = LayerDef { weight: 13, dash: Dash::Dashed, ..LayerDef::new(section::HIDDEN_LAYER.into()) };
    r.edit(vec![
        Edit::AddLayer { id: LayerId("h".into()), def: def.clone() },
        // Behind the first row of frames, seen from the front.
        facade("a", p(0.0, -100.0), p(4000.0, -100.0)),
    ]);
    assert!(r.recut());
    let sheet = r.book.sheet(&sid("a")).unwrap();
    let on = |i: &Item| i.on.as_ref().map(|o| o.layer.0.clone());
    let of = |kind: &str| sheet.live().filter(|i| i.meta.id.starts_with(kind)).map(on).collect::<Vec<_>>();
    assert!(!of("hidden/").is_empty() && of("hidden/").iter().all(|l| l.as_deref() == Some("h")));
    assert!(!of("seen/").is_empty() && of("seen/").iter().all(Option::is_none));
    // Shut, the layer takes them all out of sight.
    r.edit(vec![Edit::SetLayer { id: LayerId("h".into()), def: LayerDef { hidden: true, ..def } }]);
    assert!(!r.recut());
}

#[test]
fn a_line_through_a_part_cuts_it_and_one_along_its_face_does_not() {
    let mut r = rig();
    // Along the front of the house: the wall lies before it and is gone, the house is seen and not cut.
    r.edit(vec![facade("face", p(0.0, 2000.0), p(6000.0, 2000.0))]);
    assert!(r.recut());
    let ids = |r: &Rig, sheet: &str| lines(&r.book, sheet).into_iter().map(|l| l.0).collect::<Vec<_>>();
    let on = ids(&r, "face");
    assert!(on.len() == 4 && on.iter().all(|id| id.starts_with("seen/house/")), "{on:?}");
    // Through the house: a heavy outline, and nothing behind it but its own back, which the cut hides.
    r.edit(vec![facade("through", p(0.0, 3000.0), p(6000.0, 3000.0))]);
    assert!(r.recut());
    assert_eq!(ids(&r, "through"), ["cut/house/0/0"]);
}

#[test]
fn a_round_part_shows_its_outline_and_one_that_leans_shows_ellipses() {
    let mut r = rig();
    let round = Circle::new(p(4000.0, 800.0), 200.0, Tol::RESOLUTION).unwrap();
    r.edit(vec![
        add("disc", path::Path::from_circle(round, Tol::RESOLUTION).unwrap()),
        part("Column", "disc", 2000.0),
        Edit::AddView {
            id: sid("top"),
            name: "top".into(),
            frame: Frame::plan(Point3::new(0.0, 0.0, 9000.0)),
            shows: ALL,
        },
    ]);
    assert!(r.recut());
    let column = |r: &Rig, sheet: &str| {
        lines(&r.book, sheet).into_iter().filter(|l| l.0.contains("/Column/")).collect::<Vec<_>>()
    };
    let sides: Vec<_> = column(&r, "a").into_iter().filter(|l| l.1[0] == l.1[2]).map(|l| l.1[0]).collect();
    assert_eq!(sides, [3800.0, 4200.0], "{:?}", column(&r, "a"));
    // From above it is a circle, in arcs.
    let sheet = r.book.sheet(&sid("top")).unwrap();
    let arcs: Vec<_> = sheet.live().filter(|i| i.meta.id.starts_with("seen/Column/")).collect();
    let arc = |i: &Item| matches!(&i.body, Body::Path(q) if q.path.spans().all(|s| matches!(s, Span::Arc { center, .. } if center.distance(p(4000.0, 800.0)) < 1e-9)));
    assert!(!arcs.is_empty() && arcs.iter().all(|i| arc(i)));

    let leans = Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.8, 0.6) };
    let Edit::AddPart { id, def } = part("Column", "disc", 2000.0) else { unreachable!() };
    r.edit(vec![Edit::SetPart { id, def: Definition { places: vec![leans].into(), ..def } }]);
    assert!(r.recut());
    let cuts = r.solids.cuts(&r.book);
    assert!(cuts.iter().all(|c| c.why.is_none()), "{:?}", cuts.iter().map(|c| &c.why).collect::<Vec<_>>());
    let sheet = r.book.sheet(&sid("a")).unwrap();
    // Its foot is seen from the front, its far half hidden, and the plane cuts it in a longer ellipse.
    let oval = |id: &str| {
        let item = sheet.live().find(|i| i.meta.id == id);
        let Some(Body::Path(q)) = item.map(|i| &i.body) else { panic!("no path {id}") };
        let Some(Span::Free { way: Way::Ellipse { long, ratio, .. }, .. }) = q.path.spans().next() else { panic!() };
        (long, ratio, q.path.ellipse().is_some())
    };
    let near = |got: (Vec2, f64, bool), long: Vec2, whole: bool| {
        assert!((got.0 - long).length() < 1e-9 && (got.1 - 0.6).abs() < 1e-9 && got.2 == whole, "{got:?}");
    };
    near(oval("seen/Column/0/disc.0+start/0"), Vec2::new(200.0, 0.0), false);
    near(oval("hidden/Column/0/disc.0+start/0"), Vec2::new(200.0, 0.0), false);
    near(oval("cut/Column/0/0"), Vec2::new(0.0, 200.0 / 0.6), true);
}

#[test]
fn a_page_shows_it_to_scale_and_the_parts_alone_are_enough() {
    let mut r = rig();
    let view = Body::View(View::whole(sid("a"), 50.0));
    r.edit(vec![
        Edit::AddSheet { id: sid("page"), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::Add { sheet: sid("page"), id: iid("v"), pen: Pen::default(), layer: None, body: view },
    ]);
    let item = r.book.sheet(&sid("page")).unwrap().item(&iid("v")).unwrap().clone();
    let b = Derived::of(&r.book, &item).bounds.unwrap();
    let b = Rect { min: b.min, max: b.max };
    assert!((b.max.x - b.min.x - 5000.0 / 50.0 - 0.25).abs() < 0.01, "{b:?}");
    let least = r.book.of_parts();
    let all = r.solids.cuts(&r.book);
    r.solids.follow(&least);
    assert_eq!(r.solids.cuts(&least), all);
    assert_eq!(json::from_str::<Vec<Cut>>(&json::to_string(&all)).unwrap(), all, "to the bit");
}

#[test]
fn its_lines_are_as_wide_as_on_paper_at_the_scale_that_suits_its_size() {
    // A line of 0.25 mm drawn in model mm is not seen on a house: it is drawn as on a sheet at 1:50.
    let scales = |r: &Rig| {
        let mut all: Vec<f64> = Vec::new();
        for item in r.book.sheet(&sid("a")).unwrap().live() {
            let Body::Path(path) = &item.body else { panic!() };
            all.push(path.scale * 96.0 / 25.4);
        }
        ludwig_math::sorted::sort_by(&mut all, f64::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        all.iter().map(|n| n.round()).collect::<Vec<_>>()
    };
    let mut r = rig();
    assert_eq!(scales(&r), [50.0]);
    // A town's length away, all of them follow, and one that is made later is as wide as the rest.
    r.edit(vec![
        add("far", rectangle([100_000.0, 2000.0], [104_000.0, 5000.0])),
        Edit::AddPart { id: pid("far"), def: Definition { outline: iid("far"), ..r.book.parts[1].def.clone() } },
    ]);
    assert!(r.recut());
    assert_eq!(scales(&r), [1000.0]);
}

/// Sections, elevations and floor plans were three kinds, each asked for by name. What a view is called draws nothing now:
/// only its plane and its two switches do.
#[test]
fn what_a_view_is_called_changes_no_line_of_it() {
    let mut r = rig();
    let called = [Seen::Plan, Seen::Section, Seen::Elevation];
    // Through the low wall: the house stands behind it, a part of it hidden.
    let frame = upright(&PLAN, p(0.0, 1100.0), p(6000.0, 1100.0)).unwrap();
    let mut held = Vec::new();
    for (n, (beyond, hidden)) in [(false, false), (true, false), (true, true)].into_iter().enumerate() {
        let id = |seen| sid(&format!("{n} {seen:?}"));
        let view =
            |seen| Edit::AddView { id: id(seen), name: id(seen).0, frame, shows: Shows { seen, beyond, hidden } };
        r.edit(called.map(view).to_vec());
        let cuts = r.solids.cuts(&r.book);
        let of = |seen| cuts.iter().find(|c| c.sheet == id(seen)).map(|c| (c.loops.clone(), c.lines.clone())).unwrap();
        assert!(called.iter().all(|seen| of(*seen) == of(Seen::Plan)), "{n}");
        let (loops, lines) = of(Seen::Plan);
        held.push([loops.len(), lines.iter().filter(|l| !l.hidden).count(), lines.iter().filter(|l| l.hidden).count()]);
    }
    let [[cut, 0, 0], [same, seen, 0], [again, still, hidden]] = held[..] else { panic!("{held:?}") };
    assert!(cut == 1 && same == cut && again == cut && seen > 0 && still == seen && hidden > 0, "{held:?}");
}

#[test]
fn a_switch_in_a_view_brings_and_takes_its_lines() {
    let mut r = rig();
    // Through the low wall, the house behind it.
    r.edit(vec![facade("through", p(0.0, 1100.0), p(6000.0, 1100.0))]);
    assert!(r.recut());
    let kinds = |r: &Rig| {
        let all = lines(&r.book, "through");
        ["cut/", "seen/", "hidden/"].map(|kind| all.iter().filter(|l| l.0.starts_with(kind)).count())
    };
    let all = kinds(&r);
    let [cut, seen, hidden] = all;
    assert!(cut > 0 && seen > 0 && hidden > 0, "{all:?}");
    for (beyond, with, held) in
        [(true, false, [cut, seen, 0]), (false, false, [cut, 0, 0]), (false, true, [cut, 0, 0]), (true, true, all)]
    {
        r.edit(vec![Edit::SetShows { sheet: sid("through"), beyond, hidden: with }]);
        assert!(r.recut() || held == kinds(&r));
        assert_eq!(kinds(&r), held, "beyond {beyond}, hidden {with}");
    }
}

#[test]
fn a_solid_whose_layer_one_drawing_hides_is_gone_there_alone_and_uncovers_what_it_hid() {
    let mut r = rig();
    let id = || LayerId("front".into());
    let mut def = r.book.part(&pid("wall")).unwrap().def.clone();
    def.about.layer = Some(id());
    r.edit(vec![
        Edit::AddLayer { id: id(), def: LayerDef::new("Front".into()) },
        Edit::SetPart { id: pid("wall"), def },
        // Through the wall and the house: both are cut there.
        facade("b", p(2000.0, 0.0), p(2000.0, 6000.0)),
    ]);
    r.recut();
    let of = |r: &Rig, sheet: &str, part: &str| {
        lines(&r.book, sheet).iter().filter(|(id, _)| id.split('/').any(|name| name == part)).count()
    };
    let covered = |r: &Rig| lines(&r.book, "a").iter().filter(|(id, _)| id.starts_with("hidden/house")).count();
    let was = ["a", "b"].map(|sheet| of(&r, sheet, "wall"));
    let (before, house) = (covered(&r), lines(&r.book, "b"));
    assert!(was[0] > 0 && was[1] > 0);

    r.edit(vec![Edit::HideLayers { sheet: sid("a"), without: vec![id()] }]);
    assert!(r.recut());
    assert_eq!([of(&r, "a", "wall"), of(&r, "b", "wall")], [0, was[1]], "the other drawing keeps it");
    assert!(covered(&r) < before, "what it stood before is seen now");

    r.edit(vec![
        Edit::HideLayers { sheet: sid("a"), without: vec![] },
        Edit::HideLayers { sheet: sid("b"), without: vec![id()] },
    ]);
    assert!(r.recut());
    assert_eq!([of(&r, "a", "wall"), of(&r, "b", "wall")], [was[0], 0], "nor is it cut");
    assert!(lines(&r.book, "b").len() < house.len());
}

#[test]
fn what_lies_on_a_hidden_layer_is_neither_seen_nor_cut() {
    let mut r = rig();
    let layer = LayerId("w".into());
    let def = LayerDef::new("Walls".into());
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    r.edit(vec![
        Edit::AddView {
            id: sid("s"),
            name: "s".into(),
            frame: upright(&PLAN, p(0.0, 1100.0), p(6000.0, 1100.0)).unwrap(),
            shows,
        },
        Edit::AddLayer { id: layer.clone(), def },
        Edit::Lay {
            sheet: sid("plan"),
            id: iid("wall"),
            layer: Some(layer.clone()),
            own: ludwig_book::layer::Own::default(),
        },
    ]);
    r.recut();
    let of = |r: &Rig, sheet: &str, kind: &str| {
        r.book.sheet(&sid(sheet)).unwrap().live().filter(|i| i.meta.id.starts_with(kind)).count()
    };
    let behind = of(&r, "a", "hidden/house");
    for view in ["a", "s"] {
        r.edit(r.book.mend_layers(None, Some(&sid(view)), Act::Hide, std::slice::from_ref(&layer)));
    }
    r.recut();
    assert_eq!((of(&r, "a", "seen/wall"), of(&r, "s", "cut/wall")), (0, 0));
    assert!(of(&r, "a", "hidden/house") < behind);
}

/// A solid hidden in a drawing of one's own (V555) is its lines there: one that a new shape brings is hidden too, on another drawing not.
/// How many lines the view `a` has of a solid.
fn of(r: &Rig, solid: &str) -> usize {
    let on = r.book.sheet(&sid("a")).unwrap();
    on.live().filter(|i| i.meta.id.split('/').any(|name| name == solid)).count()
}

#[test]
fn a_solid_hidden_in_a_drawing_has_no_line_there_and_hides_none() {
    let mut r = rig();
    let (house, wall) = (of(&r, "house"), of(&r, "wall"));
    assert!(house > 0 && wall > 0);
    let on = r.book.sheet(&sid("a")).unwrap();
    let line = on.live().find(|i| i.meta.id.split('/').any(|name| name == "wall")).unwrap().meta.id.clone();
    let some = Chosen { items: vec![(sid("a"), iid(&line))], ..Chosen::default() };
    r.edit(r.book.mend_things(Some(&sid("a")), Act::Hide, &some));
    r.recut();
    assert_eq!(of(&r, "wall"), 0, "its line stands for it");
    assert!(r.book.part(&pid("wall")).unwrap().def.places.iter().all(|at| at.mark.is_none()), "the model is as it was");
    let dashed = lines(&r.book, "a").len();
    r.edit(r.book.mend_things(Some(&sid("a")), Act::Show, &some));
    r.edit(r.book.mend_things(Some(&sid("a")), Act::SwapHidden, &Chosen::default()));
    r.recut();
    assert_eq!((of(&r, "house"), of(&r, "wall")), (0, 0), "both were in sight, so neither is now: {dashed}");
}

#[test]
fn what_the_model_hides_stays_in_a_drawing_of_ones_own() {
    let mut r = rig();
    let was = lines(&r.book, "a");
    let wall = Chosen { solids: vec![(pid("wall"), PlaceId(0))], ..Chosen::default() };
    r.edit(r.book.mend_things(None, Act::Hide, &wall));
    r.recut();
    assert_eq!(lines(&r.book, "a"), was);
    r.edit(r.book.mend_things(None, Act::Show, &wall));
    r.recut();
    assert_eq!(lines(&r.book, "a"), was);
}
