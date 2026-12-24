//! The surveyed sizes, in mm.

use serde_json::Value;

pub struct Survey(Value);

pub fn mm(inches: f64) -> f64 {
    // To a thousandth, as a person would write it: the survey is sure to an eighth of an inch.
    (inches * 25_400.0).round() / 1000.0
}

impl Survey {
    pub fn read() -> Self {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/modeling/farnsworth-house.json");
        Self(serde_json::from_str(&std::fs::read_to_string(path).expect("the survey")).expect("JSON"))
    }

    fn at(&self, path: &str) -> &Value {
        self.0.pointer(path).unwrap_or_else(|| panic!("the survey has no {path}"))
    }

    /// A size, in mm.
    pub fn size(&self, path: &str) -> f64 {
        mm(self.at(path).as_f64().unwrap_or_else(|| panic!("{path} is no number")))
    }

    pub fn sizes(&self, path: &str) -> Vec<f64> {
        let list = self.at(path).as_array().unwrap_or_else(|| panic!("{path} is no list"));
        list.iter().map(|n| mm(n.as_f64().expect("a number"))).collect()
    }

    /// How many, each way.
    pub fn counts(&self, path: &str) -> [usize; 2] {
        [0, 1].map(|i| self.at(path)[i].as_u64().expect("a count") as usize)
    }

    pub fn points(&self, path: &str) -> Vec<(f64, f64)> {
        let count = self.at(path).as_array().expect("a list").len();
        let point = |i: usize| self.sizes(&format!("{path}/{i}"));
        (0..count).map(|i| (point(i)[0], point(i)[1])).collect()
    }
}

/// A rectangle on the plan: west, south, east, north.
#[derive(Clone, Copy, Debug)]
pub struct Rect(pub f64, pub f64, pub f64, pub f64);

impl Rect {
    pub fn inset(self, by: f64) -> Rect {
        Rect(self.0 + by, self.1 + by, self.2 - by, self.3 - by)
    }

    pub fn area(self) -> f64 {
        (self.2 - self.0) * (self.3 - self.1)
    }
}

impl Survey {
    /// The house's floor and roof, and the lower terrace, by their edges.
    pub fn house(&self) -> Rect {
        Rect(0.0, 0.0, self.size("/written/house/length"), self.size("/written/house/width"))
    }

    pub fn terrace(&self) -> Rect {
        let (x, y) = (self.sizes("/derived/terrace_x"), self.sizes("/derived/terrace_y"));
        Rect(x[0], y[0], x[1], y[1])
    }

    /// The levels a floor's ring of steel stands between, and the roof's.
    pub fn girder(&self, floor: &str) -> (f64, f64) {
        let top = self.size(&format!("/written/{floor}/floor_z")) - self.size("/scaled/floor_edge/steel_below_floor");
        (top - self.size("/written/house/girder_depth"), top)
    }

    pub fn roof(&self) -> (f64, f64) {
        let from = self.size("/written/house/ceiling_z") + self.size("/scaled/roof_edge/steel_above_ceiling");
        (from, from + self.size("/written/house/girder_depth"))
    }

    /// The middle of the west glass. The written chain ends at its outer face, as the other end does at the house's edge.
    pub fn west_glass(&self) -> f64 {
        self.size("/derived/entrance_glass_x") + self.size("/scaled/glazing/depth") / 2.0
    }

    /// The house's floor within its steel, west and east of the glass: where the paving lies, and the ceiling.
    pub fn porch_and_room(&self) -> [Rect; 2] {
        let all = self.house().inset(self.size("/scaled/floor_edge/paving_inset"));
        let (glass, half) = (self.west_glass(), self.size("/scaled/floor_edge/paving_gap_at_glass") / 2.0);
        [Rect(all.0, all.1, glass - half, all.3), Rect(glass + half, all.1, all.2, all.3)]
    }
}
