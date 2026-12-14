use super::*;

fn scope() -> Scope {
    Scope { units_per_px: 0.5, px_per_mm: 4.0, real_per_unit: None, paper_per_unit: 1.0, dark: false }
}

fn rule_desk() -> Desk {
    let mut d = Desk::default();
    d.lay(Kind::Rule, Point2::new(500.0, 500.0), (Point2::default(), Point2::new(1000.0, 1000.0)), &scope());
    d
}

#[test]
fn a_rule_lays_centred_and_comes_back_where_it_lay() {
    let s = scope();
    let mut d = rule_desk();
    let l = d.find(Kind::Rule).unwrap();
    // 2 sheet units per glass mm: 200 × 32 mm is 400 × 64, centred.
    assert_eq!(l.pose.at, Point2::new(300.0, 468.0));
    assert!(d.remove(Kind::Rule) && !d.remove(Kind::Rule));
    let seen = (Point2::default(), Point2::new(1000.0, 1000.0));
    d.lay(Kind::Rule, Point2::default(), seen, &s);
    assert_eq!(d.find(Kind::Rule).unwrap().pose.at, Point2::new(300.0, 468.0));
    // Laid again while out, it stays where it lies, on top; out of view, it comes back into view.
    d.lay(Kind::Rule, Point2::default(), seen, &s);
    assert_eq!((d.laid.len(), d.find(Kind::Rule).unwrap().pose.at), (1, Point2::new(300.0, 468.0)));
    let far = (Point2::new(5000.0, 5000.0), Point2::new(6000.0, 6000.0));
    d.lay(Kind::Rule, Point2::new(5500.0, 5500.0), far, &s);
    assert!(d.find(Kind::Rule).unwrap().pose.at.x > 4000.0);
}

#[test]
fn the_body_moves_it_and_the_grip_turns_it_onto_detents() {
    let s = scope();
    let mut d = rule_desk();
    assert!(d.press(1, Point2::new(350.0, 500.0), false, &s), "the body");
    assert!(d.drag(1, Point2::new(360.0, 520.0), false, &s));
    assert!(d.release(1));
    assert_eq!(d.find(Kind::Rule).unwrap().pose.at, Point2::new(310.0, 488.0));
    // The grip sits 16 mm from the far end, mid-width; the pivot is the zero.
    let pivot = Point2::new(310.0, 488.0);
    let grip = pivot + Vec2::new(368.0, 32.0);
    assert!(d.press(2, grip, false, &s));
    assert!(matches!(d.grab(), Some(Grab::Turn { .. })));
    // Swing the grip 44°: the rule settles on 45°, its zero where it was.
    let r = (grip - pivot).length();
    let from = Dir2::new(grip - pivot).unwrap();
    let to = angle::turn(from, angle::degree(44));
    d.drag(2, pivot + to * r, false, &s);
    let l = d.find(Kind::Rule).unwrap();
    assert!((l.pose.dir.vec() - angle::degree(45).vec()).length() < 1e-12, "{:?}", l.pose.dir);
    assert!(l.pose.at.distance(pivot) < 1e-9);
    assert!(d.release(2) && d.level(Kind::Rule, &s));
    let l = d.find(Kind::Rule).unwrap();
    assert_eq!(l.pose.dir, Dir2::X, "levelled");
    assert!(l.pose.at.distance(pivot) < 1e-9, "about its pivot");
    assert!(!d.level(Kind::Protractor, &s), "only one that is out");
}

#[test]
fn a_stroke_near_an_edge_is_held_and_one_on_the_body_is_not() {
    let s = scope();
    let d = rule_desk();
    // The drawing edge is y = 468 from x = 300 to 700; 12 px is 6 units.
    assert_eq!(d.capture(Point2::new(400.0, 463.0), 12.0, &s), Some(Held::Edge { kind: Kind::Rule, edge: 0 }));
    assert_eq!(d.capture(Point2::new(400.0, 470.0), 12.0, &s), Some(Held::Edge { kind: Kind::Rule, edge: 0 }));
    assert_eq!(d.capture(Point2::new(400.0, 480.0), 12.0, &s), None, "on the body past the drawing band");
    assert_eq!(d.capture(Point2::new(400.0, 450.0), 12.0, &s), None, "too far");
    let mut h = d.capture(Point2::new(400.0, 463.0), 12.0, &s).unwrap();
    let (_, at) = d.guide_point(&mut h, None, Point2::new(420.0, 459.0), &s);
    assert_eq!(at, Point2::new(420.0, 468.0));
    assert_eq!(d.guide(&h, &s), Guide::Ruler { a: Point2::new(300.0, 468.0), b: Point2::new(700.0, 468.0) });
}

#[test]
fn two_fingers_turn_and_move_it_together() {
    let s = scope();
    let mut d = rule_desk();
    let (a, b) = (Point2::new(350.0, 500.0), Point2::new(550.0, 500.0));
    assert!(d.press(1, a, true, &s));
    assert!(d.press(2, b, true, &s));
    // Both fingers turn a quarter about their midpoint.
    d.drag(2, Point2::new(450.0, 600.0), false, &s);
    d.drag(1, Point2::new(450.0, 400.0), false, &s);
    let l = d.find(Kind::Rule).unwrap();
    assert!((l.pose.dir.vec() - Dir2::Y.vec()).length() < 1e-12);
    let mid = Desk::place(l, &s).local(Point2::new(450.0, 500.0));
    assert!(mid.distance(Point2::new(75.0, 16.0)) < 1e-9, "{mid:?}");
    assert!(d.release(1));
    assert!(matches!(d.grab(), Some(Grab::Move { id: 2, .. })));
}

#[test]
fn records_round_trip_and_drop_bad_poses() {
    let d = rule_desk();
    let mut r = d.records();
    r.push(DeskRecord {
        kind: Kind::Template,
        at: Point2::ORIGIN,
        dir: Vec2::new(2.0, 0.0),
        out: true,
        size: 1.0,
        handles: Handles::default(),
    });
    let back = Desk::from_records(&r);
    assert_eq!(back.kinds().collect::<Vec<_>>(), [Kind::Rule]);
    // A size is kept on the shelf and read back within its range only.
    let (mut d, s) = (rule_desk(), scope());
    d.lay(Kind::Template, Point2::ORIGIN, (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    assert!(d.resize(Kind::Template, 1.5, &s) && d.remove(Kind::Template));
    let mut r = d.records();
    assert_eq!((r[1].kind, r[1].out, r[1].size), (Kind::Template, false, 1.5));
    r[0].size = 3.0;
    let back = Desk::from_records(&r);
    assert_eq!((back.find(Kind::Rule).unwrap().form.size, back.shelf.get(Kind::Template).unwrap().1), (1.0, 1.5));
}

#[test]
fn the_rule_and_both_set_squares_capture_each_perimeter_and_window_side() {
    let scope = Scope { units_per_px: 1.0, px_per_mm: 1.0, ..scope() };
    for kind in [Kind::Rule, Kind::Square45, Kind::Square60, Kind::Template] {
        let form = Form::of(kind);
        let mut desk = Desk::from_records(&[DeskRecord {
            kind,
            at: Point2::ORIGIN,
            dir: Dir2::X.vec(),
            out: true,
            size: 1.0,
            handles: Handles { move_at: Some(Point2::new(300.0, 300.0)), rotate_at: Some(Point2::new(340.0, 300.0)) },
        }]);
        for (i, edge) in form.edges.iter().enumerate() {
            let from = match *edge {
                Edge::Line { a, b } => a.lerp(b, 0.5) - Dir2::new(b - a).unwrap().perp() * 0.3,
                Edge::Arc { c, r, sector: Some(s), .. } => c + angle::turn(angle::degree(45), s.start) * (r + 0.3),
                _ => continue,
            };
            assert_eq!(desk.capture(from, 0.5, &scope), Some(Held::Edge { kind, edge: i }), "{kind:?} {edge:?}");
        }
        desk.drop_grab();
    }
}
