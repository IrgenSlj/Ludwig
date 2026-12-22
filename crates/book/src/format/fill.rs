//! A hatch's section fill and the spans that bend its rings (D8), as a book writes them. A section keeps its
//! families as laid: `{"material", "families": [{"angle", "pitch", "origin"?, "shift"?, "dashes"?}], "unit"}`. A
//! ring's span is `null` for a straight edge and `{"center", "ccw"}` for an arc.

use crate::Vec2;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value, read_name};
use crate::model::{Section, Span};
use ludwig_material::catalogue::Material;
use ludwig_material::pattern::Family;

impl ToJson for Section {
    fn write(&self, out: &mut Out) {
        out.obj().field("material", &self.material).field("families", &self.families).field("unit", &self.unit);
    }
}

impl FromJson for Section {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Section { material: f.req("material")?, families: f.req("families")?, unit: f.req("unit")? })
    }
}

impl ToJson for Family {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("angle", &self.angle_deg)
            .field("pitch", &self.pitch)
            .field_if(self.origin != Vec2::ZERO, "origin", &self.origin)
            .field_if(self.shift != 0.0, "shift", &self.shift)
            .field_if(!self.dashes.is_empty(), "dashes", &self.dashes);
    }
}

impl FromJson for Family {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Family {
            angle_deg: f.req("angle")?,
            origin: f.or("origin", Vec2::ZERO)?,
            shift: f.or("shift", 0.0)?,
            pitch: f.req("pitch")?,
            dashes: f.or("dashes", Vec::new())?,
        })
    }
}

impl ToJson for Span {
    fn write(&self, out: &mut Out) {
        match self {
            Span::Line => out.null(),
            Span::Arc { center, ccw } => {
                out.obj().field("center", center).field("ccw", ccw);
            }
        }
    }
}

impl FromJson for Span {
    fn read(v: &Value) -> Result<Self, Error> {
        if let Value::Null = v {
            return Ok(Span::Line);
        }
        let f = Fields::of(v)?;
        Ok(Span::Arc { center: f.req("center")?, ccw: f.req("ccw")? })
    }
}

/// A material's JSON form is its catalogue name, as a section fill keeps it.
impl ToJson for Material {
    fn write(&self, out: &mut Out) {
        out.str(self.name());
    }
}

impl FromJson for Material {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(Material::ALL[read_name(v, &Material::ALL.map(Material::name))?])
    }
}
