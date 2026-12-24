//! What is exact is as large as its paper says, whatever the zoom it is drawn at (G3).

use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::line::{ludwig, start, talk};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, CAPITAL, Item, SheetKind};
use ludwig_book::nib::made_for;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::tool::talk::Val;

const PAPER: f64 = 1.0 / CSS_PX_PER_MM;

/// Ludwig on this sheet, seen at so many sheet units to a px.
fn seen(sheet: &str, units_per_px: f64) -> Rig {
    let mut r = ludwig(Mode::Design);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
    zoom(&mut r, units_per_px);
    r
}

/// Ludwig on a figure with nothing on it.
fn empty(units_per_px: f64) -> Rig {
    let mut r = ludwig(Mode::Design);
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    commit(&mut r, vec![Edit::AddSheet { id: sid("new"), name: "New".into(), kind: SheetKind::Paper, anchor }]);
    r.cmd(r#"{"do":"select","sheet":"new"}"#);
    zoom(&mut r, units_per_px);
    r
}

fn zoom(r: &mut Rig, units_per_px: f64) {
    let k = 1.0 / (units_per_px * r.pad.viewport().px_per_unit);
    r.cmd(&format!(r#"{{"do":"zoom","k":{k}}}"#));
    let now = 1.0 / r.pad.viewport().px_per_unit;
    assert!((now / units_per_px - 1.0).abs() < 1e-9, "the pad zooms as far: {now} for {units_per_px}");
}

/// What a call adds to the sheet.
fn made(r: &mut Rig, row: &str, args: &str) -> Vec<Item> {
    let before: Vec<String> = r.sheet().live().map(|i| i.meta.id.clone()).collect();
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    r.sheet().live().filter(|i| !before.contains(&i.meta.id)).cloned().collect()
}

/// The size each exact thing is drawn at: a line, a circle, and a dimension with its lettering in paper mm of 1:N.
fn sizes(r: &mut Rig) -> Vec<f64> {
    let mut out = Vec::new();
    for (row, args) in [
        ("line", r#"{"refs":[[0,900],[300,900]]}"#),
        ("circle", r#"{"center":[700,700],"radius":50}"#),
        ("dimension", r#"{"a":[0,900],"b":[300,900],"line":[0,1000],"text":"3000"}"#),
    ] {
        for item in made(r, row, args) {
            match &item.body {
                Body::Path(p) => out.push(p.scale),
                Body::Dimension(d) => out.extend([d.scale, d.em * CAPITAL / made_for(d.scale)]),
                other => panic!("{other:?}"),
            }
        }
    }
    out
}

fn close(a: &[f64], b: &[f64]) {
    let same = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a / b - 1.0).abs() < 1e-9);
    assert!(same, "{a:?} is not {b:?}");
}

#[test]
fn on_a_page_what_is_exact_is_as_large_at_every_zoom() {
    for zoom in [0.05, 0.4, 1.5] {
        close(&sizes(&mut seen("sheet-1", zoom)), &[PAPER, PAPER, PAPER, 3.5]);
    }
}

#[test]
fn on_a_figure_it_goes_with_what_is_there_at_every_zoom() {
    // The outline of the frame is drawn at one unit to a px.
    for zoom in [0.2, 1.0, 13.0] {
        close(&sizes(&mut seen("frame", zoom))[..3], &[1.0, 1.0, 1.0]);
    }
}

#[test]
fn the_first_line_of_a_figure_settles_its_scale() {
    let mut r = empty(PAPER * 43.0);
    close(&sizes(&mut r), &[PAPER * 50.0, PAPER * 50.0, PAPER * 50.0, 3.5]);
    zoom(&mut r, PAPER * 5.0);
    close(&sizes(&mut r), &[PAPER * 50.0, PAPER * 50.0, PAPER * 50.0, 3.5]);
}

#[test]
fn the_hand_draws_as_the_call_does() {
    let mut r = seen("sheet-1", 0.8);
    start(&mut r, "circle");
    let before = r.sheet().live().count();
    r.pick(r.at(100.0, 100.0));
    r.pick(r.at(160.0, 100.0));
    let circle = r.sheet().live().last().unwrap();
    assert_eq!(r.sheet().live().count(), before + 1);
    let Body::Path(p) = &circle.body else { panic!("a circle") };
    assert_eq!(p.scale, PAPER);
}

#[test]
fn a_number_starts_as_long_on_paper_at_every_scale() {
    for (tool, mm) in [("offset", 5.0), ("fillet", 5.0), ("chamfer", 5.0), ("shell", 1.0), ("rim", 0.5)] {
        for n in [1.0, 20.0, 50.0] {
            let mut r = empty(PAPER * n);
            start(&mut r, tool);
            let number = talk(&r).settings.into_iter().find_map(|s| match s.value {
                Val::Number(n) => Some(n.now),
                _ => None,
            });
            assert_eq!(number, Some(Some(mm * n)), "{tool} at 1:{n}");
        }
    }
}

/// Where the wheel stands for a line or a letter this many mm large: as far on between two stops as it is wider.
fn place(r: &Rig, mm: f64) -> f64 {
    let widths = r.pad.chrome().wheel.unwrap().widths;
    let px = mm * CSS_PX_PER_MM;
    let j = widths.windows(2).position(|w| w[0] <= px && px < w[1]).unwrap();
    j as f64 + (px - widths[j]) / (widths[j + 1] - widths[j])
}

/// Turns the wheel to a place; what it says it draws there, in mm.
fn turned(r: &mut Rig, to: f64, fine: bool) -> f64 {
    r.cmd(&format!(r#"{{"do":"turn","to":{to},"fine":{fine}}}"#));
    r.pad.chrome().wheel.unwrap().mm
}

#[test]
fn the_size_wheel_rests_on_the_line_weights_of_drawing_practice() {
    let mut r = empty(1.0);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for mm in [0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1.0, 1.4] {
        let at = place(&r, mm);
        for near in [at - 0.07, at, at + 0.07] {
            let is = turned(&mut r, near, false);
            assert!((is / mm - 1.0).abs() < 0.002, "{is} for {mm} mm");
        }
        let is = turned(&mut r, at + 0.07, true);
        assert!(is / mm > 1.01, "turned finely it takes {is} too");
    }
}

#[test]
fn the_wheel_finds_the_weight_of_the_layer_again() {
    let mut r = empty(1.0);
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    let id = r.pad.chrome().layers.unwrap().picked.unwrap();
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{id}","weight":30}}"#));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let own = |r: &Rig| r.pad.chrome().layers.unwrap().own.weight;
    let home = r.pad.chrome().wheel.unwrap().at;
    turned(&mut r, home + 0.5, false);
    assert!(own(&r), "a weight set by hand is the pen's own");
    turned(&mut r, home - 0.08, false);
    assert!(!own(&r), "and the layer's again where the wheel rests on it");
}

#[test]
fn for_letters_the_wheel_says_how_high_their_capitals_will_be() {
    let mut r = empty(1.0);
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    for (mm, high) in [(3.5, 3.5), (4.1, 3.5), (4.4, 5.0), (5.0, 5.0), (10.0, 10.0)] {
        let to = place(&r, mm / CAPITAL);
        assert_eq!(turned(&mut r, to, false), high, "capitals of {mm} mm");
    }
}
