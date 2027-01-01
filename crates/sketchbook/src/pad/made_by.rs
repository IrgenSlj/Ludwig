//! What made the things that are picked (3.16): with the fields beside the tool a person gives its run other values.

use super::Pad;
use ludwig_book::family::Values;
use ludwig_book::json::{Out, ToJson};
use std::collections::HashSet;

/// The run of a recipe that made all that is picked.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeBy {
    pub recipe: String,
    /// Those that are others than the recipe is drawn at.
    pub values: Values,
    /// What is picked, by the ids the run has for them.
    pub picked: Vec<String>,
}

impl ToJson for MadeBy {
    fn write(&self, out: &mut Out) {
        out.obj().field("recipe", &self.recipe).field("values", &self.values).field("picked", &self.picked);
    }
}

impl Pad {
    /// `None` while a command works on them, and where some of them came from elsewhere.
    pub(super) fn made_by(&self) -> Option<MadeBy> {
        if !self.idle() || self.book.live_uses().next().is_none() {
            return None;
        }
        let held = self.modelled();
        let solids = held.solids.into_iter().map(|(part, _)| part.0);
        let lines = held.items.into_iter().chain(held.away.into_iter().map(|(_, id)| id)).map(|id| id.0);
        let mut picked: Vec<String> = solids.chain(lines).collect();
        picked.dedup();
        let first = picked.first()?;
        let (used, recipe) = self.book.live_uses().find(|(used, _)| used.def.made.contains(first))?;
        if picked.len() > 1 {
            let made: HashSet<&str> = used.def.made.iter().map(|id| &**id).collect();
            if !picked.iter().all(|id| made.contains(&**id)) {
                return None;
            }
        }
        Some(MadeBy { recipe: recipe.def.name.clone(), values: used.def.values.clone(), picked })
    }
}
