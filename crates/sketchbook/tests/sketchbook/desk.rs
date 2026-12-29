//! The drafting desk through the pad: instruments laid and moved, strokes held to their edges, the quick rule and
//! the compass, and what the painter is sent.
//!
//! The rig's canvas is 800×600 px with the sheet origin at its centre and 96 px per inch, so one paper mm is 3.78
//! px, and a glass mm is one sheet unit. A rule laid in the middle of the view spans x −100..100 mm and y −16..16
//! mm: its top edge shows at y 239.5 px, its bottom (scale) edge at 360.5 px.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_book::model::{Body, Guide, Stroke};
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::{Dir2, Point2, Vec2};

const PX: f64 = 96.0 / 25.4;

fn strokes(r: &Rig) -> Vec<Stroke> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    sheet
        .live()
        .filter_map(|i| match &i.body {
            Body::Stroke(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// Settings with one instrument put away in the middle of the view at its standard size, chosen by hand.
fn kept(kind: &str, at: &str) -> String {
    format!(r#"{{"do":"prefs","prefs":{{"desk":[{{"kind":"{kind}","at":{at},"dir":[1,0],"out":false,"size":1}}]}}}}"#)
}

fn with_rule() -> Rig {
    let mut r = Rig::new();
    r.cmd(&kept("rule", "[-100,-16]"));
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    r
}

#[test]
fn laying_a_rule_keeps_the_pen_and_sends_its_body_once() {
    let mut r = with_rule();
    let chrome = r.pad.chrome();
    assert_eq!((chrome.tool, chrome.desk.as_slice()), ("pencil", ["rule"].as_slice()), "the pencil stays in hand");
    let delta = r.pad.take_scene();
    assert_eq!(delta.instruments.iter().map(|(c, _)| *c).collect::<Vec<_>>(), [1]);
    let desk = delta.desk.unwrap();
    assert!(
        desk.len() == 1 && desk[0].at.distance(Point2::new(-100.0, -16.0)) < 1e-9 && (desk[0].k - 1.0).abs() < 1e-12
    );

    r.wheel_pan(40.0);
    let delta = r.pad.take_scene();
    assert!(delta.instruments.is_empty() && delta.desk.is_none(), "a pan moves the paper and the desk together");

    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    assert!(r.pad.chrome().desk.is_empty(), "picked again, it is put away");
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    assert_eq!(r.pad.chrome().desk, ["rule"]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(r.pad.chrome().desk.is_empty(), "Escape puts it away");
    assert_eq!(r.pad.take_scene().desk, Some(Vec::new()));

    // Out of sight, its key brings it back instead.
    r.cmd(r#"{"do":"run","id":"rule"}"#);
    r.wheel_pan(5000.0);
    r.cmd(r#"{"do":"run","id":"rule"}"#);
    assert_eq!(r.pad.chrome().desk, ["rule"]);
    r.cmd(r#"{"do":"run","id":"rule"}"#);
    assert!(r.pad.chrome().desk.is_empty());
}

/// Comment P4: a template lay over the glasses, and nothing put either away.
#[test]
fn one_instrument_is_out_at_a_time_and_each_comes_back_where_it_lay() {
    let mut r = with_rule();
    r.drag((400.0, 300.0), (400.0, 262.0));
    let rule = r.pad.take_scene().desk.unwrap()[0].at;
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    assert_eq!(r.pad.chrome().desk, ["template"]);
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    let desk = r.pad.take_scene().desk.unwrap();
    assert_eq!(desk.iter().map(|p| p.code).collect::<Vec<_>>(), [1]);
    assert!(desk[0].at.distance(rule) < 1e-9);
}

/// Comment P5: the template came half below the screen's edge.
#[test]
fn an_instrument_comes_whole_into_view() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"resize","width":1600,"height":900}"#);
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    let first = r.pad.take_scene().desk.unwrap()[0].at;
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    // Its corner is still in view after a pan, most of it is not.
    r.wheel_pan(-600.0);
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    let there = r.pad.take_scene().desk.unwrap()[0].at;
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    let again = r.pad.take_scene().desk.unwrap()[0].at;
    assert!(there.distance(first) > 10.0, "moved into view: {first:?} {there:?}");
    assert!(again.distance(there) < 1e-9, "and there it stays");
}

#[test]
fn a_stroke_started_by_an_edge_is_held_to_it() {
    let mut r = with_rule();
    r.drag((380.0, 232.0), (520.0, 214.0)); // starts 7.5 px above the top edge, wanders up
    let s = &strokes(&r)[0];
    assert!(s.samples.iter().all(|p| (p.at.y - 16.0).abs() < 1e-9), "every point on the edge");
    assert!((s.samples.last().unwrap().at.x - 120.0 / PX).abs() < 1e-9, "as far along as the pen went");
    assert!(matches!(s.guide, Guide::Ruler { a, b } if (a.y - 16.0).abs() < 1e-9 && (b.y - 16.0).abs() < 1e-9));

    r.drag((380.0, 200.0), (520.0, 180.0)); // 40 px off: free
    assert_eq!(strokes(&r)[1].guide, Guide::Hand);
}

#[test]
fn a_latched_pen_started_by_an_edge_stays_on_it() {
    let mut r = with_rule();
    r.click(380.0, 232.0);
    r.down(380.0, 232.0);
    assert!(r.pad.chrome().latched, "a double tap by the edge puts the pen down");
    r.up(380.0, 232.0);
    for i in 1..=14 {
        r.mv(380.0 + f64::from(i) * 10.0, 232.0 - f64::from(i)); // hovering, wandering up
    }
    r.click(520.0, 100.0);
    assert!(!r.pad.chrome().latched);
    r.settle();
    let s = &strokes(&r)[0];
    assert!(matches!(s.guide, Guide::Ruler { .. }));
    assert!(s.samples.iter().all(|p| (p.at.y - 16.0).abs() < 1e-9), "every point on the edge");
}

#[test]
fn a_double_tap_on_the_grip_levels_it_and_on_the_body_takes_it_away() {
    let mut r = with_rule();
    r.pad.take_scene();
    // The zero (the pivot) is at sheet (−100, −16); the grip is 16 mm short of the far end, mid-width. Sheet y is up.
    let screen = |p: Vec2| (400.0 + p.x * PX, 300.0 - p.y * PX);
    let zero = Vec2::new(-100.0, -16.0);
    let grip = Vec2::new(184.0, 16.0);
    let turned = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        zero + Vec2::new(grip.x * c - grip.y * s, grip.x * s + grip.y * c)
    };
    r.drag(screen(zero + grip), screen(turned(29.0)));
    let axis = r.pad.take_scene().desk.unwrap()[0].axis;
    assert!((axis.vec() - Vec2::new(0.8746, 0.4848)).length() < 1e-3, "turned as far as the hand went: {axis:?}");

    let at = screen(turned(29.0));
    r.click(at.0, at.1);
    r.click(at.0, at.1);
    let desk = r.pad.take_scene().desk.unwrap();
    assert_eq!(desk[0].axis, Dir2::X, "level again");
    assert!(desk[0].at.distance(Point2::new(-100.0, -16.0)) < 1e-9, "about its zero");
    assert_eq!(r.pad.chrome().desk, ["rule"], "still out");

    r.click(400.0, 300.0);
    r.click(400.0, 300.0);
    assert!(r.pad.chrome().desk.is_empty(), "a double tap on the body takes it away");
    assert_eq!(r.items(), 0, "and draws nothing");
}

#[test]
fn a_press_on_the_body_moves_it_and_draws_nothing() {
    let mut r = with_rule();
    r.pad.take_scene();
    r.drag((400.0, 300.0), (400.0, 262.0));
    assert!(strokes(&r).is_empty());
    let desk = r.pad.take_scene().desk.unwrap();
    assert!((desk[0].at.y - (-16.0 + 38.0 / PX)).abs() < 1e-9, "moved up with the pointer");
    assert_eq!(r.pad.chrome().prefs.desk[0].at, desk[0].at, "kept with the settings");
}

#[test]
fn a_finger_holds_the_rule_while_the_pen_draws_along_it() {
    let mut r = with_rule();
    r.pointer = Pointer::Touch;
    r.ev(ludwig_sketchbook::gesture::Phase::Down, 9, 300.0, 300.0);
    r.pointer = Pointer::Pen;
    r.drag((380.0, 368.0), (560.0, 380.0)); // under the bottom edge
    r.pointer = Pointer::Touch;
    r.ev(ludwig_sketchbook::gesture::Phase::Up, 9, 300.0, 300.0);
    let s = &strokes(&r)[0];
    assert!(s.samples.iter().all(|p| (p.at.y + 16.0).abs() < 1e-9));
    assert!(r.pad.chrome().prefs.desk[0].at.distance(Point2::new(-100.0, -16.0)) < 1e-9, "the held rule did not move");
}

#[test]
fn shift_draws_on_the_quick_rule_in_15_degree_steps() {
    let mut r = Rig::new();
    r.mods = Mods { shift: true, ..Mods::default() };
    r.drag((100.0, 100.0), (300.0, 152.0)); // 14.6° below level
    let s = &strokes(&r)[0];
    let (a, b) = (s.samples[0].at, s.samples.last().unwrap().at);
    let u = (b - a) * (1.0 / b.distance(a));
    let c15 = (15.0f64).to_radians();
    assert!((u.x - c15.cos()).abs() < 1e-9 && (u.y + c15.sin()).abs() < 1e-9, "{u:?}");
    assert!(matches!(s.guide, Guide::Ruler { .. }));
    let over = r.pad.take_scene().over.unwrap();
    assert!(over.is_empty(), "the quick rule goes with the stroke");
}

#[test]
fn the_compass_opens_then_swings_an_arc() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"compass"}"#);
    r.drag((400.0, 300.0), (400.0 + 50.0 * PX, 300.0)); // needle at the origin, 50 mm open
    assert!(strokes(&r).is_empty());
    let over = r.pad.take_scene().over.unwrap();
    assert_eq!(over.iter().map(|s| s.code).collect::<Vec<_>>(), [7], "the compass stands on the sheet");
    r.drag((400.0 + 50.0 * PX, 300.0), (400.0, 300.0 - 50.0 * PX)); // a quarter, counter-clockwise
    let s = &strokes(&r)[0];
    assert!(
        matches!(s.guide, Guide::Compass { centre, radius } if centre == Point2::default() && (radius - 50.0).abs() < 1e-9)
    );
    assert!(s.samples.iter().all(|p| (p.at.distance(Point2::ORIGIN) - 50.0).abs() < 1e-6));
    assert!(s.samples.last().unwrap().at.distance(Point2::new(0.0, 50.0)) < 1e-6);
}

#[test]
fn a_glass_rule_reads_the_drawing_at_each_zoom_and_a_template_only_regraduates() {
    let sent = |tool: &str| {
        let mut r = Rig::new();
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        r.pad.take_scene();
        let mut bodies = 0;
        for _ in 0..40 {
            r.cmd(r#"{"do":"zoom","k":1.02}"#);
            let delta = r.pad.take_scene();
            assert_eq!(delta.desk.is_some(), tool == "rule", "glass keeps its size on screen, so its pose changes");
            bodies += delta.instruments.len();
        }
        bodies
    };
    let (rule, template) = (sent("rule"), sent("template"));
    assert_eq!(rule, 40, "the rule's ticks slide as it covers more of the drawing");
    assert!(template <= 2, "{template}: the template's mm only change their steps");
}

#[test]
fn the_next_session_finds_the_desk_as_it_was_left() {
    let mut r = with_rule();
    r.drag((400.0, 300.0), (440.0, 300.0));
    let json = json::to_string(&r.pad.chrome().prefs);
    let mut next = Rig::new();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{json}}}"#));
    let chrome = next.pad.chrome();
    assert_eq!((chrome.desk.as_slice(), chrome.tool, chrome.current), (["rule"].as_slice(), "pencil", "pencil"));
    assert_eq!(chrome.prefs.desk, r.pad.chrome().prefs.desk);
}

#[test]
fn settings_kept_by_an_earlier_pad_still_read() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"prefs","prefs":{"tool":"polyline","straight":true}}"#);
    // The polyline of an earlier pad is the line among Sketch's shapes now.
    assert_eq!(r.pad.chrome().current, "line");
    let mut r = Rig::new();
    r.cmd(r#"{"do":"prefs","prefs":{"last":["hand"]}}"#);
    assert!(r.pad.chrome().groups.iter().any(|g| g.last == "pan"));
}

#[test]
fn the_knob_steps_the_protractor_through_its_sizes_about_its_centre() {
    let mut r = Rig::new();
    r.cmd(&kept("protractor", "[0,-37.5]"));
    r.cmd(r#"{"do":"pick","tool":"protractor"}"#);
    r.pad.take_scene();
    // A 150 mm protractor laid in the middle: its centre (the pivot) at sheet (0, −37.5), its knob 20 mm right of
    // the grip, 24 mm above the base.
    let screen = |p: Vec2| (400.0 + p.x * PX, 300.0 - p.y * PX);
    let centre = Vec2::new(0.0, -37.5);
    let knob = centre + Vec2::new(20.0, 24.0);
    // Alt detents onto the nearest standard size, 200 mm, and only the body is sent again.
    r.mods.alt = true;
    r.drag(screen(knob), screen(centre + (knob - centre) * 1.3));
    let delta = r.pad.take_scene();
    assert_eq!(delta.instruments.iter().map(|(c, _)| *c).collect::<Vec<_>>(), [5]);
    assert!(delta.desk.is_none(), "about its centre: the pose is unchanged");
    let kept = r.pad.chrome().prefs.desk[0];
    assert_eq!(kept.size, 4.0 / 3.0, "kept with the settings");
    assert!(json::to_string(&kept).contains(r#""size":1.33"#));

    // An ordinary drag goes freely by whole mm. The knob now sits 32 mm above the base.
    let knob = centre + Vec2::new(20.0, 32.0);
    r.mods.alt = false;
    r.down(screen(knob).0, screen(knob).1);
    let to = screen(centre + (knob - centre) * 1.1);
    r.mv(to.0, to.1);
    let over = r.pad.take_scene().over.unwrap();
    assert!(format!("{over:?}").contains("⌀220 mm"), "the size read beside the knob");
    r.up(to.0, to.1);
    r.mods = Mods::default();
    assert_eq!(r.pad.chrome().prefs.desk[0].size, 220.0 / 150.0);

    // A double tap on the knob brings back the size it begins in: nine tenths of the view, here 191 mm across.
    let knob = screen(centre + Vec2::new(20.0, 0.32 * 110.0));
    r.click(knob.0, knob.1);
    r.click(knob.0, knob.1);
    let begins = r.pad.chrome().prefs.desk[0];
    assert_eq!((begins.size, begins.own), (191.0 / 150.0, false));
    let back: ludwig_sketchbook::instrument::DeskRecord = json::from_str(&json::to_string(&begins)).unwrap();
    assert_eq!(back, begins, "kept as no choice of the person's");
    assert_eq!(r.items(), 0, "and nothing drawn");
}

#[test]
fn the_ink_edge_accounts_for_width_and_keeps_its_alignment_after_reopen() {
    use ludwig_book::model::EdgeAlignment;
    use ludwig_book::outline;
    use ludwig_sketchbook::pad::Command;

    let mut r = with_rule();
    assert_eq!(r.pad.chrome().prefs.instrument_edge, EdgeAlignment::Outer);
    for (mode, sign) in [("outer", 1.0), ("centerline", 0.0), ("inner", -1.0)] {
        r.cmd(&format!(r#"{{"do":"instrument_edge","alignment":"{mode}"}}"#));
        r.drag((380.0, 232.0), (520.0, 214.0));
        let item = r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().last().unwrap();
        let Body::Stroke(s) = &item.body else { panic!("guided stroke") };
        let nodes = outline::trace(item.medium, item.size, s);
        assert!(nodes.windows(2).any(|p| p[0].r != p[1].r), "simulated pressure changes the width");
        assert!(nodes.iter().all(|n| (n.at.y - (16.0 + sign * n.r)).abs() < 1e-10));
        let saved = r.pad.book().to_json();
        let mut next = Rig::new();
        next.pad.command(Command::Load { book: saved }).unwrap();
        let reopened = next.pad.book().sheet(next.pad.active_sheet()).unwrap().live().last().unwrap();
        assert_eq!(reopened.body, item.body);
    }
    let saved = json::to_string(&r.pad.chrome().prefs);
    let mut next = Rig::new();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{saved}}}"#));
    assert_eq!(next.pad.chrome().prefs.instrument_edge, EdgeAlignment::Inner);
}

#[test]
fn select_drags_the_centre_mark_and_a_double_tap_puts_it_back() {
    let mut r = with_rule();
    let before = r.pad.chrome().prefs.desk[0];
    // The grip is at 184 × 16 mm on the rule; the mark starts on the zero.
    let zero = (400.0 + 84.0 * PX - 184.0 * PX, 300.0 + 16.0 * PX);
    r.drag(zero, (zero.0 + 20.0 * PX, zero.1));
    assert_eq!((r.items(), r.pad.chrome().prefs.desk[0].centre), (1, None), "the pencil draws from the zero");
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(zero, (400.0, 300.0));
    let s = r.pad.chrome();
    let c = s.prefs.desk[0].centre.expect("moved");
    assert!(c.distance(Point2::new(100.0, 16.0)) < 1e-9, "{c:?}");
    assert_eq!((s.prefs.desk[0].at, s.prefs.desk[0].dir, r.items()), (before.at, before.dir, 1), "the rule stays");

    let saved = json::to_string(&s.prefs);
    let mut next = Rig::new();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{saved}}}"#));
    assert_eq!(next.pad.chrome().prefs.desk, s.prefs.desk, "kept with the settings");
    r.click(400.0, 300.0);
    r.click(400.0, 300.0);
    assert_eq!(r.pad.chrome().prefs.desk[0].centre, None, "back on the zero");
}

#[test]
fn numeric_template_scale_accepts_fractional_percentages() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"template"}"#);
    let before = r.pad.chrome().prefs.desk[0].at;
    r.cmd(r#"{"do":"instrument_size","kind":"template","percent":127.5}"#);
    let kept = r.pad.chrome().prefs.desk[0];
    assert_eq!(kept.size, 1.275);
    assert_eq!(kept.at, before);
    let cmd = json::from_str(r#"{"do":"instrument_size","kind":"template","percent":500}"#).unwrap();
    assert!(r.pad.command(cmd).is_err());
    assert_eq!(r.pad.chrome().prefs.desk[0], kept);
}

#[test]
fn the_touch_band_extends_inside_the_instrument_and_leaves_the_middle_to_move_it() {
    let mut r = with_rule();
    r.pointer = Pointer::Touch;
    let before = r.pad.chrome().prefs.desk[0].at;
    // The top edge is at y=239.5 px. Start 9 px into the acrylic.
    r.drag((340.0, 249.0), (490.0, 231.0));
    let s = strokes(&r);
    assert_eq!(s.len(), 1);
    assert!(matches!(s[0].guide, Guide::Ruler { .. }));
    assert_eq!(r.pad.chrome().prefs.desk[0].at, before);
    r.drag((340.0, 300.0), (380.0, 300.0));
    assert_ne!(r.pad.chrome().prefs.desk[0].at, before);
    assert_eq!(r.items(), 1);
}

/// The glasses laid in the middle of the view: the rig, their lenses' centres and radius in sheet units.
fn with_glasses() -> (Rig, [Point2; 2], f64) {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"run","id":"glasses"}"#);
    let g = r.pad.take_scene().desk.unwrap()[0];
    let c = [-34.0, 34.0].map(|x| g.at + g.axis.vec() * (x * g.k));
    (r, c, 23.0 * g.k)
}

fn screen(p: Point2) -> (f64, f64) {
    (400.0 + p.x * PX, 300.0 - p.y * PX)
}

#[test]
fn a_stroke_stops_where_it_meets_a_lens_and_one_begun_on_a_lens_is_void() {
    let (mut r, c, lens) = with_glasses();
    let outside = |s: &Stroke| s.samples.iter().all(|p| c.iter().all(|&c| p.at.distance(c) >= lens - 1e-9));
    // Towards a lens's centre, from well clear of its rim: the stroke ends on the lens's circle.
    let from = c[0] - Vec2::new(60.0, 0.0);
    r.drag(screen(from), screen(c[0]));
    let s = &strokes(&r)[0];
    assert!((s.samples.last().unwrap().at.distance(c[0]) - lens).abs() < 1e-9, "ends on the lens's circle");
    assert!(outside(s), "nothing inside a lens");
    // In one move across the lens and on: stopped where it enters.
    r.down(screen(from).0, screen(from).1);
    let past = screen(c[0] + Vec2::new(30.0, 0.0));
    r.mv(past.0, past.1);
    r.up(past.0, past.1);
    let s = &strokes(&r)[1];
    assert!(s.samples.last().unwrap().at.distance(c[0] - Vec2::new(lens, 0.0)) < 1e-9, "where it enters");
    assert!(outside(s));
    // A finger holds the glasses by one lens while the pen presses on the other: nothing is drawn, nothing moves.
    let hold = screen(c[1]);
    let laid = r.pad.chrome().prefs.desk[0].at;
    r.pointer = Pointer::Touch;
    r.ev(ludwig_sketchbook::gesture::Phase::Down, 9, hold.0, hold.1);
    r.pointer = Pointer::Pen;
    r.drag(screen(c[0] + Vec2::new(5.0, 5.0)), screen(c[0] - Vec2::new(60.0, 5.0)));
    r.pointer = Pointer::Touch;
    r.ev(ludwig_sketchbook::gesture::Phase::Up, 9, hold.0, hold.1);
    r.settle();
    assert_eq!(strokes(&r).len(), 2, "begun on a lens: void");
    assert_eq!(r.pad.chrome().prefs.desk[0].at, laid);
    // Held to a lens's own rim, the stroke runs inside it.
    r.pointer = Pointer::Mouse;
    r.drag(screen(c[1] + Vec2::new(lens - 1.0, 0.0)), screen(c[1] + Vec2::new(0.0, lens - 1.0)));
    let s = &strokes(&r)[2];
    assert!(s.samples.len() > 5 && s.samples.iter().all(|p| (p.at.distance(c[1]) - lens).abs() < 1e-9));
}

/// Where the rule's zero shows, its centre mark on it: 100 mm left of the middle and 16 mm below it.
const ZERO: (f64, f64) = (400.0 - 100.0 * PX, 300.0 + 16.0 * PX);

/// A finger that presses the mark with the pencil in hand and holds still until the two keys are out.
fn asked() -> Rig {
    let mut r = with_rule();
    r.pointer = Pointer::Touch;
    let fx = r.down(ZERO.0, ZERO.1);
    assert!(fx.tick && r.pad.chrome().ask.is_none(), "it waits, and wants to be told the time");
    r.mv(ZERO.0 + 2.0, ZERO.1 + 1.0);
    r.wait(600.0);
    let both = r.pad.chrome().ask.is_some_and(|a| a.draw.is_some() && a.centre.is_some());
    assert_eq!((both, r.items()), (true, 0), "two keys and no ink");
    r
}

/// Where a key of the two is, screen px.
fn key(r: &Rig, id: &str) -> (f64, f64) {
    let ask = r.pad.chrome().ask.expect("the keys are out");
    let at = if id == "draw" { ask.draw } else { ask.centre }.expect("a key");
    (at[0], at[1])
}

/// The owner, testing (2026-12-27): the mark is hard to move, as the press draws.
#[test]
fn a_press_held_on_the_centre_mark_asks_whether_to_draw_or_to_move_it() {
    let centre = |r: &Rig| r.pad.chrome().prefs.desk[0].centre;
    // Slid over the key and on: the mark goes along from where the finger left the key.
    let mut r = asked();
    let k = key(&r, "centre");
    r.mv(k.0, k.1);
    assert!(r.pad.chrome().ask.unwrap().lit == Some("centre") && centre(&r).is_none(), "lit, and nothing moves yet");
    r.mv(k.0 + 60.0, k.1);
    r.mv(k.0 + 60.0 + 10.0 * PX, k.1);
    r.up(k.0 + 60.0 + 10.0 * PX, k.1);
    let c = centre(&r).expect("moved");
    assert!(c.distance(Point2::new(10.0, 0.0)) < 1e-9, "{c:?}");
    assert_eq!((r.pad.chrome().ask, r.items()), (None, 0));

    // Lifted, then tapped: the next press moves it, wherever that is.
    let mut r = asked();
    r.up(ZERO.0, ZERO.1);
    let k = key(&r, "centre");
    r.click(k.0, k.1);
    assert_eq!(r.pad.chrome().ask.unwrap().draw, None, "the one chosen stays lit until it is used");
    r.drag((600.0, 100.0), (600.0 + 20.0 * PX, 100.0));
    assert!(centre(&r).expect("moved").distance(Point2::new(20.0, 0.0)) < 1e-9);
    r.drag((600.0, 100.0), (700.0, 100.0));
    assert_eq!((r.pad.chrome().ask, r.items()), (None, 1), "once: then the pencil draws again");
}

#[test]
fn a_press_on_the_centre_mark_that_moves_or_lifts_draws_from_where_it_went_down() {
    let mut r = with_rule();
    r.pointer = Pointer::Touch;
    r.drag(ZERO, (ZERO.0 + 80.0, ZERO.1));
    let s = strokes(&r);
    assert_eq!(s.len(), 1);
    assert!(s[0].samples[0].at.distance(Point2::new(-100.0, -16.0)) < 1e-9, "from the zero: {:?}", s[0].samples[0]);

    // "Draw", chosen on the key: the next press on the mark draws at once, however long it holds.
    let mut r = asked();
    let k = key(&r, "draw");
    r.mv(k.0, k.1);
    r.up(k.0, k.1);
    r.down(ZERO.0, ZERO.1);
    r.wait(600.0);
    r.mv(ZERO.0 + 80.0, ZERO.1);
    r.up(ZERO.0 + 80.0, ZERO.1);
    assert_eq!((r.pad.chrome().ask, r.items()), (None, 1));

    // Escape, and a press beside the keys, put them away; that press draws.
    let mut r = asked();
    r.up(ZERO.0, ZERO.1);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().ask, r.pad.chrome().desk.len()), (None, 1), "the keys, not the rule");
    let mut r = asked();
    r.up(ZERO.0, ZERO.1);
    r.drag((600.0, 100.0), (700.0, 100.0));
    assert_eq!((r.pad.chrome().ask, r.items()), (None, 1));
}

#[test]
fn the_rule_takes_the_chosen_step_and_shift_reverses_it() {
    let turn = |steps: bool, shift: bool| {
        let mut r = with_rule();
        r.cmd(&format!(r#"{{"do":"assist","step":45,"instruments":{steps}}}"#));
        r.mods.shift = shift;
        let pivot = Vec2::new(-100.0, -16.0);
        let grip = |degrees: f64| {
            let (s, c) = degrees.to_radians().sin_cos();
            let p = pivot + Vec2::new(184.0 * c - 16.0 * s, 184.0 * s + 16.0 * c);
            (400.0 + p.x * PX, 300.0 - p.y * PX)
        };
        r.drag(grip(0.0), grip(29.0));
        r.pad.take_scene().desk.unwrap()[0].axis
    };
    for (enabled, shift) in [(true, false), (false, true), (true, true), (false, false)] {
        let angle: f64 = if enabled != shift { 45.0 } else { 29.0 };
        let (s, c) = angle.to_radians().sin_cos();
        assert!((turn(enabled, shift).vec() - Vec2::new(c, s)).length() < 1e-9);
    }
}
