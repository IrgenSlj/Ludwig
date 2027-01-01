//! Why an edit is refused, said the same whatever part of the book it would change.

use crate::ids::{
    EyeId, GridId, ItemId, LayerId, LevelId, LineTypeId, MatterId, PartId, PrintId, RecipeId, SheetId, UseId,
};
use crate::order::OrderError;

/// Why an edit was refused. A refused batch changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum EditError {
    NoSheet(SheetId),
    NoItem(ItemId),
    NoPart(PartId),
    NoLayer(LayerId),
    NoPrint(PrintId),
    NoEye(EyeId),
    NoMaterial(MatterId),
    NoLevel(LevelId),
    NoLineType(LineTypeId),
    NoGrid(GridId),
    NoRecipe(RecipeId),
    NoUse(UseId),
    /// The sheet or the layer is locked: its items do not change.
    Locked(String),
    /// The id is taken (deleted things keep their ids).
    Exists(String),
    Invalid(&'static str),
    /// It would make another view of one that every project has, by its name ([`crate::views::free`]).
    Fixed(String),
    /// It stands here for a line of the drawing with this name ([`crate::across`]).
    Elsewhere(String),
    /// What a block's rules would break, by name.
    Breaks(String),
    Order(OrderError),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::NoSheet(s) => write!(f, "no sheet `{}`", s.0),
            EditError::NoItem(i) => write!(f, "no item `{}`", i.0),
            EditError::NoPart(p) => write!(f, "no part `{}`", p.0),
            EditError::NoLayer(l) => write!(f, "no layer `{}`", l.0),
            EditError::NoPrint(p) => write!(f, "no print look `{}`", p.0),
            EditError::NoEye(e) => write!(f, "no kept view `{}`", e.0),
            EditError::NoMaterial(m) => write!(f, "no material `{}`", m.0),
            EditError::NoLevel(l) => write!(f, "no level `{}`", l.0),
            EditError::NoLineType(l) => write!(f, "no line type `{}`", l.0),
            EditError::NoGrid(g) => write!(f, "no grid `{}`", g.0),
            EditError::NoRecipe(r) => write!(f, "no recipe `{}`", r.0),
            EditError::NoUse(u) => write!(f, "no run `{}` of a recipe", u.0),
            EditError::Locked(name) => write!(f, "{name} is locked"),
            EditError::Exists(id) => write!(f, "id `{id}` is taken"),
            EditError::Invalid(why) => f.write_str(why),
            EditError::Fixed(name) => write!(
                f,
                "every project has this view: {name} can be hidden, but not renamed, moved, turned or deleted"
            ),
            EditError::Elsewhere(name) => write!(f, "this line is drawn on {name}: change it there"),
            EditError::Breaks(why) => f.write_str(why),
            EditError::Order(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for EditError {}

impl From<OrderError> for EditError {
    fn from(e: OrderError) -> Self {
        EditError::Order(e)
    }
}

#[cfg(test)]
mod tests {
    use super::EditError;

    /// The reason is a sentence for a person: Fillet in a section answered with "invalid edit:" before it (V440).
    #[test]
    fn a_refusal_is_its_reason_alone() {
        assert_eq!(EditError::Invalid("a line type needs a name").to_string(), "a line type needs a name");
    }
}
