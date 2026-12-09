//! Harness revision state for the fixture part: typed edits, validation and a
//! single-writer preview/commit. This is the qualification harness's own state,
//! not the engine document (PLAN section 2); it exists so the runner can prove
//! that rejected edits leave the committed state untouched.

use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};

use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};

/// Ludwig modelling policy that applies before any kernel call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Policy {
    /// Coincidence tolerance for profile closure and intersection, mm.
    pub coincidence_tol_mm: f64,
    /// A cut boundary closer than this to the part boundary is rejected, mm.
    pub near_coincident_reject_band_mm: f64,
}

/// Raw part parameters as the user states them. May be invalid.
#[derive(Debug, Clone, PartialEq)]
pub struct PartInput {
    pub outer: Vec<Segment>,
    pub base_z_mm: f64,
    pub depth_mm: f64,
    pub opening_min: DVec2,
    pub opening_max: DVec2,
    pub cutter_z_mm: (f64, f64),
    /// Occurrence placements as (x, y, z axes, origin).
    pub occurrences: Vec<([DVec3; 3], DVec3)>,
}

/// A typed edit command against the part.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    SetOuter(Vec<Segment>),
    SetOpening {
        min: DVec2,
        max: DVec2,
    },
    /// Sets the opening width symmetrically about `about_x_mm`.
    SetOpeningWidth {
        width_mm: f64,
        about_x_mm: f64,
    },
    SetDepth {
        depth_mm: f64,
    },
    SetOccurrence {
        index: usize,
        axes: [DVec3; 3],
        origin: DVec3,
    },
}

/// A rejected edit. `code` is stable and matched by fixtures.
#[derive(Debug, Clone, PartialEq)]
pub struct EditError {
    pub code: &'static str,
    pub detail: String,
}

impl EditError {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for EditError {}

/// Validated part state. Only [`PartState::build`] constructs it.
#[derive(Debug, Clone, PartialEq)]
pub struct PartState {
    input: PartInput,
    pub outer: Profile,
    pub opening: Profile,
    pub depth: PositiveDepthMm,
    pub cutter_depth: PositiveDepthMm,
    pub occurrences: Vec<Placement>,
}

impl PartState {
    pub fn build(input: PartInput, policy: &Policy) -> Result<Self, EditError> {
        let tol = policy.coincidence_tol_mm;
        let outer = Profile::new(input.outer.clone(), tol).map_err(|e| EditError::new(e.code(), e.to_string()))?;
        let depth = PositiveDepthMm::from_mm(input.depth_mm).map_err(|e| EditError::new(e.code(), e.to_string()))?;
        for (name, v) in [
            ("base_z_mm", input.base_z_mm),
            ("cutter_z_mm.0", input.cutter_z_mm.0),
            ("cutter_z_mm.1", input.cutter_z_mm.1),
        ] {
            if !v.is_finite() {
                return Err(EditError::new("non_finite", format!("{name} is not finite")));
            }
        }
        let (lo, hi) = (input.opening_min, input.opening_max);
        if !(lo.is_finite() && hi.is_finite()) {
            return Err(EditError::new("non_finite", "opening has a non-finite value"));
        }
        let opening =
            Profile::rectangle("opening", lo, hi, tol).map_err(|e| EditError::new(e.code(), e.to_string()))?;
        let corners = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        if !corners.iter().all(|&c| outer.contains_point(c)) {
            return Err(EditError::new("cut_not_inside", "opening is not inside the outer profile"));
        }
        let clearance = outer.clearance_to(&opening, tol);
        if clearance.distance_mm < policy.near_coincident_reject_band_mm {
            return Err(EditError::new(
                "near_coincident_cut",
                format!(
                    "opening {} is {} mm from {}, inside the {} mm reject band",
                    clearance.other_segment,
                    clearance.distance_mm,
                    clearance.segment,
                    policy.near_coincident_reject_band_mm
                ),
            ));
        }
        let top = input.base_z_mm + depth.mm();
        let (c0, c1) = input.cutter_z_mm;
        if !(c0 < input.base_z_mm && c1 > top) {
            return Err(EditError::new("cut_not_through", format!("cutter z {c0}..{c1} does not span the part")));
        }
        let cutter_depth = PositiveDepthMm::from_mm(c1 - c0).map_err(|e| EditError::new(e.code(), e.to_string()))?;
        let occurrences = input
            .occurrences
            .iter()
            .map(|(axes, origin)| Placement::from_axes(axes[0], axes[1], axes[2], *origin))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| EditError::new(e.code(), e.to_string()))?;
        Ok(Self { input, outer, opening, depth, cutter_depth, occurrences })
    }

    pub fn input(&self) -> &PartInput {
        &self.input
    }

    /// Validates `edit` against this state and returns the resulting state.
    pub fn apply(&self, edit: &Edit, policy: &Policy) -> Result<Self, EditError> {
        let mut input = self.input.clone();
        match edit {
            Edit::SetOuter(segments) => input.outer = segments.clone(),
            Edit::SetOpening { min, max } => {
                input.opening_min = *min;
                input.opening_max = *max;
            }
            Edit::SetOpeningWidth { width_mm, about_x_mm } => {
                if !width_mm.is_finite() || !about_x_mm.is_finite() {
                    return Err(EditError::new("non_finite", "opening width is not finite"));
                }
                if *width_mm <= 0.0 {
                    return Err(EditError::new("non_positive", format!("opening width {width_mm} must be > 0")));
                }
                input.opening_min.x = about_x_mm - width_mm / 2.0;
                input.opening_max.x = about_x_mm + width_mm / 2.0;
            }
            Edit::SetDepth { depth_mm } => input.depth_mm = *depth_mm,
            Edit::SetOccurrence { index, axes, origin } => {
                let slot = input
                    .occurrences
                    .get_mut(*index)
                    .ok_or_else(|| EditError::new("unknown_occurrence", format!("no occurrence {index}")))?;
                *slot = (*axes, *origin);
            }
        }
        Self::build(input, policy)
    }
}

/// A validated edit waiting to be committed against `base_revision`.
#[derive(Debug, Clone)]
pub struct Proposal {
    pub base_revision: u64,
    pub state: PartState,
}

/// Single-writer revision holder.
#[derive(Debug, Clone)]
pub struct PartDocument {
    revision: u64,
    state: PartState,
    policy: Policy,
}

impl PartDocument {
    pub fn new(state: PartState, policy: Policy) -> Self {
        Self { revision: 1, state, policy }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn state(&self) -> &PartState {
        &self.state
    }

    /// Previews `edit` from `base_revision`. Never changes the document.
    pub fn propose(&self, base_revision: u64, edit: &Edit) -> Result<Proposal, EditError> {
        self.check_base(base_revision)?;
        Ok(Proposal { base_revision, state: self.state.apply(edit, &self.policy)? })
    }

    /// Commits a proposal if nothing was committed since it was made.
    pub fn commit(&mut self, proposal: Proposal) -> Result<u64, EditError> {
        self.check_base(proposal.base_revision)?;
        self.state = proposal.state;
        self.revision += 1;
        Ok(self.revision)
    }

    fn check_base(&self, base_revision: u64) -> Result<(), EditError> {
        if base_revision != self.revision {
            return Err(EditError::new(
                "stale_revision",
                format!("based on revision {base_revision}, document is at {}", self.revision),
            ));
        }
        Ok(())
    }

    /// Hash of the revision and the exact committed input; equal before and
    /// after a rejected edit.
    pub fn fingerprint(&self) -> String {
        let mut h = DefaultHasher::new();
        self.revision.hash(&mut h);
        format!("{:?}", self.state.input).hash(&mut h);
        format!("{:016x}", h.finish())
    }
}
