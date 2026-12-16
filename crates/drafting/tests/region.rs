//! Regions (docs/PLANE.md 11.4): Boundary keeps a face's loops as closed paths, the same to the bit by pick and by
//! call, through a reopen; a point in no face is refused with the open ends; the page's bridge gives the answer
//! that pad-check expects of the browser's modules.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::json;
use ludwig_sketchbook::pad::{Command, Config};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::wire::{Bridge, REFUSED};
use rig::{Rig, bits, path};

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

/// The arched frame's calls, as the page's client sends them.
const FRAME: [&str; 3] = [
    r#"{"id":"polyline","args":{"refs":[[0,1450],[0,0],[1200,0],[1200,1450]]}}"#,
    r#"{"id":"arc","args":{"center":[600,325],"start":[1200,1450],"end":[0,1450],"ccw":true}}"#,
    r#"{"id":"rectangle","args":{"corners":[[110,200],[1090,1380]]}}"#,
];
const BOUNDARY: &str = r#"{"id":"boundary","args":{"at":[50,50]}}"#;
const SEED: u32 = 18;
const FIXTURE: &str = include_str!("../../../fixtures/plane/boundary.json");

/// The page's bridge, run natively: the arched frame drawn by call, then its region's proposal as the page receives
/// it. pad-check replays the fixture's calls in the browser's modules, where the drafting module asks the analysis
/// module, and expects this answer to the bit (`docs/PLANE.md` 11.4a). `BLESS=1` rewrites the fixture.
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
    let fixture = format!(
        "{{\n  \"about\": \"The arched frame by call in the page's bridge, then its region: written by \
         crates/drafting/tests/region.rs (BLESS=1), replayed by tools/pad-check.mjs (docs/PLANE.md 11.4a).\",\n  \
         \"seed\": {SEED},\n  \"calls\": [\n    {}\n  ],\n  \"boundary\": {BOUNDARY},\n  \"proposal\": {answer}\n}}\n",
        FRAME.join(",\n    ")
    );
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/plane/boundary.json"), &fixture).unwrap();
    } else {
        assert_eq!(FIXTURE, fixture, "BLESS=1 rewrites fixtures/plane/boundary.json");
    }
}
