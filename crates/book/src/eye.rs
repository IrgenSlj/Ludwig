//! Eyes (V125): the places the solids are looked at from that a project keeps, each by its name. An eye says what a view
//! shows in numbers a view takes back exactly, what the solids look like there, and nothing of the screen, so it is the same view on another one. The book
//! stores it; the engine looks through it.

use crate::Point3;
use crate::dress::Dress;
pub use crate::ids::EyeId;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::layer::LayerId;
use crate::model::{Book, Meta};
use crate::refused::EditError;
use crate::walk::Walk;

/// The name of the kept view a book opens on, in any case.
pub const HOME: &str = "Home";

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
    /// How it sees in perspective: mm, before a picture 24 mm high. A short one sees wide.
    pub lens: f64,
    /// Whether what stands upright stays so in perspective, however it looks up or down: the picture is shifted, not tilted.
    pub upright: bool,
    /// How wide the picture is to how high, as 3 to 2; else it is as wide as its window.
    pub format: Option<[f64; 2]>,
}

/// The lens of a view that says none, a wide one for a building without its edges running away.
pub const LENS: f64 = 28.0;
/// From a view all round to a far detail.
pub const LENSES: [f64; 2] = [8.0, 1200.0];
/// The longest picture is so many times as long as it is wide.
const LONGEST: f64 = 10.0;
/// With upright lines an eye looks no steeper up or down, degrees: beyond it the picture is all stretched.
pub const STEEPEST: f64 = 60.0;

impl Stand {
    /// A parallel view, or one through the usual lens, as wide as its window.
    pub fn new(middle: Point3, [turn, tilt]: [f64; 2], height: f64, perspective: bool) -> Self {
        Self { middle, turn, tilt, height, perspective, lens: LENS, upright: false, format: None }
    }

    /// Why nothing can be looked at from there.
    pub fn fault(&self) -> Option<&'static str> {
        let Self { middle, turn, tilt, height, perspective, lens, upright, format } = *self;
        if !(middle.is_finite() && turn.is_finite() && tilt.abs() <= 90.0 && height.is_finite() && height > 0.0) {
            return Some("a kept view needs a finite middle and turn, a tilt within 90 degrees and a height above 0");
        }
        if !(LENSES[0]..=LENSES[1]).contains(&lens) {
            return Some("a lens is from 8 to 1200 mm");
        }
        if perspective && upright && tilt.abs() > STEEPEST {
            return Some("with upright lines an eye looks at most 60 degrees up or down");
        }
        let fits =
            |[wide, high]: [f64; 2]| wide > 0.0 && high > 0.0 && (1.0 / LONGEST..=LONGEST).contains(&(wide / high));
        if !format.is_none_or(fits) {
            return Some("a format is how wide to how high, as [3, 2], and at most ten times as long as wide");
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeDef {
    pub name: String,
    pub stand: Stand,
    pub dress: Dress,
    /// The layers that are not shown in it, beside those that are hidden anyway.
    pub without: Vec<LayerId>,
    /// It goes along instead of standing still; the stand then says how it looks, and not from where.
    pub walk: Option<Walk>,
    /// The folder it lies in, in the list of them.
    pub folder: Option<String>,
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
    /// On paper, with all its layers.
    pub fn new(name: impl Into<String>, stand: Stand) -> Self {
        Self { name: name.into(), stand, dress: Dress::default(), without: Vec::new(), walk: None, folder: None }
    }

    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&EyeId>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a kept view needs a name");
        }
        if self.folder.as_ref().is_some_and(|name| name.trim().is_empty()) {
            return bad("a folder needs a name");
        }
        if book.eye_named(&self.name, but).is_some() {
            return bad("another kept view has that name");
        }
        if let Some(walk) = &self.walk {
            if !self.stand.perspective {
                return bad("a walk is seen in perspective, through a lens");
            }
            walk.check(book, but, but.and_then(|id| book.eye(id)).and_then(|e| e.def.walk.as_ref()))?;
        }
        self.stand.fault().map_or(Ok(()), bad)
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
        o.field_if(self.lens != LENS, "lens", &self.lens).field_if(self.upright, "upright", &true);
        o.field_if(self.format.is_some(), "format", &self.format);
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
            lens: f.or("lens", LENS)?,
            upright: f.or("upright", false)?,
            format: f.opt("format")?,
        })
    }
}

impl ToJson for Eye {
    fn write(&self, out: &mut Out) {
        let EyeDef { name, stand, dress, without, walk, folder } = &self.def;
        let without: Vec<&String> = without.iter().map(|l| &l.0).collect();
        let mut o = out.obj();
        o.field("meta", &self.meta).field("name", name).field("stand", stand);
        o.field_if(*dress != Dress::default(), "dress", dress).field_if(!without.is_empty(), "without", &without);
        o.field_if(walk.is_some(), "walk", walk).field_if(folder.is_some(), "folder", folder);
    }
}

impl FromJson for Eye {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let dress = f.or("dress", Dress::default())?;
        let without = f.or("without", Vec::new())?.into_iter().map(LayerId).collect();
        let (name, stand, walk, folder) = (f.req("name")?, f.req("stand")?, f.opt("walk")?, f.opt("folder")?);
        Ok(Self { meta: f.req("meta")?, def: EyeDef { name, stand, dress, without, walk, folder } })
    }
}
