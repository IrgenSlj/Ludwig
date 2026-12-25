//! The section hatch (docs/PLANE.md 11.4): a material laid in the face under a point, the same to the bit by pick
//! and by call and through a reopen; its dashes end on the face's arcs; its spacing follows the paper and the
//! face's area; a material not in the catalogue and a point in no face are refused.

use crate::rig::Rig;
use ludwig_book::hatch::{self, Mark};
use ludwig_book::json;
use ludwig_book::model::{Body, Fill, Hatch, Item, Span};
use ludwig_book::paint::Geom;
use ludwig_drafting::{ARGUMENTS, ENTRIES};
use ludwig_material::catalogue::{Density, Material};
use ludwig_material::hatch::Placement;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::Style;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Control};
use ludwig_sketchbook::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// A frame with a round opening, clear of the rig's wall, beam and arc.
fn frame(r: &mut Rig) {
    for (op, data) in
        [("rectangle", r#"{"corners":[[200,-200],[320,-60]]}"#), ("circle", r#"{"center":[260,-130],"radius":30}"#)]
    {
        let proposal = r.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap();
        let (base, id) = (proposal.base, proposal.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    }
}

fn hatches(r: &Rig) -> Vec<Hatch> {
    r.drawn().into_iter().filter_map(|i: Item| if let Body::Hatch(f) = i.body { Some(f) } else { None }).collect()
}

fn call(r: &mut Rig, data: &str) -> Result<(), String> {
    let proposal = r.pad.call("hatch", &json::parse(data).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    Ok(())
}

#[test]
fn a_section_hatch_by_pick_equals_the_call_to_the_bit_and_reopens() {
    let mut typed = rig();
    frame(&mut typed);
    call(&mut typed, r#"{"at":[210,-190],"material":"LW-CONCRETE"}"#).unwrap();
    let laid = hatches(&typed);
    assert_eq!(laid.len(), 1);
    let f = &laid[0];
    let Fill::Section(s) = &f.fill else { panic!("a section") };
    assert_eq!((s.material.as_str(), s.families.clone()), ("LW-CONCRETE", Material::Concrete.pattern().families));
    assert_eq!((f.holes.len(), f.spans.len()), (1, 2), "the opening, and the spans of both rings");
    assert!(f.spans[1].iter().all(|s| matches!(s, Span::Arc { center, .. } if *center == p(260.0, -130.0))));

    let mut pointer = rig();
    frame(&mut pointer);
    pointer.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    let inside = pointer.pad.viewport().to_screen(p(210.0, -190.0)) + Vec2::new(2.0, -1.5);
    pointer.ev(Phase::Move, inside);
    let parts = pointer.take_draft().expect("a hover shows the hatch it would lay");
    assert_eq!(parts.iter().filter(|part| matches!(part.geom, Geom::Frame(_))).count(), 2, "the frame, the opening");
    let dashes =
        parts.iter().find_map(|part| if let Geom::Lines { segs, .. } = &part.geom { Some(segs.len()) } else { None });
    assert!(dashes > Some(20), "and its marks: {dashes:?}");
    assert!(hatches(&pointer).is_empty(), "a hover keeps nothing");
    pointer.pick(p(210.0, -190.0));
    assert_eq!(hatches(&pointer), laid, "the hand lays concrete, as the call named");

    let book = pointer.pad.book().to_json();
    let mut reopened = rig();
    reopened.pad.command(Command::Load { book }).unwrap();
    assert_eq!(hatches(&reopened), laid);
}

#[test]
fn a_pick_lays_the_material_on_the_hatch_key_and_the_style_keeps_it() {
    let mut typed = rig();
    frame(&mut typed);
    call(&mut typed, r#"{"at":[210,-190],"material":"LW-METAL"}"#).unwrap();

    let mut pointer = rig();
    frame(&mut pointer);
    pointer.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    let c = pointer.pad.chrome();
    assert_eq!((c.controls.first(), c.style.material), (Some(&Control::Material), Material::Concrete));
    pointer.cmd(r#"{"do":"style","material":"LW-METAL"}"#);
    assert_eq!(pointer.pad.chrome().style.material, Material::Metal);
    pointer.pick(p(210.0, -190.0));
    assert_eq!(hatches(&pointer), hatches(&typed), "the hand lays the key's material, as the call named it");

    let style = json::to_string(&pointer.pad.chrome().style);
    assert!(style.contains(r#""material":"LW-METAL""#), "{style}");
    let style: Style = json::from_str(&style.replace(r#","material":"LW-METAL""#, "")).unwrap();
    assert_eq!(style.material, Material::Concrete, "a style saved before the key reads as concrete");
    let unknown = json::from_str::<Command>(r#"{"do":"style","material":"LW-CHEESE"}"#).unwrap_err();
    assert!(unknown.to_string().contains("LW-SAND"), "{unknown}");
}

#[test]
fn its_dashes_end_on_the_frame_and_on_the_openings_arcs() {
    let mut r = rig();
    frame(&mut r);
    call(&mut r, r#"{"at":[210,-190],"material":"LW-GROUND"}"#).unwrap();
    let f = &hatches(&r)[0];
    let size = r.drawn().last().unwrap().pen().size;
    let ends: Vec<Point2> = hatch::marks(f, size)
        .into_iter()
        .flat_map(|m| if let Mark::Dash(a, b) = m { vec![a, b] } else { vec![] })
        .collect();
    assert!(ends.len() > 100, "{} ends", ends.len());
    let mut on_arc = 0;
    for q in &ends {
        let hole = (q.distance(p(260.0, -130.0)) - 30.0).abs() < 1e-9;
        let edge = (q.x - 200.0).abs() < 1e-9
            || (q.x - 320.0).abs() < 1e-9
            || (q.y + 200.0).abs() < 1e-9
            || (q.y + 60.0).abs() < 1e-9;
        assert!(q.distance(p(260.0, -130.0)) >= 30.0 - 1e-9, "{q:?} inside the opening");
        assert!((200.0 - 1e-9..=320.0 + 1e-9).contains(&q.x) && (-200.0 - 1e-9..=-60.0 + 1e-9).contains(&q.y), "{q:?}");
        on_arc += usize::from(hole && !edge);
    }
    assert!(on_arc > 10, "{on_arc} dash ends on the opening");
}

#[test]
fn the_spacing_follows_the_paper_and_the_area() {
    let mut r = rig();
    frame(&mut r);
    call(&mut r, r#"{"at":[210,-190],"material":"LW-RC"}"#).unwrap();
    let Fill::Section(s) = &hatches(&r)[0].fill else { panic!("a section") };
    // A page's units are paper millimetres: 120 by 140 less the opening is a normal area, at the pattern's own size.
    let area = 120.0 * 140.0 - std::f64::consts::PI * 900.0;
    assert_eq!(Density::for_area(area), Density::Normal);
    let pattern = Material::ReinforcedConcrete.pattern();
    assert_eq!(s.unit, Placement::of(&pattern, 1.0, Density::Normal.factor(&pattern)).mm_per_unit);
}

#[test]
fn an_unknown_material_and_a_point_in_no_face_are_refused() {
    let mut r = rig();
    frame(&mut r);
    let e = call(&mut r, r#"{"at":[210,-190],"material":"oak"}"#).unwrap_err();
    assert!(e.contains("unknown material oak; one of LW-MASONRY,"), "{e}");
    let e = call(&mut r, r#"{"at":[210,-190]}"#).unwrap_err();
    assert!(e.contains("material"), "{e}");
    let e = call(&mut r, r#"{"at":[0,500],"material":"LW-RC"}"#).unwrap_err();
    assert!(e.contains("the point is in no closed region"), "{e}");
    assert!(hatches(&r).is_empty());
}

#[test]
fn the_material_argument_names_the_catalogue() {
    let schema = ARGUMENTS.rows.iter().flat_map(|r| r.fields).find(|(name, _)| *name == "material").unwrap().1;
    let names: Vec<String> = Material::ALL.iter().map(|m| format!("\"{}\"", m.name())).collect();
    assert!(schema.contains(&format!("[{}]", names.join(","))), "{schema}");
}

/// A room of four lines, one of them short of its corner by `gap`, clear of the rig's own lines.
fn room(r: &mut Rig, gap: f64) {
    let ends = [[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 80.0], [100.0, 80.0, 0.0, 80.0], [0.0, 80.0, 0.0, gap]];
    for [a, b, c, d] in ends {
        let line = json::parse(&format!(r#"{{"refs":[[{},{}],[{},{}]]}}"#, a + 200.0, b - 200.0, c + 200.0, d - 200.0))
            .unwrap();
        let proposal = r.pad.call("line", &line, vec![]).unwrap();
        let (base, id) = (proposal.base, proposal.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    }
}

#[test]
fn a_gap_too_small_to_see_is_closed_by_hand_and_by_its_width_in_a_call() {
    let mut hand = rig();
    room(&mut hand, 2.0);
    hand.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    hand.pick(p(250.0, -160.0));
    let laid = hatches(&hand);
    assert_eq!(laid.len(), 1);
    assert!((hatch::area(&laid[0]) - 8000.0).abs() < 1e-9);
    let said = hand.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert!(said.contains("gap"), "{said}");

    let mut typed = rig();
    room(&mut typed, 2.0);
    let refused = call(&mut typed, r#"{"at":[250,-160],"material":"LW-CONCRETE"}"#).unwrap_err();
    assert!(refused.contains("open at"), "a call closes only what it names: {refused}");
    assert!(call(&mut typed, r#"{"at":[250,-160],"material":"LW-CONCRETE","gap":1}"#).is_err(), "too narrow");
    assert!(call(&mut typed, r#"{"at":[250,-160],"material":"LW-CONCRETE","gap":-1}"#).is_err());
    call(&mut typed, r#"{"at":[250,-160],"material":"LW-CONCRETE","gap":2}"#).unwrap();
    assert_eq!(hatches(&typed), laid);

    let mut wide = rig();
    room(&mut wide, 40.0);
    wide.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    wide.pick(p(250.0, -160.0));
    assert!(hatches(&wide).is_empty(), "a door is no small gap");
}
