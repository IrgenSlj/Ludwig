//! Ludwig's dimensions qualified (docs/PLANE.md 12.5): each kind, called on snapped points, measures its closed form
//! and reads it; it follows the curves its points were snapped to through a scale, a turn and a move, and undo brings
//! it back; 8.5 km from the origin it measures, reads and lays out as at home.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_math::num;
use ludwig_sketchbook::dimension::{marks, slot};
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Anchor, Body, Dimension, DimensionKind, Measure};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::{Point2, Vec2};
use rig::Rig;

/// The rig, its sheet at 1:100.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    for sheet in &mut book.sheets {
        sheet.head.anchor = Anchor::Page { scale: Some(100.0) };
    }
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

/// Proposes and commits a call; the ids of the items it made.
fn run(r: &mut Rig, op: &str, data: &str) -> Vec<String> {
    let proposal = r.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let made = proposal.made().map(|(id, _)| id.0.clone()).collect();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    made
}

fn xy(p: Point2) -> String {
    format!("[{},{}]", p.x, p.y)
}

/// Two lines from the origin `o`, `p` to (30, 40) and `q` to (60, 0); a circle of radius 25 about (100, 0); a quarter
/// arc of radius 20 about (200, 0) from its east to its north. Their ids: p, q, the circle, the arc.
fn figure(r: &mut Rig, o: Point2) -> [String; 4] {
    let at = |x: f64, y: f64| xy(o + Vec2::new(x, y));
    let calls = [
        ("line", format!(r#"{{"refs":[{},{}]}}"#, at(0.0, 0.0), at(30.0, 40.0))),
        ("line", format!(r#"{{"refs":[{},{}]}}"#, at(0.0, 0.0), at(60.0, 0.0))),
        ("circle", format!(r#"{{"center":{},"radius":25}}"#, at(100.0, 0.0))),
        (
            "arc",
            format!(
                r#"{{"start":{},"center":{},"end":{},"ccw":true}}"#,
                at(220.0, 0.0),
                at(200.0, 0.0),
                at(200.0, 20.0)
            ),
        ),
    ];
    calls.map(|(op, data)| run(r, op, &data).pop().unwrap())
}

/// Each kind's call on the figure at `o`, what it measures in closed form (sheet units, or radians), and how it
/// reads at 1:100.
fn kinds(ids: &[String; 4], o: Point2) -> Vec<(String, f64, &'static str)> {
    let [p, q, circle, arc] = ids;
    let end = |id: &str, t: u8| format!(r#"{{"on":"end","curve":{{"item":"{id}"}},"t":{t}}}"#);
    let centre = |id: &str| format!(r#"{{"on":"centre","curve":{{"item":"{id}"}}}}"#);
    let east = format!(r#"{{"on":"quadrant","curve":{{"item":"{circle}"}},"quarter":0}}"#);
    let line = |x: f64, y: f64| xy(o + Vec2::new(x, y));
    let straight = |along: &str, l: String| format!(r#"{{"a":{},"b":{},"line":{l}{along}}}"#, end(p, 0), end(p, 1));
    let round = |m: &str, a: String, b: &str, c: Option<String>, l: String| {
        let c = c.map(|c| format!(r#","c":{c}"#)).unwrap_or_default();
        format!(r#"{{"measures":"{m}","a":{a},"b":{b}{c},"line":{l}}}"#)
    };
    vec![
        (straight("", line(-10.0, 20.0)), 50.0, "5000"),
        (straight(r#","along":0"#, line(15.0, -10.0)), 30.0, "3000"),
        (straight(r#","along":90"#, line(45.0, 20.0)), 40.0, "4000"),
        (round("angle", end(q, 0), &end(q, 1), Some(end(p, 1)), line(20.0, 10.0)), num::atan2(4.0, 3.0), "53.13°"),
        (round("radius", centre(circle), &east, None, line(140.0, 10.0)), 25.0, "2500"),
        (round("diameter", centre(circle), &east, None, line(100.0, -35.0)), 50.0, "5000"),
        (round("arc_length", centre(arc), &end(arc, 0), Some(end(arc, 1)), line(225.0, 25.0)), 10.0 * PI, "3142"),
    ]
}

const PI: f64 = std::f64::consts::PI;

fn dimensions(r: &Rig) -> Vec<Dimension> {
    let of = |i: &ludwig_sketchbook::model::Item| match &i.body {
        Body::Dimension(d) => Some(d.clone()),
        _ => None,
    };
    r.sheet().live().filter_map(of).collect()
}

fn value(d: &Dimension) -> f64 {
    match d.measure() {
        Measure::Length(l) | Measure::Angle(l) => l,
    }
}

/// The figure at `o` with each kind laid on it, and its ids.
fn dimensioned(o: Point2) -> (Rig, [String; 4]) {
    let mut r = rig();
    let ids = figure(&mut r, o);
    for (call, ..) in kinds(&ids, o) {
        run(&mut r, "dimension", &call);
    }
    (r, ids)
}

#[test]
fn each_kind_measures_its_closed_form_and_reads_it() {
    let o = Point2::new(1000.0, 1000.0);
    let (r, ids) = dimensioned(o);
    let laid = dimensions(&r);
    let want = kinds(&ids, o);
    let kind = |d: &Dimension| match d.kind {
        DimensionKind::Linear(u) => format!("Linear({}, {})", u.x, u.y),
        k => format!("{k:?}"),
    };
    let names: Vec<String> = laid.iter().map(kind).collect();
    let expected = ["Aligned", "Linear(1, 0)", "Linear(0, 1)", "Angular", "Radius", "Diameter", "ArcLength"];
    assert_eq!(names, expected);
    for (d, (_, exact, text)) in laid.iter().zip(&want) {
        assert!((value(d) - exact).abs() <= 1e-12 * exact, "{:?}: {} against {exact}", d.kind, value(d));
        assert_eq!(d.text, *text, "{:?}", d.kind);
    }
}

#[test]
fn each_kind_follows_its_curves_through_a_scale_a_turn_and_a_move_and_undo_brings_it_back() {
    let o = Point2::new(1000.0, 1000.0);
    let (mut r, [p, _, circle, arc]) = dimensioned(o);
    let start = dimensions(&r);
    let texts = |r: &Rig| dimensions(r).iter().map(|d| d.text.clone()).collect::<Vec<_>>();
    let (centre, arc_centre) = (xy(o + Vec2::new(100.0, 0.0)), xy(o + Vec2::new(200.0, 0.0)));

    // p twice as long from the vertex: the straight kinds double, the angle stays.
    run(&mut r, "scale", &format!(r#"{{"items":["{p}"],"base":{},"factor":2}}"#, xy(o)));
    assert_eq!(texts(&r)[..4], ["10\u{2009}000", "6000", "8000", "53.13°"]);
    // p turned 30° about the vertex: the angle opens by as much; the aligned length stays.
    run(&mut r, "rotate", &format!(r#"{{"items":["{p}"],"base":{},"degrees":30}}"#, xy(o)));
    assert_eq!((texts(&r)[0].as_str(), texts(&r)[3].as_str()), ("10\u{2009}000", "83.13°"));
    // The circle and the arc twice as large about their centres, then the circle moved.
    run(&mut r, "scale", &format!(r#"{{"items":["{circle}"],"base":{centre},"factor":2}}"#));
    run(&mut r, "scale", &format!(r#"{{"items":["{arc}"],"base":{arc_centre},"factor":2}}"#));
    assert_eq!(texts(&r)[4..], ["5000", "10\u{2009}000", "6283"]);
    let to = o + Vec2::new(110.0, 5.0);
    run(&mut r, "move", &format!(r#"{{"items":["{circle}"],"base":{centre},"target":{}}}"#, xy(to)));
    let laid = dimensions(&r);
    for d in &laid[4..6] {
        assert_eq!(
            (d.a, d.text.as_str()),
            (to, if d.kind == DimensionKind::Radius { "5000" } else { "10\u{2009}000" })
        );
        assert!((d.a.distance(d.b) - 50.0).abs() <= 1e-12, "b kept on the moved circle");
    }

    for _ in 0..5 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!(dimensions(&r), start, "five undos, five edits");
}

#[test]
fn far_from_the_origin_each_kind_measures_reads_and_lays_out_as_at_home() {
    let home = Point2::new(1000.0, 1000.0);
    let shift = Vec2::new(8_500_000.0, -4_000_000.0);
    let (near, _) = dimensioned(home);
    let (far, _) = dimensioned(home + shift);
    let (near, far) = (dimensions(&near), dimensions(&far));
    assert_eq!(near.len(), far.len());
    for (h, f) in near.iter().zip(&far) {
        assert_eq!((h.kind, &h.text), (f.kind, &f.text));
        assert!((value(f) - value(h)).abs() <= 1e-9 * value(h), "{:?}: {} at home, {} far", h.kind, value(h), value(f));
        // Every mark and the number's frame are the home ones moved, to well under a micrometre.
        let points = |d: &Dimension| {
            let m = marks(d);
            let mut all: Vec<Point2> = m.lines.iter().chain(&m.ticks).flatten().copied().collect();
            all.extend(m.arcs.iter().chain(&m.heads).flatten());
            all.extend(slot(d).frame);
            all
        };
        let (ph, pf) = (points(h), points(f));
        assert_eq!(ph.len(), pf.len(), "{:?}", h.kind);
        for (a, b) in ph.iter().zip(&pf) {
            assert!((*b - shift).distance(*a) <= 1e-6, "{:?}: {a:?} at home, {b:?} far", h.kind);
        }
    }
}
