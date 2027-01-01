//! Parts turned about a line of their figure (K3b): a knob drawn as half an outline, on the plan of the flat frame.

use crate::linked::{Rig, add, frame, iid, p, pid, polyline, rectangle, sid, side};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, By, Construction, Definition, How, PartId, Place, Turn, WHOLE_TURN, With};
use ludwig_book::placed::Seen;
use ludwig_book::refs::CurveRef;
use ludwig_book::section::{Line, Shows, upright};
use ludwig_book::{Point2, Point3, Vec2, Vec3};
use ludwig_engine::solids::{Face, Shape};
use ludwig_geometry::kernel::CurveKind;
use ludwig_geometry::kernel::SectionPlane;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Curve};
use ludwig_plane::path::{self, Span};
use std::f64::consts::PI;
use std::sync::Arc;

fn how(item: &str, span: usize, degrees: f64) -> How {
    rising(item, span, degrees, 0.0)
}

fn rising(item: &str, span: usize, degrees: f64, rise: f64) -> How {
    How::Turn(Turn { about: CurveRef { item: iid(item), span }, degrees, rise })
}

/// A foot 40 wide, a neck and half a ball, left of the line x = 2000: its spans are the foot, the axis, the ball, the neck.
fn knob() -> path::Path {
    let ball = Span::Arc { to: p(1980.0, 30.0), center: p(2000.0, 30.0), ccw: true };
    let spans = [
        Span::Line { to: p(2000.0, 0.0) },
        Span::Line { to: p(2000.0, 50.0) },
        ball,
        Span::Line { to: p(1980.0, 0.0) },
    ];
    path::Path::new(p(1980.0, 0.0), &spans, Tol::RESOLUTION).unwrap()
}

fn rig(turn: How) -> Rig {
    let mut r = Rig::new();
    let places = vec![Frame::plan(Default::default())];
    let def = Definition {
        name: "Knob".into(),
        outline: iid("knob"),
        holes: vec![],
        how: turn,
        places: places.into(),
        ..frame()
    };
    let line = add("line", polyline(&[p(2000.0, 0.0), p(2000.0, 10.0)]));
    r.edit(vec![add("knob", knob()), line, Edit::AddPart { id: pid("knob"), def }]);
    r
}

fn shape(r: &Rig) -> Arc<Shape> {
    Arc::clone(&r.solids.part(&pid("knob")).unwrap().as_ref().unwrap_or_else(|e| panic!("{e}")).shape)
}

/// No curved line goes on in another between the same faces: each is one, from where it is first seen to where it is seen last.
fn whole(lines: &[&Line]) {
    let tips = |l: &Line| {
        let (first, last) = (l.path.curves()[0], *l.path.curves().last().unwrap());
        [(l.path.start(), -first.tangent(0.0)), (l.path.end(), last.tangent(1.0))]
    };
    let curved = |l: &&&Line| l.path.curves().iter().all(|c| matches!(c, Curve::Free(_)));
    let lines: Vec<_> = lines.iter().filter(curved).collect();
    for (i, a) in lines.iter().enumerate() {
        for b in lines[..i].iter().filter(|b| (&b.faces, b.hidden, b.place) == (&a.faces, a.hidden, a.place)) {
            for ((p, out), (q, on)) in tips(a).into_iter().flat_map(|a| tips(b).map(|b| (a, b))) {
                assert!(p.distance(q) > 1e-6 || out.dot(on) > -0.999, "{:?} goes on at {p:?}", a.faces);
            }
        }
    }
}

fn refused(r: &Rig) -> String {
    r.solids.part(&pid("knob")).unwrap().as_ref().err().unwrap().to_string()
}

/// A cylinder and half a ball, of radius 20 and 30 high.
const WHOLE: f64 = PI * 400.0 * 30.0 + 2.0 / 3.0 * PI * 8000.0;

#[test]
fn a_part_is_turned_about_a_side_of_its_own_outline() {
    let r = rig(how("knob", 1, WHOLE_TURN));
    let s = shape(&r);
    assert!((s.measures.volume_mm3 - WHOLE).abs() < 1e-7, "{:?}", s.measures);
    for (a, b) in s.measures.min.iter().zip([1980.0, 0.0, -20.0]).chain(s.measures.max.iter().zip([2020.0, 50.0, 20.0]))
    {
        assert!((a - b).abs() < 1e-9, "{:?}", s.measures);
    }
    // The foot is one face, the ball and the neck two each under one name, and the side on the axis makes none.
    let named = |span| s.named(&side("knob", span)).count();
    assert_eq!([0, 1, 2, 3].map(named), [1, 0, 2, 2]);
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
}

#[test]
fn a_part_of_a_turn_goes_the_way_its_sign_says() {
    let mut r = rig(how("line", 0, 90.0));
    let part = |r: &Rig| {
        let s = shape(r);
        assert!((s.measures.volume_mm3 - WHOLE / 4.0).abs() < 1e-7, "{:?}", s.measures);
        assert_eq!([Face::Start, Face::End].map(|f| s.named(&f).count()), [1, 1]);
        [s.measures.min[2], s.measures.max[2]]
    };
    // The outline lies at -x of the line, which runs along y: right-handed it goes towards +z.
    let [low, high] = part(&r);
    assert!(low.abs() < 1e-9 && (high - 20.0).abs() < 1e-9, "{low} {high}");
    let def = Definition { how: how("line", 0, -90.0), ..r.book.part(&pid("knob")).unwrap().def.clone() };
    assert_eq!(r.edit(vec![Edit::SetPart { id: pid("knob"), def }]), ["knob"]);
    let [low, high] = part(&r);
    assert!((low + 20.0).abs() < 1e-9 && high.abs() < 1e-9, "{low} {high}");
}

/// The line lies 10 mm off the knob, so the turn has a middle way of its own; it goes along the line as that runs, up y.
#[test]
fn a_part_rises_as_it_turns_and_goes_round_more_than_once() {
    let mut r = rig(rising("line", 0, 900.0, 300.0));
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("line"), place: Place::translate(Vec2::new(10.0, 0.0)) }]);
    let s = shape(&r);
    // The area times the way its middle goes round: the rise moves each slice as a whole.
    let (neck, ball) = (20.0 * 30.0, 0.25 * PI * 400.0);
    let round = neck * 20.0 + ball * (10.0 + 80.0 / (3.0 * PI));
    let volume = 5.0 * PI * round;
    assert!((s.measures.volume_mm3 - volume).abs() < 1e-6 * volume, "{} for {volume}", s.measures.volume_mm3);
    let reach = |s: &Shape| [s.measures.min[1], s.measures.max[1]];
    let near = |a: [f64; 2], b: [f64; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(near(reach(&s), [0.0, 350.0]), "{:?}", s.measures);
    // A face for every half turn under the name of its side, and both ends.
    assert_eq!([0, 2, 3].map(|span| s.named(&side("knob", span)).count()), [5, 5, 5]);
    assert_eq!([Face::Start, Face::End].map(|f| s.named(&f).count()), [1, 1]);
    // Its height is told by its outline alone, where the line stands upright.
    let part = r.book.part(&pid("knob")).unwrap();
    let standing = Frame::Plane { origin: Point3::default(), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    assert!(near(ludwig_book::extent::heights(&r.book, part, &standing).unwrap(), [0.0, 350.0]));
    // A view cuts it and draws what lies beyond.
    let on = upright(&Frame::plan(Default::default()), p(1900.0, 160.0), p(2100.0, 170.0)).unwrap();
    let shows = Shows { seen: Seen::Section, beyond: true, hidden: false };
    r.edit(vec![Edit::AddView { id: sid("cut"), name: "Cut".into(), frame: on, shows }]);
    let cut = r.solids.cuts(&r.book).into_iter().find(|c| c.sheet == sid("cut")).unwrap();
    let own = |of: &PartId| *of == pid("knob");
    assert!(cut.why.is_none() && cut.loops.iter().any(|l| own(&l.part)), "{:?}", cut.why);
    let drawn: Vec<&Line> = cut.lines.iter().filter(|l| own(&l.part)).collect();
    assert!(drawn.iter().any(|l| l.path.curves().len() > 1));
    whole(&drawn);
    // The same the other way round goes the same way along the line.
    let turned = |how: How, r: &Rig| Definition { how, ..r.book.part(&pid("knob")).unwrap().def.clone() };
    let def = turned(rising("line", 0, -900.0, 300.0), &r);
    r.edit(vec![Edit::SetPart { id: pid("knob"), def }]);
    let back = shape(&r);
    assert!(near(reach(&back), [0.0, 350.0]), "{:?}", back.measures);
    assert!((back.measures.volume_mm3 - volume).abs() < 1e-6 * volume);
    // 40 mm a turn is not enough for a knob 50 high, and the refusal says so.
    let def = turned(rising("line", 0, 900.0, 100.0), &r);
    r.edit(vec![Edit::SetPart { id: pid("knob"), def }]);
    assert!(refused(&r).contains("Knob: "), "{}", refused(&r));
}

#[test]
fn a_turned_part_follows_its_line() {
    let mut r = rig(how("line", 0, WHOLE_TURN));
    let held = r.held.get();
    // Moved away by 10, the line leaves a hole of that radius along the part.
    let place = Place::translate(Vec2::new(10.0, 0.0));
    assert_eq!(r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("line"), place }]), ["knob"]);
    let s = shape(&r);
    assert!((s.measures.max[0] - 2040.0).abs() < 1e-9 && s.named(&side("knob", 1)).count() == 2);
    // Into the outline, it cannot be turned, and the refusal says so in the figure's words.
    let place = Place::translate(Vec2::new(-5.0, 0.0));
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("line"), place }]);
    assert!(refused(&r).contains("Knob: ") && refused(&r).contains("reaches over the axis"), "{}", refused(&r));
    assert_eq!(r.edit(vec![Edit::Delete { sheet: sid("plan"), id: iid("line") }]), ["knob"]);
    assert!(refused(&r).starts_with("axis_gone"), "{}", refused(&r));
    r.undo();
    r.undo();
    r.undo();
    assert!((shape(&r).measures.volume_mm3 - WHOLE).abs() < 1e-7);
    assert_eq!(r.held.get(), held);
}

/// Cut through its axis it shows the outline and its mirror image as one loop.
#[test]
fn a_turned_part_is_cut_along_its_axis() {
    let mut r = rig(how("knob", 1, WHOLE_TURN));
    let plane = SectionPlane { origin: [2000.0, 0.0, 0.0], normal: [1.0, 0.0, 0.0] };
    let cut = r.solids.section(&plane).unwrap();
    let [knob] = cut.loops.iter().filter(|l| l.part == pid("knob")).collect::<Vec<_>>()[..] else { panic!("{cut:?}") };
    assert!(cut.exact && knob.closed);
    let edges = &knob.edges;
    let round: f64 = edges.iter().filter(|e| e.kind.radius().is_some()).map(|e| e.length_mm).sum();
    let straight: f64 = edges.iter().filter(|e| e.kind == CurveKind::Line).map(|e| e.length_mm).sum();
    assert!((round - 20.0 * PI).abs() < 1e-9 && (straight - 100.0).abs() < 1e-9, "{edges:?}");
}

/// A cone cut beside its axis draws a hyperbola in its section, as cubics, and the ball on it a circle.
#[test]
fn a_cone_with_a_ball_on_it_is_drawn_cut_beside_its_axis() {
    let mut r = rig(how("knob", 1, WHOLE_TURN));
    let ball = Span::Arc { to: p(1990.0, 30.0), center: p(2000.0, 30.0), ccw: true };
    let spans = [
        Span::Line { to: p(2000.0, 0.0) },
        Span::Line { to: p(2000.0, 40.0) },
        ball,
        Span::Line { to: p(1980.0, 0.0) },
    ];
    let spike = path::Path::new(p(1980.0, 0.0), &spans, Tol::RESOLUTION).unwrap();
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("knob"), path: spike }]);
    // It looks along x from 4 beside the axis.
    let on = Frame::Plane {
        origin: Point3::new(2004.0, 0.0, 0.0),
        u: Vec3::new(0.0, 0.0, 1.0),
        v: Vec3::new(0.0, 1.0, 0.0),
    };
    let shows = Shows { seen: Seen::Section, beyond: false, hidden: false };
    r.edit(vec![Edit::AddView { id: sid("cut"), name: "Cut".into(), frame: on, shows }]);
    let cuts = r.solids.cuts(&r.book);
    let cut = cuts.iter().find(|c| c.sheet == sid("cut")).unwrap();
    assert_eq!(cut.why, None);
    let of = cut.loops.iter().find(|l| l.part == pid("knob")).unwrap();
    let mut kinds = [0u32; 3];
    for curve in of.path.curves() {
        match curve {
            // The cone goes from 20 out to 10 over 30.
            Curve::Free(f) => {
                for q in (0..=8).map(|i| f.at(f64::from(i) / 8.0)) {
                    assert!((q.x.hypot(4.0) - (60.0 - q.y) / 3.0).abs() < 2e-6, "{q:?}");
                }
                kinds[0] += 1;
            }
            Curve::Arc(a) => {
                assert!((a.radius() - 84f64.sqrt()).abs() < 1e-9 && a.center().distance(p(0.0, 30.0)) < 1e-9);
                kinds[1] += 1;
            }
            _ => kinds[2] += 1,
        }
    }
    // Both sides of the cone, the ball and the foot.
    assert!(kinds[0] >= 2 && kinds[0].is_multiple_of(2) && kinds[1] >= 1 && kinds[2] >= 1, "{kinds:?}");
}

/// What lies beyond a cut is drawn, a ring seen at a slant too. What the kernel cannot draw is left out, and the cut stays and says so.
#[test]
fn a_section_keeps_its_cut_when_what_lies_beyond_cannot_be_drawn() {
    let mut r = rig(how("knob", 1, WHOLE_TURN));
    let hoop = path::Path::from_circle(Circle::new(p(1900.0, 20.0), 10.0, Tol::RESOLUTION).unwrap(), Tol::RESOLUTION);
    let axis = How::Turn(Turn { about: CurveRef { item: iid("line"), span: 0 }, degrees: WHOLE_TURN, rise: 0.0 });
    let def = Definition {
        name: "Hoop".into(),
        outline: iid("hoop"),
        how: axis,
        ..r.book.part(&pid("knob")).unwrap().def.clone()
    };
    r.edit(vec![add("hoop", hoop.unwrap()), Edit::AddPart { id: pid("hoop"), def }]);
    // Through the flat frame, looking to the knob and at a slant to the line both are turned about.
    let on = upright(&Frame::plan(Default::default()), p(600.0, 700.0), p(1200.0, -100.0)).unwrap();
    let view = |beyond| Shows { seen: Seen::Section, beyond, hidden: false };
    r.edit(vec![Edit::AddView { id: sid("cut"), name: "Cut".into(), frame: on, shows: view(false) }]);
    let cut = |r: &mut Rig| r.solids.cuts(&r.book).into_iter().find(|c| c.sheet == sid("cut")).unwrap();
    let alone = cut(&mut r);
    assert!(!alone.loops.is_empty() && alone.why.is_none(), "{:?}", alone.why);
    r.edit(vec![Edit::SetShows { sheet: sid("cut"), beyond: true, hidden: false }]);
    let both = cut(&mut r);
    assert_eq!((&both.loops, &both.why), (&alone.loops, &None));
    let drawn: Vec<&Line> = both.lines.iter().filter(|l| l.part == pid("hoop")).collect();
    assert!(drawn.iter().any(|l| l.path.curves().len() > 1), "{drawn:?}");
    whole(&drawn);
    r.blind.set(true);
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("hoop"), place: Place::translate(Vec2::new(-1.0, 0.0)) }]);
    let blind = cut(&mut r);
    assert_eq!((&blind.loops, blind.lines.len()), (&alone.loops, 0));
    assert!(blind.why.as_ref().is_some_and(|why| why.contains("it cannot be drawn")), "{:?}", blind.why);
}

/// A board drawn behind the knob's foot is joined to it, and half the room taken out of it leaves half a knob.
#[test]
fn a_turned_part_is_made_with_another() {
    let mut r = rig(how("knob", 1, WHOLE_TURN));
    let places = vec![Frame::plan(Default::default())];
    let block = |name: &str, low: Point2, high: Point2| {
        let def = Definition {
            name: name.into(),
            outline: iid(name),
            holes: vec![],
            how: How::Depth(100.0),
            places: places.clone().into(),
            ..frame()
        };
        [add(name, rectangle(low, high)), Edit::AddPart { id: pid(name), def }]
    };
    r.edit(block("board", p(1900.0, -30.0), p(2100.0, 0.0)).into());
    r.edit(block("room", p(1900.0, -50.0), p(2100.0, 60.0)).into());
    let whole = r.book.part(&pid("knob")).unwrap().def.clone();
    for (by, with, want) in [(By::Join, "board", 200.0 * 30.0 * 100.0 + WHOLE), (By::Cut, "room", 0.5 * WHOLE)] {
        let def = Definition { with: vec![With { by, part: pid(with), kept: false }], ..whole.clone() };
        r.edit(vec![Edit::SetPart { id: pid("knob"), def }]);
        let got = shape(&r).measures.volume_mm3;
        assert!((got - want).abs() < 1e-6, "{by:?}: {got} for {want}");
    }
}

/// A construction line is an axis as a drawn one is, and the solid follows it.
#[test]
fn a_part_turns_about_a_construction_line_and_follows_it() {
    let mut r = rig(how("line", 0, WHOLE_TURN));
    let drawn = shape(&r).measures.volume_mm3;
    let body = Body::Construction(Construction::through(p(2000.0, 5.0), p(2000.0, 25.0), true).unwrap());
    let guide = Edit::Add { sheet: sid("plan"), id: iid("guide"), pen: Default::default(), layer: None, body };
    let part = r.book.part(&pid("knob")).unwrap().def.clone();
    let def = Definition { how: how("guide", 0, WHOLE_TURN), ..part };
    r.edit(vec![guide, Edit::SetPart { id: pid("knob"), def }]);
    assert!((shape(&r).measures.volume_mm3 - drawn).abs() < 1e-6 * drawn);
    let place = Place { t: Vec2::new(10.0, 0.0), ..Place::IDENTITY };
    // Ten to the right it leaves a hole of that radius.
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("guide"), place }]);
    assert!(shape(&r).measures.volume_mm3 > 1.2 * drawn, "{}", shape(&r).measures.volume_mm3);
}

#[test]
fn the_side_of_a_partial_turn_cannot_supply_a_flat_drawing_plane() {
    let mut r = rig(how("line", 0, 90.0));
    let place = r.part("knob").places[0].id;
    let face = side("knob", 3);
    assert_eq!(r.solids.face_plane(&pid("knob"), place, &face).unwrap_err().code, "not_plane");
    assert!(r.solids.face_plane(&pid("knob"), place, &Face::End).is_ok());
}
