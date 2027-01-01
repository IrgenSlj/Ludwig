//! Floor plans as figures of the book (X12): the parts cut level at a height over the drawing, and what is seen below.

use crate::linked::{Rig, add, iid, p, pid, rectangle, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Body, Book, By, Definition, How, Item, Size, With};
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::{Shows, follows, level};
use ludwig_book::{Point3, Vec3};

const GROUND: Frame =
    Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) };

fn part(name: &str, [from, to]: [f64; 2]) -> Edit {
    let def = Definition {
        name: name.into(),
        of: sid("plan"),
        outline: iid(name),
        holes: vec![],
        how: How::Depth(to - from),
        places: vec![Frame::plan(Point3::new(0.0, 0.0, from))].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    Edit::AddPart { id: pid(name), def }
}

fn floor(id: &str, height: f64) -> Edit {
    let shows = Shows { seen: Seen::Plan, beyond: true, hidden: false };
    Edit::AddView { id: sid(id), name: id.into(), frame: level(&GROUND, height).unwrap(), shows }
}

/// A room 4 by 3 m with a wall 2.5 m high in the front, a door 0.9 m wide and 2 m high in it; beside the wall a bench, half a
/// metre high; a lamp hangs at 2 m; and all of it stands on a slab.
fn rig() -> Rig {
    let mut r = Rig::new();
    r.edit(vec![Edit::DeletePart { id: pid("frame") }]);
    let boxes = [
        ("slab", [0.0, 0.0, 4000.0, 3000.0], [-200.0, 0.0]),
        ("wall", [0.0, 0.0, 4000.0, 300.0], [0.0, 2500.0]),
        ("door", [1000.0, -100.0, 1900.0, 400.0], [0.0, 2000.0]),
        ("bench", [2500.0, 300.0, 3500.0, 700.0], [0.0, 500.0]),
        ("lamp", [2000.0, 1500.0, 2200.0, 1700.0], [2000.0, 2300.0]),
    ];
    r.edit(boxes.iter().map(|(name, [x, y, u, v], _)| add(name, rectangle(p(*x, *y), p(*u, *v)))).collect());
    r.edit(boxes.iter().map(|(name, _, levels)| part(name, *levels)).collect());
    let wall = r.book.part(&pid("wall")).unwrap().def.clone();
    let cut = With { by: By::Cut, part: pid("door"), kept: false };
    r.edit(vec![Edit::SetPart { id: pid("wall"), def: Definition { with: vec![cut], ..wall } }]);
    r.edit(vec![floor("ground", 1000.0)]);
    assert!(r.recut());
    r
}

/// The box round each line an engine made on a sheet, by the start of its id, and how wide it is drawn.
fn lines(book: &Book, sheet: &str, kind: &str) -> Vec<([f64; 4], Size)> {
    let round = |i: &Item| match &i.body {
        Body::Path(p) => {
            let ends = p.path.spans().map(|s| s.to());
            let b = Bounds::of(ends.chain([p.path.start()])).unwrap();
            [b.min.x, b.min.y, b.max.x, b.max.y].map(|n| (n * 1e6).round() / 1e6 + 0.0)
        }
        other => panic!("{other:?}"),
    };
    let live = book.sheet(&sid(sheet)).unwrap().live().filter(|i| i.meta.id.starts_with(kind));
    let mut all: Vec<_> = live.map(|i| (round(i), book.pen(i).size)).collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| a.0.partial_cmp(&b.0).unwrap());
    all
}

#[test]
fn a_level_cut_shows_the_walls_with_their_doors_and_what_lies_below() {
    let r = rig();
    let sheet = r.book.sheet(&sid("ground")).unwrap();
    assert!(follows(sheet));
    assert_eq!(seen_as(sheet), Some(Seen::Plan), "it is listed with the plans");
    let cut = lines(&r.book, "ground", "cut/");
    let boxes: Vec<_> = cut.iter().map(|c| c.0).collect();
    assert_eq!(boxes, [[0.0, 0.0, 1000.0, 300.0], [1900.0, 0.0, 4000.0, 300.0]], "the wall on both sides of its door");
    let seen = lines(&r.book, "ground", "seen/");
    let has = |b: [f64; 4]| seen.iter().any(|s| s.0 == b);
    assert!(has([2500.0, 700.0, 3500.0, 700.0]) && has([0.0, 300.0, 0.0, 3000.0]), "the bench and the slab: {seen:?}");
    assert!(has([1000.0, 0.0, 1900.0, 0.0]), "the slab's edge in the door: {seen:?}");
    assert!(!seen.iter().any(|s| s.0[1] == 1500.0), "the lamp hangs above it");
    assert!(lines(&r.book, "ground", "hidden/").is_empty(), "a plan shows nothing that is hidden");
    assert!(seen.iter().all(|s| s.1 < cut[0].1), "what is cut is drawn heavier");
}

#[test]
fn it_follows_the_solids_and_its_height_says_what_is_cut() {
    let mut r = rig();
    let cuts = |r: &Rig, sheet: &str| lines(&r.book, sheet, "cut/").iter().map(|c| c.0).collect::<Vec<_>>();
    r.edit(vec![floor("low", 400.0), floor("high", 2200.0)]);
    assert!(r.recut());
    let bench = [2500.0, 300.0, 3500.0, 700.0];
    assert!(cuts(&r, "low").contains(&bench), "a low cut goes through the bench");
    let lamp = [2000.0, 1500.0, 2200.0, 1700.0];
    assert_eq!(cuts(&r, "high"), [[0.0, 0.0, 4000.0, 300.0], lamp], "over the door the wall is whole");

    let wide = rectangle(p(1000.0, -100.0), p(2400.0, 400.0));
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("door"), path: wide }]);
    assert!(r.recut());
    assert_eq!(cuts(&r, "ground"), [[0.0, 0.0, 1000.0, 300.0], [2400.0, 0.0, 4000.0, 300.0]], "a wider door");
}

#[test]
fn mirrored_wall_keeps_its_opening_and_its_part() {
    use ludwig_book::section::Side;
    use ludwig_engine::view::From;
    use ludwig_geometry::DVec3;

    let mut r = rig();
    let mut def = r.book.part(&pid("wall")).unwrap().def.clone();
    let copy = def.places.add_mirrored(Frame::plan(Point3::new(10000.0, 0.0, 0.0)));
    let cuts = |r: &Rig| lines(&r.book, "ground", "cut/").into_iter().map(|(b, _)| [b[0], b[2]]).collect::<Vec<_>>();
    let shows = Shows { seen: Seen::Elevation, beyond: true, hidden: false };
    let frame = ludwig_book::section::upright(&GROUND, p(0.0, -500.0), p(10000.0, -500.0)).unwrap();
    r.edit(vec![
        Edit::SetPart { id: pid("wall"), def },
        Edit::AddView { id: sid("front"), name: "Front".into(), frame, shows },
    ]);
    assert!(r.recut());
    assert_eq!(cuts(&r), [[0.0, 1000.0], [1900.0, 4000.0], [6000.0, 8100.0], [9000.0, 10000.0]]);
    assert!(r.part("wall").at(copy).unwrap().is_mirrored());
    assert!(lines(&r.book, "front", "seen/").iter().any(|(b, _)| *b == [8100.0, 0.0, 8100.0, 2000.0]));
    assert!((r.shape("wall").measures.volume_mm3 - 2.46e9).abs() < 0.01);
    let jamb = ludwig_engine::solids::Face::Of(pid("door"), Box::new(crate::linked::side("door", 1)));
    let plane = r.solids.face_plane(&pid("wall"), copy, &jamb).unwrap();
    assert_eq!(plane.normal().vec(), Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(plane.origin().x, 8100.0);
    let front = crate::sight::from(&r, From::Side(Side::Front));
    let pick = |x| front.pick(r.solids.parts(), front.screen(DVec3::new(x, 0.0, 1000.0)));
    assert!(pick(8500.0).is_none());
    let face = pick(7500.0).unwrap();
    assert_eq!((&face.part, face.place), (&pid("wall"), copy));
    assert_eq!(face.face, pick(2500.0).unwrap().face);
    let file = r.book.to_json();
    assert!(file.contains(r#""mirrored":true"#));
    let mut reopened = Rig::new();
    reopened.book = Book::from_json(&file).unwrap();
    reopened.follow();
    assert!(reopened.part("wall").at(copy).unwrap().is_mirrored());
    assert_eq!(reopened.book.to_json(), file);
    let step = reopened.solids.step(&reopened.book, "2026-12-29T12:00:00").unwrap();
    assert!(step.left_out.is_empty());
    let wide = rectangle(p(1000.0, -100.0), p(2000.0, 400.0));
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("door"), path: wide }]);
    r.recut();
    assert_eq!(cuts(&r), [[0.0, 1000.0], [2000.0, 4000.0], [6000.0, 8000.0], [9000.0, 10000.0]]);
    assert_eq!(r.solids.face_plane(&pid("wall"), copy, &jamb).unwrap().origin().x, 8000.0);
    r.undo();
    r.recut();
    assert_eq!(cuts(&r), cuts(&reopened));
    r.undo();
    assert_eq!(r.part("wall").places.len(), 1);
}

#[test]
fn mirrored_wall_as_first_place_carries_its_cutter_and_dimensions() {
    use ludwig_geometry::kernel::SectionPlane;

    let mut r = rig();
    let mut edits = Vec::new();
    for name in ["wall", "door"] {
        let mut def = r.book.part(&pid(name)).unwrap().def.clone();
        def.places = Default::default();
        def.places.add_mirrored(Frame::plan(Point3::new(10000.0, 0.0, 0.0)));
        edits.push(Edit::SetPart { id: pid(name), def });
    }
    r.edit(edits);
    r.recut();
    let section =
        |r: &mut Rig| r.solids.section(&SectionPlane { origin: [0.0, 0.0, 1000.0], normal: [0.0, 0.0, 1.0] }).unwrap();
    let cut = section(&mut r);
    assert!(cut.exact);
    assert!(cut.dimensions.iter().any(|d| d.value_mm == 2100.0 && d.at[0] == 7050.0));
    assert!(cut.dimensions.iter().any(|d| d.value_mm == 1000.0 && d.at[0] == 9500.0));
    let area = |r: &mut Rig| {
        section(r)
            .loops
            .iter()
            .filter(|l| l.part == pid("wall"))
            .map(|l| {
                l.edges
                    .iter()
                    .map(|e| {
                        let [a, b] = [e.points[0], e.points[1]];
                        a[0] * b[1] - b[0] * a[1]
                    })
                    .sum::<f64>()
                    / 2.0
            })
            .sum::<f64>()
    };
    let mirrored = area(&mut r);
    r.undo();
    assert_eq!(mirrored, area(&mut r), "the outside keeps its winding");
}
