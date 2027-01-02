//! What a solid is swept from: an outline, the holes in it and its depth or its turn, checked before any kernel sees them.

use std::fmt;

use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::{Cover, RoofFace, Top};
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_math::curve::Way3;

/// Why a part has no solid, or a cut no answer. `code` is stable for clients to match.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub detail: String,
}

impl Refusal {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Refusal {}

/// Modelling policy applied before any kernel call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Policy {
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

/// How the region becomes a solid.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum How {
    Depth(PositiveDepthMm),
    /// About the line from the first point to the second, by so many radians or all the way.
    Turn {
        axis: [DVec2; 2],
        angle: Option<f64>,
    },
    /// The same while it goes so many mm along the line, and so more than once round too.
    Wind {
        axis: [DVec2; 2],
        angle: f64,
        rise: f64,
    },
    /// Along these lines and arcs, and back to the first where they are closed; the region's zero runs on them.
    Along {
        way: Vec<Segment>,
        closed: bool,
    },
    /// Along these lines and arcs, which end elsewhere, evenly from the first of these heights to the second.
    Climb {
        way: Vec<Segment>,
        heights: [f64; 2],
    },
    /// Straight up to another shape.
    Loft {
        height: PositiveDepthMm,
        top: Top,
    },
    /// Along a way in space; the region's zero runs on it.
    Pipe(Way3),
    /// Up to these faces, one over each side.
    Roof {
        corners: Vec<[f64; 3]>,
        faces: Vec<RoofFace>,
    },
    /// From a level bottom up to this surface.
    Ground {
        cover: Cover,
        bottom: f64,
    },
}

/// Exact inputs for building one part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PartGeometry {
    pub outer: Profile,
    pub how: How,
    pub openings: Vec<Profile>,
}

/// Checks that each hole lies inside the outline and clear of the others, `called` giving a hole's name in a refusal.
/// Boundaries a band apart do not cross, so one point of each settles which side of the other it lies on.
pub(crate) fn check_region(
    outer: &Profile,
    holes: &[Profile],
    called: impl Fn(usize) -> String,
    policy: Policy,
) -> Result<(), Refusal> {
    let (tol, band) = (policy.coincidence_tol_mm, policy.near_coincident_reject_band_mm);
    let starts = |p: &Profile| p.segments().iter().map(Segment::start).collect::<Vec<_>>();
    // Most pairs of holes are settled by their boxes; only near ones are compared curve by curve.
    let reach: Vec<_> = holes.iter().map(reach).collect();
    let apart = |a: &(DVec2, DVec2), b: &(DVec2, DVec2), by: f64| {
        (a.0 - b.1).max_element() > by || (b.0 - a.1).max_element() > by
    };
    for (i, hole) in holes.iter().enumerate() {
        if !starts(hole).iter().all(|&c| outer.contains_point(c)) {
            return Err(Refusal::new("cut_not_inside", format!("{} is not inside the outline", called(i))));
        }
        let c = outer.clearance_to(hole, tol);
        if c.distance_mm < band {
            return Err(Refusal::new(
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
                return Err(Refusal::new(
                    "openings_too_close",
                    format!("{} overlaps or is within {band} mm of another opening", called(i)),
                ));
            }
        }
    }
    Ok(())
}

/// A box that holds the whole boundary.
fn reach(p: &Profile) -> (DVec2, DVec2) {
    let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
    for s in p.segments() {
        let of = s.curve.bbox();
        (lo, hi) = (lo.min(DVec2::new(of.min.x, of.min.y)), hi.max(DVec2::new(of.max.x, of.max.y)));
    }
    (lo, hi)
}
