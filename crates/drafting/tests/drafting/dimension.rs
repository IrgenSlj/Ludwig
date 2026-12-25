//! Ludwig's dimension (docs/PLANE.md 12.3, 12.4b): the hand's picks and the call make the same item to the bit,
//! straight, round or an angle, each point kept on the curve its snap named, so a trim or a fillet after it moves
//! the point with its curve and measures it again in the same step.

use crate::rig::{Rig, on, path};
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Dimension, DimensionKind, ItemId, MEASURES, Measure, Number};
use ludwig_book::scale::whole_mm;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{CurveRef, Ref};
use ludwig_math::num;
use ludwig_plane::path::Span;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// The rig, its sheet at 1:100 when `scale` says so.
fn rig(scale: Option<f64>) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    for sheet in &mut book.sheets {
        sheet.head.anchor = Anchor::Page { scale };
    }
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn call(r: &mut Rig, row: &str, data: &str) -> Result<(), String> {
    let proposal = r.pad.call(row, &json::parse(data).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    Ok(())
}

fn dimensions(r: &Rig) -> Vec<(ItemId, Dimension)> {
    let sheet = r.sheet();
    let of = |i: &ludwig_book::model::Item| match &i.body {
        Body::Dimension(d) => Some((ItemId(i.meta.id.clone()), d.clone())),
        _ => None,
    };
    sheet.live().filter_map(of).collect()
}

fn only(r: &Rig) -> Dimension {
    let mut all = dimensions(r);
    assert_eq!(all.len(), 1);
    all.pop().unwrap().1
}

/// The wall's start, the beam's top end, and a line through the beam's foot: linear along x, or aligned.
fn typed(along: bool, text: &str) -> String {
    let along = if along { r#","along":0"# } else { "" };
    format!(
        r#"{{"a":{{"on":"end","curve":{{"item":"wall"}},"t":0}},"b":{{"on":"end","curve":{{"item":"beam"}},"t":1}},"line":{{"on":"end","curve":{{"item":"beam"}},"t":0}}{along}{text}}}"#
    )
}

fn picks(r: &mut Rig, aligned: bool) {
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(r.at(-200.0, 0.0));
    r.pick(r.at(-50.0, 150.0));
    if aligned {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    r.pick(r.at(-50.0, -150.0));
}

/// A sheet length at 1:100, as a drawing writes it.
fn at_100(units: f64) -> String {
    whole_mm(units * 100.0)
}

#[test]
fn a_dimension_picked_is_the_call_to_the_bit() {
    for aligned in [false, true] {
        let mut hand = rig(Some(100.0));
        picks(&mut hand, aligned);
        let mut typed_in = rig(Some(100.0));
        call(&mut typed_in, "dimension", &typed(!aligned, "")).unwrap();
        assert_eq!(dimensions(&hand), dimensions(&typed_in), "aligned: {aligned}");

        let d = only(&hand);
        let (a, b) = (hand.at(-200.0, 0.0), hand.at(-50.0, 150.0));
        assert_eq!(
            *d.on,
            [Some(On::End { curve: on("wall", 0), t: 0.0 }), Some(On::End { curve: on("beam", 0), t: 1.0 }), None]
        );
        assert_eq!((d.a, d.b, d.at), (a, b, Some(hand.at(-50.0, -150.0))));
        assert_eq!(d.number, Number::Plain);
        if aligned {
            assert_eq!(d.kind, DimensionKind::Aligned);
            assert_eq!(d.text, at_100(a.distance(b)));
        } else {
            assert_eq!(d.kind, DimensionKind::Linear(ludwig_sketchbook::Vec2::new(1.0, 0.0)));
            assert_eq!(d.text, at_100(b.x - a.x));
        }
    }
}

/// One pick on the body of a line, and one on open ground: the whole line, level or upright by its place, or along it.
#[test]
fn a_line_picked_is_measured_from_end_to_end() {
    let whole = |item: &str, at: Point2, along: &str| {
        let end = |t| format!(r#"{{"on":"end","curve":{{"item":"{item}"}},"t":{t}}}"#);
        format!(r#"{{"a":{},"b":{},"line":{}{along}}}"#, end(0), end(1), point(at))
    };
    for (item, body, place, along, tabs) in [
        ("wall", (-120.0, 0.0), (-90.0, -70.0), r#","along":0"#, 0),
        ("beam", (-50.0, 90.0), (-130.0, 60.0), r#","along":90"#, 0),
        ("wall", (-120.0, 0.0), (-90.0, -70.0), "", 1),
    ] {
        let mut hand = rig(Some(100.0));
        hand.cmd(r#"{"do":"pick","tool":"dimension"}"#);
        for _ in 0..tabs {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        hand.tap(hand.at(body.0, body.1));
        let at = hand.tap(hand.at(place.0, place.1));
        let mut typed_in = rig(Some(100.0));
        call(&mut typed_in, "dimension", &whole(item, at, along)).unwrap();
        assert_eq!(dimensions(&hand), dimensions(&typed_in), "{item} {along}");
        assert_eq!(hand.pad.chrome().tool, "dimension", "and the next can be picked");
    }
}

/// The middle is a place of its own, and yet the first click there means the line; to a second pick it is a point.
#[test]
fn a_line_clicked_in_its_middle_is_measured_whole() {
    let mut r = rig(Some(100.0));
    let (a, b) = (r.at(-150.0, -250.0), r.at(50.0, -250.0));
    call(&mut r, "line", &format!(r#"{{"refs":[{},{}]}}"#, point(a), point(b))).unwrap();
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.tap(r.at(-50.0, -250.0));
    r.tap(r.at(-30.0, -200.0));
    let d = only(&r);
    assert!(d.a.distance(a) < 1e-9 && d.b.distance(b) < 1e-9, "{d:?}");
    r.cmd(r#"{"do":"undo"}"#);
    r.tap(r.at(-200.0, 0.0));
    r.tap(r.at(-50.0, -250.0));
    assert!(dimensions(&r).is_empty(), "two points, and its place is still to come");
}

/// A quarter of a circle is a place of its own, and yet a click there and one on open ground mean the circle.
#[test]
fn a_circle_clicked_at_its_quarter_is_measured_whole() {
    for (tabs, kind) in [(0, DimensionKind::Radius), (1, DimensionKind::Diameter), (2, DimensionKind::Radius)] {
        let mut r = rig(Some(100.0));
        let (c, east) = (r.at(-50.0, -250.0), r.at(-10.0, -250.0));
        call(&mut r, "circle", &format!(r#"{{"center":{},"radius":{}}}"#, point(c), c.distance(east))).unwrap();
        r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
        r.tap(east);
        for _ in 0..tabs {
            r.cmd(r#"{"do":"cycle"}"#);
        }
        r.tap(r.at(20.0, -200.0));
        let d = only(&r);
        assert_eq!(d.kind, kind);
        assert!(d.a.distance(c) < 1e-9, "{d:?}");
    }
}

/// So does the middle of an arc, a place of its own too.
#[test]
fn an_arc_clicked_in_its_middle_is_measured_whole() {
    let mut r = rig(Some(100.0));
    let (c, radius, _) = arc(&r);
    let half = 60.0 * std::f64::consts::FRAC_1_SQRT_2;
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.tap(r.at(100.0 + half, 60.0 - half));
    r.tap(r.at(200.0, 20.0));
    let d = only(&r);
    assert_eq!((d.kind, d.a), (DimensionKind::Radius, c));
    let Measure::Length(measured) = d.measure() else { panic!("a length") };
    assert!((measured - radius).abs() < 1e-9);
}

/// From a quarter of a circle to another point it is the distance between the two.
#[test]
fn a_quarter_of_a_circle_and_another_point_measure_between_the_two() {
    let mut r = rig(Some(100.0));
    let (c, east) = (r.at(-50.0, -250.0), r.at(-10.0, -250.0));
    call(&mut r, "circle", &format!(r#"{{"center":{},"radius":{}}}"#, point(c), c.distance(east))).unwrap();
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.tap(east);
    r.tap(r.at(-50.0, 150.0));
    assert!(dimensions(&r).is_empty(), "two points, and its place is still to come");
    r.tap(r.at(-90.0, -70.0));
    let d = only(&r);
    assert!(d.a.distance(east) < 1e-9 && d.b == r.at(-50.0, 150.0), "{d:?}");
}

/// A second pick that lands on something is a second point, as before; so is a typed one.
#[test]
fn a_point_on_a_line_and_another_point_measure_between_the_two() {
    let mut r = rig(Some(100.0));
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    let from = r.tap(r.at(-120.0, 0.0));
    r.tap(r.at(-50.0, 150.0));
    assert!(dimensions(&r).is_empty(), "two points, and its place is still to come");
    r.tap(r.at(-90.0, -70.0));
    let d = only(&r);
    assert!(d.a.distance(from) < 1e-9 && d.b == r.at(-50.0, 150.0));
}

#[test]
fn on_a_sheet_not_to_scale_the_number_is_typed() {
    let mut typed_in = rig(None);
    let refused = call(&mut typed_in, "dimension", &typed(true, "")).unwrap_err();
    assert!(refused.contains("not to scale"), "{refused}");
    call(&mut typed_in, "dimension", &typed(true, r#","text":" 3000 ""#)).unwrap();

    let mut hand = rig(None);
    picks(&mut hand, false);
    assert_eq!(only(&hand).text, "", "laid with its number open");
    hand.cmd(r#"{"do":"text","text":"3000"}"#);
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    assert_eq!(dimensions(&hand), dimensions(&typed_in));
    assert_eq!((only(&hand).text.as_str(), only(&hand).number), ("3000", Number::Typed));
}

#[test]
fn a_dimension_needs_its_points_apart_along_it() {
    let mut r = rig(Some(100.0));
    let level = r#"{"a":{"on":"end","curve":{"item":"beam"},"t":0},"b":{"on":"end","curve":{"item":"beam"},"t":1},"line":[0,0],"along":0}"#;
    assert!(call(&mut r, "dimension", level).unwrap_err().contains("not apart"));
    let lost = r#"{"a":{"on":"end","curve":{"item":"gone"},"t":0},"b":[0,0],"line":[1,1]}"#;
    assert!(call(&mut r, "dimension", lost).unwrap_err().contains("a does not resolve"));
    assert!(dimensions(&r).is_empty());
}

/// The wall dimensioned end to end, aligned, below it.
fn wall_dimensioned() -> Rig {
    let mut r = rig(Some(100.0));
    let data = r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"b":{"on":"end","curve":{"item":"wall"},"t":1},"line":{"on":"end","curve":{"item":"beam"},"t":0}}"#;
    call(&mut r, "dimension", data).unwrap();
    r
}

fn wall_ends(r: &Rig) -> (Point2, Point2) {
    let wall = path(r.sheet().item(&ItemId("wall".into())).unwrap());
    let Some(Span::Line { to }) = wall.spans().next() else { panic!("a straight wall") };
    (wall.start(), to)
}

fn point(p: Point2) -> String {
    format!("[{},{}]", p.x, p.y)
}

#[test]
fn a_trim_after_it_moves_the_end_with_the_wall_and_measures_again() {
    let mut r = wall_dimensioned();
    let before = only(&r);
    let near = point(r.at(60.0, 0.0));
    call(
        &mut r,
        "trim",
        &format!(r#"{{"pick":{{"curve":{{"item":"wall"}},"near":{near}}},"boundaries":[{{"item":"beam"}}]}}"#),
    )
    .unwrap();
    let (start, end) = wall_ends(&r);
    let d = only(&r);
    assert_eq!((d.a, d.b), (start, end), "the end follows the wall to the beam");
    assert!(d.b.distance(r.at(-50.0, 0.0)) < 1e-9, "at the beam");
    assert_eq!(d.text, at_100(start.distance(end)));
    assert_eq!(d.on, before.on, "the wall kept its one span, so its end stays kept");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before, "one undo takes back the trim and the dimension's step");
}

#[test]
fn trimming_a_rectangle_keeps_a_dimension_on_its_untouched_edge() {
    let mut r = rig(Some(50.0));
    call(&mut r, "rectangle", r#"{"corners":[[20,20],[40,40]]}"#).unwrap();
    let rect = r.drawn()[0].meta.id.clone();
    let rail = r#"{"refs":[[30,30],[50,30]]}"#;
    call(&mut r, "line", rail).unwrap();
    let rail = r.drawn()[1].meta.id.clone();
    call(
        &mut r,
        "dimension",
        &format!(r#"{{"a":{{"on":"middle","curve":{{"item":"{rect}"}}}},"b":[35,10],"line":[30,5]}}"#),
    )
    .unwrap();
    let before = only(&r);
    assert_eq!(before.a, Point2::new(30.0, 20.0));
    call(
        &mut r,
        "trim",
        &format!(
            r#"{{"pick":{{"curve":{{"item":"{rect}","span":1}},"near":[40,25]}},"boundaries":[{{"item":"{rail}"}}]}}"#
        ),
    )
    .unwrap();
    assert_eq!(path(r.sheet().item(&ItemId(rect.clone())).unwrap()).curves().len(), 4);
    let after = only(&r);
    assert_eq!((after.a, &after.text), (before.a, &before.text));
    assert_eq!(after.on, before.on, "the edge now lies last in the path and is still called 0");
    // What the trim left is picked by the names from before it: the edges called 3 and 0 still meet at a corner.
    let fillet = format!(
        r#"{{"picks":[{{"curve":{{"item":"{rect}","span":3}},"near":[20,25]}},{{"curve":{{"item":"{rect}"}},"near":[25,20]}}],"radius":2}}"#
    );
    let args = json::parse(&fillet).unwrap();
    let made = r.pad.call("fillet", &args, vec![]).unwrap();
    let Body::Path(filleted) = &made.changed[0].body else { panic!("a path") };
    let names: Vec<usize> = (0..filleted.count()).map(|i| filleted.names.name(i)).collect();
    assert_eq!(names, [1, 2, 3, 4, 0], "the arc takes a name no span has had");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(only(&r), after);
    r.pad.command(Command::Load { book: r.pad.book().to_json() }).unwrap();
    assert_eq!(only(&r), after);
}

#[test]
fn a_split_marks_the_old_midpoint_unresolved_and_moves_the_untouched_reference() {
    let mut r = rig(Some(50.0));
    call(&mut r, "polyline", r#"{"refs":[[20,20],[50,20],[50,40]]}"#).unwrap();
    call(&mut r, "line", r#"{"refs":[[30,10],[30,25]]}"#).unwrap();
    call(&mut r, "line", r#"{"refs":[[40,10],[40,25]]}"#).unwrap();
    let [path, left, right]: [String; 3] =
        r.drawn().into_iter().map(|item| item.meta.id).collect::<Vec<_>>().try_into().unwrap();
    let args = format!(
        r#"{{"a":{{"on":"middle","curve":{{"item":"{path}"}}}},"b":{{"on":"middle","curve":{{"item":"{path}","span":1}}}},"line":[35,5]}}"#
    );
    call(&mut r, "dimension", &args).unwrap();
    let before = only(&r);
    let args = format!(
        r#"{{"pick":{{"curve":{{"item":"{path}"}},"near":[35,20]}},"boundaries":[{{"item":"{left}"}},{{"item":"{right}"}}]}}"#
    );
    let proposal = r.pad.call("trim", &json::parse(&args).unwrap(), vec![]).unwrap();
    let child = proposal.made().next().unwrap().0.clone();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let after = only(&r);
    assert_eq!((after.a, after.b), (before.a, before.b));
    assert_eq!(*after.on, [None, Some(On::Middle { curve: CurveRef { item: child, span: 1 } }), None]);
    assert_eq!(ludwig_book::dimension::shown(&after), "UNRESOLVED");
    assert!(after.measured(&r.sheet().head.anchor).is_none());
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before);
    r.cmd(r#"{"do":"redo"}"#);
    r.pad.command(Command::Load { book: r.pad.book().to_json() }).unwrap();
    assert_eq!(only(&r), after);
}

#[test]
fn an_old_book_with_a_stale_ordinal_keeps_its_saved_point() {
    let mut r = wall_dimensioned();
    let old = r.pad.book().to_json();
    assert!(!old.contains("unresolved"));
    r.pad.command(Command::Load { book: old.clone() }).unwrap();
    assert!(only(&r).on[1].is_some());
    let broken =
        old.replace(r#""b_on":{"on":"end","curve":{"item":"wall""#, r#""b_on":{"on":"end","curve":{"item":"beam""#);
    assert_ne!(broken, old);
    let b = only(&r).b;
    r.pad.command(Command::Load { book: broken }).unwrap();
    let d = only(&r);
    assert_eq!(d.b, b);
    assert!(d.on[1].is_none() && d.on[0].is_some() && d.unresolved);
}

#[test]
fn a_fillet_after_it_moves_the_end_to_the_round_and_measures_again() {
    let mut r = wall_dimensioned();
    let before = only(&r);
    let radius = r.at(0.0, 0.0).distance(r.at(20.0, 0.0));
    let (wall, beam) = (point(r.at(-120.0, 0.0)), point(r.at(-50.0, 80.0)));
    let picks = format!(
        r#"{{"picks":[{{"curve":{{"item":"wall"}},"near":{wall}}},{{"curve":{{"item":"beam"}},"near":{beam}}}],"radius":{radius}}}"#
    );
    call(&mut r, "fillet", &picks).unwrap();
    let (start, end) = wall_ends(&r);
    let d = only(&r);
    assert_eq!((d.a, d.b), (start, end), "the end follows the wall to where the round meets it");
    assert!((end.x - (r.at(-50.0, 0.0).x - radius)).abs() < 1e-9);
    assert_eq!(d.text, at_100(start.distance(end)));
    assert_ne!(d.text, before.text);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before);
}

/// The call a dimension laid by hand names: its kind, its points by the constructions they keep, its place.
fn call_of(d: &Dimension) -> String {
    let at = |p: Point2, on: &Option<On<CurveRef>>| json::to_string(&on.clone().map_or(Ref::At(p), Ref::On));
    let measures = MEASURES.iter().find(|(_, k)| *k == d.kind).map(|(n, _)| format!(r#""measures":"{n}","#));
    let c = d.c.map(|c| format!(r#","c":{}"#, at(c, &d.on[2]))).unwrap_or_default();
    let (a, b, line) = (at(d.a, &d.on[0]), at(d.b, &d.on[1]), point(d.at.unwrap()));
    format!(r#"{{{}"a":{a},"b":{b}{c},"line":{line}}}"#, measures.unwrap_or_default())
}

/// The rig's quarter arc: its centre and radius in sheet units, and a point on it off its snaps.
fn arc(r: &Rig) -> (Point2, f64, Point2) {
    let (c, a) = (r.at(100.0, 60.0), -std::f64::consts::FRAC_PI_8);
    (c, c.distance(r.at(100.0, 0.0)), r.at(100.0 + 60.0 * num::cos(a), 60.0 + 60.0 * num::sin(a)))
}

#[test]
fn a_round_dimension_picked_is_the_call_to_the_bit() {
    for (tabs, kind) in [(0, DimensionKind::Radius), (1, DimensionKind::Diameter), (2, DimensionKind::ArcLength)] {
        let mut hand = rig(Some(100.0));
        hand.cmd(r#"{"do":"pick","tool":"dimension"}"#);
        let (centre, radius, on_arc) = arc(&hand);
        hand.pick(on_arc);
        for _ in 0..tabs {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        hand.pick(hand.at(200.0, 20.0));
        let d = only(&hand);
        let mut typed_in = rig(Some(100.0));
        call(&mut typed_in, "dimension", &call_of(&d)).unwrap();
        assert_eq!(dimensions(&hand), dimensions(&typed_in), "{kind:?}");

        assert_eq!((d.kind, d.a, d.on[0].clone()), (kind, centre, Some(On::Centre { curve: on("arc", 0) })));
        let length = match kind {
            DimensionKind::Radius => radius,
            DimensionKind::Diameter => 2.0 * radius,
            _ => radius * std::f64::consts::FRAC_PI_2,
        };
        let Measure::Length(measured) = d.measure() else { panic!("a length") };
        assert!((measured - length).abs() < 1e-9, "{kind:?}: {measured} against {length}");
        assert_eq!(d.text, at_100(measured));
        if kind == DimensionKind::ArcLength {
            assert_eq!(
                d.on[1..],
                [Some(On::End { curve: on("arc", 0), t: 0.0 }), Some(On::End { curve: on("arc", 0), t: 1.0 })]
            );
        } else {
            assert!(matches!(d.on[1], Some(On::Nearest { .. })), "b on the arc, toward the number");
        }
    }
}

#[test]
fn an_angle_picked_is_the_call_to_the_bit_on_the_side_its_place_lies() {
    // The vertex where the beam crosses the wall, the wall's start to the west, the beam's top to the north.
    for (place, text) in [((-100.0, 50.0), "90°"), ((50.0, -50.0), "270°")] {
        let mut hand = rig(None);
        hand.cmd(r#"{"do":"pick","tool":"dimension"}"#);
        hand.pick(hand.at(-50.0, 0.0));
        hand.cmd(r#"{"do":"cycle"}"#);
        hand.cmd(r#"{"do":"cycle"}"#);
        for (x, y) in [(-200.0, 0.0), (-50.0, 150.0), place] {
            hand.pick(hand.at(x, y));
        }
        let d = only(&hand);
        let mut typed_in = rig(None);
        call(&mut typed_in, "dimension", &call_of(&d)).unwrap();
        assert_eq!(dimensions(&hand), dimensions(&typed_in), "{text}");
        assert_eq!(
            (d.kind, d.text.as_str(), d.number),
            (DimensionKind::Angular, text, Number::Plain),
            "measured on a sheet not to scale"
        );
        assert!(matches!(d.on[0], Some(On::Intersection { .. })));
    }
}

#[test]
fn a_round_call_names_its_kind_and_its_points() {
    let mut r = rig(Some(100.0));
    let centre = r#"{"on":"centre","curve":{"item":"arc"}}"#;
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"arc"}},"t":{t}}}"#);
    let (b, c) = (end(0), end(1));
    let refused = [
        (format!(r#"{{"measures":"radius","a":{centre},"b":{b},"line":[0,0],"along":0}}"#), "along is for a straight"),
        (format!(r#"{{"measures":"angle","a":{centre},"b":{b},"line":[0,0]}}"#), "need c"),
        (format!(r#"{{"measures":"radius","a":{centre},"b":{b},"c":{c},"line":[0,0]}}"#), "c is for an angle"),
        (format!(r#"{{"measures":"chord","a":{centre},"b":{b},"line":[0,0]}}"#), "one of angle"),
        (format!(r#"{{"measures":"radius","a":{centre},"b":{centre},"line":[0,0]}}"#), "not apart"),
    ];
    for (data, why) in refused {
        let got = call(&mut r, "dimension", &data).unwrap_err();
        assert!(got.contains(why), "{got}");
    }
    assert!(dimensions(&r).is_empty());
    call(&mut r, "dimension", &format!(r#"{{"measures":"arc_length","a":{centre},"b":{b},"c":{c},"line":[0,0]}}"#))
        .unwrap();
    let (_, radius, _) = arc(&r);
    let Measure::Length(measured) = only(&r).measure() else { panic!("a length") };
    assert!((measured - radius * std::f64::consts::FRAC_PI_2).abs() < 1e-9);
}
