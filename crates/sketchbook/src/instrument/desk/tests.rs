use super::*;
use ludwig_book::paint::Geom;

fn scope() -> Scope {
    Scope { units_per_px: 0.5, px_per_mm: 4.0, real_per_unit: None, paper_per_unit: 1.0, dark: false }
}

/// A 200 mm rule in the middle of 1000 × 1000 units, its size the person's own.
fn rule_desk() -> Desk {
    let (at, dir) = (Point2::new(300.0, 468.0), Dir2::X.vec());
    Desk::from_records(&[DeskRecord { kind: Kind::Rule, at, dir, out: true, size: 1.0, own: true, centre: None }])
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
fn the_body_moves_it_and_the_grip_turns_it_as_finely_as_the_hand_goes() {
    let s = scope();
    let mut d = rule_desk();
    assert!(d.press(1, Point2::new(350.0, 500.0), false, &s), "the body");
    assert!(d.drag(1, Point2::new(360.0, 520.0), Mods::default(), &s));
    assert!(d.release(1));
    assert_eq!(d.find(Kind::Rule).unwrap().pose.at, Point2::new(310.0, 488.0));
    // The grip sits 16 mm from the far end, mid-width; the pivot is the zero.
    let pivot = Point2::new(310.0, 488.0);
    let grip = pivot + Vec2::new(368.0, 32.0);
    assert!(d.press(2, grip, false, &s));
    assert!(matches!(d.grab(), Some(Grab::Turn { .. })));
    // Each degree is there, 1° from level too, and half of one: a line of a perspective is laid on (V297). Its zero stays where it was.
    let r = (grip - pivot).length();
    let from = Dir2::new(grip - pivot).unwrap();
    let mut swing = |by: Dir2, mods: Mods| {
        d.drag(2, pivot + angle::turn(from, by) * r, mods, &s);
        d.find(Kind::Rule).unwrap().pose.dir
    };
    let half = Dir2::new(Vec2::new(1.0, 0.5_f64.to_radians().tan())).unwrap();
    for by in [angle::degree(1), half, angle::degree(7), angle::degree(44), angle::degree(89)] {
        assert!((swing(by, Mods::default()).vec() - by.vec()).length() < 1e-12, "{by:?}");
    }
    // Two px from level, 738 px from the centre, it is level.
    let near = Dir2::new(Vec2::new(1.0, 0.0027)).unwrap();
    assert_eq!(swing(near, Mods::default()), Dir2::X);
    let shift = Mods { shift: true, ..Mods::default() };
    assert_eq!(swing(angle::degree(40), shift), angle::degree(45), "by steps with Shift");
    let l = d.find(Kind::Rule).unwrap();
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
    d.drag(2, Point2::new(450.0, 600.0), Mods::default(), &s);
    d.drag(1, Point2::new(450.0, 400.0), Mods::default(), &s);
    let l = d.find(Kind::Rule).unwrap();
    assert!((l.pose.dir.vec() - Dir2::Y.vec()).length() < 1e-12);
    let mid = Desk::place(l, &s).local(Point2::new(450.0, 500.0));
    assert!(mid.distance(Point2::new(75.0, 16.0)) < 1e-9, "{mid:?}");
    assert!(d.release(1));
    assert!(matches!(d.grab(), Some(Grab::Move { id: 2, .. })));
}

/// The rule's length and the share of it under a sheet point.
fn length_and_share(d: &Desk, p: Point2) -> (f64, Vec2) {
    let l = d.find(Kind::Rule).unwrap();
    let (_, hi) = l.form.bounds();
    let q = Desk::place(l, &scope()).local(p);
    (hi.x, Vec2::new(q.x / hi.x, q.y / hi.y))
}

#[test]
fn two_fingers_size_it_under_them() {
    let s = scope();
    let mut d = rule_desk();
    let (a, b) = (Point2::new(400.0, 500.0), Point2::new(600.0, 500.0));
    assert!(d.press(1, a, true, &s) && d.press(2, b, true, &s));
    // A small change of the span is the hand's own: the size holds, so a turn alone keeps it.
    d.drag(2, Point2::new(610.0, 500.0), Mods::default(), &s);
    assert_eq!(length_and_share(&d, a).0, 200.0);
    // Twice as far apart: longer by as much, less the part that held, by whole mm; no wider.
    d.drag(1, Point2::new(300.0, 500.0), Mods::default(), &s);
    d.drag(2, Point2::new(700.0, 500.0), Mods::default(), &s);
    let (long, under) = length_and_share(&d, Point2::new(500.0, 500.0));
    assert!(long > 360.0 && long < 400.0 && long.fract() == 0.0, "{long}");
    assert!((under - Vec2::new(0.5, 0.5)).length() < 1e-9, "the same place on it under the fingers: {under:?}");
    assert_eq!(d.find(Kind::Rule).unwrap().form.bounds().1.y, 32.0);
    // It stops at its longest, and keeps the size when put away.
    d.drag(2, Point2::new(9000.0, 500.0), Mods::default(), &s);
    assert_eq!(length_and_share(&d, a).0, 800.0);
    assert!(d.release(1) && d.release(2) && d.remove(Kind::Rule));
    d.lay(Kind::Rule, Point2::ORIGIN, (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    assert_eq!(length_and_share(&d, a).0, 800.0);
    // Glasses have one size: two fingers turn and move them only.
    let mut d = Desk::default();
    d.lay(Kind::Glasses, Point2::new(500.0, 500.0), (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    let c = d.laid[0].form.lenses[0].c;
    let p = Desk::place(&d.laid[0], &s).sheet(c);
    assert!(d.press(1, p, true, &s) && d.press(2, p + Vec2::new(20.0, 0.0), true, &s));
    d.drag(2, p + Vec2::new(200.0, 0.0), Mods::default(), &s);
    assert_eq!(d.laid[0].form.size, 1.0);
}

/// An instrument no hand has sized fills nine tenths of the view each time it is laid out.
#[test]
fn it_begins_at_nine_tenths_of_the_view() {
    let s = scope();
    // A phone held upright, a phone on its side, a tablet and a large screen, in mm of glass.
    for (w, h) in [(103.0, 180.0), (200.0, 95.0), (240.0, 160.0), (380.0, 210.0), (677.0, 381.0)] {
        let seen = (Point2::ORIGIN, Point2::new(2.0 * w, 2.0 * h));
        for kind in [Kind::Rule, Kind::Square45, Kind::Square60, Kind::Head, Kind::Protractor] {
            let mut d = Desk::default();
            d.lay(kind, seen.0.lerp(seen.1, 0.5), seen, &s);
            let l = d.find(kind).unwrap();
            let Box2(lo, hi) = extent(&l.form, &Desk::place(l, &s));
            let fills = ((hi.x - lo.x) / (2.0 * w)).max((hi.y - lo.y) / (2.0 * h));
            let most = size::read(kind, l.form.size + 0.02).is_none();
            assert!((fills - 0.9).abs() < 0.012 || (most && fills < 0.9), "{kind:?} on {w} × {h}: {fills}");
            assert!(lo.x >= 0.0 && lo.y >= 0.0 && hi.x <= 2.0 * w && hi.y <= 2.0 * h, "{kind:?} on {w} × {h}");
        }
        for kind in [Kind::Template, Kind::Glasses, Kind::Cocktail] {
            let mut d = Desk::default();
            d.lay(kind, seen.1, seen, &s);
            assert_eq!(d.laid[0].form.size, 1.0, "{kind:?} is true to size");
        }
    }
    // Put away and laid out in a smaller view, it fits that one; a size the person chose stays.
    let mut d = Desk::default();
    let seen = |x: f64| (Point2::ORIGIN, Point2::new(x, 600.0));
    d.lay(Kind::Rule, Point2::ORIGIN, seen(800.0), &s);
    assert_eq!(length_and_share(&d, Point2::ORIGIN).0, 360.0);
    let mut d = Desk::from_records(&d.records());
    let middle = Point2::new(200.0, 300.0);
    d.lay(Kind::Rule, middle, seen(400.0), &s);
    let (long, share) = length_and_share(&d, middle);
    assert!(long == 180.0 && (share - Vec2::new(0.5, 0.5)).length() < 1e-9, "in the middle again: {long} {share:?}");
    assert!(d.resize(Kind::Rule, 0.5, &s) && d.remove(Kind::Rule));
    let mut d = Desk::from_records(&d.records());
    d.lay(Kind::Rule, Point2::ORIGIN, seen(800.0), &s);
    assert_eq!(length_and_share(&d, Point2::ORIGIN).0, 100.0);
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
        own: false,
        centre: None,
    });
    let back = Desk::from_records(&r);
    assert_eq!(back.kinds().collect::<Vec<_>>(), [Kind::Rule]);
    // A size is kept on the shelf and read back within its range only.
    let (mut d, s) = (rule_desk(), scope());
    d.lay(Kind::Template, Point2::ORIGIN, (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    assert!(d.resize(Kind::Template, 1.5, &s) && d.remove(Kind::Template));
    let mut r = d.records();
    assert_eq!((r[1].kind, r[1].out, r[1].size), (Kind::Template, false, 1.5));
    r[0].size = 9.0;
    let mut back = Desk::from_records(&r);
    let template = back.shelf.take(Kind::Template).unwrap();
    assert_eq!((back.find(Kind::Rule).unwrap().form.size, template.form.size), (1.0, 1.5));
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
            own: true,
            centre: None,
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

/// D17's invariants: the mark moves alone; a turn, a levelling and a resize keep its sheet point still; a resize
/// keeps its place on the instrument; a double tap's reset puts it back on the pivot.
#[test]
fn the_centre_mark_drags_alone_and_a_turn_keeps_it_still() {
    let s = scope();
    let mut d = rule_desk();
    let zero = Point2::new(300.0, 468.0);
    assert!(d.press(1, zero, false, &s), "the mark starts on the pivot, the zero");
    assert!(matches!(d.grab(), Some(Grab::Centre { .. })));
    let mark = Point2::new(500.0, 500.0);
    assert!(d.drag(1, mark, Mods::default(), &s) && d.release(1));
    let l = d.find(Kind::Rule).unwrap();
    assert_eq!((l.pose.at, l.pose.dir), (zero, Dir2::X), "the rule stays");
    assert!(l.centre.unwrap().distance(Point2::new(100.0, 16.0)) < 1e-12);
    let at = |d: &Desk| {
        let l = d.find(Kind::Rule).unwrap();
        Desk::place(l, &s).sheet(l.centre.unwrap())
    };
    let grip = zero + Vec2::new(368.0, 32.0);
    assert!(d.press(2, grip, false, &s));
    let to = mark + angle::turn(Dir2::new(grip - mark).unwrap(), angle::degree(44)) * (grip - mark).length();
    assert!(d.drag(2, to, Mods::default(), &s) && d.release(2));
    assert!((d.find(Kind::Rule).unwrap().pose.dir.vec() - angle::degree(44).vec()).length() < 1e-12);
    assert!(at(&d).distance(mark) < 1e-9, "turned about the mark");
    assert!(d.level(Kind::Rule, &s) && at(&d).distance(mark) < 1e-9, "levelled about the mark");
    assert!(d.recentre(Kind::Rule) && d.find(Kind::Rule).unwrap().centre.is_none());
    assert!(!d.recentre(Kind::Protractor), "only one that is out");
}

#[test]
fn the_knob_sizes_about_the_mark_which_keeps_its_place_on_the_dial() {
    let s = scope();
    let mut d = Desk::default();
    d.lay(Kind::Protractor, Point2::new(500.0, 500.0), (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    assert!(d.resize(Kind::Protractor, 1.0, &s));
    d.laid[0].centre = Some(Point2::new(10.0, 20.0));
    let place = Desk::place(&d.laid[0], &s);
    let (at, knob) = (place.sheet(Point2::new(10.0, 20.0)), place.sheet(d.laid[0].form.knob.unwrap().0));
    assert!(d.press(1, knob, false, &s) && matches!(d.grab(), Some(Grab::Size { .. })));
    assert!(d.drag(1, at + (knob - at) * 2.0, Mods::default(), &s) && d.release(1));
    let l = d.find(Kind::Protractor).unwrap();
    assert_eq!(l.form.size, 2.0, "300 mm across");
    assert!(l.centre.unwrap().distance(Point2::new(20.0, 40.0)) < 1e-12, "its place on the dial as the dial grows");
    assert!(Desk::place(l, &s).sheet(l.centre.unwrap()).distance(at) < 1e-9, "and on the sheet");
}

#[test]
fn the_mark_is_kept_with_the_desk_and_a_bad_one_left_out() {
    let mut r = rule_desk().records();
    r[0].centre = Some(Point2::new(100.0, 16.0));
    let back: DeskRecord = ludwig_book::json::from_str(&ludwig_book::json::to_string(&r[0])).unwrap();
    assert_eq!(back, r[0]);
    assert_eq!(Desk::from_records(&r).records(), r);
    r[0].centre = Some(Point2::new(f64::NAN, 0.0));
    assert_eq!(Desk::from_records(&r).records()[0].centre, None);
}

#[test]
fn the_turn_ring_and_the_mark_are_drawn_at_the_knobs_weight() {
    let s = scope();
    let shown = rule_desk().marks(&s, None);
    let parts = &shown[0].coats[0].parts;
    assert_eq!(parts.len(), 3, "the ring, the mark and the size sign; no move key");
    for p in parts {
        assert!(matches!(p.geom, Geom::Lines { width, .. } if width == 1.15 * s.units_per_px), "{p:?}");
    }
}

#[test]
fn a_stroke_meets_a_lens_where_it_first_enters_its_disc() {
    let (c, r) = (Point2::new(3.0, -2.0), 23.0);
    let at = |a: Point2, b: Point2, t: f64| a + (b - a) * t;
    // From each of 96 directions, from outside towards the centre and on past it.
    for u in angle::circle(2) {
        let (a, b) = (c + u.vec() * 40.0, c - u.vec() * 10.0);
        let t = meets(a, b, c, r).unwrap();
        assert!((at(a, b, t).distance(c) - r).abs() < 1e-12 * r, "on the circle");
        assert!((0..100).all(|i| at(a, b, t * f64::from(i) / 100.0).distance(c) >= r), "nothing before it inside");
        // Straight across the disc in one step: stopped where it enters.
        assert!((meets(a, c - u.vec() * 40.0, c, r).unwrap() - 17.0 / 80.0).abs() < 1e-12);
        // Begun inside: at once. Short of it, leaving it, or grazing it: never.
        assert_eq!(meets(c + u.vec() * 22.0, a, c, r), Some(0.0));
        assert_eq!(meets(a, c + u.vec() * 24.0, c, r), None);
        assert_eq!(meets(c - u.vec() * 30.0, c - u.vec() * 40.0, c, r), None);
        let side = c + u.perp().vec() * (r + 1e-9);
        assert_eq!(meets(side - u.vec() * 30.0, side + u.vec() * 30.0, c, r), None);
    }
    assert_eq!(meets(c, c, c, r), Some(0.0));
    assert_eq!(meets(c + Vec2::new(30.0, 0.0), c + Vec2::new(30.0, 0.0), c, r), None);
}

#[test]
fn a_lens_cuts_a_stroke_unless_the_stroke_is_held_to_its_own_instrument() {
    let s = scope();
    let mut d = Desk::default();
    d.lay(Kind::Glasses, Point2::new(500.0, 500.0), (Point2::default(), Point2::new(1000.0, 1000.0)), &s);
    let l = d.find(Kind::Glasses).unwrap();
    let place = Desk::place(l, &s);
    let (c, r) = (place.sheet(l.form.lenses[0].c), l.form.lenses[0].r * place.k);
    let (a, b) = (c - place.dir.vec() * (2.0 * r), c);
    let t = d.lens_cut(a, b, None, &s).unwrap();
    assert!(((a + (b - a) * t).distance(c) - r).abs() < 1e-9, "on the lens's circle in sheet units");
    assert_eq!(d.lens_cut(a, b, Some(Kind::Glasses), &s), None, "held to the glasses' own edge");
    assert_eq!(d.lens_cut(a, a, None, &s), None, "off the lenses");
}
