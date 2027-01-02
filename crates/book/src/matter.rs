//! The materials of a project (4.6, V291): each has a name of its own, is one of the catalogue's kinds, and says how it looks.
//! The kind gives the hatch where a part of it is cut. A part says one of them, or a kind and no more.

use crate::edit::Edit;
use crate::facts;
pub use crate::ids::MatterId;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta, Part, PartId, PlaceId};
use crate::pen::Colour;
use crate::refused::EditError;
use crate::sift::{self, Thing};
use crate::types::{PartType, TypeDef};
use ludwig_material::catalogue::Material;
use ludwig_material::look::{Known, Look};

/// How each name of a kind begins, and no id or name of a project's own.
const CATALOGUE: &str = "LW-";

/// What a part is made of.
#[derive(Clone, Debug, PartialEq)]
pub enum MadeOf {
    /// No more is known than its kind.
    Kind(Material),
    /// One of the project's.
    Own(MatterId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatterDef {
    pub name: String,
    pub kind: Material,
    pub look: Look,
}

/// A material of the project, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Matter {
    pub meta: Meta,
    pub def: MatterDef,
}

impl Matter {
    pub fn id(&self) -> MatterId {
        MatterId(self.meta.id.clone())
    }
}

impl From<Material> for MadeOf {
    fn from(kind: Material) -> Self {
        MadeOf::Kind(kind)
    }
}

impl From<&Known> for MatterDef {
    fn from(known: &Known) -> Self {
        Self { name: known.name.to_owned(), kind: known.kind, look: known.look }
    }
}

impl MatterDef {
    fn fault(&self) -> Option<&'static str> {
        let share = |x: f64| (0.0..=1.0).contains(&x);
        if self.name.is_empty() || self.name.trim() != self.name {
            return Some("a material needs a name, without a space before or after it");
        }
        if self.name.starts_with(CATALOGUE) {
            return Some("a material's own name does not begin with LW-");
        }
        // What nobody could see is not there.
        (self.look.colour > 0xff_ffff || !share(self.look.gloss) || !share(self.look.clear) || self.look.clear == 1.0)
            .then_some("a material's gloss is from 0 to 1, and how clear it is from 0 to less than 1")
    }

    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub(crate) fn check(&self, book: &Book, but: Option<&MatterId>) -> Result<(), EditError> {
        match self.fault() {
            Some(why) => Err(EditError::Invalid(why)),
            None if book.matter_named(&self.name, but).is_some() => {
                Err(EditError::Invalid("another material has that name"))
            }
            None => Ok(()),
        }
    }
}

/// A material of the project, or a kind with no more said, and the solids that are of it and show.
#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    pub of: MadeOf,
    pub solids: Vec<(PartId, PlaceId)>,
    /// Something is of it, whether it shows or not.
    pub used: bool,
}

impl MadeOf {
    pub(crate) fn check(&self, book: &Book) -> Result<(), EditError> {
        match self {
            MadeOf::Own(id) if book.matter(id).is_none() => Err(EditError::NoMaterial(id.clone())),
            _ => Ok(()),
        }
    }

    /// Its kind; none where the project does not know it.
    pub fn kind(&self, book: &Book) -> Option<Material> {
        match self {
            MadeOf::Kind(kind) => Some(*kind),
            MadeOf::Own(id) => Some(book.matter(id)?.def.kind),
        }
    }

    pub fn look(&self, book: &Book) -> Option<Look> {
        match self {
            MadeOf::Kind(kind) => Some(kind.look()),
            MadeOf::Own(id) => Some(book.matter(id)?.def.look),
        }
    }

    /// What it is asked for by: the kind's name in the catalogue, or its own.
    pub fn name<'a>(&self, book: &'a Book) -> Option<&'a str> {
        match self {
            MadeOf::Kind(kind) => Some(kind.name()),
            MadeOf::Own(id) => Some(&book.matter(id)?.def.name),
        }
    }

    /// What a file and a call have for it.
    pub fn id(&self) -> &str {
        match self {
            MadeOf::Kind(kind) => kind.name(),
            MadeOf::Own(id) => &id.0,
        }
    }

    /// The same as a person reads it.
    pub fn called<'a>(&self, book: &'a Book) -> Option<&'a str> {
        match self {
            MadeOf::Kind(kind) => Some(kind.description()),
            own => own.name(book),
        }
    }
}

impl Book {
    /// The project's live materials, in the order they were made.
    pub fn live_materials(&self) -> impl Iterator<Item = &Matter> {
        self.materials.iter().filter(|m| !m.meta.deleted)
    }

    /// Also one that was removed since: a part that another copy of the book gave it to meanwhile keeps its look.
    pub fn matter(&self, id: &MatterId) -> Option<&Matter> {
        self.materials.iter().find(|m| m.meta.id == id.0)
    }

    /// The live material of that name, whatever its case, `but` one.
    pub fn matter_named(&self, name: &str, but: Option<&MatterId>) -> Option<&Matter> {
        let name = name.trim();
        self.live_materials().find(|m| m.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != m.meta.id))
    }

    /// Its live materials as they were made, then the kinds that solids are of with no more said.
    pub fn stock(&self) -> Vec<Stock> {
        let own = |m: &Matter| Stock { of: MadeOf::Own(m.id()), solids: Vec::new(), used: self.uses(&m.id()) };
        let mut all: Vec<Stock> = self.live_materials().map(own).collect();
        for thing in sift::solids(self) {
            let Thing::Solid(part, place) = thing else { continue };
            let Some(of) = facts::material(part, Some(place)) else { continue };
            let solid = (part.id(), place.id);
            match all.iter_mut().find(|s| s.of == *of) {
                Some(stock) => stock.solids.push(solid),
                None => all.push(Stock { of: of.clone(), solids: vec![solid], used: true }),
            }
        }
        all
    }

    /// What puts `new` wherever `old` is said: of a live part, of one of its places, of a type for the next part.
    pub fn put_for(&self, old: &MadeOf, new: &MadeOf) -> Vec<Edit> {
        let parts = self.parts.iter().filter(|p| !p.meta.deleted).filter_map(|p| {
            let mut def = p.def.clone();
            def.about.put_for(old, new);
            let places: Vec<PlaceId> = def.places.iter().map(|place| place.id).collect();
            places.into_iter().for_each(|id| def.places.about(id).into_iter().for_each(|a| a.put_for(old, new)));
            (def != p.def).then(|| Edit::SetPart { id: p.id(), def })
        });
        let of_old = |t: &&PartType| !t.meta.deleted && t.def.material.as_ref() == Some(old);
        let types = self.part_types.iter().filter(of_old).map(|t| {
            let def = TypeDef { material: Some(new.clone()), ..t.def.clone() };
            Edit::SetType { id: t.id(), def }
        });
        parts.chain(types).collect()
    }

    /// Whether a live part, one of its places or a type for the next part is of it.
    pub fn uses(&self, id: &MatterId) -> bool {
        let of = |made: Option<&MadeOf>| matches!(made, Some(MadeOf::Own(own)) if own == id);
        let of_part = |p: &Part| {
            of(facts::material(p, None)) || p.def.places.iter().any(|place| of(facts::material(p, Some(place))))
        };
        self.parts.iter().filter(|p| !p.meta.deleted).any(of_part)
            || self.part_types.iter().any(|t| !t.meta.deleted && of(t.def.material.as_ref()))
    }
}

/// The name of a kind, or the id of a material of the project.
impl ToJson for MadeOf {
    fn write(&self, out: &mut Out) {
        match self {
            MadeOf::Kind(kind) => kind.write(out),
            MadeOf::Own(id) => out.str(&id.0),
        }
    }
}

impl FromJson for MadeOf {
    fn read(v: &Value) -> Result<Self, Error> {
        let name = String::read(v)?;
        if name.starts_with(CATALOGUE) {
            return Material::read(v).map(MadeOf::Kind);
        }
        Ok(MadeOf::Own(MatterId(name)))
    }
}

/// `{"meta", "name": "Oak", "kind": "LW-TIMBER", "colour": "#c9a578", "gloss": 0.2, "metal": true, "clear": 0.5}`; the last three
/// are left out where it is matt, no metal and nothing is seen through it.
impl ToJson for Matter {
    fn write(&self, out: &mut Out) {
        let MatterDef { name, kind, look } = &self.def;
        let mut o = out.obj();
        o.field("meta", &self.meta).field("name", name).field("kind", kind).field("colour", &Colour(look.colour));
        o.field_if(look.gloss != 0.0, "gloss", &look.gloss).field_if(look.metal, "metal", &look.metal);
        o.field_if(look.clear != 0.0, "clear", &look.clear);
    }
}

impl FromJson for Matter {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let Colour(colour) = f.req("colour")?;
        let look =
            Look { colour, gloss: f.or("gloss", 0.0)?, metal: f.or("metal", false)?, clear: f.or("clear", 0.0)? };
        let def = MatterDef { name: f.req("name")?, kind: f.req("kind")?, look };
        match def.fault() {
            Some(why) => Err(Error::new(why)),
            None => Ok(Self { meta: f.req("meta")?, def }),
        }
    }
}
