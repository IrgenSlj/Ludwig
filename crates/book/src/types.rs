//! A project keeps the sizes to use for the next part of each building type.
//! A part names its type by id and keeps its own geometry and material.
use crate::about::Role;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::layer::LayerId;
use crate::matter::MadeOf;
use crate::model::{Book, Meta};
use crate::refused::EditError;
use ludwig_math::tol::{EXTENT, RESOLUTION};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypeId(pub String);

/// The sizes that belong to a profile, in mm. The path or the standing height
/// that the hand supplies belongs to each individual part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Wall { thickness: f64, height: f64 },
    Slab { thickness: f64 },
    Beam { width: f64, height: f64 },
    Column { width: f64, depth: f64 },
    Roof { thickness: f64 },
    Finish { thickness: f64 },
}

impl Size {
    pub fn role(self) -> Role {
        match self {
            Self::Wall { .. } => Role::Wall,
            Self::Slab { .. } => Role::Slab,
            Self::Beam { .. } => Role::Beam,
            Self::Column { .. } => Role::Column,
            Self::Roof { .. } => Role::Roof,
            Self::Finish { .. } => Role::Covering,
        }
    }

    fn valid(self) -> bool {
        let good = |mm: f64| (RESOLUTION..=EXTENT).contains(&mm);
        match self {
            Self::Wall { thickness, height } => good(thickness) && good(height),
            Self::Slab { thickness } | Self::Roof { thickness } | Self::Finish { thickness } => good(thickness),
            Self::Beam { width, height } => good(width) && good(height),
            Self::Column { width, depth } => good(width) && good(depth),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeDef {
    pub name: String,
    pub size: Size,
    pub layer: Option<LayerId>,
    pub material: Option<MadeOf>,
}

impl TypeDef {
    fn fault(&self) -> Option<&'static str> {
        if self.name.is_empty() || self.name.trim() != self.name {
            return Some("A part type needs a name without leading or trailing spaces");
        }
        (!self.size.valid()).then_some("A part type needs positive sizes within model space")
    }

    pub(crate) fn check(&self, book: &Book, id: &TypeId) -> Result<(), EditError> {
        if let Some(why) = self.fault() {
            return Err(EditError::Invalid(why));
        }
        if book
            .part_types
            .iter()
            .any(|t| !t.meta.deleted && t.meta.id != id.0 && t.def.name.eq_ignore_ascii_case(&self.name))
        {
            return Err(EditError::Invalid("Another part type has that name"));
        }
        if let Some(layer) = self.layer.as_ref().filter(|l| book.layer(l).is_none_or(|l| l.meta.deleted)) {
            return Err(EditError::NoLayer(layer.clone()));
        }
        self.material.as_ref().map_or(Ok(()), |of| of.check(book))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartType {
    pub meta: Meta,
    pub def: TypeDef,
}

impl PartType {
    pub fn id(&self) -> TypeId {
        TypeId(self.meta.id.clone())
    }
}

impl Book {
    pub fn part_type(&self, id: &TypeId) -> Option<&PartType> {
        self.part_types.iter().find(|t| t.meta.id == id.0)
    }
}

impl ToJson for PartType {
    fn write(&self, out: &mut Out) {
        let d = &self.def;
        let mut row = out.obj();
        row.field("meta", &self.meta).field("name", &d.name).field("role", &d.size.role());
        match d.size {
            Size::Wall { thickness, height } => row.field("thickness", &thickness).field("height", &height),
            Size::Slab { thickness } | Size::Roof { thickness } | Size::Finish { thickness } => {
                row.field("thickness", &thickness)
            }
            Size::Beam { width, height } => row.field("width", &width).field("height", &height),
            Size::Column { width, depth } => row.field("width", &width).field("depth", &depth),
        };
        row.field_if(d.layer.is_some(), "layer", &d.layer.as_ref().map(|l| &l.0)).field_if(
            d.material.is_some(),
            "material",
            &d.material,
        );
    }
}

impl FromJson for PartType {
    fn read(value: &Value) -> Result<Self, Error> {
        let f = Fields::of(value)?;
        let size = match f.req("role")? {
            Role::Wall => Size::Wall { thickness: f.req("thickness")?, height: f.req("height")? },
            Role::Slab => Size::Slab { thickness: f.req("thickness")? },
            Role::Beam => Size::Beam { width: f.req("width")?, height: f.req("height")? },
            Role::Column => Size::Column { width: f.req("width")?, depth: f.req("depth")? },
            Role::Roof => Size::Roof { thickness: f.req("thickness")? },
            Role::Covering => Size::Finish { thickness: f.req("thickness")? },
            _ => return Err(Error::new("This role has no part type").in_field("role")),
        };
        let def =
            TypeDef { name: f.req("name")?, size, layer: f.opt("layer")?.map(LayerId), material: f.opt("material")? };
        if let Some(why) = def.fault() {
            return Err(Error::new(why));
        }
        Ok(Self { meta: f.req("meta")?, def })
    }
}
