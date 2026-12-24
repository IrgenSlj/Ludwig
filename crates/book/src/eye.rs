//! Eyes (V125): the places the solids are looked at from that a project keeps, each by its name. An eye says what a view
//! shows in numbers a view takes back exactly, what the solids look like there, and nothing of the screen, so it is the same view on another one. The book
//! stores it; the engine looks through it.

use crate::Point3;
use crate::dress::Dress;
use crate::edit::EditError;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta};

/// The name of the kept view a book opens on, in any case.
pub const HOME: &str = "Home";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EyeId(pub String);

/// Where an eye stands and what it sees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The point of the model in the middle of the view, which it turns about.
    pub middle: Point3,
    /// Degrees the eye stands round the upright axis from +x, and above the ground: 90 looks straight down.
    pub turn: f64,
    pub tilt: f64,
    /// How much of the model, in mm at the middle, the view shows from top to bottom.
    pub height: f64,
    /// Else the view is parallel.
    pub perspective: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeDef {
    pub name: String,
    pub stand: Stand,
    pub dress: Dress,
}

/// An eye, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Eye {
    pub meta: Meta,
    pub def: EyeDef,
}

impl Eye {
    pub fn id(&self) -> EyeId {
        EyeId(self.meta.id.clone())
    }
}

impl EyeDef {
    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&EyeId>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        let Stand { middle, turn, tilt, height, .. } = self.stand;
        if self.name.trim().is_empty() {
            return bad("a kept view needs a name");
        }
        if book.eye_named(&self.name, but).is_some() {
            return bad("another kept view has that name");
        }
        if !(middle.is_finite() && turn.is_finite() && tilt.abs() <= 90.0 && height.is_finite() && height > 0.0) {
            return bad("a kept view needs a finite middle and turn, a tilt within 90 degrees and a height above 0");
        }
        Ok(())
    }
}

impl Book {
    /// The live eyes, in the order they were kept.
    pub fn live_eyes(&self) -> impl Iterator<Item = &Eye> {
        self.eyes.iter().filter(|e| !e.meta.deleted)
    }

    pub fn eye(&self, id: &EyeId) -> Option<&Eye> {
        self.eyes.iter().find(|e| e.meta.id == id.0)
    }

    /// The live eye of that name, whatever its case, `but` one.
    pub fn eye_named(&self, name: &str, but: Option<&EyeId>) -> Option<&Eye> {
        let name = name.trim();
        self.live_eyes().find(|e| e.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != e.meta.id))
    }
}

impl ToJson for Stand {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("middle", &self.middle).field("turn", &self.turn).field("tilt", &self.tilt);
        o.field("height", &self.height).field_if(self.perspective, "perspective", &true);
    }
}

impl FromJson for Stand {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            middle: f.req("middle")?,
            turn: f.req("turn")?,
            tilt: f.req("tilt")?,
            height: f.req("height")?,
            perspective: f.or("perspective", false)?,
        })
    }
}

impl ToJson for Eye {
    fn write(&self, out: &mut Out) {
        let EyeDef { name, stand, dress } = &self.def;
        let mut o = out.obj();
        o.field("meta", &self.meta).field("name", name).field("stand", stand);
        o.field_if(*dress != Dress::default(), "dress", dress);
    }
}

impl FromJson for Eye {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let dress = f.or("dress", Dress::default())?;
        Ok(Self { meta: f.req("meta")?, def: EyeDef { name: f.req("name")?, stand: f.req("stand")?, dress } })
    }
}
