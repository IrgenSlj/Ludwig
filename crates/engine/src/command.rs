//! Typed modelling commands. Every client (browser, MCP, CLI, agent) submits
//! these through [`crate::session::Session::apply`]; there is no other way to
//! change a document.

use serde::{Deserialize, Serialize};

pub use crate::model::MAX_ARRAY;
use crate::model::{ArraySpec, CommandError, Document, EntityId, Instance, Opening, Outer, Part};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    AddPart {
        name: String,
        outer: Outer,
        depth_mm: f64,
    },
    RenamePart {
        part: EntityId,
        name: String,
    },
    SetOuter {
        part: EntityId,
        outer: Outer,
    },
    SetDepth {
        part: EntityId,
        depth_mm: f64,
    },
    AddOpening {
        part: EntityId,
        min: [f64; 2],
        max: [f64; 2],
    },
    SetOpening {
        part: EntityId,
        opening: EntityId,
        min: [f64; 2],
        max: [f64; 2],
    },
    RemoveOpening {
        part: EntityId,
        opening: EntityId,
    },
    /// Replaces the part's instances with a `columns` × `rows` grid in the XY
    /// plane. A surviving (column, row) keeps its instance id.
    SetArray {
        part: EntityId,
        columns: u32,
        rows: u32,
        pitch_mm: [f64; 2],
    },
}

impl Command {
    /// Applies the command to a copy of `doc`. The result is not validated
    /// as a whole; the session does that before committing.
    pub fn apply(&self, doc: &Document) -> Result<Document, CommandError> {
        let mut d = doc.clone();
        match self {
            Self::AddPart { name, outer, depth_mm } => {
                let id = d.allocate()?;
                d.parts.push(Part {
                    id,
                    name: name.clone(),
                    outer: outer.clone(),
                    depth_mm: *depth_mm,
                    openings: vec![],
                    array: None,
                });
            }
            Self::RenamePart { part, name } => {
                if name.trim().is_empty() {
                    return Err(CommandError::new("empty_name", "a part name cannot be empty"));
                }
                d.part_mut(*part)?.name = name.clone();
            }
            Self::SetOuter { part, outer } => d.part_mut(*part)?.outer = outer.clone(),
            Self::SetDepth { part, depth_mm } => d.part_mut(*part)?.depth_mm = *depth_mm,
            Self::AddOpening { part, min, max } => {
                d.part(*part)?;
                let id = d.allocate()?;
                d.part_mut(*part)?.openings.push(Opening { id, min: *min, max: *max });
            }
            Self::SetOpening { part, opening, min, max } => {
                let o = find_opening(d.part_mut(*part)?, *opening)?;
                (o.min, o.max) = (*min, *max);
            }
            Self::RemoveOpening { part, opening } => {
                let p = d.part_mut(*part)?;
                find_opening(p, *opening)?;
                p.openings.retain(|o| o.id != *opening);
            }
            Self::SetArray { part, columns, rows, pitch_mm } => {
                d.part(*part)?;
                let array = ArraySpec { columns: *columns, rows: *rows, pitch_mm: *pitch_mm };
                array.validate()?;
                let previous = d.array_spec(*part);
                let ids = d.instances.iter().filter(|i| i.part == *part).map(|i| i.id).collect::<Vec<_>>();
                d.instances.retain(|i| i.part != *part);
                for row in 0..*rows {
                    for col in 0..*columns {
                        let keep = previous
                            .filter(|p| col < p.columns && row < p.rows)
                            .and_then(|p| ids.get((row * p.columns + col) as usize));
                        let id = match keep {
                            Some(&id) => id,
                            None => d.allocate()?,
                        };
                        d.instances.push(Instance::translated(id, *part, array.origin(col, row)));
                    }
                }
                d.part_mut(*part)?.array = Some(array);
            }
        }
        Ok(d)
    }

    /// The parts whose geometry this command may change.
    pub fn target_part(&self) -> Option<EntityId> {
        match self {
            Self::AddPart { .. } => None,
            Self::RenamePart { part, .. }
            | Self::SetOuter { part, .. }
            | Self::SetDepth { part, .. }
            | Self::AddOpening { part, .. }
            | Self::SetOpening { part, .. }
            | Self::RemoveOpening { part, .. }
            | Self::SetArray { part, .. } => Some(*part),
        }
    }
}

fn find_opening(part: &mut Part, id: EntityId) -> Result<&mut Opening, CommandError> {
    let pid = part.id;
    part.openings
        .iter_mut()
        .find(|o| o.id == id)
        .ok_or_else(|| CommandError::new("unknown_opening", format!("part {pid} has no opening {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with_part() -> (Document, EntityId) {
        let add = Command::AddPart {
            name: "p".into(),
            outer: Outer::Arched { width_mm: 100.0, spring_mm: 100.0, rise_mm: 0.0 },
            depth_mm: 10.0,
        };
        let d = add.apply(&Document::empty()).unwrap();
        let id = d.parts[0].id;
        (d, id)
    }

    #[test]
    fn array_keeps_ids_and_never_reuses_removed_ones() {
        let (d, part) = doc_with_part();
        let grid = |c, r| Command::SetArray { part, columns: c, rows: r, pitch_mm: [200.0, 0.0] };
        let d = grid(3, 1).apply(&d).unwrap();
        let first: Vec<_> = d.instances.iter().map(|i| i.id).collect();
        let d = grid(2, 1).apply(&d).unwrap();
        assert_eq!(d.instances.iter().map(|i| i.id).collect::<Vec<_>>(), first[..2]);
        let d = grid(3, 1).apply(&d).unwrap();
        assert!(d.instances[2].id > first[2], "a dropped id is not reused");
        assert_eq!(d.instances[2].origin, [400.0, 0.0, 0.0]);
        d.validate().unwrap();
    }

    #[test]
    fn signed_legacy_grid_retains_cells_when_columns_change_and_intent_reopens() {
        let (d, part) = doc_with_part();
        let grid = |columns, pitch_mm| Command::SetArray { part, columns, rows: 2, pitch_mm };
        let mut d = grid(2, [-400.0, 200.0]).apply(&d).unwrap();
        d.part_mut(part).unwrap().array = None; // a pre-array-intent document
        let old = crate::persist::from_json(&crate::persist::to_json(&d)).unwrap();
        assert_eq!(old.array_spec(part).unwrap().pitch_mm, [-400.0, 200.0]);

        let new = grid(3, [-400.0, 250.0]).apply(&old).unwrap();
        assert_eq!(new.instances[1].origin, [-400.0, 0.0, 0.0]);
        assert_eq!(new.instances[4].origin, [-400.0, 250.0, 0.0]);
        for (before, after) in [(0, 0), (1, 1), (2, 3), (3, 4)] {
            assert_eq!(old.instances[before].id, new.instances[after].id);
        }
        let reopened = crate::persist::from_json(&crate::persist::to_json(&new)).unwrap();
        assert_eq!(reopened, new);

        let stacked = grid(2, [0.0, 0.0]).apply(&new).unwrap();
        assert_eq!(stacked.array_spec(part).unwrap().columns, 2);
        assert_eq!(crate::persist::from_json(&crate::persist::to_json(&stacked)).unwrap(), stacked);
    }

    #[test]
    fn commands_parse_from_client_json() {
        let c: Command = serde_json::from_str(r#"{"op":"set_depth","part":1,"depth_mm":90}"#).unwrap();
        assert_eq!(c, Command::SetDepth { part: EntityId(1), depth_mm: 90.0 });
        assert!(serde_json::from_str::<Command>(r#"{"op":"set_depth","part":1,"depth":90}"#).is_err());
    }

    #[test]
    fn rejected_values_name_their_problem() {
        let (d, part) = doc_with_part();
        let bad = |c: Command| c.apply(&d).and_then(|d| d.validate()).unwrap_err().code;
        assert_eq!(bad(Command::SetDepth { part, depth_mm: 0.0 }), "non_positive_depth");
        assert_eq!(bad(Command::AddOpening { part, min: [10.0, 10.0], max: [120.0, 50.0] }), "cut_not_inside");
        assert_eq!(bad(Command::AddOpening { part, min: [0.05, 10.0], max: [50.0, 50.0] }), "near_coincident_cut");
        assert_eq!(bad(Command::SetDepth { part: EntityId(99), depth_mm: 1.0 }), "unknown_part");
    }
}
