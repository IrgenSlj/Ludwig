//! A cut is hatched by what is cut (V162): the material a part says, or one of its places, fills its loops.

use crate::linked::{Rig, frame, iid, pid, sid};
use ludwig_book::about::About;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::hatch;
use ludwig_book::json;
use ludwig_book::model::{Body, Definition, Fill, Hatch, Item, Pen, PlaceId};
use ludwig_book::pen::Size;
use ludwig_book::placed::Seen;
use ludwig_book::section::{Shows, level};
use ludwig_book::{Point3, Vec3};

const PLAN: Frame =
    Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) };

/// The frames in their six places, cut level through the middle: a ring each.
fn rig(material: Option<&str>) -> Rig {
    let mut r = Rig::new();
    let shows = Shows { seen: Seen::Plan, beyond: true, hidden: false };
    r.edit(vec![
        made_of(material),
        Edit::AddView { id: sid("a"), name: "a".into(), frame: level(&PLAN, 45.0).unwrap(), shows },
    ]);
    assert!(r.recut());
    r
}

/// Of a material, by its catalogue name.
pub fn of_a(material: &str) -> About {
    About { material: Some(json::from_str(&format!("{material:?}")).unwrap()), ..About::default() }
}

fn made_of(material: Option<&str>) -> Edit {
    let about = material.map_or_else(About::default, of_a);
    Edit::SetPart { id: pid("frame"), def: Definition { about, ..frame() } }
}

fn fills(r: &Rig) -> Vec<(String, Hatch)> {
    let hatch = |i: &Item| match &i.body {
        Body::Hatch(h) => Some((i.meta.id.clone(), h.clone())),
        _ => None,
    };
    r.book.sheet(&sid("a")).unwrap().live().filter_map(hatch).collect()
}

fn of(h: &Hatch) -> &str {
    let Fill::Section(s) = &h.fill else { panic!("{:?}", h.fill) };
    &s.material
}

#[test]
fn a_part_that_says_its_material_is_hatched_where_it_is_cut() {
    let mut r = rig(None);
    assert!(fills(&r).is_empty(), "nothing is guessed");
    r.edit(vec![made_of(Some("LW-PANEL"))]);
    assert!(r.recut() && !r.recut());
    let all = fills(&r);
    assert_eq!(all.len(), 6);
    let (_, first) = all.iter().find(|(id, _)| id == "fill/frame/0/0").unwrap();
    assert_eq!((of(first), first.holes.len()), ("LW-PANEL", 1));
    // Its area is the frame's own: the outline less the opening.
    assert!((hatch::area(first) - (1200.0 * 1450.0 - 980.0 * 1180.0)).abs() < 1e-6, "{}", hatch::area(first));
    // Under every line, however late it came.
    let kinds: Vec<bool> = r.book.sheet(&sid("a")).unwrap().live().map(|i| i.meta.id.starts_with("fill/")).collect();
    assert!(kinds[..6].iter().all(|f| *f) && kinds[6..].iter().all(|f| !f), "{kinds:?}");

    // One place says another, and is hatched as it says.
    let Edit::SetPart { mut def, .. } = made_of(Some("LW-PANEL")) else { unreachable!() };
    def.places.about(PlaceId(3)).unwrap().clone_from(&of_a("LW-METAL"));
    r.edit(vec![Edit::SetPart { id: pid("frame"), def }]);
    assert!(r.recut());
    let said: Vec<String> = fills(&r).iter().map(|(_, h)| of(h).to_owned()).collect();
    assert_eq!(said.iter().filter(|m| *m == "LW-METAL").count(), 1);

    // None again, and it is gone; one undo takes both back.
    r.edit(vec![made_of(None)]);
    assert!(r.recut() && fills(&r).is_empty());
    r.undo();
    assert_eq!(fills(&r).len(), 6);
}

#[test]
fn a_cuts_hatch_follows_the_part_alone_and_keeps_its_look() {
    let mut r = rig(Some("LW-CONCRETE"));
    let was = fills(&r)[0].1.clone();
    let id = iid("fill/frame/0/0");
    let other = Fill::Pattern(hatch::Pattern::Grid);
    for held in [
        Edit::Refill { sheet: sid("a"), id: id.clone(), fill: other },
        Edit::Delete { sheet: sid("a"), id: id.clone() },
    ] {
        let said = r.refused(held);
        assert!(said.contains("follows its parts"), "{said}");
    }
    // Its pen is the person's, and stays when the drawing changes under it.
    let item = |r: &Rig| r.book.sheet(&sid("a")).unwrap().item(&iid("fill/frame/0/0")).unwrap().clone();
    let pen = Pen { size: Size::BOLD, ..item(&r).pen() };
    r.edit(vec![Edit::Restyle { sheet: sid("a"), id, pen }]);
    r.edit(vec![crate::linked::widen()]);
    assert!(r.recut());
    assert!(fills(&r)[0].1 != was && item(&r).pen() == pen);
}
