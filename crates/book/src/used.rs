//! What a run of a recipe made (3.16, V489): which recipe, at which values and where, and the ids of all that came of it, in the order in
//! which it came. The same run makes the same things in the same order, so a run at other values says what each of them becomes.

pub use crate::ids::UseId;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta, SheetId};
use crate::recipe::{Recipe, RecipeDef, RecipeId};
use crate::refused::EditError;
use crate::{Point2, family::Values};

/// A run of a recipe, versioned as the recipe is.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub meta: Meta,
    pub def: UseDef,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UseDef {
    pub recipe: RecipeId,
    /// Those that are others than the recipe is drawn at.
    pub values: Values,
    /// The drawing it was run on.
    pub on: SheetId,
    /// Where its base came to, how far it is turned about that and how high it lies over where it was drawn.
    pub at: Point2,
    pub degrees: f64,
    pub rise: f64,
    /// Lines, solids, drawings and the rest, each once. One may be gone since.
    pub made: Vec<String>,
}

impl Use {
    pub fn id(&self) -> UseId {
        UseId(self.meta.id.clone())
    }
}

impl UseDef {
    pub(crate) fn check(&self, book: &Book) -> Result<(), EditError> {
        if book.recipe(&self.recipe).is_none_or(|r| r.meta.deleted) {
            return Err(EditError::NoRecipe(self.recipe.clone()));
        }
        let numbers = [self.at.x, self.at.y, self.degrees, self.rise];
        if !numbers.iter().chain(self.values.0.iter().map(|(_, v)| v)).all(|n| n.is_finite()) {
            return Err(EditError::Invalid("the place and the values of a run are numbers"));
        }
        Ok(())
    }
}

impl Book {
    /// The runs that do not come out the same with `def` in place of this recipe: its own, and those of others that run it.
    pub fn let_go(&self, recipe: &Recipe, def: &RecipeDef) -> Vec<UseId> {
        let was = &recipe.def;
        let whole = (&was.steps, &was.varies, was.base) == (&def.steps, &def.varies, def.base);
        let other = |(used, of): &(&Use, &Recipe)| {
            if of.meta.id != recipe.meta.id {
                return !whole && of.def.runs_ever(self, &was.name);
            }
            let values = &used.def.values;
            was.base != def.base || was.steps_at(values).ok().is_none_or(|steps| def.steps_at(values) != Ok(steps))
        };
        self.live_uses().filter(other).map(|(used, _)| used.id()).collect()
    }

    /// The runs of recipes that are still there, in order, each with its recipe.
    pub fn live_uses(&self) -> impl Iterator<Item = (&Use, &Recipe)> {
        let live = self.uses.iter().filter(|u| !u.meta.deleted);
        live.filter_map(|u| Some((u, self.recipe(&u.def.recipe).filter(|r| !r.meta.deleted)?)))
    }

    /// One by its id, deleted or not.
    pub fn used(&self, id: &UseId) -> Option<&Use> {
        self.uses.iter().find(|u| u.meta.id == id.0)
    }
}

impl ToJson for Use {
    fn write(&self, out: &mut Out) {
        out.obj().field("meta", &self.meta).field("def", &self.def);
    }
}

impl FromJson for Use {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { meta: f.req("meta")?, def: f.req("def")? })
    }
}

impl ToJson for UseDef {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("recipe", &self.recipe.0)
            .field_if(!self.values.0.is_empty(), "values", &self.values)
            .field("on", &self.on.0)
            .field("at", &self.at)
            .field_if(self.degrees != 0.0, "degrees", &self.degrees)
            .field_if(self.rise != 0.0, "rise", &self.rise)
            .field("made", &self.made);
    }
}

impl FromJson for UseDef {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            recipe: RecipeId(f.req("recipe")?),
            values: f.or("values", Values::default())?,
            on: SheetId(f.req("on")?),
            at: f.req("at")?,
            degrees: f.or("degrees", 0.0)?,
            rise: f.or("rise", 0.0)?,
            made: f.req("made")?,
        })
    }
}
