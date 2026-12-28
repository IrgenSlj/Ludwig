//! Hatches read in (D2h): each filled area with its holes, its pattern where the file has it, a solid one in its colour.

use crate::common::p;
use crate::dxf_blocks::{block, drawn};
use crate::dxf_read::{counted, file, in_unit, mm};
use ludwig_book::dxf::read::{Drawing, read};
use ludwig_book::hatch::{self, Mark, Pattern};
use ludwig_book::model::{Body, Fill, Hatch, Size};
use ludwig_book::pen::{Colour, Opacity};
use ludwig_book::{Point2, Vec2};
use std::f64::consts::PI;

fn hatches(d: &Drawing) -> Vec<&Hatch> {
    d.items.iter().filter_map(|i| if let Body::Hatch(h) = &i.body { Some(h) } else { None }).collect()
}

/// A square outline as a polyline, its corners from `(x, y)`.
fn square(x: f64, y: f64, w: f64) -> String {
    let (r, t) = (x + w, y + w);
    format!("92 3 72 0 73 1 93 4 10 {x} 20 {y} 10 {r} 20 {y} 10 {r} 20 {t} 10 {x} 20 {t} 97 0")
}

/// A solid hatch of these outlines.
fn solid(style: u8, outlines: &[String]) -> String {
    format!(
        "0 HATCH 10 0 20 0 30 0 2 SOLID 70 1 71 0 91 {} {} 75 {style} 76 1 98 0",
        outlines.len(),
        outlines.join(" ")
    )
}

fn of_edges(edges: &[&str]) -> String {
    solid(0, &[format!("92 1 93 {} {} 97 0", edges.len(), edges.join(" "))])
}

/// Its areas, and how many holes each has.
fn areas(d: &Drawing) -> Vec<(f64, usize)> {
    hatches(d).iter().map(|h| ((hatch::area(h) * 1e6).round() / 1e6, h.holes.len())).collect()
}

/// An island in a hole in an area, and another area beside it, listed in no order.
#[test]
fn outlines_are_areas_and_holes_as_the_file_counts_its_islands() {
    let all = [square(20.0, 20.0, 10.0), square(200.0, 0.0, 5.0), square(0.0, 0.0, 100.0), square(10.0, 10.0, 50.0)];
    let lone = (25.0, 0);
    for (style, want) in
        [(0, vec![(100.0, 0), lone, (7500.0, 1)]), (1, vec![lone, (7500.0, 1)]), (2, vec![lone, (10_000.0, 0)])]
    {
        let read = mm(&solid(style, &all));
        assert_eq!(areas(&read), want, "{style}");
        assert!(counted(&read.unread).is_empty() && counted(&read.changed).is_empty());
        assert!(hatches(&read).iter().all(|h| h.fill == Fill::Pattern(Pattern::Solid) && h.spans.is_empty()));
    }
    // One that only laps over another is no hole of it.
    let lap = mm(&solid(0, &[square(0.0, 0.0, 100.0), square(90.0, 90.0, 50.0)]));
    assert_eq!(areas(&lap), [(1e4, 0), (2500.0, 0)]);
    // A round hole that its two corners alone do not show to lie in the area.
    let round = "92 2 72 1 73 1 93 2 10 40 20 70 42 1 10 60 20 70 42 1 97 0".to_owned();
    let small = "92 2 72 1 73 1 93 2 10 48 20 78 42 1 10 50 20 78 42 1 97 0".to_owned();
    let read = mm(&solid(0, &[round.clone(), square(0.0, 0.0, 100.0)]));
    assert_eq!(areas(&read), [((1e10 - PI * 1e8).round() / 1e6, 1)]);
    let read = mm(&solid(0, &[small, round]));
    assert_eq!(areas(&read), [((PI * 99.0) * 1e6).round() / 1e6].map(|a| (a, 1)));
}

/// Half a disc by its edges: in turn, out of order, turned round, and with its ends a little off one another.
#[test]
fn edges_make_an_outline_in_any_order() {
    let up = "72 2 10 50 20 0 40 50 50 0 51 180 73 1";
    // Clockwise, its angles count the other way: this one runs over the top, and the next one below.
    let over = "72 2 10 50 20 0 40 50 50 180 51 360 73 0";
    let under = "72 2 10 50 20 0 40 50 50 0 51 180 73 0";
    let (left, right) = ("72 1 10 0 20 0 11 30 21 0", "72 1 10 30 20 0 11 100 21 0");
    let turned = "72 1 10 100 20 0 11 30 21 0";
    let near = "72 1 10 30 20 0 11 100.4 21 0";
    let half = ((PI * 1250.0) * 1e6).round() / 1e6;
    for edges in [
        [left, right, up],
        [up, right, left],
        [up, turned, left],
        [over, left, right],
        [turned, over, left],
        [left, right, over],
        [under, left, right],
    ] {
        let read = mm(&of_edges(&edges));
        assert_eq!(areas(&read), [(half, 0)], "{edges:?}");
        let h = hatches(&read)[0];
        let side = if edges.contains(&under) { -1.0 } else { 1.0 };
        assert!(
            h.boundary.len() == 3 && hatch::contains(h, p(50.0, 49.0 * side)) && !hatch::contains(h, p(50.0, -side))
        );
    }
    let read = mm(&of_edges(&[left, near, up]));
    assert_eq!((hatches(&read)[0].boundary.len(), areas(&read)), (4, vec![(half, 0)]));
    // The last end a little off the first, with another outline to come.
    let beside = ["72 1 10 0 20 200 11 9 21 200", "72 1 10 9 20 200 11 0 21 209", "72 1 10 0 20 209 11 0 21 200"];
    let read = mm(&of_edges(&[&[right, up, "72 1 10 0 20 0 11 29.6 21 0"], &beside[..]].concat()));
    assert_eq!(areas(&read), [(half, 0), (40.5, 0)]);
    // Two outlines in one, their edges mixed; an edge of no length says nothing.
    let mixed = [
        left,
        "72 1 10 0 20 200 11 9 21 200",
        up,
        "72 1 10 9 20 200 11 0 21 209",
        right,
        "72 1 10 0 20 209 11 0 21 200",
    ];
    assert_eq!(areas(&mm(&of_edges(&mixed))), [(half, 0), (40.5, 0)]);
    assert_eq!(areas(&mm(&of_edges(&[left, "72 1 10 30 20 0 11 30 21 0", right, up]))), [(half, 0)]);
    for open in [vec![left, right], vec![left, "72 1 10 32 20 0 11 100 21 0", up]] {
        assert_eq!(counted(&mm(&of_edges(&open)).unread), [("HATCH whose outline does not close", 1)]);
    }
}

#[test]
fn round_and_free_edges_are_followed() {
    let near = |d: &Drawing, want: f64| {
        let got = hatch::area(hatches(d)[0]);
        assert!((got - want).abs() < want * 2e-4, "{got}, not {want}");
    };
    for way in [0, 1] {
        let read = mm(&of_edges(&[&format!("72 2 10 5 20 5 40 10 50 0 51 360 73 {way}")]));
        assert_eq!(areas(&read), [((PI * 1e8).round() / 1e6, 0)]);
        assert!(counted(&read.changed).is_empty());
        near(&mm(&of_edges(&[&format!("72 3 10 5 20 5 11 0 21 100 40 0.5 50 0 51 360 73 {way}")])), PI * 5000.0);
    }
    // Up to 45 degrees as seen from the centre, which is not where the ellipse's parameter is 45 degrees.
    let part = |way: u8, side: f64| {
        let end = 100.0 * 0.5 / 1.25_f64.sqrt();
        let b = format!("72 1 10 {end} 20 {} 11 0 21 0", side * end);
        mm(&of_edges(&[
            "72 1 10 0 20 0 11 100 21 0",
            &format!("72 3 10 0 20 0 11 100 21 0 40 0.5 50 0 51 45 73 {way}"),
            &b,
        ]))
    };
    for (way, side) in [(1, 1.0), (0, -1.0)] {
        near(&part(way, side), 0.5 * 100.0 * 50.0 * 2.0_f64.atan());
        assert!(hatch::contains(hatches(&part(way, side))[0], p(80.0, 20.0 * side)));
    }
    let arch = "72 4 94 3 73 0 74 0 95 8 96 4 40 0 40 0 40 0 40 0 40 1 40 1 40 1 40 1 10 0 20 0 10 0 20 90 10 90 20 90 10 90 20 0 97 0";
    let read = mm(&of_edges(&[arch, "72 1 10 90 20 0 11 0 21 0"]));
    near(&read, 0.6 * 90.0 * 90.0);
    let back = mm(&of_edges(&["72 1 10 0 20 0 11 90 21 0", arch]));
    near(&back, 0.6 * 90.0 * 90.0);
    assert!(hatch::contains(hatches(&back)[0], p(45.0, 60.0)) && !hatch::contains(hatches(&back)[0], p(45.0, 70.0)));
    assert!(counted(&read.changed).is_empty(), "a cubic is one");
    let weights =
        arch.replace("73 0", "73 1").replace("10 0 20 90", "10 0 20 90 42 2").replace("20 0 97", "20 0 42 1 97");
    let weights = weights.replacen("10 0 20 0", "10 0 20 0 42 1", 1).replace("10 90 20 90", "10 90 20 90 42 2");
    let read = mm(&of_edges(&[&weights, "72 1 10 90 20 0 11 0 21 0"]));
    assert_eq!(counted(&read.changed), [("HATCH drawn as arcs that lie within 0.01 mm of it", 1)]);
}

/// In a copy that is stretched and turned over, and in a plane that faces over.
#[test]
fn a_copy_s_hatch_lies_where_the_copy_does() {
    let half = of_edges(&["72 1 10 0 20 0 11 100 21 0", "72 2 10 50 20 0 40 50 50 0 51 180 73 1"]);
    for (scale, times) in [("41 2 42 -2", 4.0), ("41 -1 42 3", 3.0)] {
        let read = drawn(&block("b", "10 0 20 0", &half), &format!("0 INSERT 2 b 10 7 20 9 {scale}"));
        let h = hatches(&read)[0];
        let [sx, sy] = [1, 3].map(|n| scale.split(' ').nth(n).unwrap().parse::<f64>().unwrap());
        assert!((hatch::area(h) - PI * 1250.0 * times).abs() < 1.0);
        assert!(
            hatch::contains(h, p(7.0 + 50.0 * sx, 9.0 + 40.0 * sy))
                && !hatch::contains(h, p(7.0 + 50.0 * sx, 9.0 - sy))
        );
    }
    let under = mm(&format!("{half} 210 0 220 0 230 -1"));
    assert!(hatch::contains(hatches(&under)[0], p(-50.0, 40.0)));
}

/// Dashed lines at 30 degrees through (3, 4), and dots, each with its step, as a file writes them.
const LINES: &str =
    "77 0 78 2 53 30 43 3 44 4 45 -2 46 9 79 2 49 6 49 -3 53 90 43 1 44 0.5 45 -8 46 2.5 79 2 49 0 49 -5";

fn patterned(lines: &str) -> String {
    format!("0 HATCH 10 0 20 0 2 BRICK 70 0 91 1 {} 75 1 76 1 52 30 41 2 {lines} 98 0", square(0.0, 0.0, 60.0))
}

fn marks(h: &Hatch) -> Vec<[Point2; 2]> {
    let ends = |m| match m {
        Mark::Dash(a, b) => [a, b],
        Mark::Dot(at) => [at, at],
    };
    hatch::marks(h, Size::MEDIUM).into_iter().map(ends).collect()
}

#[test]
fn a_pattern_has_its_lines_where_the_file_has_them() {
    let read = mm(&patterned(LINES));
    let h = hatches(&read)[0];
    let all = marks(h);
    assert!(matches!(&h.fill, Fill::Section(s) if s.material == "BRICK"));
    let has = |a: Point2, b: Point2| all.iter().any(|m| m[0].distance(a) < 1e-9 && m[1].distance(b) < 1e-9);
    let along = Vec2::new(0.75_f64.sqrt(), 0.5);
    // The first dash starts at the base; the next line's is one step on, the next dash nine along.
    for start in [p(3.0, 4.0), p(1.0, 13.0), p(3.0, 4.0) + along * 9.0] {
        assert!(has(start, start + along * 6.0), "{start:?}");
    }
    assert!(has(p(1.0, 5.5), p(1.0, 5.5)) && has(p(9.0, 3.0), p(9.0, 3.0)) && !has(p(9.0, 5.5), p(9.0, 5.5)));

    // A copy has the same marks, moved, turned, scaled, turned over or stretched with it.
    for (sx, sy, angle) in [(2.0, 2.0, 30.0_f64), (-1.0, 1.0, 0.0), (1.0, -3.0, 200.0), (2.0, 0.5, 45.0)] {
        let read = drawn(
            &block("b", "10 0 20 0", &patterned(LINES)),
            &format!("0 INSERT 2 b 10 70 20 -5 41 {sx} 42 {sy} 50 {angle}"),
        );
        let copy = marks(hatches(&read)[0]);
        let (s, c) = angle.to_radians().sin_cos();
        let to = |q: Point2| p(70.0 + q.x * sx * c - q.y * sy * s, -5.0 + q.x * sx * s + q.y * sy * c);
        assert_eq!(copy.len(), all.len(), "{sx} {sy} {angle}");
        for m in &all {
            let (a, b) = (to(m[0]), to(m[1]));
            let same = |n: &[Point2; 2]| {
                n[0].distance(a) + n[1].distance(b) < 1e-6 || n[0].distance(b) + n[1].distance(a) < 1e-6
            };
            assert!(copy.iter().any(same), "{sx} {sy} {angle}: {a:?} {b:?}");
        }
    }
    // In metres, a thousand times as large.
    let read = in_unit(6, &patterned(LINES));
    let far = marks(hatches(&read)[0]);
    assert!(far.len() == all.len() && far[0][0].distance(p(all[0][0].x * 1e3, all[0][0].y * 1e3)) < 1e-6);
}

/// A thing keeps its colour, its own or its layer's or its copy's, and a solid area what it lets through. Black over what was
/// a light floor would hide the plan.
#[test]
fn a_solid_area_keeps_its_colour() {
    let tables = "0 LAYER 2 floor 70 0 62 31 6 Continuous 0 LAYER 2 tan 70 0 62 7 420 16369531";
    let area = |more: &str| format!("{} {more}", solid(0, &[square(0.0, 0.0, 9.0)]));
    let entities = [
        area("8 floor"),
        area("8 tan"),
        area("8 tan 62 256"),
        area("8 tan 62 1"),
        area("62 5 420 660510"),
        area("62 7"),
        area("62 250 440 33554559"),
        area("62 9 440 33554432"),
        area("62 0 440 16777216"),
        format!("{} 62 1", patterned(LINES)),
        "0 LINE 10 0 20 0 11 9 21 0 62 1".to_owned(),
    ];
    let all = read(&file("9 $INSUNITS 70 4", tables, &entities.join(" ")), None).unwrap();
    let got: Vec<_> = all.items.iter().map(|i| (i.colour.map(|c| c.0), i.opacity)).collect();
    let (full, half) = (Opacity::FULL, Opacity::new(127.0 / 255.0).unwrap());
    let own = [Some(0xff_bf7f), Some(0xf9_c77b), Some(0xf9_c77b), Some(0xff_0000), Some(0x0a_141e), None];
    let mut want: Vec<_> = own.map(|c| (c, full)).into();
    want.extend([
        (Some(0x33_3333), half),
        (Some(0xc0_c0c0), Opacity::new(0.1).unwrap()),
        (None, full),
        (Some(0xff_0000), full),
        (Some(0xff_0000), full),
    ]);
    assert_eq!(got, want);
    let copy = drawn(&block("b", "10 0 20 0", &area("62 0")), "0 INSERT 2 b 10 0 20 0 62 4");
    assert_eq!(copy.items[0].colour, Some(Colour(0x00_ffff)));
    // A copy on a layer that is off still shows what lies on others, in that layer's colour where they ask for it.
    let tables = "0 LAYER 2 off 70 0 62 -5 0 LAYER 2 on 70 0 62 7";
    let blocks = block("b", "10 0 20 0", &area("8 on 62 0"));
    let text = file("9 $INSUNITS 70 4", tables, "0 INSERT 2 b 8 off 10 0 20 0");
    let entities = "0\r\nSECTION\r\n2\r\nENTITIES\r\n";
    let blocks: String = blocks.split_whitespace().map(|w| w.replace('_', " ") + "\r\n").collect();
    let text = text.replace(entities, &format!("0\r\nSECTION\r\n2\r\nBLOCKS\r\n{blocks}0\r\nENDSEC\r\n{entities}"));
    assert_eq!(read(&text, None).unwrap().items[0].colour, Some(Colour(0x00_00ff)));
}

/// Pure ones, a hue of each sixth of the circle, a dark pale one and the greys. Programs' own tables differ from the
/// rule by a step here and there, and more in the greys and the darkest pale ones.
#[test]
fn a_colour_s_number_is_a_place_on_the_wheel() {
    for (n, rgb) in [
        (1, 0xff_0000),
        (2, 0xff_ff00),
        (3, 0x00_ff00),
        (4, 0x00_ffff),
        (5, 0x00_00ff),
        (6, 0xff_00ff),
        (8, 0x80_8080),
        (10, 0xff_0000),
        (20, 0xff_3f00),
        (62, 0x7b_a500),
        (103, 0x52_a566),
        (142, 0x00_7ba5),
        (170, 0x00_00ff),
        (195, 0x5f_3f7f),
        (240, 0xff_003f),
        (249, 0x26_1317),
        (252, 0x84_8484),
        (255, 0xff_ffff),
    ] {
        let read = mm(&format!("{} 62 {n}", solid(0, &[square(0.0, 0.0, 9.0)])));
        assert_eq!(read.items[0].colour.map(|c| format!("{:06x}", c.0)), Some(format!("{rgb:06x}")), "{n}");
    }
}

#[test]
fn what_cannot_be_filled_says_why() {
    let good = solid(0, &[square(0.0, 0.0, 9.0)]);
    let fine = LINES.replace("45 -2 46 9", "45 0 46 0.0001");
    for (entity, why) in [
        (good.replace("91 1", "91 2"), "HATCH with a value missing"),
        (good.replace("91 1", "91 -1"), "HATCH with a value missing"),
        (good.replace("91 1", "91 0"), "HATCH with a value missing"),
        (good.replace("91 1", "91 10001"), "HATCH with too many outlines"),
        (good.replace("93 4", "93 9"), "HATCH with a value missing"),
        (of_edges(&["72 7 10 0 20 0"]), "HATCH with a value missing"),
        (patterned(""), "HATCH with a value missing"),
        (patterned("78 0"), "HATCH with a value missing"),
        (patterned(&fine), "HATCH too small or too fine to draw"),
        (
            solid(0, &["92 2 72 0 73 1 93 3 10 0 20 0 10 5 20 0 10 9 20 0".into()]),
            "HATCH too small or too fine to draw",
        ),
        (format!("{good} 210 1 220 0 230 0"), "HATCH that does not lie flat"),
    ] {
        assert_eq!(counted(&mm(&entity).unread), [(why, 1)], "{entity}");
    }
    let read = mm(&format!("{good} 450 1 452 0"));
    assert_eq!(counted(&read.changed), [("HATCH that runs from one colour to another, filled in one", 1)]);
}
