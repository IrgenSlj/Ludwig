//! STEP files read: what was written comes back the same, and a text that is damaged is refused, never more than that.

use crate::cones::{above, cone};
use crate::rig::{circle, cuboid, frame, inside_out, moved, prism, rect, round_prism, with};
use crate::round_booleans::{free, how, place};
use crate::turns::{about_y, half, outline};
use ludwig_kernel::{Body, Exported, Imported, Join, Refusal, Unread, join, read_step, step};
use ludwig_math::area::Span;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

const WHEN: &str = "2026-12-31T12:00:00";

fn written(body: &Body) -> String {
    let part = Exported { name: "Part", body, faces: &[], places: &[Transform::IDENTITY] };
    step("House", WHEN, &[part]).unwrap()
}

/// The one part of a file with a body, which holds what that body holds, by the same corners; and written again it is the same file
/// but for the last digits.
fn back(body: &Body) -> Imported {
    let text = written(body);
    let mut all = read_step(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(all.len(), 1);
    let read = all.remove(0);
    assert_eq!((read.body.counts(), read.body.genus()), (body.counts(), body.genus()));
    assert_eq!((read.name.as_str(), read.places.as_slice()), ("Part", [Transform::IDENTITY].as_slice()));
    let corners = |b: &Body| -> Vec<Point3> { (0..b.counts().vertices).map(|v| b.vertex(v).unwrap().at).collect() };
    let mut mine = corners(body);
    for p in corners(&read.body) {
        let i = mine.iter().position(|q| *q == p).expect("a corner, to the bit");
        mine.swap_remove(i);
    }
    let (m, n) = (body.measures(), read.body.measures());
    let size = corners(body).iter().fold(1.0, |most: f64, p| most.max(p.to_vec().length()));
    // A place a million units off has fewer digits left for its shape.
    let off = 1e-15 * size;
    assert!((m.area - n.area).abs() <= (1e-11 + off) * m.area.max(1.0) * 10.0, "{} for {}", n.area, m.area);
    // Along a fitted edge its two faces stand some 1e-7 mm apart, so a volume hangs by so much on the corner that it is summed from: the
    // first, which is another one here.
    let open = if text.contains("B_SPLINE") { 1e-9 * m.area } else { 0.0 };
    let within = 1e-11 * m.volume + 1e2 * off * m.area + open;
    assert!((m.volume - n.volume).abs() <= within, "{} for {}", n.volume, m.volume);
    let kinds = |text: &str| -> Vec<String> {
        let mut all: Vec<String> =
            text.lines().filter_map(|l| Some(l.split_once('=')?.1.split('(').next()?.to_owned())).collect();
        ludwig_math::sorted::sort_by(&mut all, Ord::cmp);
        all
    };
    assert_eq!(kinds(&written(&read.body)), kinds(&text));
    read
}

#[test]
fn flat_bodies_with_openings_and_cavities_come_back() {
    let hollow = with(
        prism(&rect(0.0, 0.0, 9.0, 9.0), &[], 0.0, 9.0),
        inside_out(moved(cuboid(), &Transform::translation(Vec3::new(2.0, 2.0, 2.0)))),
    );
    let two = with(cuboid(), moved(cuboid(), &Transform::translation(Vec3::new(20.0, 0.0, 0.0))));
    for draft in [cuboid(), frame(200.0, 1000.0), hollow, two] {
        back(&Body::new(draft).unwrap());
    }
}

#[test]
fn balls_and_lenses_come_back() {
    let arc = |middle: f64| {
        let end = 40.0;
        about_y(&[vec![((0.0, -end), crate::rig::arc(middle, 0.0, true)), ((0.0, end), Span::Line)]], None)
    };
    // The arc's middle on the axis, beyond it, and before it: a ball, a lens, and a ring that goes through its axis.
    for middle in [0.0, -30.0, 25.0] {
        let body = arc(middle).unwrap().body;
        back(&body);
        back(&body.placed(&Transform::rotation(Point3::ORIGIN, Dir3::X, 33.0)).unwrap());
    }
}

/// A cone with a bar leaned through it, its edges curves that no closed form holds.
fn flue(how: Join) -> Body {
    let lean =
        Transform::rotation(Point3::ORIGIN, Dir3::X, 25.0).then(&Transform::translation(Vec3::new(9.0, 12.0, 0.0)));
    let bar = Body::new(moved(round_prism(&circle(0.0, 0.0, 6.0), &[], -90.0, 180.0), &lean)).unwrap();
    join(&cone(40.0, 0.0, 50.0), &bar, how).unwrap().body
}

#[test]
fn fitted_edges_come_back() {
    let steep =
        [Join::Common, Join::Cut].map(|how| join(&cone(40.0, 0.0, 40.0), &above(20.0, 70.0, 25.0), how).unwrap().body);
    let flues = [Join::Union, Join::Cut, Join::Common].map(flue);
    for body in steep.iter().chain(&flues) {
        assert!(written(body).contains("B_SPLINE_CURVE_WITH_KNOTS"));
        back(body);
        back(&body.placed(&Transform::rotation(Point3::ORIGIN, Dir3::X, 33.0)).unwrap());
    }
}

#[test]
fn a_curve_that_does_not_fit_its_knots_is_named() {
    let text = written(&flue(Join::Common));
    let line = text.lines().find(|l| l.contains("B_SPLINE")).unwrap();
    let id = line.split('=').next().unwrap();
    for (a, b) in [("('',3,", "('',2,"), (",(4,", ",(3,"), (",(0.", ",(1."), ("('',3,", "('',99,")] {
        let wrong = read_step(&text.replacen(line, &line.replacen(a, b, 1), 1)).unwrap_err().to_string();
        assert!(wrong.starts_with(&format!("{id} should be or have ")), "{a} to {b}: {wrong}");
    }
}

#[test]
fn parts_come_back_with_their_names_and_places() {
    let (one, two) =
        (Body::new(cuboid()).unwrap(), Body::new(prism(&rect(0.0, 0.0, 10.0, 20.0), &[], 0.0, 30.0)).unwrap());
    let name = "it's 5\\6 \u{e9}\n\u{1fab5}";
    let faces: Vec<String> = (0..6).map(|i| format!("side {i} \u{6728}")).collect();
    let lean =
        Transform::rotation(Point3::ORIGIN, Dir3::X, 30.0).then(&Transform::translation(Vec3::new(5.0, 6.0, 7.0)));
    let at = [Transform::IDENTITY, lean, Transform::translation(Vec3::new(0.0, -90.0, 0.0))];
    let mirror = Transform::mirror(Point3::ORIGIN, Dir3::X);
    let parts = [
        Exported { name, body: &one, faces: &faces, places: &at },
        Exported { name: "Post", body: &two, faces: &[], places: &[at[2], mirror] },
    ];
    let read = read_step(&step("", WHEN, &parts).unwrap()).unwrap();
    // What stands mirrored is a part of its own.
    let told: Vec<(&str, usize)> = read.iter().map(|p| (p.name.as_str(), p.places.len())).collect();
    assert_eq!(told, [(name, 3), ("Post", 1), ("Post", 1)]);
    assert_eq!(read[0].faces, faces);
    for (t, u) in read[0].places.iter().zip(&at) {
        for p in [Point3::ORIGIN, Point3::new(100.0, -50.0, 30.0)] {
            assert!(t.apply_point(p).distance(u.apply_point(p)) < 1e-12);
        }
    }
    let mirrored = two.placed(&mirror).unwrap().measures().centroid;
    assert_eq!(read[2].body.measures().centroid, mirrored);
    assert_eq!(read_step(&step("Empty", WHEN, &[]).unwrap()).unwrap(), []);
}

#[test]
fn what_is_not_known_is_named_by_its_number() {
    let text = written(&Body::new(cuboid()).unwrap());
    let with = |a: &str, b: &str| {
        assert!(text.contains(a), "{a}");
        read_step(&text.replacen(a, b, 1)).unwrap_err().to_string()
    };
    let number = |kind: &str| text.lines().find(|l| l.contains(kind)).unwrap().split('=').next().unwrap().to_owned();
    assert_eq!(
        with("PLANE('',", "OFFSET_SURFACE('',"),
        format!("{} is of the kind OFFSET_SURFACE, which is not read yet", number("PLANE('"))
    );
    assert!(with(".MILLI.", ".PICO.").contains("LENGTH_UNIT NAMED_UNIT SI_UNIT, which is not read yet"));
    assert!(with("EDGE_CURVE('',", "EDGE_CURVE('',#99999,").contains("#99999 should be or have a line of the file"));
    assert_eq!(with("DATA;\n", "DATA;\n#1=;\n"), "line 8 of the text is not as a STEP file has it");
    assert_eq!(with("#2=", "#1="), "#1 is there twice");
    // One corner moved: the check names what no longer fits.
    let vertex = text.lines().find(|l| l.contains("VERTEX_POINT")).unwrap();
    let id = vertex.split(['#', ')']).nth(2).unwrap();
    let corner = text.lines().find(|l| l.starts_with(&format!("#{id}="))).unwrap();
    let moved = format!("#{id}=CARTESIAN_POINT('',(0.5,0.,0.));");
    let wrong = read_step(&text.replacen(corner, &moved, 1)).unwrap_err();
    assert!(matches!(wrong, Unread::Unsound { .. }), "{wrong}");
}

#[test]
fn remarks_and_line_ends_change_nothing() {
    let text = written(&Body::new(cuboid()).unwrap());
    let loose = text.replace(",#", " , /* a 'remark' ; */ #").replace(";\n", ";\r\n\r\n");
    assert_eq!(read_step(&loose).unwrap(), read_step(&text).unwrap());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn any_turned_body_comes_back(r in outline(), angle in 0.1..6.2f64, whole in any::<bool>(), at in place()) {
        let body = about_y(&[r], (!whole).then_some(angle)).unwrap().body;
        back(&body);
        back(&body.placed(&at).unwrap());
    }

    #[test]
    fn any_two_bodies_joined_come_back(a in free(), b in free(), how in how(), at in place()) {
        let made = match join(&Body::new(a.draft()).unwrap(), &Body::new(b.draft()).unwrap(), how) {
            Ok(made) => made.body,
            Err(Refusal::Nothing) => return Ok(()),
            Err(_) => return Err(TestCaseError::reject("not joined")),
        };
        back(&made);
        back(&made.placed(&at).unwrap());
    }

    #[test]
    fn a_ball_or_a_cone_cut_comes_back(
        round in any::<bool>(), high in 0.1..0.9f64, lean in 0.0..40.0f64, about in 0.0..360.0f64, how in how(), at in place(),
    ) {
        let body = if round { about_y(&[half(40.0, 0.0)], None).unwrap().body } else { cone(40.0, 0.0, 40.0) };
        let Ok(made) = join(&body, &above(high * 40.0, lean, about), how) else { return Err(TestCaseError::reject("not joined")) };
        back(&made.body);
        back(&made.body.placed(&at).unwrap());
    }

    /// Signs changed, taken out or put in anywhere: it is read or refused.
    #[test]
    fn a_damaged_file_does_no_harm(
        turned in any::<bool>(),
        harm in prop::collection::vec((0.0..1.0f64, 0..3u8, "[#(),.;'*$0-9A-Z\\\\ ]"), 1..4),
    ) {
        let body = if turned { about_y(&[half(40.0, 0.0)], None).unwrap().body } else { Body::new(cuboid()).unwrap() };
        let mut text = written(&body).into_bytes();
        for (at, how, sign) in harm {
            let (at, sign) = ((at * text.len() as f64) as usize, sign.as_bytes()[0]);
            match how {
                0 => text[at] = sign,
                1 => _ = text.remove(at),
                _ => text.insert(at, sign),
            }
        }
        _ = read_step(std::str::from_utf8(&text).unwrap());
    }

    /// The same done to the lines of its curves alone.
    #[test]
    fn a_damaged_curve_does_no_harm(line in 0.0..1.0f64, at in 0.0..1.0f64, how in 0..3u8, sign in "[(),.*$0-9E-]") {
        let text = written(&flue(Join::Common));
        let curves: Vec<&str> = text.lines().filter(|l| l.contains("B_SPLINE")).collect();
        let was = curves[(line * curves.len() as f64) as usize];
        let at = (at * was.len() as f64) as usize;
        let rest = if how == 2 { at } else { at + 1 };
        let now = [&was[..at], if how == 1 { "" } else { &sign }, &was[rest..]].concat();
        _ = read_step(&text.replacen(was, &now, 1));
    }

    #[test]
    fn any_text_is_refused_quietly(text in "(ISO-10303-21;|DATA;|ENDSEC;|#[0-9]=|[A-Z]{2}|[(),.;'*$\\\\é0-9 ]){0,40}") {
        _ = read_step(&text);
    }
}
