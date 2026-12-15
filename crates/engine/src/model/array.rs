//! The parametric definition of a row-major XY grid.

use super::{CommandError, Document, EntityId, Instance};
use serde::{Deserialize, Serialize};

/// Largest instance grid one command may create.
pub const MAX_ARRAY: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ArraySpec {
    pub columns: u32,
    pub rows: u32,
    pub pitch_mm: [f64; 2],
}

impl ArraySpec {
    pub(crate) fn validate(self) -> Result<(), CommandError> {
        let count = u64::from(self.columns) * u64::from(self.rows);
        if count == 0 || count > u64::from(MAX_ARRAY) {
            return Err(CommandError::new(
                "bad_array",
                format!("{} × {} must be 1..={MAX_ARRAY}", self.columns, self.rows),
            ));
        }
        if !self.pitch_mm.iter().all(|d| d.is_finite()) {
            return Err(CommandError::new("non_finite", "array pitch is not finite"));
        }
        Ok(())
    }

    pub(crate) fn origin(self, column: u32, row: u32) -> [f64; 3] {
        [f64::from(column) * self.pitch_mm[0], f64::from(row) * self.pitch_mm[1], 0.0]
    }

    pub(super) fn matches(self, instances: &[&Instance]) -> bool {
        instances.len() == (self.columns * self.rows) as usize
            && instances
                .iter()
                .zip((0..self.rows).flat_map(|r| (0..self.columns).map(move |c| (c, r))))
                .all(|(i, (c, r))| i.axes == Instance::XY_AXES && i.origin == self.origin(c, r))
    }

    // Infer only layouts that an older SetArray would have written. The sign
    // comes from the ordered cells. A pitch for an unused axis is unknown.
    fn infer(instances: &[&Instance]) -> Option<Self> {
        let len = instances.len();
        if len == 0 || len > MAX_ARRAY as usize {
            return None;
        }
        let columns = if instances.iter().any(|i| i.origin[0] != 0.0) {
            instances.iter().skip(1).position(|i| i.origin[0] == 0.0).map_or(len, |i| i + 1)
        } else {
            let first_row = instances.iter().take_while(|i| i.origin[1] == 0.0).count();
            if first_row == len && len > 1 {
                return None;
            }
            first_row
        };
        if columns == 0 || !len.is_multiple_of(columns) {
            return None;
        }
        let rows = len / columns;
        let pitch_mm = [
            if columns > 1 { instances[1].origin[0] } else { 0.0 },
            if rows > 1 { instances[columns].origin[1] } else { 0.0 },
        ];
        let candidate = Self { columns: columns as u32, rows: rows as u32, pitch_mm };
        candidate.matches(instances).then_some(candidate)
    }
}

impl Document {
    /// The authored grid or a grid recovered from an older document.
    pub fn array_spec(&self, part: EntityId) -> Option<ArraySpec> {
        self.part(part).ok()?.array.or_else(|| {
            let instances: Vec<_> = self.instances.iter().filter(|i| i.part == part).collect();
            ArraySpec::infer(&instances)
        })
    }
}
