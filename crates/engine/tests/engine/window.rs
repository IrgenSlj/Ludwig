//! A window over a 3D view: to the right it takes the solids that lie wholly in it, to the left those it touches.

use crate::linked::{Rig, iid, sid};
use crate::sight::{from, nested, posts};
use ludwig_book::edit::Edit;
use ludwig_book::hit::Window;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::section::Side;
use ludwig_engine::view::{From, View};
use ludwig_geometry::DVec3;
use ludwig_math::vec::Point2;

/// What is taken from one place of the model to another, as they show.
fn taken(r: &Rig, view: &View, [a, b]: [DVec3; 2]) -> Vec<String> {
    let [from, to] = [a, b].map(|at| view.screen(at)).map(|[x, y]| Point2::new(x, y));
    view.within(r.solids.parts(), &Window { from, to }).into_iter().map(|(part, _)| part.0).collect()
}

#[test]
fn to_the_right_it_takes_what_lies_wholly_in_it_and_to_the_left_what_it_touches() {
    let r = posts();
    // The plan: the square post from 0 to 200, the round one from 850 to 1150.
    let view = from(&r, From::Side(Side::Top));
    let at = |x: f64, y: f64| DVec3::new(x, y, 3000.0);
    let all = ["square", "round"];
    assert_eq!(taken(&r, &view, [at(-50.0, -100.0), at(1200.0, 300.0)]), all);
    assert_eq!(taken(&r, &view, [at(-50.0, -100.0), at(1000.0, 300.0)]), all[..1], "the round one is cut");
    assert_eq!(taken(&r, &view, [at(1000.0, 300.0), at(-50.0, -100.0)]), all, "to the left that is enough");
    assert_eq!(taken(&r, &view, [at(800.0, 300.0), at(300.0, -100.0)]), all[..0], "between the two");
    let amid = [at(120.0, 120.0), at(80.0, 80.0)];
    assert_eq!(taken(&r, &view, amid), all[..1], "a window in the middle of a face touches it");
}

#[test]
fn where_no_faces_are_painted_a_window_touches_lines_alone() {
    let r = nested();
    let mut view = from(&r, From::Side(Side::Front));
    let at = |x: f64, z: f64| DVec3::new(x, 0.0, z);
    let round = [at(1800.0, 900.0), at(1200.0, 2100.0)];
    assert_eq!(taken(&r, &view, round), ["small", "large"], "a face is touched");
    view.bare(true);
    assert_eq!(taken(&r, &view, round), ["small"], "the box around it has no line there");
    assert_eq!(
        taken(&r, &view, [at(1600.0, 1400.0), at(1400.0, 1200.0)]),
        [""; 0],
        "nor has any in the middle of the small one"
    );
    assert_eq!(
        taken(&r, &view, [at(100.0, 1400.0), at(-100.0, 1200.0)]),
        ["large"],
        "a window across a line of it takes it"
    );
    assert_eq!(taken(&r, &view, [round[1], round[0]]), ["small"], "to the right as ever what lies wholly in it");
}

#[test]
fn each_place_of_a_part_is_taken_alone_and_one_behind_another_too() {
    let r = Rig::new();
    let view = from(&r, From::Perspective);
    let [w, h] = [800.0, 600.0];
    let whole = Window { from: Point2::new(0.0, 0.0), to: Point2::new(w, h) };
    let all = view.within(r.solids.parts(), &whole);
    let places: Vec<u32> = all.iter().map(|(_, place)| place.0).collect();
    assert_eq!(places, [0, 1, 2, 3, 4, 5], "each frame by itself");
    let half = Window { from: Point2::new(w, h), to: Point2::new(w - 1.0, 0.0) };
    assert_eq!(view.within(r.solids.parts(), &half), vec![], "nothing shows at the very edge");
}

#[test]
fn what_lies_on_a_hidden_layer_is_neither_taken_nor_measured_by() {
    let mut r = posts();
    let layer = LayerId("columns".into());
    let def = LayerDef::new("Columns".into());
    r.edit(vec![
        Edit::AddLayer { id: layer.clone(), def: def.clone() },
        Edit::Lay { sheet: sid("plan"), id: iid("round"), layer: Some(layer.clone()), own: Own::default() },
    ]);
    let view = from(&r, From::Side(Side::Top));
    let over = view.screen(DVec3::new(1000.0, 100.0, 3000.0));
    let whole = [DVec3::new(-900.0, -900.0, 3000.0), DVec3::new(1900.0, 900.0, 3000.0)];
    assert_eq!(view.pick(r.solids.parts(), over).unwrap().part.0, "round");
    let built = r.edit(vec![Edit::SetLayer { id: layer.clone(), def: LayerDef { hidden: true, ..def.clone() } }]);
    assert!(built.is_empty(), "nothing is made again");
    assert!(view.pick(r.solids.parts(), over).is_none());
    assert!(view.caught(r.solids.parts(), over, 400.0).is_none_or(|c| c.at[0] < 500.0));
    assert_eq!(taken(&r, &view, whole), ["square"]);
    assert!(from(&r, From::Side(Side::Top)).px_per_mm() > view.px_per_mm(), "the view fits what is seen");
    r.edit(vec![Edit::SetLayer { id: layer.clone(), def: LayerDef { faded: true, ..def.clone() } }]);
    assert!(view.pick(r.solids.parts(), over).is_none(), "faded, a hand goes past it");
    assert_eq!(taken(&r, &view, whole), ["square"]);
    r.edit(vec![Edit::SetLayer { id: layer, def }]);
    assert_eq!(taken(&r, &view, whole), ["square", "round"]);
}
