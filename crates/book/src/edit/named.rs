//! Edits of what the book keeps beside its sheets, each by an id of its own: parts, layers, print looks, kept views, levels, the grid.

use super::writer::{Writer, free, live_layer, live_sheet, made};
use super::{Change, EditError, State};
use crate::eye::{Eye, EyeDef, EyeId};
use crate::grid::{Grid, GridDef, GridId};
use crate::layer::{Layer, LayerDef, LayerId};
use crate::level::{Level, LevelDef, LevelId};
use crate::line_type::{LineType, LineTypeDef, LineTypeId};
use crate::matter::{Matter, MatterDef, MatterId};
use crate::model::SheetKind;
use crate::off::Mark;
use crate::order::OrderKey;
use crate::part::{Definition, Part, PartId};
use crate::places::{PartPlace, PlaceId};
use crate::prints::{Print, PrintDef, PrintId};
use crate::recipe::{Recipe, RecipeDef, RecipeId};
use crate::types::{PartType, TypeDef, TypeId};
use crate::used::{Use, UseDef, UseId};

type Changed = Result<Change, EditError>;

impl<'a> Writer<'a> {
    pub fn add_part(&mut self, id: &PartId, def: Definition) -> Changed {
        free(self.book.part(id).is_some(), &id.0)?;
        def.check(id, self.book)?;
        let meta = self.first(&id.0, self.book.parts.last().map(|p| &p.meta))?;
        let own = self.own(id, &def);
        Ok(made(State::Part(Part { meta, def, own })))
    }

    pub fn set_part(&mut self, id: &PartId, def: Definition) -> Changed {
        let part = self.live_part(id)?.clone();
        def.check(id, self.book)?;
        self.open_part(&part, Some(&def))?;
        let own = self.own(id, &def);
        Ok(self.rewritten(part, State::Part, |p| (p.def, p.own) = (def, own)))
    }

    pub fn delete_part(&self, id: &PartId) -> Changed {
        let part = self.live_part(id)?;
        self.open_part(part, None)?;
        Ok(self.rewritten(part.clone(), State::Part, |p| p.meta.deleted = true))
    }

    /// Refuses what would change a part where it is locked by itself: it stands there as it stands, and is what it is. What is said of it may change.
    fn open_part(&self, part: &Part, to: Option<&Definition>) -> Result<(), EditError> {
        let locked: Vec<&PartPlace> = part.def.places.iter().filter(|p| p.mark.off.locked).collect();
        let stands = |to: &Definition, p: &PartPlace| to.places.find(p.id).is_some_and(|now| now.pose == p.pose);
        let stays = |to: &Definition| to.is_made_as(&part.def) && locked.iter().all(|p| stands(to, p));
        if locked.is_empty() || to.is_some_and(stays) { Ok(()) } else { Err(EditError::Locked(part.def.name.clone())) }
    }

    pub fn mark_part(&self, id: &PartId, marks: Vec<(PlaceId, Mark)>) -> Changed {
        let part = self.live_part(id)?;
        let over =
            marks.into_iter().filter_map(|(place, mark)| Some((place, mark.over(&part.def.places.find(place)?.mark))));
        let over: Vec<_> = over.collect();
        Ok(self.rewritten(part.clone(), State::Part, |p| p.def.places.mark(over)))
    }

    fn live_part(&self, id: &PartId) -> Result<&'a Part, EditError> {
        self.book.part(id).filter(|p| !p.meta.deleted).ok_or_else(|| EditError::NoPart(id.clone()))
    }

    pub fn add_layer(&self, id: &LayerId, def: LayerDef) -> Changed {
        free(self.book.layer(id).is_some(), &id.0)?;
        def.check()?;
        if let Some(sketch) = &def.of
            && live_sheet(self.book, sketch)?.head.kind != SheetKind::Trace
        {
            return Err(EditError::Invalid("only a sketch has layers of its own"));
        }
        let meta = self.first(&id.0, self.book.layers.last().map(|l| &l.meta))?;
        Ok(made(State::Layer(Layer { meta, def })))
    }

    pub fn set_layer(&self, id: &LayerId, def: LayerDef) -> Changed {
        def.check()?;
        let layer = live_layer(self.book, id)?;
        if def.of != layer.def.of {
            return Err(EditError::Invalid("a layer stays with its sketch, or with the project"));
        }
        let mark = def.mark().over(&layer.def.mark());
        Ok(self.rewritten(layer.clone(), State::Layer, |l| l.def = def.marked(mark)))
    }

    pub fn delete_layer(&self, id: &LayerId) -> Changed {
        Ok(self.rewritten(live_layer(self.book, id)?.clone(), State::Layer, |l| l.meta.deleted = true))
    }

    pub fn add_print(&self, id: &PrintId, def: PrintDef) -> Changed {
        free(self.book.print(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.prints.last().map(|p| &p.meta))?;
        Ok(made(State::Print(Print { meta, def })))
    }

    pub fn set_print(&self, id: &PrintId, def: PrintDef) -> Changed {
        let print = self.live_print(id)?;
        def.check(self.book, Some(&print.def))?;
        Ok(self.rewritten(print.clone(), State::Print, |p| p.def = def))
    }

    pub fn delete_print(&self, id: &PrintId) -> Changed {
        let print = self.live_print(id)?;
        if self.book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.print.as_ref() == Some(id)) {
            return Err(EditError::Invalid("a sheet prints in this look: give it another one first"));
        }
        Ok(self.rewritten(print.clone(), State::Print, |p| p.meta.deleted = true))
    }

    pub fn live_print(&self, id: &PrintId) -> Result<&'a Print, EditError> {
        self.book.live_prints().find(|p| p.meta.id == id.0).ok_or_else(|| EditError::NoPrint(id.clone()))
    }

    pub fn add_eye(&self, id: &EyeId, def: EyeDef) -> Changed {
        free(self.book.eye(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        self.leaves(&def, &[])?;
        let meta = self.first(&id.0, self.book.eyes.last().map(|e| &e.meta))?;
        Ok(made(State::Eye(Eye { meta, def })))
    }

    pub fn set_eye(&self, id: &EyeId, def: EyeDef) -> Changed {
        let eye = self.live_eye(id)?;
        def.check(self.book, Some(id))?;
        self.leaves(&def, &eye.def.without)?;
        Ok(self.rewritten(eye.clone(), State::Eye, |e| e.def = def))
    }

    /// The layers a kept view leaves out are there; one it left out before may be gone since.
    fn leaves(&self, def: &EyeDef, was: &[LayerId]) -> Result<(), EditError> {
        def.without.iter().filter(|l| !was.contains(l)).try_for_each(|l| live_layer(self.book, l).map(|_| ()))
    }

    pub fn delete_eye(&self, id: &EyeId) -> Changed {
        Ok(self.rewritten(self.live_eye(id)?.clone(), State::Eye, |e| e.meta.deleted = true))
    }

    /// Between `after` and the next key above it: two views that were kept apart may have the same key.
    pub fn move_eye(&self, id: &EyeId, after: Option<&EyeId>) -> Changed {
        let eye = self.live_eye(id)?;
        if after == Some(id) {
            return Err(EditError::Invalid("a kept view cannot come after itself"));
        }
        let lo = after.map(|a| self.live_eye(a)).transpose()?.map(|a| &a.meta.order);
        let mut others = self.book.eyes.iter().filter(|e| e.meta.id != id.0).map(|e| &e.meta.order);
        let order = OrderKey::between(lo, others.find(|o| lo.is_none_or(|lo| *o > lo)))?;
        Ok(self.rewritten(eye.clone(), State::Eye, |e| e.meta.order = order))
    }

    fn live_eye(&self, id: &EyeId) -> Result<&'a Eye, EditError> {
        self.book.live_eyes().find(|e| e.meta.id == id.0).ok_or_else(|| EditError::NoEye(id.clone()))
    }

    pub fn add_type(&self, id: &TypeId, def: TypeDef) -> Changed {
        free(self.book.part_type(id).is_some(), &id.0)?;
        def.check(self.book, id)?;
        let meta = self.first(&id.0, self.book.part_types.last().map(|t| &t.meta))?;
        Ok(made(State::Type(PartType { meta, def })))
    }

    pub fn set_type(&self, id: &TypeId, def: TypeDef) -> Changed {
        let old = self
            .book
            .part_type(id)
            .filter(|t| !t.meta.deleted)
            .ok_or(EditError::Invalid("The part type is missing"))?;
        if old.def.size.role() != def.size.role() {
            return Err(EditError::Invalid("A part type keeps its role"));
        }
        def.check(self.book, id)?;
        Ok(self.rewritten(old.clone(), State::Type, |t| t.def = def))
    }

    pub fn add_material(&self, id: &MatterId, def: MatterDef) -> Changed {
        free(self.book.matter(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.materials.last().map(|m| &m.meta))?;
        Ok(made(State::Matter(Matter { meta, def })))
    }

    pub fn set_material(&self, id: &MatterId, def: MatterDef) -> Changed {
        let matter = self.live_matter(id)?;
        def.check(self.book, Some(id))?;
        Ok(self.rewritten(matter.clone(), State::Matter, |m| m.def = def))
    }

    pub fn delete_material(&self, id: &MatterId) -> Changed {
        let matter = self.live_matter(id)?;
        if self.book.uses(id) {
            return Err(EditError::Invalid("a part is made of this material: give it another one first"));
        }
        Ok(self.rewritten(matter.clone(), State::Matter, |m| m.meta.deleted = true))
    }

    fn live_matter(&self, id: &MatterId) -> Result<&'a Matter, EditError> {
        self.book.live_materials().find(|m| m.meta.id == id.0).ok_or_else(|| EditError::NoMaterial(id.clone()))
    }

    pub fn add_level(&self, id: &LevelId, def: LevelDef) -> Changed {
        free(self.book.level(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.levels.last().map(|l| &l.meta))?;
        Ok(made(State::Level(Level { meta, def })))
    }

    pub fn set_level(&self, id: &LevelId, def: LevelDef) -> Changed {
        let level = self.live_level(id)?;
        def.check(self.book, Some(id))?;
        Ok(self.rewritten(level.clone(), State::Level, |l| l.def = def))
    }

    pub fn delete_level(&self, id: &LevelId) -> Changed {
        Ok(self.rewritten(self.live_level(id)?.clone(), State::Level, |l| l.meta.deleted = true))
    }

    fn live_level(&self, id: &LevelId) -> Result<&'a Level, EditError> {
        self.book.live_levels().find(|l| l.meta.id == id.0).ok_or_else(|| EditError::NoLevel(id.clone()))
    }

    pub fn add_line_type(&self, id: &LineTypeId, def: LineTypeDef) -> Changed {
        free(self.book.line_type(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.line_types.last().map(|l| &l.meta))?;
        Ok(made(State::LineType(LineType { meta, def })))
    }

    pub fn set_line_type(&self, id: &LineTypeId, def: LineTypeDef) -> Changed {
        let line_type = self.live_line_type(id)?;
        def.check(self.book, Some(id))?;
        Ok(self.rewritten(line_type.clone(), State::LineType, |l| l.def = def))
    }

    pub fn delete_line_type(&self, id: &LineTypeId) -> Changed {
        Ok(self.rewritten(self.live_line_type(id)?.clone(), State::LineType, |l| l.meta.deleted = true))
    }

    fn live_line_type(&self, id: &LineTypeId) -> Result<&'a LineType, EditError> {
        self.book.live_line_types().find(|l| l.meta.id == id.0).ok_or_else(|| EditError::NoLineType(id.clone()))
    }

    pub fn add_grid(&self, id: &GridId, def: GridDef) -> Changed {
        free(self.book.grid(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.grids.last().map(|g| &g.meta))?;
        Ok(made(State::Grid(Grid { meta, def })))
    }

    pub fn set_grid(&self, id: &GridId, def: GridDef) -> Changed {
        let grid = self.the_grid(id)?;
        def.check(self.book, Some(id))?;
        Ok(self.rewritten(grid.clone(), State::Grid, |g| g.def = def))
    }

    pub fn delete_grid(&self, id: &GridId) -> Changed {
        Ok(self.rewritten(self.the_grid(id)?.clone(), State::Grid, |g| g.meta.deleted = true))
    }

    fn the_grid(&self, id: &GridId) -> Result<&'a Grid, EditError> {
        self.book.grid(id).filter(|g| !g.meta.deleted).ok_or_else(|| EditError::NoGrid(id.clone()))
    }

    pub fn add_recipe(&self, id: &RecipeId, def: RecipeDef) -> Changed {
        free(self.book.recipe(id).is_some(), &id.0)?;
        def.check(self.book, None)?;
        let meta = self.first(&id.0, self.book.recipes.last().map(|r| &r.meta))?;
        Ok(made(State::Recipe(Recipe { meta, def })))
    }

    pub fn set_recipe(&self, id: &RecipeId, def: RecipeDef) -> Changed {
        let recipe = self.the_recipe(id)?;
        if !def.name.eq_ignore_ascii_case(&recipe.def.name) {
            self.book.nobody_runs(recipe)?;
        }
        def.check(self.book, Some(id))?;
        Ok(self.rewritten(recipe.clone(), State::Recipe, |r| r.def = def))
    }

    pub fn delete_recipe(&self, id: &RecipeId) -> Changed {
        let recipe = self.the_recipe(id)?;
        self.book.nobody_runs(recipe)?;
        Ok(self.rewritten(recipe.clone(), State::Recipe, |r| r.meta.deleted = true))
    }

    pub fn add_use(&self, id: &UseId, def: UseDef) -> Changed {
        free(self.book.used(id).is_some(), &id.0)?;
        def.check(self.book)?;
        let meta = self.first(&id.0, self.book.uses.last().map(|u| &u.meta))?;
        Ok(made(State::Use(Use { meta, def })))
    }

    pub fn set_use(&self, id: &UseId, def: UseDef) -> Changed {
        let used = self.the_use(id)?;
        def.check(self.book)?;
        Ok(self.rewritten(used.clone(), State::Use, |u| u.def = def))
    }

    pub fn delete_use(&self, id: &UseId) -> Changed {
        Ok(self.rewritten(self.the_use(id)?.clone(), State::Use, |u| u.meta.deleted = true))
    }

    fn the_use(&self, id: &UseId) -> Result<&'a Use, EditError> {
        self.book.used(id).filter(|u| !u.meta.deleted).ok_or_else(|| EditError::NoUse(id.clone()))
    }

    fn the_recipe(&self, id: &RecipeId) -> Result<&'a Recipe, EditError> {
        self.book.recipe(id).filter(|r| !r.meta.deleted).ok_or_else(|| EditError::NoRecipe(id.clone()))
    }
}
