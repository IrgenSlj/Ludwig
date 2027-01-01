//! The outline of a wall is moved by itself: its window goes along (V339, V358), be that a hole in the outline or a solid that
//! cuts the wall. What shapes another solid too stays, and so does what is locked.

use super::*;
use crate::rig::framed;
use ludwig_book::edit::Edit;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::part::{By, With};
use ludwig_sketchbook::gesture::Phase;

/// The [`rig`] with a window drawn in the leaf as well, beside the round hole that cuts it.
fn windowed() -> Rig {
    let mut r = rig();
    let (id, mut def) = (live(&r)[0].id(), live(&r)[0].def.clone());
    def.holes.push(ItemId("opening".into()));
    framed::commit(&mut r, vec![Edit::SetPart { id, def }]);
    r
}

/// Where the leaf, its hole and the two posts stand, and where the leaf's outline, its window and the line of its hole lie.
fn all(r: &Rig) -> Vec<[Point3; 2]> {
    let lines = [ItemId("outline".into()), ItemId("opening".into()), live(r)[1].def.outline.clone()];
    let flat = |line| ends(r, line).unwrap().map(|p| Point3::new(p.x, p.y, 0.0));
    (0..4).map(|n| stands(r, n)).chain(lines.iter().map(flat)).collect()
}

fn alike(got: &Rig, want: &Rig, by: f64) {
    for (n, (got, want)) in all(got).into_iter().zip(all(want)).enumerate() {
        assert!(got.iter().zip(want).all(|(p, q)| p.distance(q) < by), "{n}: {got:?} {want:?}");
    }
}

/// How many lines are shown elsewhere than where they lie, while something is on its way.
fn on_the_way(r: &mut Rig) -> usize {
    r.pad.take_scene().draft.unwrap().hidden.len()
}

#[test]
fn the_window_goes_with_the_outline_as_it_does_with_the_wall() {
    for (row, how) in [("move", r#""base":[0,0],"target":[300,-40]"#), ("rotate", r#""base":[70,20],"degrees":30"#)] {
        let (mut line, mut wall) = (windowed(), windowed());
        let before = (lines(&line), all(&line));
        let said = call(&mut line, row, &format!(r#"{{"items":["outline"],{how}}}"#));
        assert!(said.contains("takes along Hole"), "{row}: {said}");
        call(&mut wall, row, &format!(r#"{{"parts":["Leaf"],{how}}}"#));
        alike(&line, &wall, 1e-9);
        line.cmd(r#"{"do":"undo"}"#);
        assert_eq!((lines(&line), all(&line)), before, "{row}: one step back has all of it back");
    }
}

#[test]
fn a_mirrored_outline_has_its_window_on_the_other_side() {
    let mut r = windowed();
    let (hole, post) = (middle(&r, 1), middle(&r, 2));
    call(&mut r, "mirror", r#"{"items":["outline"],"base":[1000,0],"target":[1000,100]}"#);
    assert!(middle(&r, 1).distance(Point3::new(2000.0 - hole.x, hole.y, hole.z)) < 1e-9);
    assert_eq!(middle(&r, 2), post);
    let window = ends(&r, &ItemId("opening".into())).unwrap();
    assert_eq!(window[0].x, 2000.0 - 110.0);
}

#[test]
fn in_a_mirrored_wall_the_window_goes_the_way_the_wall_does() {
    let mut r = windowed();
    call(&mut r, "mirror", r#"{"parts":["Leaf"],"base":[5000,0],"target":[5000,100]}"#);
    let hole = |r: &Rig| {
        let (p, x, y, _) = live(r)[1].def.places[0].pose.axes().unwrap();
        let (_, u, v, _) = live(r)[0].def.places[0].pose.axes().unwrap();
        assert_eq!((x, y), (u, v), "it still lies as the wall does");
        let round = ends(r, &live(r)[1].def.outline).unwrap()[0];
        p + x * round.x + y * round.y
    };
    let was = hole(&r);
    call(&mut r, "move", r#"{"items":["outline"],"base":[0,0],"target":[300,40]}"#);
    assert!(
        hole(&r).distance(was + ludwig_book::Vec3::new(-300.0, 40.0, 0.0)) < 1e-9,
        "300 on in the wall is back here"
    );
}

#[test]
fn a_cut_shared_with_a_wall_that_stays_stays() {
    let mut r = windowed();
    let (hole, post) = (live(&r)[1].id(), live(&r)[2]);
    let (id, mut def) = (post.id(), post.def.clone());
    def.with.push(With { by: By::Cut, part: hole, kept: false });
    framed::commit(&mut r, vec![Edit::SetPart { id, def }]);
    let was = all(&r);
    let said = call(&mut r, "move", r#"{"items":["outline"],"base":[0,0],"target":[300,0]}"#);
    assert!(said.contains("Hole stays, for it shapes Post too"), "{said}");
    assert_eq!((stands(&r, 1), &all(&r)[6]), (was[1], &was[6]));
    assert_eq!(ends(&r, &ItemId("opening".into())).unwrap()[0].x, 410.0, "the window in the outline is its own");
}

#[test]
fn a_copy_of_the_outline_alone_takes_nothing_along() {
    let mut r = windowed();
    let was = all(&r);
    let said = call(&mut r, "copy", r#"{"items":["outline"],"base":[0,0],"target":[0,5000]}"#);
    assert!(said.contains("not copied, for it is made from more than these: Leaf"), "{said}");
    assert_eq!((all(&r), live(&r).len()), (was, 4));
}

#[test]
fn a_locked_window_stays_as_it_is_drawn_and_a_locked_cut_still_goes_with_its_wall() {
    let mut r = windowed();
    let walls = LayerId("locked".into());
    let round = live(&r)[1].def.outline.clone();
    let lay = |id: ItemId| Edit::Lay { sheet: sid("frame"), id, layer: Some(walls.clone()), own: Own::default() };
    let def = LayerDef::new("Locked".into());
    let edits = vec![
        Edit::AddLayer { id: walls.clone(), def: def.clone() },
        lay(ItemId("opening".into())),
        lay(round.clone()),
        Edit::SetLayer { id: walls.clone(), def: LayerDef { locked: true, ..def } },
    ];
    framed::commit(&mut r, edits);
    let lie = |r: &Rig| [&ItemId("opening".into()), &round].map(|id| ends(r, id));
    let was = lie(&r);
    call(&mut r, "move", r#"{"items":["outline"],"base":[0,0],"target":[300,0]}"#);
    assert_eq!(lie(&r), was);
    near(stands(&r, 1), at(300.0, 0.0));
}

#[test]
fn by_hand_the_window_goes_along_with_move_and_with_a_drag() {
    let mut typed = windowed();
    call(&mut typed, "move", r#"{"items":["outline"],"base":[0,0],"target":[300,400]}"#);
    let mut moved = windowed();
    moved.pick(Point2::new(1200.0, 700.0));
    moved.cmd(r#"{"do":"pick","tool":"move"}"#);
    moved.pick(Point2::new(5000.0, 5000.0));
    moved.ev(Phase::Move, moved.pad.viewport().to_screen(Point2::new(5200.0, 5200.0)));
    assert_eq!(on_the_way(&mut moved), 3);
    moved.pick(Point2::new(5300.0, 5400.0));
    alike(&moved, &typed, 1e-9);
    let mut dragged = windowed();
    let [from, to] =
        [Point2::new(1200.0, 700.0), Point2::new(1500.0, 1100.0)].map(|p| dragged.pad.viewport().to_screen(p));
    for (phase, at) in [(Phase::Move, from), (Phase::Down, from), (Phase::Move, to)] {
        dragged.ev(phase, at);
    }
    assert_eq!(on_the_way(&mut dragged), 3);
    dragged.ev(Phase::Up, to);
    alike(&dragged, &typed, 30.0);
}

/// A wall that is locked stays, and so does its window, also where the window is not locked itself.
#[test]
fn a_locked_wall_that_is_dragged_or_moved_keeps_its_window() {
    let mut r = windowed();
    let layer = LayerId("locked".into());
    let def = LayerDef::new("Locked".into());
    let edits = vec![
        Edit::AddLayer { id: layer.clone(), def: def.clone() },
        Edit::Lay {
            sheet: sid("frame"),
            id: ItemId("outline".into()),
            layer: Some(layer.clone()),
            own: Own::default(),
        },
        Edit::SetLayer { id: layer, def: LayerDef { locked: true, ..def } },
    ];
    framed::commit(&mut r, edits);
    let was = all(&r);
    let [from, to] = [Point2::new(1200.0, 700.0), Point2::new(1500.0, 1100.0)].map(|p| r.pad.viewport().to_screen(p));
    for (phase, at) in [(Phase::Move, from), (Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
        r.ev(phase, at);
    }
    assert_eq!(all(&r), was, "by a drag");
    r.pick(Point2::new(1200.0, 700.0));
    r.cmd(r#"{"do":"pick","tool":"move"}"#);
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5300.0, 5400.0));
    assert_eq!(all(&r), was, "by Move");
}
