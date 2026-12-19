//! Ludwig 2D's face commands qualified (docs/PLANE.md 11.5): boundary, area and the section hatch give the same bits
//! for any pick in a face and any order the face was drawn in; 8.5 km from the origin they measure and hatch as at
//! home; an island in an opening is a face of its own and no hole of the frame; a point on an edge gets one face from
//! every command; a face too large for its pattern is refused, its hover showing the outline alone; a hover that
//! stays in one face sends its draft once.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_material::catalogue::{Density, Material};
use ludwig_material::hatch::Placement;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::hatch::{self, Mark};
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Body, Fill, Hatch};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::paint::Geom;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Measure, Quantity};
use ludwig_sketchbook::{Point2, Vec2};
use rig::{Rig, bits};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// Proposes and commits a call.
fn run(r: &mut Rig, op: &str, data: &str) {
    let proposal = r.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

/// The bodies a call at `q` would make, left proposed, or why it makes none.
fn made(r: &mut Rig, op: &str, q: Point2, more: &str) -> Result<Vec<Body>, String> {
    let data = format!(r#"{{"at":[{},{}]{more}}}"#, q.x, q.y);
    let proposal = r.pad.call(op, &json::parse(&data).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    Ok(proposal.made().map(|(_, b)| b.clone()).collect())
}

fn boundary(r: &mut Rig, q: Point2) -> Vec<Body> {
    made(r, "boundary", q, "").unwrap()
}

fn hatch_of(r: &mut Rig, q: Point2, material: &str) -> Result<Hatch, String> {
    let bodies = made(r, "hatch", q, &format!(r#","material":"{material}""#))?;
    let [Body::Hatch(f)] = &bodies[..] else { panic!("one hatch, got {bodies:?}") };
    Ok(f.clone())
}

/// A face's area, perimeter and centroid as the area reading gives them.
fn measures(r: &mut Rig, q: Point2) -> (f64, f64, Point2) {
    let read = r.pad.measure("area", &json::parse(&format!(r#"{{"at":[{},{}]}}"#, q.x, q.y)).unwrap()).unwrap();
    let [
        Measure { value: Quantity::Area(a), .. },
        Measure { value: Quantity::Length(l), .. },
        Measure { value: Quantity::Point(c), .. },
    ] = read[..]
    else {
        panic!("area, perimeter, centroid: {read:?}")
    };
    (a, l, c)
}

/// A frame with a round opening, `s` from where the region tests draw it, clear of the rig's wall, beam and arc.
fn frame(r: &mut Rig, s: Vec2) {
    let (a, b, c) = (p(200.0, -200.0) + s, p(320.0, -60.0) + s, p(260.0, -130.0) + s);
    run(r, "rectangle", &format!(r#"{{"corners":[[{},{}],[{},{}]]}}"#, a.x, a.y, b.x, b.y));
    run(r, "circle", &format!(r#"{{"center":[{},{}],"radius":30}}"#, c.x, c.y));
}

/// The ends of a hatch's dashes.
fn ends(r: &Rig, f: &Hatch) -> Vec<Point2> {
    let size = r.pad.style().pen.size;
    hatch::marks(f, size).into_iter().flat_map(|m| if let Mark::Dash(a, b) = m { vec![a, b] } else { vec![] }).collect()
}

const PI: f64 = std::f64::consts::PI;
const BAND: f64 = 120.0 * 140.0 - PI * 900.0;

#[test]
fn boundary_area_and_hatch_share_the_rim_without_loose_curves() {
    let mut plain = rig();
    let square = r#"{"corners":[[200,-200],[210,-190]]}"#;
    let inside = p(201.0, -199.0);
    run(&mut plain, "rectangle", square);
    let expected = hatch_of(&mut plain, inside, "LW-RC").unwrap();

    let mut drawn = rig();
    run(&mut drawn, "rectangle", square);
    run(&mut drawn, "line", r#"{"refs":[[210,-195],[207,-195]]}"#);
    run(&mut drawn, "line", r#"{"refs":[[202,-198],[204,-197]]}"#);
    assert_eq!(measures(&mut drawn, inside), (100.0, 40.0, p(205.0, -195.0)));
    let paths = boundary(&mut drawn, inside);
    let [Body::Path(rim)] = paths.as_slice() else { panic!("one rim, got {paths:?}") };
    assert!(rim.path.closed());
    assert_eq!(rim.path.curves().len(), 5);
    let hatch = hatch_of(&mut drawn, inside, "LW-RC").unwrap();
    assert!(hatch.holes.is_empty());
    let dashes = ends(&plain, &expected);
    assert!(!dashes.is_empty());
    assert_eq!(ends(&drawn, &hatch), dashes);
}

#[test]
fn any_pick_in_a_face_and_any_drawing_order_give_the_same_bits() {
    let mut a = rig();
    frame(&mut a, Vec2::new(0.0, 0.0));
    // The same frame drawn the other way: the opening first, the outline as a polyline the other way round.
    let mut b = rig();
    run(&mut b, "circle", r#"{"center":[260,-130],"radius":30}"#);
    run(&mut b, "polyline", r#"{"refs":[[320,-60],[320,-200],[200,-200],[200,-60],[320,-60]]}"#);
    let answer = |r: &mut Rig, q: Point2| {
        let (area, length, centroid) = measures(r, q);
        let m = [area, length, centroid.x, centroid.y].map(f64::to_bits);
        (boundary(r, q), hatch_of(r, q, "LW-RC").unwrap(), m)
    };
    let home = answer(&mut a, p(210.0, -190.0));
    assert_eq!(home.0.len(), 2, "the outline and the opening");
    for r in [&mut a, &mut b] {
        for q in [p(210.0, -190.0), p(315.0, -65.0), p(228.0, -98.0)] {
            assert!(answer(r, q) == home, "at {q:?}");
        }
    }
}

#[test]
fn far_from_the_origin_a_face_measures_and_hatches_as_at_home() {
    let s = Vec2::new(8_500_000.0, -4_000_000.0);
    let (mut home, mut far) = (rig(), rig());
    frame(&mut home, Vec2::new(0.0, 0.0));
    frame(&mut far, s);
    let q = p(210.0, -190.0);

    let (a0, l0, c0) = measures(&mut home, q);
    let (a1, l1, c1) = measures(&mut far, q + s);
    assert!((a1 - a0).abs() <= 1e-9 * a0 && (a0 - BAND).abs() <= 1e-9 * BAND, "{a0} {a1}");
    assert!((l1 - l0).abs() <= 1e-9 * l0, "{l0} {l1}");
    assert!((c1 - s).distance(c0) <= 1e-6, "{c0:?} {c1:?}");

    // The loops are the home loops moved, to well under a micrometre.
    let coords = |bodies: Vec<Body>| -> Vec<f64> {
        let path = |b: &Body| if let Body::Path(p) = b { bits(&p.path) } else { panic!("a path, got {b:?}") };
        bodies.iter().flat_map(path).map(f64::from_bits).collect()
    };
    let (h, f) = (coords(boundary(&mut home, q)), coords(boundary(&mut far, q + s)));
    assert_eq!(h.len(), f.len());
    for (i, (h, f)) in h.iter().zip(&f).enumerate() {
        let shift = if i % 2 == 0 { s.x } else { s.y };
        assert!((f - shift - h).abs() <= 1e-6, "coordinate {i}: {h} and {f}");
    }

    // The same pattern at the same spacing; its dashes end inside the moved frame and out of its opening.
    let (h, f) = (hatch_of(&mut home, q, "LW-GROUND").unwrap(), hatch_of(&mut far, q + s, "LW-GROUND").unwrap());
    assert_eq!((&h.fill, h.spans.len()), (&f.fill, f.spans.len()));
    let (eh, ef) = (ends(&home, &h), ends(&far, &f));
    assert!(ef.len().abs_diff(eh.len()) * 50 <= eh.len(), "{} ends at home, {} far", eh.len(), ef.len());
    let centre = p(260.0, -130.0) + s;
    for e in &ef {
        let (x, y) = (e.x - s.x, e.y - s.y);
        assert!((200.0 - 1e-6..=320.0 + 1e-6).contains(&x) && (-200.0 - 1e-6..=-60.0 + 1e-6).contains(&y), "{e:?}");
        assert!(e.distance(centre) >= 30.0 - 1e-6, "{e:?} inside the opening");
    }
}

#[test]
fn an_island_in_the_opening_is_a_face_of_its_own() {
    let mut r = rig();
    frame(&mut r, Vec2::new(0.0, 0.0));
    run(&mut r, "circle", r#"{"center":[260,-130],"radius":10}"#);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b;
    for (q, loops, area) in
        [(p(210.0, -190.0), 2, BAND), (p(260.0, -110.0), 2, PI * (900.0 - 100.0)), (p(260.0, -130.0), 1, PI * 100.0)]
    {
        assert_eq!(boundary(&mut r, q).len(), loops, "at {q:?}");
        let (a, _, c) = measures(&mut r, q);
        assert!(near(a, area) && c.distance(p(260.0, -130.0)) <= 1e-9, "at {q:?}: {a} at {c:?}");
    }
    // The ring between the opening and the island: its dashes keep off both circles.
    let ring = hatch_of(&mut r, p(260.0, -110.0), "LW-GROUND").unwrap();
    assert_eq!(ring.holes.len(), 1);
    let ends = ends(&r, &ring);
    assert!(ends.len() > 20, "{} ends", ends.len());
    for e in ends {
        let d = e.distance(p(260.0, -130.0));
        assert!((10.0 - 1e-9..=30.0 + 1e-9).contains(&d), "{e:?} at {d}");
    }
}

#[test]
fn a_point_on_an_edge_gets_one_face_from_every_command() {
    let mut r = rig();
    frame(&mut r, Vec2::new(0.0, 0.0));
    let inside = p(210.0, -190.0);
    let band = (boundary(&mut r, inside), measures(&mut r, inside), hatch_of(&mut r, inside, "LW-RC").unwrap());
    // On the outline's side, its corner, the opening's top and its right.
    for q in [p(200.0, -150.0), p(200.0, -200.0), p(260.0, -100.0), p(290.0, -130.0)] {
        assert!(boundary(&mut r, q) == band.0, "boundary at {q:?}");
        assert!(measures(&mut r, q) == band.1, "area at {q:?}");
        assert!(hatch_of(&mut r, q, "LW-RC").unwrap() == band.2, "hatch at {q:?}");
    }
}

#[test]
fn a_small_face_hatches_fine_and_one_too_large_for_its_pattern_is_refused() {
    let mut r = rig();
    run(&mut r, "rectangle", r#"{"corners":[[400,400],[402,402]]}"#);
    let small = hatch_of(&mut r, p(401.0, 401.0), "LW-CONCRETE").unwrap();
    let Fill::Section(s) = &small.fill else { panic!("a section") };
    let pattern = Material::Concrete.pattern();
    assert_eq!(s.unit, Placement::of(&pattern, 1.0, Density::Fine.factor(&pattern)).mm_per_unit);

    // Nine metres square on the paper: concrete would lay millions of marks; masonry's lines are few enough.
    run(&mut r, "rectangle", r#"{"corners":[[20000,20000],[29000,29000]]}"#);
    let q = p(25_000.0, 25_000.0);
    assert_eq!(hatch_of(&mut r, q, "LW-CONCRETE").unwrap_err(), r#"Call("the hatch is too fine for its size")"#);
    let masonry = hatch_of(&mut r, q, "LW-MASONRY").unwrap();
    assert!(!ends(&r, &masonry).is_empty());

    // By hand the hover shows the face's outline alone, and the pick says why it lays nothing.
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.ev(Phase::Move, r.pad.viewport().to_screen(q));
    let parts = r.take_draft().expect("the outline shows");
    let outline = |g: &Geom| matches!(g, Geom::Frame(_) | Geom::Ink(_));
    assert!(parts.iter().all(|part| outline(&part.geom)), "{} parts", parts.len());
    let items = r.drawn().len();
    r.pick(q);
    assert_eq!(r.drawn().len(), items);
}

#[test]
fn a_hover_that_stays_in_one_face_sends_its_draft_once() {
    let mut r = rig();
    frame(&mut r, Vec2::new(0.0, 0.0));
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    let hover = |r: &mut Rig, q: Point2| {
        r.ev(Phase::Move, r.pad.viewport().to_screen(q));
        r.take_draft().map(|parts| parts.len())
    };
    assert!(hover(&mut r, p(210.0, -190.0)).is_some_and(|n| n > 0), "the band's hatch shows");
    assert_eq!(hover(&mut r, p(300.0, -80.0)), None, "the same face: nothing new is sent");
    assert!(hover(&mut r, p(260.0, -130.0)).is_some_and(|n| n > 0), "the opening's hatch");
    assert_eq!(hover(&mut r, p(0.0, 500.0)), Some(0), "no face: the draft clears");
    assert_eq!(hover(&mut r, p(0.0, 520.0)), None, "and stays clear");
    // A reopened book is shown afresh, so the face's hatch is sent again.
    let book = r.pad.book().to_json();
    r.pad.command(Command::Load { book }).unwrap();
    r.pad.take_scene();
    assert!(hover(&mut r, p(260.0, -130.0)).is_some_and(|n| n > 0), "shown again after a reopen");
}
