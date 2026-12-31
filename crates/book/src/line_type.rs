//! The line types that a project keeps, each by a name (2.18, V403). A line keeps the pieces it is drawn with: what is changed or
//! removed here is what the next line is offered, and a layer is what changes many lines at once.

use crate::edit::EditError;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta};
use crate::pen::Dash;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineTypeId(pub String);

#[derive(Clone, Debug, PartialEq)]
pub struct LineTypeDef {
    pub name: String,
    /// Of pieces or lengths of its own: the usual ones have their names already.
    pub dash: Dash,
}

/// A kept line type, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct LineType {
    pub meta: Meta,
    pub def: LineTypeDef,
}

impl LineType {
    pub fn id(&self) -> LineTypeId {
        LineTypeId(self.meta.id.clone())
    }
}

impl LineTypeDef {
    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&LineTypeId>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a line type needs a name");
        }
        if Dash::ALL.contains(&self.dash) {
            return bad(
                "that line type is there already: a kept one has lengths or pieces of its own, as dashed 10 5 or made 10 -3 0 -3",
            );
        }
        if book.line_type_named(&self.name, but).is_some() {
            return bad("another line type has that name");
        }
        let same = |l: &LineType| l.def.dash == self.dash && but.is_none_or(|b| b.0 != l.meta.id);
        if book.live_line_types().any(same) { bad("another line type has those pieces") } else { Ok(()) }
    }
}

impl Book {
    /// The live line types, in the order they were made.
    pub fn live_line_types(&self) -> impl Iterator<Item = &LineType> {
        self.line_types.iter().filter(|l| !l.meta.deleted)
    }

    pub fn line_type(&self, id: &LineTypeId) -> Option<&LineType> {
        self.line_types.iter().find(|l| l.meta.id == id.0)
    }

    /// The live line type of that name, whatever its case, `but` one.
    pub fn line_type_named(&self, name: &str, but: Option<&LineTypeId>) -> Option<&LineType> {
        let name = name.trim();
        self.live_line_types().find(|l| l.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != l.meta.id))
    }
}

impl ToJson for LineType {
    fn write(&self, out: &mut Out) {
        out.obj().field("meta", &self.meta).field("name", &self.def.name).field("dash", &self.def.dash);
    }
}

impl FromJson for LineType {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { meta: f.req("meta")?, def: LineTypeDef { name: f.req("name")?, dash: f.req("dash")? } })
    }
}
