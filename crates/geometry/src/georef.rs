//! Map conversion from local modelling coordinates to a projected CRS.
//!
//! Kept separate from the local placement chain: part and occurrence
//! coordinates stay local, and this transform is applied only when a map
//! coordinate is asked for. The parameters follow the IfcMapConversion
//! pattern (eastings, northings, orthogonal height, x-axis abscissa/ordinate,
//! scale) with the local-to-map unit conversion stated explicitly rather than
//! folded into the scale.

use std::fmt;

use glam::DVec3;

use crate::units::LengthUnit;

#[derive(Debug, Clone, PartialEq)]
pub struct MapConversion {
    pub crs: String,
    pub local_unit: LengthUnit,
    pub map_unit: LengthUnit,
    pub eastings: f64,
    pub northings: f64,
    pub orthogonal_height: f64,
    /// Unit direction of the local x axis in map coordinates.
    axis: (f64, f64),
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MapConversionError {
    NonFinite,
    ZeroAxis,
    NonPositiveScale,
}

impl fmt::Display for MapConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("map conversion has a non-finite value"),
            Self::ZeroAxis => f.write_str("map conversion x axis has zero length"),
            Self::NonPositiveScale => f.write_str("map conversion scale must be > 0"),
        }
    }
}

impl std::error::Error for MapConversionError {}

impl MapConversion {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        crs: impl Into<String>,
        local_unit: LengthUnit,
        map_unit: LengthUnit,
        eastings: f64,
        northings: f64,
        orthogonal_height: f64,
        x_axis_abscissa: f64,
        x_axis_ordinate: f64,
        scale: f64,
    ) -> Result<Self, MapConversionError> {
        let all = [eastings, northings, orthogonal_height, x_axis_abscissa, x_axis_ordinate, scale];
        if !all.iter().all(|v| v.is_finite()) {
            return Err(MapConversionError::NonFinite);
        }
        let len = x_axis_abscissa.hypot(x_axis_ordinate);
        if len == 0.0 {
            return Err(MapConversionError::ZeroAxis);
        }
        if scale <= 0.0 {
            return Err(MapConversionError::NonPositiveScale);
        }
        Ok(Self {
            crs: crs.into(),
            local_unit,
            map_unit,
            eastings,
            northings,
            orthogonal_height,
            axis: (x_axis_abscissa / len, x_axis_ordinate / len),
            scale,
        })
    }

    fn factor(&self) -> f64 {
        self.scale * self.local_unit.mm_per_unit() / self.map_unit.mm_per_unit()
    }

    /// Local point (in `local_unit`) to map coordinates (in `map_unit`).
    pub fn local_to_map(&self, p: DVec3) -> DVec3 {
        let (a, b) = self.axis;
        let f = self.factor();
        let (x, y, z) = (p.x * f, p.y * f, p.z * f);
        DVec3::new(self.eastings + a * x - b * y, self.northings + b * x + a * y, self.orthogonal_height + z)
    }

    pub fn map_to_local(&self, m: DVec3) -> DVec3 {
        let (a, b) = self.axis;
        let f = self.factor();
        let (de, dn, dh) = (m.x - self.eastings, m.y - self.northings, m.z - self.orthogonal_height);
        DVec3::new((a * de + b * dn) / f, (-b * de + a * dn) / f, dh / f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_four_five_rotation_round_trips() {
        let mc = MapConversion::new(
            "EPSG:28992",
            LengthUnit::Millimetre,
            LengthUnit::Metre,
            155_000.0,
            463_000.0,
            2.5,
            0.8,
            0.6,
            1.0,
        )
        .unwrap();
        let m = mc.local_to_map(DVec3::new(2700.0, 1750.0, 0.0));
        assert!((m.x - 155_001.11).abs() < 1e-9 && (m.y - 463_003.02).abs() < 1e-9 && (m.z - 2.5).abs() < 1e-12);
        let back = mc.map_to_local(m);
        assert!(back.distance(DVec3::new(2700.0, 1750.0, 0.0)) < 1e-6);
    }
}
