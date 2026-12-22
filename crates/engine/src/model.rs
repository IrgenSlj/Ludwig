//! The persisted document: exact modelling intent only. Shapes, meshes and
//! measurements are derived from it and never stored.
//!
//! A [`Document`] may hold invalid values while a command is being checked;
//! [`Document::validate`] is the single gate that turns it into geometry the
//! kernel can build.

use std::collections::HashSet;
use std::fmt;

use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve2, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

mod array;
pub use array::{ArraySpec, MAX_ARRAY};

/// Schema tag written into every saved document.
pub const SCHEMA: &str = "ludwig.document/1";

/// Stable entity identity. Allocated once, never reused, survives save/reopen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub u64);

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// A rejected command or document. `code` is stable for clients to match.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub detail: String,
}

impl CommandError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for CommandError {}

/// Modelling policy applied before any kernel call.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Policy {
    /// Coincidence tolerance for profile closure and intersection, mm.
    pub coincidence_tol_mm: f64,
    /// A cut boundary closer than this to another boundary is rejected, mm.
    pub near_coincident_reject_band_mm: f64,
}

impl Default for Policy {
    fn default() -> Self {
        Self { coincidence_tol_mm: 1e-3, near_coincident_reject_band_mm: 0.1 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveSpec {
    Line { from: [f64; 2], to: [f64; 2] },
    Arc { from: [f64; 2], to: [f64; 2], center: [f64; 2], radius: f64, ccw: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentSpec {
    pub id: String,
    pub curve: CurveSpec,
}

/// The outer boundary of a part in its XY plane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outer {
    /// Rectangle `width` × `spring` with a circular segment of height `rise`
    /// on top; `rise = 0` is a plain rectangle. Origin at the lower left.
    Arched { width_mm: f64, spring_mm: f64, rise_mm: f64 },
    /// Any closed loop of lines and arcs.
    Segments { segments: Vec<SegmentSpec> },
}

impl Outer {
    /// The exact segments this outline stands for. Errors are value errors;
    /// closure and self-intersection are checked by [`Profile::new`].
    pub fn segments(&self) -> Result<Vec<Segment>, CommandError> {
        match self {
            Self::Segments { segments } => Ok(segments.iter().map(segment).collect()),
            &Self::Arched { width_mm: w, spring_mm: s, rise_mm: r } => {
                for (name, v) in [("width_mm", w), ("spring_mm", s)] {
                    if !(v.is_finite() && v > 0.0) {
                        return Err(CommandError::new("non_positive", format!("{name} {v} must be > 0")));
                    }
                }
                if !(r.is_finite() && r >= 0.0) {
                    return Err(CommandError::new("non_positive", format!("rise_mm {r} must be >= 0")));
                }
                if r > w / 2.0 {
                    return Err(CommandError::new(
                        "rise_too_high",
                        format!("rise {r} mm exceeds half the width ({} mm), the semicircle", w / 2.0),
                    ));
                }
                let (bl, br, tr, tl) = (DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, s), DVec2::new(0.0, s));
                let crown = if r == 0.0 {
                    Curve2::Line { from: tr, to: tl }
                } else {
                    let radius = (w * w / 4.0 + r * r) / (2.0 * r);
                    Curve2::Arc { from: tr, to: tl, center: DVec2::new(w / 2.0, s + r - radius), radius, ccw: true }
                };
                let seg = |id: &str, curve| Segment { id: SegmentId::new(id), curve };
                Ok(vec![
                    seg("base", Curve2::Line { from: bl, to: br }),
                    seg("right", Curve2::Line { from: br, to: tr }),
                    seg("crown", crown),
                    seg("left", Curve2::Line { from: tl, to: bl }),
                ])
            }
        }
    }
}

fn v2(p: [f64; 2]) -> DVec2 {
    DVec2::new(p[0], p[1])
}

fn segment(s: &SegmentSpec) -> Segment {
    let curve = match s.curve {
        CurveSpec::Line { from, to } => Curve2::Line { from: v2(from), to: v2(to) },
        CurveSpec::Arc { from, to, center, radius, ccw } => {
            Curve2::Arc { from: v2(from), to: v2(to), center: v2(center), radius, ccw }
        }
    };
    Segment { id: SegmentId::new(s.id.clone()), curve }
}

/// A rectangular through-opening in part coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    pub id: EntityId,
    pub min: [f64; 2],
    pub max: [f64; 2],
}

/// Shared definition: outline extruded along +Z by `depth_mm`, minus openings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: EntityId,
    pub name: String,
    pub outer: Outer,
    pub depth_mm: f64,
    pub openings: Vec<Opening>,
    /// Parametric grid intent. Older files may hold only the ordered occurrences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array: Option<ArraySpec>,
}

/// One placed occurrence of a part. Axes are the columns of a rigid basis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: EntityId,
    pub part: EntityId,
    pub axes: [[f64; 3]; 3],
    pub origin: [f64; 3],
}

impl Instance {
    const XY_AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    pub fn translated(id: EntityId, part: EntityId, origin: [f64; 3]) -> Self {
        Self { id, part, axes: Self::XY_AXES, origin }
    }

    pub fn placement(&self) -> Result<Placement, CommandError> {
        let v = |a: [f64; 3]| DVec3::from_array(a);
        Placement::from_axes(v(self.axes[0]), v(self.axes[1]), v(self.axes[2]), v(self.origin))
            .map_err(|e| CommandError::new(e.code(), format!("instance {}: {e}", self.id)))
    }
}

/// The whole persisted model. Units are millimetres throughout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub schema: String,
    pub length_unit: String,
    pub policy: Policy,
    pub parts: Vec<Part>,
    pub instances: Vec<Instance>,
    /// Next unallocated entity id; ids are never reused.
    pub next_id: u64,
}

/// Exact inputs for building one part.
#[derive(Debug, Clone, PartialEq)]
pub struct PartGeometry {
    pub outer: Profile,
    pub depth: PositiveDepthMm,
    /// In opening order; each segment is named `opening<id>.<side>`.
    pub openings: Vec<Profile>,
}

impl Document {
    /// An empty millimetre document.
    pub fn empty() -> Self {
        Self {
            schema: SCHEMA.into(),
            length_unit: "mm".into(),
            policy: Policy::default(),
            parts: Vec::new(),
            instances: Vec::new(),
            next_id: 1,
        }
    }

    pub(crate) fn allocate(&mut self) -> Result<EntityId, CommandError> {
        let id = EntityId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| CommandError::new("entity_ids_exhausted", "no remaining entity ids"))?;
        Ok(id)
    }

    pub fn part(&self, id: EntityId) -> Result<&Part, CommandError> {
        self.parts.iter().find(|p| p.id == id).ok_or_else(|| CommandError::new("unknown_part", format!("no part {id}")))
    }

    pub fn part_mut(&mut self, id: EntityId) -> Result<&mut Part, CommandError> {
        self.parts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| CommandError::new("unknown_part", format!("no part {id}")))
    }

    /// Checks the whole document. Called after every command and on load;
    /// a document that fails is never committed.
    pub fn validate(&self) -> Result<(), CommandError> {
        if self.schema != SCHEMA {
            return Err(CommandError::new("unsupported_schema", format!("{:?}, expected {SCHEMA:?}", self.schema)));
        }
        if self.length_unit != "mm" {
            return Err(CommandError::new("unsupported_unit", format!("length unit {:?}", self.length_unit)));
        }
        let p = self.policy;
        if !(p.coincidence_tol_mm > 0.0 && p.near_coincident_reject_band_mm >= p.coincidence_tol_mm) {
            return Err(CommandError::new("invalid_policy", format!("{p:?}")));
        }
        let mut ids = HashSet::new();
        let all =
            self.parts.iter().map(|p| p.id).chain(self.parts.iter().flat_map(|p| p.openings.iter().map(|o| o.id)));
        for id in all.chain(self.instances.iter().map(|i| i.id)) {
            if id.0 >= self.next_id || !ids.insert(id) {
                return Err(CommandError::new("bad_entity_id", format!("{id} is duplicated or unallocated")));
            }
        }
        for part in &self.parts {
            self.geometry(part)?;
            if let Some(array) = part.array {
                array.validate()?;
                let instances: Vec<_> = self.instances.iter().filter(|i| i.part == part.id).collect();
                if !array.matches(&instances) {
                    return Err(CommandError::new(
                        "bad_array",
                        format!("part {}: grid and occurrences disagree", part.id),
                    ));
                }
            }
        }
        for inst in &self.instances {
            self.part(inst.part)?;
            inst.placement()?;
        }
        Ok(())
    }

    /// Validated exact inputs for `part`.
    pub fn geometry(&self, part: &Part) -> Result<PartGeometry, CommandError> {
        let ctx =
            |e: CommandError| CommandError::new(e.code, format!("part {} ({}): {}", part.id, part.name, e.detail));
        self.part_geometry(part).map_err(ctx)
    }

    fn part_geometry(&self, part: &Part) -> Result<PartGeometry, CommandError> {
        let tol = self.policy.coincidence_tol_mm;
        let outer =
            Profile::new(part.outer.segments()?, tol).map_err(|e| CommandError::new(e.code(), e.to_string()))?;
        let depth = PositiveDepthMm::from_mm(part.depth_mm).map_err(|e| CommandError::new(e.code(), e.to_string()))?;
        let mut openings = Vec::with_capacity(part.openings.len());
        for o in &part.openings {
            let rect = Profile::rectangle(&format!("opening{}", o.id.0), v2(o.min), v2(o.max), tol)
                .map_err(|e| CommandError::new(e.code(), format!("opening {}: {e}", o.id)))?;
            openings.push(rect);
        }
        check_region(&outer, &openings, |i| format!("opening {}", part.openings[i].id), self.policy)?;
        Ok(PartGeometry { outer, depth, openings })
    }
}

/// Checks that each hole lies inside the outline and clear of the others, `called` giving a hole's name in a refusal.
/// Boundaries a band apart do not cross, so one point of each settles which side of the other it lies on.
pub(crate) fn check_region(
    outer: &Profile,
    holes: &[Profile],
    called: impl Fn(usize) -> String,
    policy: Policy,
) -> Result<(), CommandError> {
    let (tol, band) = (policy.coincidence_tol_mm, policy.near_coincident_reject_band_mm);
    let starts = |p: &Profile| p.segments().iter().map(|s| s.curve.start()).collect::<Vec<_>>();
    // Most pairs of holes are settled by their boxes; only near ones are compared curve by curve.
    let reach: Vec<_> = holes.iter().map(reach).collect();
    let apart = |a: &(DVec2, DVec2), b: &(DVec2, DVec2), by: f64| {
        (a.0 - b.1).max_element() > by || (b.0 - a.1).max_element() > by
    };
    for (i, hole) in holes.iter().enumerate() {
        if !starts(hole).iter().all(|&c| outer.contains_point(c)) {
            return Err(CommandError::new("cut_not_inside", format!("{} is not inside the outline", called(i))));
        }
        let c = outer.clearance_to(hole, tol);
        if c.distance_mm < band {
            return Err(CommandError::new(
                "near_coincident_cut",
                format!("{} is {:.4} mm from the outline, inside the {band} mm reject band", called(i), c.distance_mm),
            ));
        }
        for (other, far) in holes[..i].iter().zip(&reach) {
            if apart(&reach[i], far, band) {
                continue;
            }
            let within = |a: &Profile, b: &Profile| a.contains_point(starts(b)[0]);
            if hole.clearance_to(other, tol).distance_mm < band || within(hole, other) || within(other, hole) {
                return Err(CommandError::new(
                    "openings_too_close",
                    format!("{} overlaps or is within {band} mm of another opening", called(i)),
                ));
            }
        }
    }
    Ok(())
}

/// A box that holds the whole boundary; an arc counts as its full circle.
fn reach(p: &Profile) -> (DVec2, DVec2) {
    let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
    for s in p.segments() {
        let (a, b) = match s.curve {
            Curve2::Line { from, to } => (from.min(to), from.max(to)),
            Curve2::Arc { center, radius, .. } => (center - radius, center + radius),
        };
        (lo, hi) = (lo.min(a), hi.max(b));
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arched_outline_matches_the_fixture_profile() {
        let segs = Outer::Arched { width_mm: 1200.0, spring_mm: 1450.0, rise_mm: 150.0 }.segments().unwrap();
        let Curve2::Arc { center, radius, .. } = segs[2].curve else { panic!("crown is an arc") };
        assert!((radius - 1275.0).abs() < 1e-9 && (center - DVec2::new(600.0, 325.0)).length() < 1e-9);
        let area = Profile::new(segs, 1e-3).unwrap().area();
        assert!((area - 1_861_486.878_491).abs() < 1e-3, "{area}");
    }

    #[test]
    fn flat_and_overhigh_arches() {
        let flat = Outer::Arched { width_mm: 100.0, spring_mm: 50.0, rise_mm: 0.0 }.segments().unwrap();
        assert!(matches!(flat[2].curve, Curve2::Line { .. }));
        let e = Outer::Arched { width_mm: 100.0, spring_mm: 50.0, rise_mm: 51.0 }.segments().unwrap_err();
        assert_eq!(e.code, "rise_too_high");
    }
}
