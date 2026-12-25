//! Rigid placement of an occurrence in its parent's local frame.

use std::fmt;

use glam::{DMat3, DVec3};

/// Below this absolute determinant a basis is singular.
pub const SINGULAR_DETERMINANT: f64 = 1e-9;
/// Maximum entry of |BᵀB − I| for a basis to count as orthonormal.
pub const ORTHONORMAL_TOLERANCE: f64 = 1e-9;

/// Orthonormal basis (rotation, optionally mirrored for handing) plus translation, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    basis: DMat3,
    origin: DVec3,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlacementError {
    NonFinite,
    Singular { determinant: f64 },
    NotOrthonormal { deviation: f64 },
}

impl PlacementError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFinite => "non_finite",
            Self::Singular { .. } => "singular_placement",
            Self::NotOrthonormal { .. } => "non_rigid_placement",
        }
    }
}

impl fmt::Display for PlacementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("placement has a non-finite value"),
            Self::Singular { determinant } => write!(f, "placement basis is singular (det {determinant})"),
            Self::NotOrthonormal { deviation } => {
                write!(f, "placement basis is not orthonormal (deviation {deviation})")
            }
        }
    }
}

impl std::error::Error for PlacementError {}

impl Placement {
    pub fn identity() -> Self {
        Self { basis: DMat3::IDENTITY, origin: DVec3::ZERO }
    }

    pub fn translation(origin: DVec3) -> Result<Self, PlacementError> {
        Self::from_axes(DVec3::X, DVec3::Y, DVec3::Z, origin)
    }

    /// Builds a placement from axis columns and an origin, rejecting singular
    /// or non-rigid bases. A mirrored basis (det −1) is accepted for handing.
    pub fn from_axes(x: DVec3, y: DVec3, z: DVec3, origin: DVec3) -> Result<Self, PlacementError> {
        if ![x, y, z, origin].iter().all(|v| v.is_finite()) {
            return Err(PlacementError::NonFinite);
        }
        let basis = DMat3::from_cols(x, y, z);
        let determinant = basis.determinant();
        if determinant.abs() < SINGULAR_DETERMINANT {
            return Err(PlacementError::Singular { determinant });
        }
        let gram = basis.transpose() * basis - DMat3::IDENTITY;
        let deviation = gram.to_cols_array().iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        if deviation > ORTHONORMAL_TOLERANCE {
            return Err(PlacementError::NotOrthonormal { deviation });
        }
        Ok(Self { basis, origin })
    }

    pub fn origin(&self) -> DVec3 {
        self.origin
    }

    pub fn basis(&self) -> DMat3 {
        self.basis
    }

    pub fn is_mirrored(&self) -> bool {
        self.basis.determinant() < 0.0
    }

    pub fn transform_point(&self, p: DVec3) -> DVec3 {
        self.basis * p + self.origin
    }

    /// Where a point of the space it stands in lies in its own: the way back of [`Placement::transform_point`].
    pub fn own_point(&self, p: DVec3) -> DVec3 {
        self.basis.transpose() * (p - self.origin)
    }

    /// Row-major 3×4 matrix `[R | t]` for a kernel transform.
    pub fn row_major_3x4(&self) -> [f64; 12] {
        let m = self.basis;
        let t = self.origin;
        [
            m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x, m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y, m.x_axis.z, m.y_axis.z,
            m.z_axis.z, t.z,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singular_basis_is_rejected() {
        let err = Placement::from_axes(DVec3::X, DVec3::new(2.0, 0.0, 0.0), DVec3::Z, DVec3::ZERO).unwrap_err();
        assert_eq!(err.code(), "singular_placement");
    }

    #[test]
    fn scaled_basis_is_not_rigid() {
        let err = Placement::from_axes(DVec3::X * 2.0, DVec3::Y, DVec3::Z, DVec3::ZERO).unwrap_err();
        assert_eq!(err.code(), "non_rigid_placement");
    }

    #[test]
    fn mirrored_basis_is_allowed_for_handing() {
        let p = Placement::from_axes(-DVec3::X, DVec3::Y, DVec3::Z, DVec3::ZERO).unwrap();
        assert!(p.is_mirrored());
    }

    #[test]
    fn translation_row_major() {
        let p = Placement::translation(DVec3::new(2700.0, 1750.0, 0.0)).unwrap();
        assert_eq!(p.row_major_3x4(), [1.0, 0.0, 0.0, 2700.0, 0.0, 1.0, 0.0, 1750.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(p.transform_point(DVec3::new(600.0, 1600.0, 0.0)), DVec3::new(3300.0, 3350.0, 0.0));
    }
}
