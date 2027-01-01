//! What a part stands beside: its clashes and the nearest of the rest, from the solids where they stand.

use crate::linked::{Rig, add, iid, pid, rectangle, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Definition, How, PlaceId};
use ludwig_book::section::Asked;
use ludwig_geometry::kernel::Standing;
use ludwig_math::vec::{Point2, Point3};

/// A block on the plan, `deep` high, at each of the places along x.
fn block(r: &mut Rig, id: &str, [x, y, u, v]: [f64; 4], deep: f64, at: &[f64]) {
    let line = format!("{id} line");
    let def = Definition {
        name: id.into(),
        of: sid("plan"),
        outline: iid(&line),
        holes: vec![],
        how: How::Depth(deep),
        places: at.iter().map(|x| Frame::plan(Point3::new(*x, 0.0, 0.0))).collect(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    r.edit(vec![add(&line, rectangle(Point2::new(x, y), Point2::new(u, v))), Edit::AddPart { id: pid(id), def }]);
}

#[test]
fn a_part_tells_its_clashes_and_the_nearest_of_the_rest() {
    let mut r = Rig::new();
    r.edit(vec![Edit::DeletePart { id: pid("frame") }]);
    block(&mut r, "wall", [0.0, 0.0, 4000.0, 200.0], 2700.0, &[0.0]);
    block(&mut r, "column", [1000.0, 100.0, 1300.0, 400.0], 2700.0, &[0.0, 2000.0]);
    block(&mut r, "bench", [0.0, 500.0, 400.0, 900.0], 450.0, &[0.0]);
    block(&mut r, "hut", [9000.0, 0.0, 9500.0, 500.0], 2700.0, &[0.0]);
    let found = r.solids.beside(&pid("wall"), PlaceId(0)).unwrap();
    let short = |b: &ludwig_engine::beside::Beside| (b.part.0.clone(), b.place);
    let who: Vec<_> = found.iter().map(short).collect();
    assert_eq!(who, [("column".into(), PlaceId(0)), ("column".into(), PlaceId(1)), ("bench".into(), PlaceId(0))]);
    for b in &found[..2] {
        let Standing::Clashing { volume_mm3 } = b.how else { panic!("{b:?}") };
        assert!((volume_mm3 - 300.0 * 100.0 * 2700.0).abs() < 1e-3);
    }
    assert!(matches!(found[2].how, Standing::Apart { distance: 300.0, .. }), "{found:?}");
    // The other place of the same part counts too, and a part far off is still the nearest there is.
    let found = r.solids.beside(&pid("hut"), PlaceId(0)).unwrap();
    assert!(matches!(found[..], [ref b] if matches!(b.how, Standing::Apart { distance: 5000.0, .. })), "{found:?}");
    assert_eq!(r.solids.beside(&pid("wall"), PlaceId(1)).unwrap_err().code, "no_part");
    // Moved to stand against the wall, it touches.
    block(&mut r, "post", [4000.0, 0.0, 4200.0, 200.0], 2700.0, &[0.0]);
    let found = r.solids.beside(&pid("post"), PlaceId(0)).unwrap();
    assert!(matches!(found[..], [ref b] if b.part == pid("wall") && matches!(b.how, Standing::Touching { .. })));
}

/// What touches a solid or shares room with it stands against it, each part once; what is near does not.
#[test]
fn what_stands_against_a_solid_is_found() {
    let mut r = Rig::new();
    r.edit(vec![Edit::DeletePart { id: pid("frame") }]);
    block(&mut r, "wall", [0.0, 0.0, 4000.0, 200.0], 2700.0, &[0.0]);
    block(&mut r, "column", [1000.0, 100.0, 1300.0, 400.0], 2700.0, &[0.0, 2000.0]);
    block(&mut r, "post", [4000.0, 0.0, 4200.0, 200.0], 2700.0, &[0.0]);
    block(&mut r, "bench", [0.0, 201.0, 400.0, 900.0], 450.0, &[0.0]);
    let mut against = |these: &[(&str, u32)]| {
        let these = these.iter().map(|(id, n)| (pid(id), PlaceId(*n))).collect();
        let asked = Asked { against: these, ..Asked::default() };
        let built = r.solids.built(&r.book, Some(&asked));
        built.against.into_iter().map(|id| id.0).collect::<Vec<_>>()
    };
    assert_eq!(against(&[("wall", 0)]), ["column", "post"]);
    assert_eq!(against(&[("wall", 0), ("column", 0), ("column", 1)]), ["post"], "what goes with it is not told");
    assert_eq!(against(&[("bench", 0)]), [""; 0]);
    assert_eq!(against(&[("none", 0)]), [""; 0]);
}
