//! A window over a 3D view: to the right it takes the solids that lie wholly in it, to the left those it touches.

use crate::linked::Rig;
use crate::sight::{from, posts};
use ludwig_book::hit::Window;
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
    let view = from(&r, From::Top);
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
