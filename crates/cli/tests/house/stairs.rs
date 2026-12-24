//! Chapter 5, the stairs: treads that float over two bars, the bars drawn on a section through them; and what serves the
//! house, the shaft below it and the hoods on its roof.

use crate::build::{House, ONCE, Outline, near};
use crate::survey::{Rect, Survey};

/// A flight that goes down southwards from a face of the building. Lengths count from that face, levels as the house's do.
struct Flight {
    name: &'static str,
    face: f64,
    /// The level it starts from, and how far below that its first tread lies.
    top: f64,
    first: f64,
    /// The first tread's own length, for a landing.
    landing: Option<f64>,
    treads: usize,
    run: f64,
    riser: f64,
    over: f64,
}

/// What both flights have: the tread, the plate under it, and the bars.
struct Parts {
    thick: f64,
    plate: f64,
    inset: f64,
    depth: f64,
    foot: f64,
    post: f64,
}

impl Flight {
    fn both(s: &Survey) -> [Flight; 2] {
        let flight = |name, at: &str, face: f64, top: f64, landing: Option<f64>| {
            let size = |n: &str| s.size(&format!("/scaled/{at}/{n}"));
            let (run, riser, over) = (size("tread_run"), size("riser"), size("tread_over"));
            let first = if landing.is_some() { 0.0 } else { riser };
            Flight {
                name,
                face,
                top,
                first,
                landing,
                treads: s.count(&format!("/scaled/{at}/treads")),
                run,
                riser,
                over,
            }
        };
        let landing = Some(s.size("/scaled/upper_stair/landing_run"));
        [
            flight("Upper stair", "upper_stair", s.house().1, s.size("/written/house/floor_z"), landing),
            flight("Lower stair", "lower_stair", s.terrace().1, s.size("/written/terrace/floor_z"), None),
        ]
    }

    /// Where a tread begins, and its top.
    fn tread(&self, n: usize) -> (f64, f64) {
        let begins = match self.landing {
            Some(_) if n == 0 => 0.0,
            Some(long) => long + self.run * (n - 1) as f64,
            None => self.run * n as f64,
        };
        (begins, self.top - self.first - self.riser * n as f64)
    }

    /// The upper edge of the bars slopes along the inner corners of the treads' plates.
    fn slope(&self, p: &Parts, at: f64) -> f64 {
        let (begins, top) = self.tread(1);
        top - p.thick - p.plate - (at - begins) * self.riser / self.run
    }

    /// One bar with its posts, as the section shows it: down along the top, back along the underside.
    fn bar(&self, p: &Parts) -> Vec<(f64, f64)> {
        let under = |n: usize| self.tread(n).1 - p.thick - p.plate;
        let mut edge = Vec::new();
        // Level under a landing, as far as the slope comes up to it.
        let level = self.landing.map(|_| (self.tread(1).0 - self.run, under(0)));
        edge.push((0.0, level.map_or(self.slope(p, 0.0), |l| l.1)));
        edge.extend(level);
        // A post below the middle of each step; the lower flight's last tread lies on the bars' foot instead.
        let (first, _) = self.tread(1);
        let steps = self.treads - usize::from(self.landing.is_none());
        for n in 0..steps {
            let middle = first + self.run * (n as f64 - 0.5);
            let (a, b) = (middle - p.post / 2.0, middle + p.post / 2.0);
            edge.extend([(a, self.slope(p, a)), (a, under(n)), (b, under(n)), (b, self.slope(p, b))]);
        }
        let along = self.run / self.riser;
        let foot = if self.landing.is_some() {
            // It ends on the floor below.
            let end = first + self.slope(p, first) * along;
            edge.push((end, 0.0));
            0.0
        } else {
            let (last, _) = self.tread(steps);
            let end = last + (self.run + p.post) / 2.0;
            let foot = under(steps) - p.foot;
            edge.extend([(last, under(steps)), (end, under(steps)), (end, foot)]);
            foot
        };
        // The underside runs `depth` below, level and sloping as the top does.
        edge.push((first + (self.slope(p, first) - p.depth - foot) * along, foot));
        edge.extend(level.map(|(x, z)| (x, z - p.depth)));
        edge.push((0.0, edge[0].1 - p.depth));
        // The upper flight's last post ends just where the slope meets the floor.
        edge.dedup_by(|a, b| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-6);
        edge
    }
}

impl Parts {
    fn of(s: &Survey) -> Self {
        let size = |n: &str| s.size(&format!("/scaled/{n}"));
        Self {
            thick: size("tread/thickness"),
            plate: size("tread/plate"),
            inset: size("tread/plate_inset"),
            depth: size("stringer/depth"),
            foot: size("stringer/foot"),
            post: size("stringer/post"),
        }
    }
}

pub fn build(h: &mut House) {
    let (p, sides) = (Parts::of(&h.survey), h.survey.sizes("/derived/stairs_x"));
    let flights = Flight::both(&h.survey);
    h.figure("Stairs");
    for f in &flights {
        // A slab and its plate at each step; a landing is a slab of its own.
        let mut slabs = |name: String, long: f64, from: usize, to: usize| {
            let (begins, top) = f.tread(from);
            let plan = Rect(sides[0], f.face - begins - long, sides[1], f.face - begins);
            let steps: Vec<_> = (0..to - from).map(|n| (0.0, -f.run * n as f64, -f.riser * n as f64)).collect();
            let under = top - p.thick;
            h.solid(&name, "stair", &Outline::Rect(plan), None, (under, top), &steps);
            let plate = Outline::Rect(plan.inset(p.inset));
            h.solid(&format!("{name}, plate"), "stair", &plate, None, (under - p.plate, under), &steps);
        };
        if let Some(long) = f.landing {
            slabs(format!("{}, landing", f.name), long, 0, 1);
        }
        slabs(format!("{}, treads", f.name), f.run + f.over, usize::from(f.landing.is_some()), f.treads);
    }
    // The bars are drawn from the side, on a section through the middle of the stairs.
    let middle = (sides[0] + sides[1]) / 2.0;
    let face = flights[0].face;
    h.section("Section through the stairs", (middle, face), (middle, h.survey.terrace().1 * 1.5));
    let (inside, wide) = (h.survey.size("/scaled/stringer/inside"), h.survey.size("/assumed/stringer_thickness"));
    let both = [(sides[0] + inside + wide, face, 0.0), (sides[1] - inside, face, 0.0)];
    for f in &flights {
        let bar = f.bar(&p).into_iter().map(|(x, z)| (face - f.face + x, z)).collect();
        h.solid(&format!("{}, bars", f.name), "stair", &Outline::Corners(bar), None, (0.0, wide), &both);
    }

    h.figure("Services");
    for (name, b) in h.survey.boxes("/scaled/services") {
        let role = if name == "Utility shaft" { "wall" } else { "roof" };
        h.solid(&name, role, &Outline::Rect(b.plan), None, (b.from, b.to), &ONCE);
    }
}

#[test]
fn the_stairs_go_down_as_the_survey_has_them() {
    let mut h = House::new();
    build(&mut h);
    let rows = ["describe", "extrude", "new_figure", "polyline", "rectangle", "section"];
    assert_eq!(h.rows(), rows, "the commands this chapter proves");
    let p = Parts::of(&h.survey);
    let [upper, lower] = Flight::both(&h.survey);
    let floor = h.survey.size("/written/house/floor_z");
    near("the landing lies level with the floor", h.levels("Upper stair, landing")[1], floor);
    near("five equal risers to the terrace", upper.riser * upper.treads as f64, floor);
    for (f, count, run) in [(&upper, 4, "upper_run"), (&lower, 4, "lower_run")] {
        let treads = format!("{}, treads", f.name);
        assert_eq!(h.part(&treads).def.places.len(), count, "{treads}");
        let made = h.shape(&treads).measures;
        near("as wide as written", made.max[0] - made.min[0], h.survey.size("/written/stairs/width"));
        let written = h.survey.size(&format!("/written/stairs/{run}"));
        let ends = f.face - (made.min[1] + h.origin(&treads, count - 1)[1]);
        assert!((ends - written).abs() <= 25.4, "{treads} end at {ends}, written {written}");

        // Two bars of one profile, which bear the highest plate and are as thick as their volume over the drawing.
        let (bars, drawn) = (format!("{}, bars", f.name), f.bar(&p));
        assert_eq!(h.part(&bars).def.places.len(), 2, "{bars}");
        let profile: f64 = (0..drawn.len())
            .map(|i| (drawn[i], drawn[(i + 1) % drawn.len()]))
            .map(|(a, b)| (a.0 * b.1 - b.0 * a.1) / 2.0)
            .sum();
        let wide = h.survey.size("/assumed/stringer_thickness");
        let made = h.shape(&bars).measures;
        near(&bars, made.volume_mm3, profile.abs() * wide);
        near("the bars reach the first plate", made.max[1], f.tread(0).1 - p.thick - p.plate);
    }
    near("the upper bars stand on the terrace", h.shape("Upper stair, bars").measures.min[1], 0.0);
    let shaft = h.levels("Utility shaft");
    near("the shaft meets the floor's steel", shaft[1], h.survey.girder("house").0);
}
