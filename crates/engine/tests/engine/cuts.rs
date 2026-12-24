//! Sections as figures of the book (S1b): the flat frame of docs/KERNEL.md in its six places, cut along lines of the plan, on
//! a page, and following the drawing.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, sid, widen};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Anchor, Body, Book, Definition, Dimension, How, Number, Path, Pen, Place, Rect};
use ludwig_book::model::{Item, PlaceId, SheetKind, View};
use ludwig_book::pen::Size;
use ludwig_book::placed::Seen;
use ludwig_book::refs::CurveRef;
use ludwig_book::section::{self, Cut, Shows, upright};
use ludwig_book::{Point2, Point3, Vec2, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

const PLAN: Frame =
    Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) };

fn section(id: &str, frame: Frame) -> Edit {
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    Edit::AddView { id: sid(id), name: id.into(), frame, shows }
}

/// The frame cut upright across the middle of the first column, from below it upwards.
fn rig() -> Rig {
    let mut r = Rig::new();
    r.edit(vec![section("a", upright(&PLAN, p(600.0, -100.0), p(600.0, 4000.0)).unwrap())]);
    assert!(r.recut());
    r
}

fn lines(book: &Book, sheet: &str) -> Vec<(String, path::Path)> {
    let path = |i: &Item| match &i.body {
        Body::Path(p) => p.path.clone(),
        other => panic!("{other:?}"),
    };
    let live = book.sheet(&sid(sheet)).unwrap().live();
    live.filter(|i| i.meta.id.starts_with("cut/")).map(|i| (i.meta.id.clone(), path(i))).collect()
}

/// The box round each line of the section, as `[x0, y0, x1, y1]`.
fn boxes(r: &Rig) -> Vec<[f64; 4]> {
    let of = |path: &path::Path| {
        let ends = || path.spans().map(|s| s.to());
        let least = |k: fn(Point2) -> f64| ends().map(k).fold(f64::MAX, f64::min);
        let most = |k: fn(Point2) -> f64| ends().map(k).fold(f64::MIN, f64::max);
        [least(|p| p.x), least(|p| p.y), most(|p| p.x), most(|p| p.y)]
    };
    lines(&r.book, "a").iter().map(|(_, path)| of(path)).collect()
}

#[test]
fn a_line_on_the_plan_gives_the_exact_cut_seen_from_its_right() {
    let r = rig();
    // The sill and the head of the two frames it crosses, 90 mm deep, measured from where the line starts.
    let sill = |up: f64| [up + 100.0, 0.0, up + 300.0, 90.0];
    let head = |up: f64| [up + 1480.0, 0.0, up + 1550.0, 90.0];
    let mut is = boxes(&r);
    ludwig_math::sorted::sort_by(&mut is, |a, b| a[0].total_cmp(&b[0]));
    assert_eq!(is, [sill(0.0), head(0.0), sill(1750.0), head(1750.0)]);
    let ids: Vec<String> = lines(&r.book, "a").into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["cut/frame/0/0", "cut/frame/0/1", "cut/frame/3/0", "cut/frame/3/1"]);
    let sheet = r.book.sheet(&sid("a")).unwrap();
    assert!(lines(&r.book, "a").iter().all(|(_, path)| path.closed() && path.curves().len() == 4));
    let orders: Vec<_> = sheet.items.iter().map(|i| i.meta.order.clone()).collect();
    assert!(orders.windows(2).all(|w| w[0] < w[1]), "each has its own place in the order");

    // The other way along the line it is seen from the other side: x runs back.
    let back = upright(&PLAN, p(600.0, 4000.0), p(600.0, -100.0)).unwrap();
    let Frame::Plane { u, v, .. } = back else { unreachable!() };
    assert_eq!((u, v), (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)));
    assert!(upright(&PLAN, p(1.0, 1.0), p(1.0, 1.0)).is_none());
}

#[test]
fn the_side_that_is_looked_at_is_what_a_cut_along_a_face_shows() {
    // The line lies on the right side of the frame: with the frame on its left there is something, turned round nothing.
    for (from, to, shown) in [(-100.0, 1500.0, 1), (1500.0, -100.0, 0)] {
        let mut r = Rig::new();
        let one = Definition { places: vec![PLAN].into(), ..frame() };
        r.edit(vec![
            Edit::SetPart { id: pid("frame"), def: one },
            section("a", upright(&PLAN, p(1200.0, from), p(1200.0, to)).unwrap()),
        ]);
        assert_eq!((r.recut(), boxes(&r).len()), (shown > 0, shown));
    }
}

/// Along the left side of the opening. A part that goes through the plane is cut just beyond it: to the right those are its two
/// rails, and the far stile is seen between them; to the left it is the stile, over its whole length.
#[test]
fn a_section_along_an_openings_side_cuts_what_is_beyond_it() {
    let rails = [[1180.0, 0.0, 1380.0, 90.0], [-70.0, 0.0, 0.0, 90.0]];
    for (from, to, cut, seen) in [(1380.0, 200.0, &rails[..], 2), (200.0, 1380.0, &[[-200.0, 0.0, 1250.0, 90.0]], 0)] {
        let mut r = Rig::new();
        let one = Definition { places: vec![PLAN].into(), ..frame() };
        let shows = Shows { seen: Seen::Section, beyond: true, hidden: false };
        let along = upright(&PLAN, p(110.0, from), p(110.0, to)).unwrap();
        r.edit(vec![
            Edit::SetPart { id: pid("frame"), def: one },
            Edit::AddView { id: sid("a"), name: "a".into(), frame: along, shows },
        ]);
        assert!(r.recut());
        let lines = r.book.sheet(&sid("a")).unwrap().live().filter(|i| i.meta.id.starts_with("seen/")).count();
        assert_eq!((&boxes(&r)[..], lines), (cut, seen));
    }
}

#[test]
fn it_follows_the_drawing_in_the_same_step() {
    let mut r = rig();
    let was = r.book.sheet(&sid("a")).unwrap().clone();
    assert!(!r.recut(), "a cut that is right already changes nothing");
    let lower = polyline(&[p(110.0, 150.0), p(1090.0, 150.0), p(1090.0, 1380.0), p(110.0, 1380.0), p(110.0, 150.0)]);
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path: lower }]);
    assert!(r.recut());
    assert!(boxes(&r).contains(&[100.0, 0.0, 250.0, 90.0]), "{:?}", boxes(&r));
    let now = lines(&r.book, "a");
    let again = Book::from_json(&r.book.to_json()).unwrap();
    assert_eq!(lines(&again, "a"), now, "kept in the file");

    r.undo();
    let paths = |s: &ludwig_book::model::Sheet| s.live().map(|i| i.body.clone()).collect::<Vec<_>>();
    assert_eq!(paths(r.book.sheet(&sid("a")).unwrap()), paths(&was), "one undo takes the drawing and its cut back");
    assert!(!r.recut());
    r.redo();
    assert_eq!(lines(&r.book, "a"), now);
    assert!(!r.recut());

    // Something of it changes across its plane only: no line of the section does.
    r.edit(vec![widen()]);
    let narrow = p(100.0, 200.0);
    assert!(narrow.x < 600.0 && r.recut(), "the sill is back at 200");
    // The part goes, and so do its lines, until the undo.
    let drawn = lines(&r.book, "a");
    r.edit(vec![Edit::DeletePart { id: pid("frame") }]);
    assert!(r.recut() && lines(&r.book, "a").is_empty());
    r.undo();
    assert_eq!(lines(&r.book, "a"), drawn);
    // Moved off the plane and back, it is there again.
    let away = Definition { places: vec![Frame::plan(Point3::new(9000.0, 0.0, 0.0))].into(), ..frame() };
    for (def, shown) in [(away, 0), (frame(), 4)] {
        r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
        assert_eq!((r.recut(), lines(&r.book, "a").len()), (true, shown));
    }
}

#[test]
fn what_is_measured_on_it_follows_and_its_look_stays() {
    let mut r = rig();
    let end = |t: f64| On::End { curve: CurveRef { item: iid("cut/frame/0/0"), span: 0 }, t };
    let sill = lines(&r.book, "a")[0].1.clone();
    let (a, b) = (sill.start(), sill.spans().next().unwrap().to());
    let long = a.distance(b);
    let d = Dimension::new(a, b, String::new(), 60.0, 1.0);
    let on = Box::new([Some(end(0.0)), Some(end(1.0)), None]);
    let layer = LayerId("cut".into());
    let bold = Pen { size: Size::BOLD, ..Pen::default() };
    r.edit(vec![
        Edit::Add {
            sheet: sid("a"),
            id: iid("d"),
            pen: Pen::default(),
            layer: None,
            body: Body::Dimension(Dimension { on, number: Number::Plain, ..d }),
        },
        Edit::AddLayer { id: layer.clone(), def: ludwig_book::layer::LayerDef::new("Cut".into()) },
        Edit::Restyle { sheet: sid("a"), id: iid("cut/frame/0/0"), pen: bold },
        Edit::Lay { sheet: sid("a"), id: iid("cut/frame/0/1"), layer: Some(layer.clone()), own: Default::default() },
    ]);
    let wide = Definition { how: How::Depth(120.0), ..frame() };
    let lower = polyline(&[p(110.0, 150.0), p(1090.0, 150.0), p(1090.0, 1380.0), p(110.0, 1380.0), p(110.0, 150.0)]);
    r.edit(vec![
        Edit::SetPart { id: pid("frame"), def: wide },
        Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path: lower },
    ]);
    assert!(r.recut());
    let sheet = r.book.sheet(&sid("a")).unwrap();
    assert_eq!(sheet.item(&iid("cut/frame/0/0")).unwrap().size, Size::BOLD);
    assert_eq!(sheet.item(&iid("cut/frame/0/1")).unwrap().on.as_ref().unwrap().layer, layer);
    let Body::Dimension(d) = &sheet.item(&iid("d")).unwrap().body else { panic!() };
    let side = sheet.item(&iid("cut/frame/0/0")).unwrap();
    let Body::Path(Path { path, .. }) = &side.body else { panic!() };
    let new = path.start().distance(path.spans().next().unwrap().to());
    assert!(new != long && !d.unresolved && d.text == format!("{new}"), "{long} is {new} and reads {}", d.text);
}

/// Taken out of a part, a place takes only its own lines along: those of the others stay the lines they were, with their look
/// and what is measured on them.
#[test]
fn a_place_that_is_taken_away_leaves_the_others_their_lines() {
    let mut r = rig();
    let second = iid("cut/frame/3/0");
    r.edit(vec![Edit::Restyle {
        sheet: sid("a"),
        id: second.clone(),
        pen: Pen { size: Size::BOLD, ..Pen::default() },
    }]);
    let of = |r: &Rig| {
        let item = r.book.sheet(&sid("a")).unwrap().item(&second).filter(|i| !i.meta.deleted).unwrap();
        let Body::Path(Path { path, .. }) = &item.body else { panic!("{item:?}") };
        (path.clone(), item.size)
    };
    let was = of(&r);
    let mut def = frame();
    assert!(def.places.take(PlaceId(0)).is_some());
    r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
    assert!(r.recut());
    let ids: Vec<String> = lines(&r.book, "a").into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["cut/frame/3/0", "cut/frame/3/1"]);
    assert_eq!((&of(&r), was.1), (&was, Size::BOLD));
}

#[test]
fn a_cut_line_is_moved_by_its_part_alone() {
    let mut r = rig();
    let (sheet, id) = (sid("a"), iid("cut/frame/0/0"));
    let shift = Place::translate(Vec2::new(5.0, 0.0));
    let other = polyline(&[p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0), p(0.0, 0.0)]);
    for edit in [
        Edit::Delete { sheet: sheet.clone(), id: id.clone() },
        Edit::Place { sheet: sheet.clone(), id: id.clone(), place: shift },
        Edit::Reshape { sheet: sheet.clone(), id: id.clone(), path: other.clone() },
    ] {
        let why = r.refused(edit);
        assert!(why.contains("a section follows its parts"), "{why}");
    }
    // What the person draws on it is theirs, and so is a trace over it.
    r.edit(vec![Edit::Add {
        sheet: sheet.clone(),
        id: iid("mine"),
        pen: Pen::default(),
        layer: None,
        body: Body::Path(Path::new(other, 1.0)),
    }]);
    assert!(!r.recut());
    r.edit(vec![Edit::Place { sheet: sheet.clone(), id: iid("mine"), place: shift }]);
    let anchor = r.book.sheet(&sheet).unwrap().head.anchor.clone();
    r.edit(vec![Edit::AddSheet { id: sid("trace"), name: "Trace".into(), kind: SheetKind::Trace, anchor }]);
    assert_eq!(section::views(&r.book).count(), 1);
    assert!(!r.recut());
}

#[test]
fn round_parts_are_cut_to_arcs_and_at_a_slant_to_ellipses() {
    let mut r = Rig::new();
    let round = Circle::new(p(600.0, 700.0), 200.0, Tol::RESOLUTION).unwrap();
    let level = Frame::plan(Point3::new(0.0, 0.0, 40.0));
    r.edit(vec![
        Edit::Reshape {
            sheet: sid("plan"),
            id: iid("opening"),
            path: path::Path::from_circle(round, Tol::RESOLUTION).unwrap(),
        },
        section("a", level),
    ]);
    assert!(r.recut());
    let is = lines(&r.book, "a");
    assert_eq!(is.len(), 12);
    let arcs = &is.iter().find(|(id, _)| id == "cut/frame/0/1").unwrap().1;
    let ring: Vec<Point2> = arcs.spans().map(|s| s.to()).collect();
    assert!(arcs.closed() && arcs.spans().all(|s| matches!(s, Span::Arc { center, .. } if center == p(600.0, 700.0))));
    assert!(ring.iter().all(|q| (q.distance(p(600.0, 700.0)) - 200.0).abs() < 1e-9));
    assert_eq!(arcs.circle().map(|c| c.radius()), Some(200.0), "one whole turn");

    // Half a disc cut out of a plate with a round top: one arc goes one way round, the other the other.
    let half = |low: f64, r: f64| {
        let (a, b) = (p(600.0 - r, low), p(600.0 + r, low));
        path::Path::new(
            a,
            &[Span::Line { to: b }, Span::Arc { center: p(600.0, low), to: a, ccw: true }],
            Tol::RESOLUTION,
        )
        .unwrap()
    };
    let shape = |id: &str, path| Edit::Reshape { sheet: sid("plan"), id: iid(id), path };
    r.edit(vec![shape("outline", half(0.0, 600.0)), shape("opening", half(100.0, 300.0))]);
    assert!(r.recut());
    for (id, high) in [("cut/frame/0/0", 599.0), ("cut/frame/0/1", 399.0)] {
        let is = lines(&r.book, "a");
        let path = &is.iter().find(|(i, _)| i == id).unwrap().1;
        assert!(path.holds(p(600.0, high)) && !path.holds(p(600.0, high + 2.0)), "{id}: {path:?}");
    }

    let slant = Frame::Plane {
        origin: Point3::new(600.0, 380.0, 45.0),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.8, 0.6),
    };
    r.edit(vec![section("b", slant)]);
    let cuts = r.solids.cuts(&r.book);
    assert!(cuts[1].sheet == sid("b") && cuts.iter().all(|c| c.why.is_none() && !c.loops.is_empty()));
    let ovals = |s: Span| match s {
        Span::Free { way: Way::Ellipse { long, ratio, .. }, .. } => Some((long.length(), ratio)),
        _ => None,
    };
    let all: Vec<_> = cuts[1].loops.iter().flat_map(|l| l.path.spans()).filter_map(ovals).collect();
    // The two arcs, 300 and 600 in radius, are as wide in it and longer by the slant.
    let is =
        |r: f64| all.iter().filter(move |(long, ratio)| (long * 0.8 - r).abs() < 1e-9 && (ratio - 0.8).abs() < 1e-12);
    assert!(is(300.0).count() > 0 && is(600.0).count() > 0, "{all:?}");
    assert_eq!(is(300.0).count() + is(600.0).count(), all.len());
}

#[test]
fn two_sections_along_one_line_are_two_drawings() {
    let mut r = rig();
    r.edit(vec![section("b", upright(&PLAN, p(600.0, -100.0), p(600.0, 4000.0)).unwrap())]);
    assert!(r.recut());
    assert_eq!(lines(&r.book, "a"), lines(&r.book, "b"));
    let shown: Vec<_> = r.book.shown(&sid("b")).map(|s| s.id()).collect();
    assert_eq!(shown, [sid("b")]);
}

#[test]
fn a_page_shows_it_to_scale_and_the_parts_alone_are_enough_to_cut_it() {
    let mut r = rig();
    let view = Body::View(View::whole(sid("a"), 50.0));
    r.edit(vec![
        Edit::AddSheet { id: sid("page"), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::Add { sheet: sid("page"), id: iid("v"), pen: Pen::default(), layer: None, body: view },
    ]);
    let of = |r: &Rig| {
        let item = r.book.sheet(&sid("page")).unwrap().item(&iid("v")).unwrap().clone();
        let b = Derived::of(&r.book, &item).bounds.unwrap();
        Rect { min: b.min, max: b.max }
    };
    let b = of(&r);
    // From the first sill to the last head, 3,200 mm, and 90 mm up; its heavy line lies half outside.
    assert!((b.max.x - b.min.x - 3200.0 / 50.0 - 0.5).abs() < 0.01, "{b:?}");
    assert!((b.max.y - b.min.y - 90.0 / 50.0 - 0.5).abs() < 0.01, "{b:?}");
    r.edit(vec![Edit::SetPart { id: pid("frame"), def: Definition { how: How::Depth(190.0), ..frame() } }]);
    assert!(r.recut());
    assert!((of(&r).max.y - b.max.y - 2.0).abs() < 1e-9, "the page has it at once");

    let least = r.book.of_parts();
    assert!(least.sheets.iter().all(|s| s.id() != sid("a") || s.items.is_empty()));
    let all = r.solids.cuts(&r.book);
    r.solids.follow(&least);
    assert_eq!(r.solids.cuts(&least), all);
    let sent = json::to_string(&all);
    assert_eq!(json::from_str::<Vec<Cut>>(&sent).unwrap(), all, "to the bit");
    r.edit(vec![add("ink", polyline(&[p(0.0, 0.0), p(5.0, 5.0)]))]);
}
