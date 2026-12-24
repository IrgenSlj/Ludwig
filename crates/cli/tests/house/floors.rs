//! Chapter 2, the floors: a bed in each ring of steel, travertine on it with open joints, the ceiling, and the roof's edge.

use crate::build::{House, ONCE, Outline, near};
use crate::survey::{Rect, Survey};
use serde_json::json;

/// A field of paving that fills its area, and how many stones it has each way.
struct Paving {
    name: &'static str,
    area: Rect,
    top: f64,
    count: [usize; 2],
}

impl Paving {
    /// One stone with its joint.
    fn stone(&self) -> [f64; 2] {
        let Rect(west, south, east, north) = self.area;
        [(east - west) / self.count[0] as f64, (north - south) / self.count[1] as f64]
    }
}

/// The house's two fields share its written count: as many stones of the written length as come nearest.
fn pavings(s: &Survey) -> [Paving; 3] {
    let (long, top) = (s.size("/written/paving/east_west"), s.size("/written/house/floor_z"));
    let up = s.counts("/written/paving/house")[1];
    let [porch, room] = s.porch_and_room();
    let in_house = |name, area: Rect| {
        let across = ((area.2 - area.0) / long).round() as usize;
        Paving { name, area, top, count: [across, up] }
    };
    let low = s.terrace().inset(s.size("/scaled/floor_edge/paving_inset"));
    let count = s.counts("/written/paving/terrace");
    [
        in_house("Porch paving", porch),
        in_house("Room paving", room),
        Paving { name: "Terrace paving", area: low, top: s.size("/written/terrace/floor_z"), count },
    ]
}

pub fn build(h: &mut House) {
    let (thick, joint) = (h.survey.size("/written/paving/thickness"), h.survey.size("/assumed/paving_joint"));
    let broad = h.survey.size("/scaled/channel/width");
    for (name, at) in [("Terrace", "terrace/floor_z"), ("House", "house/floor_z"), ("Ceiling", "house/ceiling_z")] {
        let level = h.survey.size(&format!("/written/{at}"));
        h.call("level", &json!({ "name": name, "level": level }));
    }
    h.figure("Floors");
    for (name, floor, edge) in [("House", "house", h.survey.house()), ("Terrace", "terrace", h.survey.terrace())] {
        let levels = (h.survey.girder(floor).0, h.survey.size(&format!("/written/{floor}/floor_z")) - thick);
        h.solid(&format!("{name} floor bed"), "slab", &Outline::Rect(edge.inset(broad)), None, levels, &ONCE);
    }
    for p in pavings(&h.survey) {
        let ([long, short], [across, up]) = (p.stone(), p.count);
        let one = Rect(p.area.0, p.area.1, p.area.0 + long, p.area.1 + short).inset(joint / 2.0);
        let at: Vec<_> =
            (0..up).flat_map(|j| (0..across).map(move |i| (long * i as f64, short * j as f64, 0.0))).collect();
        h.solid(p.name, "covering", &Outline::Rect(one), None, (p.top - thick, p.top), &at);
    }

    h.figure("Roof");
    let (edge, (under, top)) = (h.survey.house(), h.survey.roof());
    let ceiling = h.survey.size("/written/house/ceiling_z");
    for (name, area) in ["Porch ceiling", "Room ceiling"].into_iter().zip(h.survey.porch_and_room()) {
        h.solid(name, "covering", &Outline::Rect(area), None, (ceiling, under), &ONCE);
    }
    h.solid("Roof bed", "roof", &Outline::Rect(edge.inset(broad)), None, (under, top), &ONCE);

    // The edge: a plate on the steel, a face that stands proud of it, and a guard over the face's top.
    let size = |name: &str| h.survey.size(&format!("/scaled/roof_edge/{name}"));
    let ring = |name: &str| [format!("{name}/from"), format!("{name}/to")].map(|n| edge.inset(-size(&n)));
    let ([plate, face, guard], last) =
        (["plate", "face", "guard"].map(ring), h.survey.size("/written/house/cornice_z"));
    let (on, cap) = (top + size("plate/thickness"), last - size("guard/thickness"));
    let (foot, leg) = (top - size("face/below_steel_top"), last - size("guard/leg"));
    let roofing = (on, top + size("roofing_above_steel"));
    let mut rim = |name: &str, [inner, outer]: [Rect; 2], levels: (f64, f64)| {
        h.solid(name, "roof", &Outline::Rect(outer), Some(inner), levels, &ONCE);
    };
    rim("Cornice, plate", [plate[0], face[0]], (top, on));
    rim("Cornice, face", face, (foot, cap));
    rim("Cornice, guard", guard, (cap, last));
    rim("Cornice, guard's leg", [face[1], guard[1]], (leg, cap));
    h.solid("Roofing", "roof", &Outline::Rect(face[0]), None, roofing, &ONCE);
}

#[test]
fn the_floors_are_paved_as_the_survey_counts_them() {
    let mut h = House::new();
    build(&mut h);
    assert_eq!(
        h.rows(),
        ["describe", "extrude", "level", "new_figure", "rectangle"],
        "the commands this chapter proves"
    );
    let [thick, joint] = ["/written/paving/thickness", "/assumed/paving_joint"].map(|at| h.survey.size(at));
    let printed = ["/written/paving/east_west", "/written/paving/north_south"].map(|at| h.survey.size(at));
    let all = pavings(&h.survey);
    assert_eq!(all[0].count[0] + all[1].count[0], h.survey.counts("/written/paving/house")[0], "28 across");
    for (p, count) in all.iter().zip([8 * 14, 20 * 14, 20 * 11]) {
        let [long, short] = p.stone();
        for (stone, printed) in p.stone().into_iter().zip(printed) {
            assert!((stone - printed).abs() < 0.6 * 25.4, "{}: {stone}, printed {printed}", p.name);
        }
        assert_eq!(h.part(p.name).def.places.len(), count, "{}: one solid, stood so many times", p.name);
        let made = h.shape(p.name).measures;
        near(p.name, made.volume_mm3, (long - joint) * (short - joint) * thick);
        // The last stone ends where the field does, as the first begins.
        let last = h.origin(p.name, count - 1);
        near("east", p.area.2 - (made.max[0] + last[0]), made.min[0] - p.area.0);
        near("north", p.area.3 - (made.max[1] + last[1]), made.min[1] - p.area.1);
        near("the floor's level", h.levels(p.name)[1], p.top);
    }
    near("the bed carries it", h.levels("House floor bed")[1], h.levels("Room paving")[0]);
    near("the ceiling", h.levels("Room ceiling")[0], h.survey.size("/written/house/ceiling_z"));
    near("the top of the house", h.levels("Cornice, guard")[1], h.survey.size("/written/house/cornice_z"));
}
