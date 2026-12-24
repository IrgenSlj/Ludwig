//! Chapter 5, the core and the wardrobe: walls cut open for their doors, cabinets, a bath hollowed out, and the block that
//! reaches the ceiling.

use crate::build::{House, ONCE, Outline, near};
use crate::survey::{Box3, Rect};
use serde_json::json;

/// Stands a box of the core's own places in the house, once or at each step east.
fn stand(h: &mut House, name: &str, role: &str, b: Box3, steps: &[f64]) {
    let (corner, floor) = (h.survey.sizes("/scaled/core_min"), h.survey.size("/written/house/floor_z"));
    let plan = Outline::Rect(b.plan.moved(corner[0], corner[1]));
    let at: Vec<_> = steps.iter().map(|x| (*x, 0.0, 0.0)).collect();
    h.solid(name, role, &plan, None, (floor + b.from, floor + b.to), &at);
}

fn cuboid(h: &House, name: &str) -> Box3 {
    h.survey.cuboid(&format!("/scaled/core/{name}"))
}

pub fn build(h: &mut House) {
    h.figure("Core");
    for (group, role) in [("walls", "wall"), ("cabinets", "furniture")] {
        for sure in ["scaled", "assumed"] {
            for (name, b) in h.survey.boxes(&format!("/{sure}/core/{group}")) {
                let again = format!("/scaled/core/again/{name}");
                let steps = if h.survey.has(&again) { vec![0.0, h.survey.size(&again)] } else { vec![0.0] };
                stand(h, &name, role, b, &steps);
            }
        }
    }
    // A bathroom's door in each side wall; both walls are one solid, so one cut opens both.
    let opening = cuboid(h, "door_opening");
    stand(h, "Door opening", "opening", opening, &[0.0]);
    h.combine("subtract", "Side walls", "Door opening");

    let all = cuboid(h, "panels/box");
    let count = h.survey.count("/scaled/core/panels/count");
    let (wide, joint) = ((all.plan.2 - all.plan.0) / count as f64, h.survey.size("/assumed/core/panel_joint") / 2.0);
    let one = Rect(all.plan.0 + joint, all.plan.1, all.plan.0 + wide - joint, all.plan.3);
    let steps: Vec<f64> = (0..count).map(|i| wide * i as f64).collect();
    stand(h, "Panels", "furniture", Box3 { plan: one, ..all }, &steps);

    let (bath, wall) = (cuboid(h, "bath"), h.survey.size("/assumed/core/bath_wall"));
    stand(h, "Bath", "furniture", bath, &[0.0]);
    h.change("shell", "Bath", json!({ "thick": wall, "open": ["front"] }));

    let (block, low) = (cuboid(h, "block"), cuboid(h, "low_block"));
    stand(h, "Block to the ceiling", "wall", block, &[0.0]);
    stand(h, "Low block", "wall", low, &[0.0]);
    h.combine("union", "Block to the ceiling", "Low block");

    h.figure("Wardrobe");
    let (plan, foot) = (wardrobe(h), h.survey.size("/assumed/wardrobe_foot"));
    let floor = h.survey.size("/written/house/floor_z");
    let top = h.survey.size("/written/wardrobe/top_z");
    h.solid("Wardrobe", "furniture", &Outline::Rect(plan), None, (floor + foot, top), &ONCE);
    h.solid("Wardrobe, foot", "furniture", &Outline::Rect(plan.inset(foot)), None, (floor, floor + foot), &ONCE);
}

/// It stands lengthwise north to south.
fn wardrobe(h: &House) -> Rect {
    let at = h.survey.sizes("/scaled/wardrobe_min");
    let [long, wide] = ["length", "width"].map(|n| h.survey.size(&format!("/written/wardrobe/{n}")));
    Rect(at[0], at[1], at[0] + wide, at[1] + long)
}

#[test]
fn the_core_is_as_long_and_as_high_as_the_survey_writes_it() {
    let mut h = House::new();
    build(&mut h);
    let rows = ["describe", "extrude", "new_figure", "rectangle", "shell", "subtract", "union"];
    assert_eq!(h.rows(), rows, "the commands this chapter proves");
    let [long, wide, top] = ["length", "width", "top_z"].map(|n| h.survey.size(&format!("/written/core/{n}")));
    let walls = h.shape("Side walls").measures;
    let again = h.origin("Side walls", 1)[0] - h.origin("Side walls", 0)[0];
    near("the core's length", again + walls.max[0] - walls.min[0], long);
    near("its width", walls.max[1] - walls.min[1], wide);
    near("its top", h.levels("Side walls")[1], top);
    near(
        "the block reaches the ceiling",
        h.levels("Block to the ceiling")[1],
        h.survey.size("/written/house/ceiling_z"),
    );

    // What the commands took away and put together, by its volume.
    let (wall, door) = (h.survey.cuboid("/scaled/core/walls/Side walls"), cuboid(&h, "door_opening"));
    let hole = (wall.plan.2 - wall.plan.0) * (door.plan.3 - door.plan.1) * door.to;
    near("a wall less its door", walls.volume_mm3, wall.volume() - hole);
    let (bath, thick) = (cuboid(&h, "bath"), h.survey.size("/assumed/core/bath_wall"));
    let hollow = bath.plan.inset(thick).area() * (bath.to - bath.from - thick);
    near("the bath less its hollow", h.shape("Bath").measures.volume_mm3, bath.volume() - hollow);
    let (block, low) = (cuboid(&h, "block"), cuboid(&h, "low_block"));
    let shared = (block.plan.2 - block.plan.0) * (low.plan.3 - low.plan.1) * (low.to - low.from);
    let joined = h.shape("Block to the ceiling").measures.volume_mm3;
    near("the two blocks are one", joined, block.volume() + low.volume() - shared);

    // Along the kitchen and along a side wall, the parts stand where the printed chains have them, to the chains' own inch.
    let inch = 25.4;
    let mut at = h.survey.sizes("/scaled/core_min")[0];
    let written = h.survey.sizes("/written/chains/5/parts");
    let kitchen = ["Side walls", "Tall cupboard, west", "Counter", "Tall cupboard, east"];
    for (name, part) in kitchen.into_iter().zip(&written) {
        let from = h.shape(name).measures.min[0];
        assert!((from - at).abs() <= inch, "{name} begins at {from}, written {at}");
        at += part;
    }
    let side = h.survey.sizes("/written/chains/4/parts");
    assert!((door.plan.1 - side[2]).abs() <= inch && (door.plan.3 - door.plan.1 - side[1]).abs() <= inch, "the door");

    let teak = h.shape("Wardrobe").measures;
    near("the wardrobe", teak.max[1] - teak.min[1], h.survey.size("/written/wardrobe/length"));
}
