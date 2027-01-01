//! Extrude (L4): a figure's closed path becomes a part with the closed paths in it as holes, by hand and by call alike.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, ToJson};
use ludwig_book::model::{Body, Definition, How, ItemId, Path, Place};
use ludwig_book::paint::Geom;
use ludwig_book::{Point3, Vec2};
use ludwig_drafting::refs::TOL;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{Command, Request};

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

/// The flat frame's figure, worked on, the empty one that lies over it hidden.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn draw(r: &mut Rig, id: &str, points: &[Point2]) {
    let spans: Vec<Span> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    let body = Body::Path(Path::new(PlanePath::new(points[0], &spans, TOL).unwrap(), 1.0));
    let pen = r.pad.style().pen;
    commit(r, vec![Edit::Add { sheet: sid("frame"), id: iid(id), pen, layer: None, body }]);
}

fn square(x: f64, y: f64, side: f64) -> [Point2; 5] {
    [p(x, y), p(x + side, y), p(x + side, y + side), p(x, y + side), p(x, y)]
}

fn call(r: &mut Rig, args: &str) -> Result<(), String> {
    let made = r.pad.call("extrude", &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map_err(|e| e.to_string())?;
    Ok(())
}

fn parts(r: &Rig) -> Vec<Definition> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn by_hand(r: &mut Rig, depth: &str, at: Point2) {
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.cmd(&format!(r#"{{"do":"text","text":"{depth}"}}"#));
    r.pick(at);
}

#[test]
fn the_hand_and_the_call_make_the_same_part_in_one_step() {
    let mut r = rig();
    by_hand(&mut r, "90", p(1200.0, 700.0));
    let frame = Definition {
        name: "Part 1".into(),
        of: sid("frame"),
        outline: iid("outline"),
        holes: vec![iid("opening")],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    assert_eq!(parts(&r), std::slice::from_ref(&frame), "{}", notice(&r));
    let mut typed = rig();
    call(&mut typed, r#"{"outline":"outline","depth":90}"#).unwrap();
    assert_eq!(parts(&typed), parts(&r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(parts(&r), []);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(parts(&r), std::slice::from_ref(&frame));

    // Named, without holes, in two places.
    call(&mut typed, r#"{"outline":"outline","depth":12.5,"holes":[],"name":"Panel","origins":[[0,0,0],[1350,0,40]]}"#)
        .unwrap();
    let places = [Point3::default(), Point3::new(1350.0, 0.0, 40.0)].map(Frame::plan).to_vec();
    assert_eq!(
        parts(&typed)[1],
        Definition { name: "Panel".into(), holes: vec![], how: How::Depth(12.5), places: places.into(), ..frame }
    );
}

/// The outline first, then its depth: typed alone, typed in the field and kept by Enter or a click, or pulled.
#[test]
fn the_depth_may_come_after_the_outline() {
    let (edge, away) = (p(1200.0, 700.0), p(1800.0, 700.0));
    let ways: [&dyn Fn(&mut Rig); 5] = [
        &|r| {
            r.pick(edge);
            r.cmd(r#"{"do":"typed","text":"600"}"#);
        },
        &|r| {
            r.pick(edge);
            r.cmd(r#"{"do":"text","text":"600"}"#);
            r.cmd(r#"{"do":"finish"}"#);
        },
        &|r| {
            r.pick(edge);
            r.cmd(r#"{"do":"text","text":"600"}"#);
            r.pick(p(-800.0, 0.0));
        },
        &|r| {
            r.pick(edge);
            r.pick(away);
        },
        &|r| r.drag(edge, away),
    ];
    for (i, way) in ways.iter().enumerate() {
        let mut r = rig();
        r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
        way(&mut r);
        let made: Vec<How> = parts(&r).into_iter().map(|p| p.how).collect();
        assert_eq!(made, [How::Depth(600.0)], "way {i}: {}", notice(&r));
        let hand = if i == 1 { "select" } else { "extrude" };
        assert_eq!(r.pad.chrome().current, hand, "way {i}: Enter leaves it, else the next outline is asked for");
    }
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.pick(edge);
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(away);
    assert_eq!(parts(&r), vec![], "Escape lets the outline go");
}

#[test]
fn the_holes_are_the_closed_paths_directly_in_the_outline() {
    let mut r = rig();
    draw(&mut r, "vent", &square(20.0, 1390.0, 40.0));
    draw(&mut r, "in_the_opening", &square(300.0, 300.0, 100.0));
    draw(&mut r, "across", &square(1150.0, 50.0, 100.0));
    draw(&mut r, "beside", &square(1300.0, 50.0, 100.0));
    draw(&mut r, "open", &[p(20.0, 20.0), p(60.0, 20.0), p(60.0, 60.0)]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.ev(Phase::Move, r.pad.viewport().to_screen(p(1200.0, 700.0)));
    let draft = r.pad.take_scene().draft.unwrap();
    assert_eq!(draft.parts.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count(), 3, "outline and two holes");
    by_hand(&mut r, "90", p(1200.0, 700.0));
    assert_eq!(parts(&r)[0].holes, [iid("opening"), iid("vent")]);

    // Where a path lies counts, not where it was drawn.
    let place = Place::translate(Vec2::new(2000.0, 0.0));
    commit(&mut r, vec![Edit::Place { sheet: sid("frame"), id: iid("opening"), place }]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, r#"{"outline":"outline","depth":90}"#).unwrap();
    assert_eq!(parts(&r)[1].holes, [iid("vent"), iid("in_the_opening")]);
}

/// A slot drawn over a round column: both ends of the circle's halves lie in it, and the circle does not.
#[test]
fn a_circle_that_bulges_out_of_the_outline_is_no_hole() {
    let mut r = rig();
    let slot = [p(3000.0, 0.0), p(4200.0, 0.0), p(4200.0, 600.0), p(3000.0, 600.0), p(3000.0, 0.0)];
    draw(&mut r, "slot", &slot);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (radius, holes) in [(500.0, 0), (250.0, 1)] {
        let circle = PlanePath::from_circle(Circle::new(p(3600.0, 300.0), radius, TOL).unwrap(), TOL).unwrap();
        let (pen, body) = (r.pad.style().pen, Body::Path(Path::new(circle, 1.0)));
        commit(&mut r, vec![Edit::Add { sheet: sid("frame"), id: iid(&format!("r{radius}")), pen, layer: None, body }]);
        call(&mut r, r#"{"outline":"slot","depth":90}"#).unwrap();
        assert_eq!(parts(&r).last().unwrap().holes.len(), holes, "a circle of {radius}");
    }
}

#[test]
fn what_cannot_be_extruded_is_refused_by_reason() {
    let mut r = rig();
    draw(&mut r, "open", &[p(-500.0, 0.0), p(-500.0, 900.0)]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (args, why) in [
        (r#"{"outline":"none","depth":90}"#, "none is no closed path"),
        (r#"{"outline":"open","depth":90}"#, "open is no closed path"),
        (r#"{"outline":"outline","depth":0}"#, "above zero"),
        (r#"{"outline":"outline"}"#, "depth"),
        (r#"{"outline":"outline","depth":90,"holes":["none"]}"#, "no item `none`"),
        (r#"{"outline":"outline","depth":90,"name":" "}"#, "needs a name"),
    ] {
        let said = call(&mut r, args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.pick(p(1200.0, 700.0));
    r.cmd(r#"{"do":"typed","text":"-90"}"#);
    assert!(notice(&r).contains("no depth"), "{}", notice(&r));
    r.cmd(r#"{"do":"cancel"}"#);
    by_hand(&mut r, "90", p(-500.0, 450.0));
    assert!(notice(&r).contains("closed path"), "{}", notice(&r));
    let mut page = framed();
    assert!(call(&mut page, r#"{"outline":"wall","depth":90}"#).unwrap_err().contains("made from a figure"));
    assert_eq!((parts(&r), parts(&page)), (vec![], vec![]));
}

#[test]
fn a_program_beside_the_hand_sees_the_part_it_proposes() {
    let mut r = rig();
    let request: Request =
        json::from_str(r#"{"id":"extrude","args":{"outline":"outline","depth":90,"origins":[[0,0,0],[1350,0,0]]}}"#)
            .unwrap();
    let proposal = r.pad.propose(request).unwrap();
    let text = json::to_string(&proposal as &dyn ToJson);
    assert!(
        text.contains(r#""parts":[{"id":""#) && text.contains(r#""outline":"outline","holes":["opening"],"depth":90"#),
        "{text}"
    );
    assert_eq!(
        proposal.summary("extrude", "frame"),
        "extrude on frame: makes a solid, Part 1, 90 mm deep with 1 hole, in 2 places; no checks."
    );
    let (base, id) = (proposal.base, proposal.id.clone());
    assert_eq!(parts(&r), []);
    r.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(parts(&r)[0].places.len(), 2);

    // Opened in a pad that counts its ids from the start again, the next part still has one of its own.
    let mut again = rig();
    again.pad.command(Command::Load { book: r.pad.book().to_json() }).unwrap();
    again.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut again, r#"{"outline":"outline","depth":5}"#).unwrap();
    assert_eq!(parts(&again).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Part 1", "Part 2"]);
}

/// 3D has the whole window (W1), so what is picked on the drawing is in 2D, and the hand is told where to look.
#[test]
fn a_part_is_made_in_2d_and_the_hand_is_told_where_it_shows() {
    let mut r = rig();
    let solids = |r: &Rig| r.pad.chrome().groups.iter().any(|g| g.id == "solids");
    assert!(!solids(&r), "the pad has no 3D to see a part in");
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    let modes: Vec<_> = r.pad.chrome().modes.iter().map(|m| (m.id, m.name)).collect();
    assert_eq!(modes, [("sketch", "Sketch"), ("design", "2D"), ("3d", "3D")]);
    assert!(solids(&r));
    by_hand(&mut r, "90", p(1200.0, 700.0));
    assert_eq!(parts(&r).len(), 1);
    assert_eq!(notice(&r), "Part 1 is made: it shows in 3D");
    r.in_3d();
    let c = r.pad.chrome();
    let groups: Vec<_> = c.groups.iter().map(|g| (g.id, g.on)).collect();
    assert_eq!(
        (groups, c.tool),
        (
            vec![
                ("pick", true),
                ("make", false),
                ("stand", false),
                ("shape", false),
                ("view", false),
                ("blocks", false)
            ],
            "select"
        ),
        "the tool gives way to the keys of 3D"
    );
    r.in_2d();
    assert_eq!(r.pad.chrome().tool, "extrude");
}

/// Two faces drawn in the opening, on its edge and on each other's: the opening is one hole.
#[test]
fn faces_on_the_edge_of_a_hole_are_no_holes_of_their_own() {
    let mut r = rig();
    let opening = corners(&r, "opening");
    let (a, b) = (opening[0], opening[1]);
    let mid = Point2::new(0.5 * (a.x + b.x), a.y);
    draw(&mut r, "left_face", &[a, mid, Point2::new(mid.x, b.y), Point2::new(a.x, b.y), a]);
    draw(&mut r, "right_face", &[mid, Point2::new(b.x, a.y), b, Point2::new(mid.x, b.y), mid]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, r#"{"outline":"outline","depth":90}"#).unwrap();
    assert_eq!(parts(&r)[0].holes, [iid("opening")]);
}

/// The lowest and the highest corner of a drawn rectangle.
fn corners(r: &Rig, id: &str) -> [Point2; 2] {
    let book = r.pad.book();
    let Body::Path(path) = &book.sheet(&sid("frame")).unwrap().item(&iid(id)).unwrap().body else { panic!() };
    let at: Vec<Point2> = path.path.spans().map(|s| s.to()).collect();
    let (x, y) = (|p: &Point2| p.x, |p: &Point2| p.y);
    let ends = |of: &dyn Fn(&Point2) -> f64| {
        at.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let ((x0, x1), (y0, y1)) = (ends(&x), ends(&y));
    [p(x0, y0), p(x1, y1)]
}

/// A roof over a column came out with a hole the column's size, and only an id in the answer showed it.
#[test]
fn a_hole_where_another_part_stands_is_called_by_its_name() {
    let mut r = rig();
    call(&mut r, r#"{"outline":"opening","depth":300,"name":"Column"}"#).unwrap();
    let ask = r.pad.call("extrude", &json::parse(r#"{"outline":"outline","depth":90}"#).unwrap(), vec![]).unwrap();
    let said = ask.summary("extrude", "frame");
    assert!(said.contains("with 1 hole") && said.contains("a hole where Column stands"), "{said}");
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    by_hand(&mut r, "90", p(1200.0, 700.0));
    assert_eq!(notice(&r), "Part 2 is made, with a hole where Column stands: it shows in 3D");
}

/// A floor drawn round a stair had a hole where its first step stands and none for the others: the outline of a solid in many places is
/// drawn once (5.9). So it makes none, and the answer says why; what a call names is a hole still.
#[test]
fn a_solid_in_many_places_makes_no_hole_by_itself() {
    let mut r = rig();
    call(&mut r, r#"{"outline":"opening","depth":300,"name":"Column"}"#).unwrap();
    let column = r.pad.book().parts[0].meta.id.clone();
    let row = format!(r#"{{"part":"{column}","columns":3,"rows":1,"spacing":[200,0]}}"#);
    let row = r.pad.call("array", &json::parse(&row).unwrap(), vec![]).unwrap();
    let (base, id) = (row.base, row.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let ask = r.pad.call("extrude", &json::parse(r#"{"outline":"outline","depth":90}"#).unwrap(), vec![]).unwrap();
    let said = ask.summary("extrude", "frame");
    let why = "no hole where Column stands, for it has 3 places and one outline";
    assert!(said.contains(why), "{said}");
    assert!(!said.contains("with 1 hole"), "{said}");
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    by_hand(&mut r, "90", p(1200.0, 700.0));
    assert_eq!(notice(&r), format!("Part 2 is made, with {why}: it shows in 3D"));
    assert!(r.pad.book().parts[1].def.holes.is_empty());
    call(&mut r, r#"{"outline":"outline","depth":120,"holes":["opening"],"name":"Lid"}"#).unwrap();
    assert_eq!(r.pad.book().parts[2].def.holes, [iid("opening")]);
}

/// A closed line that touches the outline cuts no hole, and the answer says which one, not only that the part is made.
#[test]
fn a_closed_line_that_touches_the_outline_is_told() {
    let mut r = rig();
    let slot = [p(3000.0, 0.0), p(4200.0, 0.0), p(4200.0, 600.0), p(3000.0, 600.0), p(3000.0, 0.0)];
    draw(&mut r, "slot", &slot);
    draw(&mut r, "touching", &square(3000.0, 100.0, 200.0));
    draw(&mut r, "clear", &square(3500.0, 100.0, 200.0));
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let made = r.pad.call("extrude", &json::parse(r#"{"outline":"slot","depth":90}"#).unwrap(), vec![]).unwrap();
    assert_eq!(made.notes, ["no hole is made of touching: a closed line that touches the outline is none"]);
}

/// `inspect` tells a place as the book keeps it, turned and mirrored too, and that is taken as it stands (3.21 d).
#[test]
fn a_place_that_inspect_gave_is_taken_as_it_is() {
    let mut r = rig();
    call(&mut r, r#"{"outline":"outline","depth":90,"name":"Beam"}"#).unwrap();
    let told = r#"[[0,0,0],{"origin":[500,20,-40],"u":[0,1,0],"v":[0,0,1]},{"origin":[9,8,7],"u":[1,0,0],"v":[0,1,0],"mirrored":true}]"#;
    call(&mut r, &format!(r#"{{"outline":"outline","depth":90,"name":"Turned","origins":{told}}}"#)).unwrap();
    let turned = parts(&r)[1].places.clone();
    let told = json::to_string(&turned);
    assert!(told.contains(r#""u":[0"#) && told.contains(r#""mirrored":true"#), "{told}");

    let id = r.pad.book().parts[0].meta.id.clone();
    call(&mut r, &format!(r#"{{"part":"{id}","origins":{told}}}"#)).unwrap();
    let stand = |i: usize| parts(&r)[i].places.iter().map(|p| p.pose).collect::<Vec<_>>();
    assert_eq!(stand(0), stand(1));
    assert!(
        call(&mut r, &format!(r#"{{"part":"{id}","origins":{told}}}"#)).is_err(),
        "the same once more is no change"
    );
}

/// A path of this sheet for a solid that is drawn on another: the refusal names that drawing, and not the path alone.
#[test]
fn a_path_of_another_drawing_than_the_solids_own_is_refused_with_its_name() {
    let mut r = rig();
    call(&mut r, r#"{"outline":"outline","depth":90}"#).unwrap();
    let id = r.pad.book().parts[0].meta.id.clone();
    let own = r.pad.book().sheet(&sid("frame")).unwrap().head.name.clone();
    r.pad.command(Command::NewFigure { name: "Yard".into() }).unwrap();
    let why = call(&mut r, &format!(r#"{{"part":"{id}","outline":"elsewhere"}}"#)).unwrap_err();
    assert!(why.contains(&format!("drawing, {own}")), "{why}");
}
