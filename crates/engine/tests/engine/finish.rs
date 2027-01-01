//! A part hollowed out, and the rims of its ends rounded or cut, before it is made with others.

use crate::linked::{Rig, add, iid, pid, rectangle, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{By, Definition, End, Finish, How, ItemId, Place, Rim, Shell, Turn, With};
use ludwig_book::refs::CurveRef;
use ludwig_engine::solids::Face;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Point3};
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{Path, Span};
use std::f64::consts::PI;

fn part(outline: &str, how: How, finish: Finish) -> Definition {
    Definition {
        name: "Tray".into(),
        of: sid("plan"),
        outline: iid(outline),
        holes: vec![],
        how,
        finish,
        places: vec![Frame::plan(Point3::new(0.0, 0.0, 0.0))].into(),
        with: vec![],
        halves: vec![],
        about: Default::default(),
    }
}

fn rig() -> Rig {
    let mut r = Rig::new();
    let round = Circle::new(Point2::new(0.0, 0.0), 50.0, Tol::RESOLUTION).unwrap();
    let round = Path::from_circle(round, Tol::RESOLUTION).unwrap();
    let at = |x: f64| Point2::new(x, 0.0);
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        add("box", rectangle(Point2::new(0.0, 0.0), Point2::new(400.0, 200.0))),
        add("disc", round),
        add(
            "half",
            Path::new(
                at(50.0),
                &[Span::Arc { center: at(0.0), to: at(-50.0), ccw: true }, Span::Line { to: at(50.0) }],
                Tol::RESOLUTION,
            )
            .unwrap(),
        ),
    ]);
    r
}

fn volume(r: &mut Rig, def: Definition) -> f64 {
    let known = r.book.part(&pid("tray")).is_some();
    r.edit(vec![if known { Edit::SetPart { id: pid("tray"), def } } else { Edit::AddPart { id: pid("tray"), def } }]);
    r.solids.part(&pid("tray")).unwrap().as_ref().unwrap().shape.measures.volume_mm3
}

fn why(r: &mut Rig, def: Definition) -> String {
    r.edit(vec![Edit::SetPart { id: pid("tray"), def }]);
    assert_eq!(r.held.get(), i32::from(r.book.part(&pid("door")).is_some()), "nothing is left behind");
    r.solids.part(&pid("tray")).unwrap().as_ref().err().unwrap().to_string()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want, "{got} for {want}");
}

#[test]
fn a_tray_a_pipe_and_a_closed_box() {
    let mut r = rig();
    let whole = 400.0 * 200.0 * 100.0;
    let shell = |open: &[End]| Finish { shell: Some(Shell { thick: 10.0, open: open.to_vec() }), ..Finish::default() };
    let tray = part("box", How::Depth(100.0), shell(&[End::Front]));
    near(volume(&mut r, tray.clone()), whole - 380.0 * 180.0 * 90.0);
    let shape = r.solids.part(&pid("tray")).unwrap().as_ref().unwrap().shape.clone();
    assert_eq!(shape.faces.len(), 11);
    assert!(shape.diagnostics.is_empty(), "{:?}", shape.diagnostics);
    assert_eq!(shape.named(&Face::Inner(Box::new(Face::Start))).count(), 1);
    assert_eq!(shape.named(&Face::Inner(Box::new(Face::End))).count(), 0, "it is open there");
    near(volume(&mut r, part("box", How::Depth(100.0), shell(&End::ALL))), whole - 380.0 * 180.0 * 100.0);
    near(volume(&mut r, part("box", How::Depth(100.0), shell(&[]))), whole - 380.0 * 180.0 * 80.0);
    let file = r.solids.step(&r.book, "").unwrap().text;
    assert_eq!(file.matches("'inside of edge ").count(), 4);
    // Both walls would take up more than there is.
    let mut thick = tray;
    thick.finish.shell.as_mut().unwrap().thick = 120.0;
    assert!(why(&mut r, thick).contains("its shell"), "it says what failed");
}

#[test]
fn a_disc_with_its_rims_eased_keeps_its_names() {
    let mut r = rig();
    let whole = PI * 50.0 * 50.0 * 30.0;
    // The area taken off, once round at the distance of its middle from the axis.
    let round = |e: f64| (1.0 - PI / 4.0) * e * e * 2.0 * PI * (50.0 - e * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI));
    let cut = |e: f64| e * e / 2.0 * 2.0 * PI * (50.0 - e / 3.0);
    let finish = Finish { front: Some(Rim::Round(6.0)), back: Some(Rim::Cut(4.0)), ..Finish::default() };
    near(volume(&mut r, part("disc", How::Depth(30.0), finish)), whole - round(6.0) - cut(4.0));
    assert_eq!(r.held.get(), 1);
    let shape = r.solids.part(&pid("tray")).unwrap().as_ref().unwrap().shape.clone();
    let side = Face::Side(CurveRef { item: ItemId("disc".into()), span: 0 });
    for end in [Face::End, Face::Start] {
        let rim = Face::Rim(Box::new(end), Box::new(side.clone()));
        assert_eq!(shape.named(&rim).count(), 2, "both halves of one circle");
    }
    assert!(shape.diagnostics.is_empty(), "{:?}", shape.diagnostics);
    // A tray's rim is flat between its two edges, and both are rounded.
    let finish =
        Finish { shell: Some(Shell { thick: 10.0, open: vec![End::Front] }), front: Some(Rim::Round(3.0)), back: None };
    let inner = (1.0 - PI / 4.0) * 9.0 * 2.0 * PI * (40.0 + 3.0 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI));
    near(volume(&mut r, part("disc", How::Depth(30.0), finish)), whole - PI * 1600.0 * 20.0 - round(3.0) - inner);
}

/// The rim of a box with sharp corners, rounded: two rounds meet in the plane that halves each corner.
#[test]
fn a_box_with_sharp_corners_has_its_rim_rounded() {
    let mut r = rig();
    let finish = Finish { front: Some(Rim::Round(6.0)), ..Finish::default() };
    let deep = 6.0 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let lost = (1.0 - PI / 4.0) * 36.0 * (1200.0 - 8.0 * deep);
    near(volume(&mut r, part("box", How::Depth(30.0), finish.clone())), 400.0 * 200.0 * 30.0 - lost);
    // Hollow and open at the front, its flat rim is rounded on both sides: the inner round is as much longer in each corner.
    let finish = Finish { shell: Some(Shell { thick: 20.0, open: vec![End::Front] }), ..finish };
    let inner = (1.0 - PI / 4.0) * 36.0 * (2.0 * (360.0 + 160.0) + 8.0 * deep);
    let whole = 400.0 * 200.0 * 30.0 - 360.0 * 160.0 * 10.0;
    near(volume(&mut r, part("box", How::Depth(30.0), finish)), whole - lost - inner);
}

#[test]
fn what_cannot_be_done_is_said_and_a_door_goes_through_after_it() {
    let mut r = rig();
    // Beside an arc a round turns no sharp corner: half the disc, cut along a straight side.
    let round = Finish { front: Some(Rim::Round(6.0)), ..Finish::default() };
    let door = part("disc", How::Depth(300.0), Finish::default());
    r.edit(vec![Edit::AddPart { id: pid("tray"), def: part("box", How::Depth(100.0), Finish::default()) }]);
    let said = why(&mut r, part("half", How::Depth(100.0), round.clone()));
    assert!(said.contains("the rim of its front: it cannot turn this corner"), "{said}");
    // The disc turned all the way about a side of the box has no front.
    let about = CurveRef { item: iid("box"), span: 0 };
    let ring = How::Turn(Turn { about, degrees: 360.0, rise: 0.0 });
    r.edit(vec![Edit::Place {
        sheet: sid("plan"),
        id: iid("disc"),
        place: Place { t: ludwig_math::vec::Vec2::new(0.0, 90.0), ..Place::IDENTITY },
    }]);
    assert!(why(&mut r, part("disc", ring, round)).contains("has no front"));
    // Hollowed out first, then cut by the door: it goes through both walls.
    r.edit(vec![Edit::AddPart { id: pid("door"), def: door }]);
    let shell = Finish { shell: Some(Shell { thick: 10.0, open: vec![] }), ..Finish::default() };
    let mut cut = part("box", How::Depth(100.0), shell);
    let whole = volume(&mut r, cut.clone());
    cut.with = vec![With { by: By::Cut, part: pid("door"), kept: false }];
    let left = volume(&mut r, cut);
    assert!(left < whole, "{left} of {whole}");
}
