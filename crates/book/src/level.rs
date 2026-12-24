//! Levels (G2, V156): the heights a project names, as "First floor" at 2,800 mm. A part stands on one of them: the one that
//! was said of it, else the one its foot tells.

use crate::about::Role;
use crate::edit::EditError;
use crate::extent::heights;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta, Part, PartPlace};
use ludwig_math::tol::RESOLUTION;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LevelId(pub String);

#[derive(Clone, Debug, PartialEq)]
pub struct LevelDef {
    pub name: String,
    /// In mm over the model's zero.
    pub height: f64,
}

/// A level, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub meta: Meta,
    pub def: LevelDef,
}

impl Level {
    pub fn id(&self) -> LevelId {
        LevelId(self.meta.id.clone())
    }
}

impl LevelDef {
    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&LevelId>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a level needs a name");
        }
        if !self.height.is_finite() {
            return bad("a level needs a height");
        }
        if book.level_named(&self.name, but).is_some() {
            return bad("another level has that name");
        }
        let near = |l: &Level| (l.def.height - self.height).abs() <= RESOLUTION && but.is_none_or(|b| b.0 != l.meta.id);
        // Nobody could tell which of the two a part stands on.
        if book.live_levels().any(near) { bad("another level lies at that height") } else { Ok(()) }
    }
}

impl Book {
    /// The live levels, in the order they were made.
    pub fn live_levels(&self) -> impl Iterator<Item = &Level> {
        self.levels.iter().filter(|l| !l.meta.deleted)
    }

    pub fn level(&self, id: &LevelId) -> Option<&Level> {
        self.levels.iter().find(|l| l.meta.id == id.0)
    }

    /// The live level of that name, whatever its case, `but` one.
    pub fn level_named(&self, name: &str, but: Option<&LevelId>) -> Option<&Level> {
        let name = name.trim();
        self.live_levels().find(|l| l.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != l.meta.id))
    }

    /// The highest live level at a height or under it.
    fn level_under(&self, height: f64) -> Option<&Level> {
        let mut under: Option<&Level> = None;
        for level in self.live_levels().filter(|l| l.def.height <= height + RESOLUTION) {
            if under.is_none_or(|u| u.def.height < level.def.height) {
                under = Some(level);
            }
        }
        under
    }

    /// The level a part stands on at one of its places, or at all of them where they agree: the one that was said, else the
    /// highest one under its foot. A slab carries the level that is walked on, so its top tells.
    pub fn level_of(&self, part: &Part, place: Option<&PartPlace>) -> Option<&Level> {
        let Some(place) = place else {
            let mut all = part.def.places.iter().map(|p| self.level_of(part, Some(p)));
            let first = all.next()??;
            return all.all(|l| l.is_some_and(|l| l.meta.id == first.meta.id)).then_some(first);
        };
        let said = place.about.level.as_ref().or(part.def.about.level.as_ref());
        said.and_then(|id| self.level(id)).filter(|l| !l.meta.deleted).or_else(|| {
            let [foot, top] = heights(self, part, &place.frame)?;
            let slab = place.about.role.or(part.def.about.role) == Some(Role::Slab);
            self.level_under(if slab { top } else { foot })
        })
    }
}

impl ToJson for Level {
    fn write(&self, out: &mut Out) {
        out.obj().field("meta", &self.meta).field("name", &self.def.name).field("height", &self.def.height);
    }
}

impl FromJson for Level {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { meta: f.req("meta")?, def: LevelDef { name: f.req("name")?, height: f.req("height")? } })
    }
}
