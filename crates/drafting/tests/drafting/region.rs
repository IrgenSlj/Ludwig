//! Regions (docs/PLANE.md 11.4): Boundary keeps a face's loops as closed paths, the same to the bit by pick and by
//! call, through a reopen; a point in no face is refused with the open ends; the page's bridge gives the answer
//! that pad-check expects of the browser's modules. Area reads a face's exact measures and keeps nothing.

use crate::rig::{Rig, bits, path};
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::TOL;
use ludwig_plane::curve::Curve;
use ludwig_plane::region;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json;
use ludwig_sketchbook::pad::{Command, Config, PadError, ProposalRefusal};
use ludwig_sketchbook::paint::Geom;
use ludwig_sketchbook::scale;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Measure, Quantity};
use ludwig_sketchbook::wire::{Bridge, REFUSED};
use ludwig_sketchbook::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// Proposes and commits a call; the bits of the paths it made.
fn run(r: &mut Rig, op: &str, data: &str) -> Vec<Vec<u64>> {
    let proposal = r.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap();
    let made = proposal.made().map(|(id, _)| id.clone()).collect::<Vec<_>>();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    made.iter().map(|id| bits(path(r.sheet().item(id).unwrap()))).collect()
}

/// A frame with a round opening, clear of the rig's wall, beam and arc.
fn frame(r: &mut Rig) {
    run(r, "rectangle", r#"{"corners":[[200,-200],[320,-60]]}"#);
    run(r, "circle", r#"{"center":[260,-130],"radius":30}"#);
}

#[test]
fn boundary_by_pick_equals_the_call_to_the_bit_and_reopens() {
    let mut typed = rig();
    frame(&mut typed);
    let loops = run(&mut typed, "boundary", r#"{"at":[210,-190]}"#);
    assert_eq!(loops.len(), 2, "the outline and the opening");

    let mut pointer = rig();
    frame(&mut pointer);
    pointer.cmd(r#"{"do":"pick","tool":"boundary"}"#);
    pointer.pick(p(210.0, -190.0));
    let drawn = pointer.drawn();
    let kept: Vec<_> = drawn[2..].iter().map(|i| bits(path(i))).collect();
    assert_eq!(kept, loops);

    let (outline, opening) = (path(&drawn[2]), path(&drawn[3]));
    assert!(outline.closed() && opening.closed());
    assert_eq!(outline.curves().len(), 4);
    assert!(opening.curves().iter().all(|c| matches!(c, Curve::Arc(a) if a.radius() == 30.0)));

    let book = pointer.pad.book().to_json();
    let mut reopened = rig();
    reopened.pad.command(Command::Load { book }).unwrap();
    let again: Vec<_> = reopened.drawn()[2..].iter().map(|i| bits(path(i))).collect();
    assert_eq!(again, loops);
}

#[test]
fn a_point_in_no_region_is_refused_with_the_open_ends() {
    let mut r = rig();
    run(&mut r, "polyline", r#"{"refs":[[200,-60],[200,-200],[320,-200],[320,-60]]}"#);
    let refused = r.pad.call("boundary", &json::parse(r#"{"at":[260,-130]}"#).unwrap(), vec![]);
    let message = format!("{:?}", refused.expect_err("refused"));
    assert!(message.contains("open at (200.0, -60.0) and (320.0, -60.0)"), "{message}");

    r.cmd(r#"{"do":"pick","tool":"boundary"}"#);
    r.pick(p(260.0, -130.0));
    assert_eq!(r.drawn().len(), 1, "the pick keeps nothing");
}

/// Area's exact invariants: the values are the region's moments to the bit (area net of the hole, the length of
/// both loops, the centre of the area), they meet the frame's closed forms, and the read keeps nothing: no item,
/// no revision, no proposal. A reading is not proposed and a row that makes is not read.
#[test]
fn area_reads_the_regions_moments_and_keeps_nothing() {
    let mut r = rig();
    frame(&mut r);
    let (revision, items) = (r.pad.revision(), r.drawn().len());
    let at = json::parse(r#"{"at":[210,-190]}"#).unwrap();
    let read = r.pad.measure("area", &at).unwrap();

    let curves: Vec<Curve> = r.curves().iter().map(|(_, c)| *c).collect();
    let m = region::find(&curves, p(210.0, -190.0), TOL).unwrap().moments;
    let centroid = m.centroid().unwrap();
    assert_eq!(
        read,
        vec![
            Measure { name: "area", value: Quantity::Area(m.area) },
            Measure { name: "perimeter", value: Quantity::Length(m.length) },
            Measure { name: "centroid", value: Quantity::Point(centroid) },
        ]
    );
    let pi = std::f64::consts::PI;
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    assert!(near(m.area, 120.0 * 140.0 - pi * 900.0), "{}", m.area);
    assert!(near(m.length, 2.0 * (120.0 + 140.0) + 60.0 * pi), "{}", m.length);
    assert!(near(centroid.x, 260.0) && near(centroid.y, -130.0), "{centroid:?}");

    assert_eq!((r.pad.revision(), r.drawn().len()), (revision, items));
    assert!(r.pad.proposal().is_none());
    assert!(matches!(r.pad.call("area", &at, vec![]), Err(PadError::Proposal(ProposalRefusal::Reads))));
    assert!(matches!(r.pad.measure("boundary", &at), Err(PadError::Proposal(ProposalRefusal::NotReading))));

    let open = r.pad.measure("area", &json::parse(r#"{"at":[0,500]}"#).unwrap());
    let message = format!("{:?}", open.expect_err("refused"));
    assert!(message.contains("the point is in no closed region"), "{message}");
}

/// The text of a hover's label, if it shows one.
fn label(parts: &[ludwig_sketchbook::paint::Part]) -> Option<String> {
    parts.iter().find_map(|part| match &part.geom {
        Geom::Text { text, .. } => Some(text.clone()),
        _ => None,
    })
}

/// By hand, a hover over the frame shows its two loops and, once the sheet is to scale, the call's area at that
/// scale; a pick keeps nothing, and a pick in no region is refused.
#[test]
fn area_by_hand_shows_the_calls_area_and_keeps_nothing() {
    let mut r = rig();
    frame(&mut r);
    let at = json::parse(r#"{"at":[210,-190]}"#).unwrap();
    let Quantity::Area(area) = r.pad.measure("area", &at).unwrap()[0].value else { panic!("an area first") };
    r.cmd(r#"{"do":"pick","tool":"area"}"#);
    let screen = |r: &Rig, q: Point2| r.pad.viewport().to_screen(q) + Vec2::new(2.0, -1.5);

    let inside = screen(&r, p(210.0, -190.0));
    r.ev(Phase::Move, inside);
    let parts = r.take_draft().expect("a hover shows the region");
    assert_eq!(parts.iter().filter(|part| matches!(part.geom, Geom::Path { .. })).count(), 2);
    assert_eq!(label(&parts), None, "no area where the sheet is not to scale");

    let sheet = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"scale","sheet":"{sheet}","n":100}}"#));
    let (revision, items) = (r.pad.revision(), r.drawn().len());
    r.ev(Phase::Move, inside + Vec2::new(1.0, 0.0));
    let parts = r.take_draft().expect("a hover shows the region");
    assert_eq!(label(&parts), Some(scale::area(area * 100.0 * 100.0)));
    assert_eq!(scale::area(area * 1e4), "139.73 m²");

    r.pick(p(210.0, -190.0));
    assert_eq!((r.pad.revision(), r.drawn().len()), (revision, items), "a pick keeps nothing");
    r.pick(p(0.0, 500.0));
    assert_eq!((r.pad.revision(), r.drawn().len()), (revision, items));
}

/// The arched frame's calls, as the page's client sends them.
const FRAME: [&str; 3] = [
    r#"{"id":"polyline","args":{"refs":[[0,1450],[0,0],[1200,0],[1200,1450]]}}"#,
    r#"{"id":"arc","args":{"center":[600,325],"start":[1200,1450],"end":[0,1450],"ccw":true}}"#,
    r#"{"id":"rectangle","args":{"corners":[[110,200],[1090,1380]]}}"#,
];
const BOUNDARY: &str = r#"{"id":"boundary","args":{"at":[50,50]}}"#;
const HATCH: &str = r#"{"id":"hatch","args":{"at":[50,50],"material":"LW-RC"}}"#;
const SEED: u32 = 18;
const FIXTURE: &str = include_str!("../../../../fixtures/plane/boundary.json");

/// The page's bridge, run natively: the arched frame drawn by call, then the proposals of its region and of its
/// section hatch as the page receives them. pad-check replays the fixture's calls in the browser's modules, where the
/// drafting module asks the analysis module, and expects these answers to the bit (`docs/PLANE.md` 11.4a, 11.4).
/// `BLESS=1` rewrites the fixture.
#[test]
fn the_pages_boundary_answer_is_the_natives_to_the_bit() {
    let config = Config { project: "sketch".into(), seed: SEED, epoch_ms: 0.0, catalogue: Catalogue::with(&ENTRIES) };
    let mut b = Bridge::new(config);
    let send = |b: &mut Bridge, text: &str, f: fn(&mut Bridge, usize) -> u32| {
        b.reserve(text.len())[..text.len()].copy_from_slice(text.as_bytes());
        let n = f(b, text.len());
        let out = String::from_utf8(b.buffer()[..(n & !REFUSED) as usize].to_vec()).unwrap();
        assert_eq!(n & REFUSED, 0, "{out}");
        out
    };
    for call in FRAME {
        send(&mut b, call, Bridge::call);
        let p = b.pad().proposal().unwrap().clone();
        send(&mut b, &format!(r#"{{"base":{},"proposal":"{}"}}"#, p.base, p.id), Bridge::commit);
    }
    let answer = send(&mut b, BOUNDARY, Bridge::call);
    assert_eq!(b.pad().proposal().unwrap().made().count(), 2, "the outline and the opening");
    let hatched = send(&mut b, HATCH, Bridge::call);
    let fixture = format!(
        "{{\n  \"about\": \"The arched frame by call in the page's bridge, then its region and its section hatch: \
         written by crates/drafting/tests/drafting/region.rs (BLESS=1), replayed by tools/pad-check.mjs (docs/PLANE.md 11.4a, \
         11.4).\",\n  \"seed\": {SEED},\n  \"calls\": [\n    {}\n  ],\n  \"boundary\": {BOUNDARY},\n  \
         \"proposal\": {answer},\n  \"hatch\": {HATCH},\n  \"hatched\": {hatched}\n}}\n",
        FRAME.join(",\n    ")
    );
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/plane/boundary.json"), &fixture).unwrap();
    } else {
        assert_eq!(FIXTURE, fixture, "BLESS=1 rewrites fixtures/plane/boundary.json");
    }
}
