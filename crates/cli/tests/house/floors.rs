//! Chapter 2, the floors: a bed in each ring of steel, travertine slabs on it with open joints, the ceiling and the roof.

use crate::build::{House, Outline, near};
use crate::survey::Rect;

/// A paved floor, and how many slabs it has each way.
struct Paving {
    edge: Rect,
    /// The top of the floor.
    level: f64,
    across: usize,
    up: usize,
}

const FLOORS: [&str; 2] = ["House", "Terrace"];

fn paving(h: &House, floor: &str) -> Paving {
    let at = format!("/written/{}", floor.to_lowercase());
    let edge = if floor == "House" { h.survey.house() } else { h.survey.terrace() };
    let [across, up] = h.survey.counts(&format!("/written/paving/{}", floor.to_lowercase()));
    Paving { edge, level: h.survey.size(&format!("{at}/floor_z")), across, up }
}

/// One slab with its joint, east to west and north to south, its thickness, and the joint.
fn slab(h: &House) -> [f64; 4] {
    ["/written/paving/east_west", "/written/paving/north_south", "/written/paving/thickness", "/assumed/paving_joint"]
        .map(|at| h.survey.size(at))
}

pub fn build(h: &mut House) {
    let [wide, long, thick, joint] = slab(h);
    let deep = h.survey.size("/written/house/girder_depth");
    let broad = h.survey.size("/assumed/channel/width");
    h.figure("Floors");
    for name in FLOORS {
        let p = paving(h, name);
        let bed = Outline::Rect(p.edge.inset(broad));
        h.solid(
            &format!("{name} floor bed"),
            "slab",
            &bed,
            None,
            (p.level - deep, p.level - thick),
            &[(0.0, 0.0, 0.0)],
        );
        // The field of slabs lies in the middle; what is left is a margin all round.
        let (west, south) = (margin(p.edge.0, p.edge.2, wide, p.across), margin(p.edge.1, p.edge.3, long, p.up));
        let one = Rect(west, south, west + wide, south + long).inset(joint / 2.0);
        let at: Vec<_> =
            (0..p.up).flat_map(|j| (0..p.across).map(move |i| (wide * i as f64, long * j as f64, 0.0))).collect();
        h.solid(&format!("{name} paving"), "covering", &Outline::Rect(one), None, (p.level - thick, p.level), &at);
    }
    h.figure("Roof");
    let (edge, once) = (h.survey.house(), [(0.0, 0.0, 0.0)]);
    let within = Outline::Rect(edge.inset(broad));
    let (ceiling, roof) = (h.survey.size("/written/house/ceiling_z"), h.survey.sizes("/assumed/roof_girder_z"));
    h.solid("Ceiling", "covering", &within, None, (ceiling, roof[0]), &once);
    h.solid("Roof bed", "roof", &within, None, (roof[0], roof[1]), &once);
    let top = h.survey.size("/written/house/cornice_z");
    h.solid("Cornice", "roof", &Outline::Rect(edge), Some(edge.inset(broad)), (roof[1], top), &once);
}

fn margin(from: f64, to: f64, one: f64, count: usize) -> f64 {
    (from + to - one * count as f64) / 2.0
}

#[test]
fn the_floors_are_paved_as_the_survey_counts_them() {
    let mut h = House::new();
    build(&mut h);
    assert_eq!(h.rows(), ["describe", "extrude", "new_figure", "rectangle"], "the commands this chapter proves");
    let [wide, long, thick, joint] = slab(&h);
    let stone = (wide - joint) * (long - joint) * thick;
    for (name, count) in [("House", 392), ("Terrace", 220)] {
        let (paving, p) = (format!("{name} paving"), paving(&h, name));
        assert_eq!(h.part(&paving).def.places.len(), count, "{name}: one solid, stood {count} times");
        let made = h.shape(&paving).measures;
        near(&paving, made.volume_mm3, stone);
        // The first slab and the last stand as far from their edges, on both sides.
        let last = h.origin(&paving, count - 1);
        near("east and west", made.min[0] - p.edge.0, p.edge.2 - (made.max[0] + last[0]));
        near("north and south", made.min[1] - p.edge.1, p.edge.3 - (made.max[1] + last[1]));
        let ends = h.levels(&paving);
        near("the floor's level", ends[1], p.level);
        near("the bed carries it", h.levels(&format!("{name} floor bed"))[1], ends[0]);
    }
    near("the ceiling", h.levels("Ceiling")[0], h.survey.size("/written/house/ceiling_z"));
    near("the top of the house", h.levels("Cornice")[1], h.survey.size("/written/house/cornice_z"));
}
