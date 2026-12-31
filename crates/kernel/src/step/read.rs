//! A STEP file back as bodies: what [`step()`](super::step()) writes comes back as it was, and what others write as they mean it.
//! A line of a kind it does not know is refused by its number, and every body passes the same check as one of our own.

use super::solid::{Making, Space};
use super::text::{Line, Value, lines};
use crate::body::Body;
use crate::fault::Fault;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::Transform;
use ludwig_math::vec::Vec3;
use std::fmt;

/// One part of a file, as [`Exported`](super::Exported) wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub name: String,
    pub body: Body,
    /// What each face is called; one without a name has an empty one.
    pub faces: Vec<String>,
    /// Where it stands; at least once.
    pub places: Vec<Transform>,
}

/// Why a file is not read, by the number of the line.
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// It breaks off or is no such file here: a line of the text, from 1.
    Text { line: usize },
    /// Two lines have this number.
    Twice { id: usize },
    /// The line is missing, or it does not have what is asked of it.
    Wanted { id: usize, what: &'static str },
    /// The line is of a kind that is not read.
    Unknown { id: usize, kind: String },
    /// The part is no sound solid.
    Unsound { part: String, faults: Vec<Fault> },
    /// The part is not what the file says of it, in mm2 or mm3.
    Other { part: String, what: Quantity, is: f64, told: f64 },
}

/// What a file may tell of a part, so that a reader can check it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    Volume,
    Area,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::Text { line } => write!(f, "line {line} of the text is not as a STEP file has it"),
            Unread::Twice { id } => write!(f, "#{id} is there twice"),
            Unread::Wanted { id, what } => write!(f, "#{id} should be or have {what}"),
            Unread::Unknown { id, kind } => write!(f, "#{id} is of the kind {kind}, which is not read yet"),
            Unread::Unsound { part, faults } => {
                write!(f, "{part} is no sound solid")?;
                faults.first().map_or(Ok(()), |fault| write!(f, ": {fault}"))
            }
            Unread::Other { part, what: Quantity::Volume, is, told } => {
                write!(f, "{part} has a volume of {is:.0} mm3, and its file says {told:.0}")
            }
            Unread::Other { part, what: Quantity::Area, is, told } => {
                write!(f, "{part} has an area of {is:.0} mm2, and its file says {told:.0}")
            }
        }
    }
}

/// Places in places in places: a part in more is a file that goes round in a ring, or one made to be endless.
const NESTED: usize = 32;
const PLACES: usize = 100_000;

/// A part may differ by this share from what its file says: other programs sum over a round face, some 3 in 10,000 off.
const OFF: f64 = 1e-3;

/// One part of a line: its number and its values.
#[derive(Clone, Copy)]
pub(super) struct Told<'a> {
    pub id: usize,
    pub values: &'a [Value<'a>],
}

impl<'a> Told<'a> {
    pub fn wanted(self, what: &'static str) -> Unread {
        Unread::Wanted { id: self.id, what }
    }

    pub fn to(self, i: usize) -> Result<usize, Unread> {
        if let Some(Value::Line(to)) = self.values.get(i) { Ok(*to) } else { Err(self.wanted("another line")) }
    }

    pub fn number(self, i: usize) -> Result<f64, Unread> {
        match self.values.get(i) {
            Some(Value::Number(x)) => Ok(*x),
            Some(Value::Told(_, own)) => match own.as_slice() {
                [Value::Number(x)] => Ok(*x),
                _ => Err(self.wanted("a number")),
            },
            _ => Err(self.wanted("a number")),
        }
    }

    pub fn length(self, i: usize) -> Result<f64, Unread> {
        Some(self.number(i)?).filter(|x| *x > 0.0).ok_or(self.wanted("a length"))
    }

    pub fn text(self, i: usize) -> &'a str {
        if let Some(Value::Text(t)) = self.values.get(i) { t } else { "" }
    }

    pub fn yes(self, i: usize) -> Result<bool, Unread> {
        match self.values.get(i) {
            Some(Value::Word("T")) => Ok(true),
            Some(Value::Word("F")) => Ok(false),
            _ => Err(self.wanted("yes or no")),
        }
    }

    pub fn list(self, i: usize) -> Result<&'a [Value<'a>], Unread> {
        if let Some(Value::List(all)) = self.values.get(i) { Ok(all) } else { Err(self.wanted("a list")) }
    }

    /// A list of other lines.
    pub fn all(self, i: usize) -> Result<Vec<usize>, Unread> {
        let one = |v: &Value| if let Value::Line(to) = v { Ok(*to) } else { Err(self.wanted("other lines")) };
        self.list(i)?.iter().map(one).collect()
    }
}

pub(super) struct File<'a> {
    lines: Vec<Line<'a>>,
}

/// The parts of a file.
pub fn read_step(text: &str) -> Result<Vec<Imported>, Unread> {
    let file = File { lines: lines(text)? };
    let stands = file.stands()?;
    let mut parts = vec![];
    for (shape, definition) in file.shapes()? {
        let mut making = None;
        for (own, solid) in file.solids(shape)? {
            let making = match &mut making {
                Some(making) => making,
                None => making.insert(Making::new(file.space(own)?)),
            };
            making.solid(solid)?;
        }
        let Some(making) = making else { continue };
        let name = file.name(definition)?;
        let (draft, faces) = making.done()?;
        let body = Body::new(draft).map_err(|faults| Unread::Unsound { part: name.clone(), faults })?;
        let holds = body.measures();
        for (measure, told) in file.told_of(definition)? {
            let is = if measure == Quantity::Volume { holds.volume } else { holds.area };
            if (is - told).abs() > OFF * is {
                return Err(Unread::Other { part: name, what: measure, is, told });
            }
        }
        parts.push(Imported { name, body, faces, places: file.places(shape, &stands, 0)? });
    }
    Ok(parts)
}

impl File<'_> {
    fn line(&self, id: usize) -> Result<&Line<'_>, Unread> {
        let at = self.lines.binary_search_by_key(&id, |l| l.id);
        at.map(|i| &self.lines[i]).map_err(|_| Unread::Wanted { id, what: "a line of the file" })
    }

    /// What a line says of itself as this kind.
    pub fn of(&self, id: usize, kind: &'static str) -> Result<Told<'_>, Unread> {
        self.line(id)?.told(kind).ok_or(Unread::Wanted { id, what: kind })
    }

    /// Every line of this kind.
    fn every(&self, kind: &'static str) -> impl Iterator<Item = Told<'_>> {
        self.lines.iter().filter_map(move |l| l.told(kind))
    }

    /// A line's kind, where only some are known.
    pub fn kind(&self, id: usize) -> Result<(&str, Told<'_>), Unread> {
        let line = self.line(id)?;
        let (kind, values) = line.parts.first().ok_or(Unread::Wanted { id, what: "a kind" })?;
        Ok((kind, Told { id, values }))
    }

    pub fn unknown(&self, id: usize) -> Unread {
        let kind = |l: &Line| l.parts.iter().map(|p| p.0).collect::<Vec<_>>().join(" ");
        Unread::Unknown { id, kind: self.line(id).map(kind).unwrap_or_default() }
    }

    pub fn three(&self, told: Told, i: usize) -> Result<Vec3, Unread> {
        let one = |v: &Value| if let Value::Number(x) = v { Some(*x) } else { None };
        let all: Option<Vec<f64>> = told.list(i)?.iter().map(one).collect();
        match all.as_deref() {
            Some([x, y, z]) => Ok(Vec3::new(*x, *y, *z)),
            _ => Err(told.wanted("three numbers")),
        }
    }

    /// Each shape and the definition of the product that has it.
    fn shapes(&self) -> Result<Vec<(usize, usize)>, Unread> {
        self.every("SHAPE_DEFINITION_REPRESENTATION")
            .map(|told| Ok((told.to(1)?, self.of(told.to(0)?, "PRODUCT_DEFINITION_SHAPE")?.to(2)?)))
            .collect()
    }

    /// The solids of a shape, each with the shape that has it: a shape may only point to another that is the same.
    fn solids(&self, shape: usize) -> Result<Vec<(usize, usize)>, Unread> {
        let same = |told: Told| Some([told.to(2).ok()?, told.to(3).ok()?]);
        let others = self.every("SHAPE_REPRESENTATION_RELATIONSHIP").filter_map(same).filter(|s| s.contains(&shape));
        let mut all = vec![];
        for own in std::iter::once(shape).chain(others.map(|[a, b]| if a == shape { b } else { a })) {
            let (kind, told) = self.kind(own)?;
            match kind {
                "ADVANCED_BREP_SHAPE_REPRESENTATION" => {
                    let solids = told.all(1)?.into_iter().filter(|i| self.of(*i, "AXIS2_PLACEMENT_3D").is_err());
                    all.extend(solids.map(|i| (own, i)));
                }
                // One without solids only gathers others.
                "SHAPE_REPRESENTATION" => {}
                _ => return Err(self.unknown(own)),
            }
        }
        Ok(all)
    }

    /// The units of a shape and its precision.
    fn space(&self, shape: usize) -> Result<Space<'_>, Unread> {
        let context = self.kind(shape)?.1.to(2)?;
        let (mut mm, mut radian) = (None, 1.0);
        for unit in self.of(context, "GLOBAL_UNIT_ASSIGNED_CONTEXT")?.all(0)? {
            if self.of(unit, "LENGTH_UNIT").is_ok() {
                mm = Some(self.unit(unit, "METRE", 0)?);
            } else if self.of(unit, "PLANE_ANGLE_UNIT").is_ok() {
                radian = self.unit(unit, "RADIAN", 0)?;
            }
        }
        let mm = mm.ok_or(Unread::Wanted { id: context, what: "a unit of length" })?;
        let mut within = RESOLUTION;
        if let Ok(told) = self.of(context, "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT")
            && let Some(first) = told.all(0)?.first()
        {
            within = (self.of(*first, "UNCERTAINTY_MEASURE_WITH_UNIT")?.length(0)? * mm).max(RESOLUTION);
        }
        Ok(Space { file: self, mm, radian, within })
    }

    /// One of a unit, in mm or in radians. An inch or a degree is told by another unit.
    fn unit(&self, id: usize, base: &'static str, deep: usize) -> Result<f64, Unread> {
        if let Ok(told) = self.of(id, "CONVERSION_BASED_UNIT") {
            let by = self.line(told.to(1)?)?;
            let by = by.parts.iter().find(|p| !p.1.is_empty()).map(|(_, values)| Told { id: by.id, values });
            let by = by.filter(|_| deep < NESTED).ok_or(told.wanted("the unit that it is measured by"))?;
            return Ok(by.length(0)? * self.unit(by.to(1)?, base, deep + 1)?);
        }
        let told = self.of(id, "SI_UNIT")?;
        match (base, told.values) {
            ("RADIAN", [Value::Nothing, Value::Word("RADIAN")]) => Ok(1.0),
            ("METRE", [Value::Nothing, Value::Word("METRE")]) => Ok(1000.0),
            ("METRE", [Value::Word(prefix), Value::Word("METRE")]) => match *prefix {
                "KILO" => Ok(1e6),
                "DECI" => Ok(100.0),
                "CENTI" => Ok(10.0),
                "MILLI" => Ok(1.0),
                "MICRO" => Ok(1e-3),
                _ => Err(self.unknown(id)),
            },
            _ => Err(self.unknown(id)),
        }
    }

    /// The first of these kinds that a line is.
    fn one_of(&self, id: usize, kinds: [&'static str; 2]) -> Result<Told<'_>, Unread> {
        self.of(id, kinds[1]).or_else(|_| self.of(id, kinds[0]))
    }

    fn name(&self, definition: usize) -> Result<String, Unread> {
        let form = ["PRODUCT_DEFINITION", "PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS"];
        let made = ["PRODUCT_DEFINITION_FORMATION", "PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE"];
        let product = self.one_of(self.one_of(definition, form)?.to(2)?, made)?.to(2)?;
        let told = self.of(product, "PRODUCT")?;
        let own = Some(told.text(1)).filter(|t| !t.is_empty());
        Ok(own.unwrap_or(told.text(0)).to_owned())
    }

    /// What the file says that a product holds, in mm2 and mm3.
    fn told_of(&self, definition: usize) -> Result<Vec<(Quantity, f64)>, Unread> {
        let its = |id: usize| {
            id == definition || self.of(id, "PRODUCT_DEFINITION_SHAPE").and_then(|t| t.to(2)) == Ok(definition)
        };
        let mut all = vec![];
        for told in self.every("PROPERTY_DEFINITION_REPRESENTATION") {
            let Ok(what) = self.of(told.to(0)?, "PROPERTY_DEFINITION") else { continue };
            if what.text(0) != "geometric validation property" || !what.to(2).is_ok_and(its) {
                continue;
            }
            // Areas of loose surfaces beside the solid are told as independent.
            let (_, has) = self.kind(told.to(1)?)?;
            if has.text(0).starts_with("independent") {
                continue;
            }
            for item in has.all(1)? {
                let Some((measure, told, at)) = self.line(item)?.measure() else { continue };
                all.push((measure, told.number(at)? * self.power(told.to(at + 1)?)?));
            }
        }
        Ok(all)
    }

    /// One of a unit that is made of others, as a square metre, in mm to that power.
    fn power(&self, id: usize) -> Result<f64, Unread> {
        let mut one = 1.0;
        for part in self.of(id, "DERIVED_UNIT").map_err(|_| self.unknown(id))?.all(0)? {
            let part = self.of(part, "DERIVED_UNIT_ELEMENT")?;
            let unit = self.unit(part.to(0)?, "METRE", 0)?;
            one *= match part.number(1)? {
                1.0 => unit,
                2.0 => unit * unit,
                3.0 => unit * unit * unit,
                _ => return Err(part.wanted("a length, an area or a volume")),
            };
        }
        Ok(one)
    }

    /// Every use of a shape in another: the one, the other, and the way it is put there.
    fn stands(&self) -> Result<Vec<(usize, usize, Transform)>, Unread> {
        let one = |told: Told| {
            let relation = told.to(0)?;
            let by = self.of(relation, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")?.to(0)?;
            let (relation, by) =
                (self.of(relation, "REPRESENTATION_RELATIONSHIP")?, self.of(by, "ITEM_DEFINED_TRANSFORMATION")?);
            let (own, other) = (relation.to(2)?, relation.to(3)?);
            let [from, to] = [self.space(own)?.frame(by.to(2)?)?, self.space(other)?.frame(by.to(3)?)?];
            Ok((own, other, Transform::from_frame(&from).inverse().then(&Transform::from_frame(&to))))
        };
        self.every("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION").map(one).collect()
    }

    /// Where a shape stands, through every other it is used in.
    fn places(
        &self,
        shape: usize,
        stands: &[(usize, usize, Transform)],
        deep: usize,
    ) -> Result<Vec<Transform>, Unread> {
        let endless = || Unread::Wanted { id: shape, what: "an end to what it stands in" };
        let mut all = vec![];
        for (_, other, by) in stands.iter().filter(|s| s.0 == shape) {
            if deep == NESTED {
                return Err(endless());
            }
            all.extend(self.places(*other, stands, deep + 1)?.iter().map(|t| by.then(t)));
            if all.len() > PLACES {
                return Err(endless());
            }
        }
        Ok(if all.is_empty() { vec![Transform::IDENTITY] } else { all })
    }
}

impl Line<'_> {
    /// The volume or the area it tells: which, and where in its values.
    fn measure(&self) -> Option<(Quantity, Told<'_>, usize)> {
        let one = |v: &Value| match v {
            Value::Told("VOLUME_MEASURE", _) => Some(Quantity::Volume),
            Value::Told("AREA_MEASURE", _) => Some(Quantity::Area),
            _ => None,
        };
        self.parts.iter().find_map(|(_, values)| {
            let (at, measure) = values.iter().enumerate().find_map(|(at, v)| Some((at, one(v)?)))?;
            Some((measure, Told { id: self.id, values }, at))
        })
    }

    fn told(&self, kind: &str) -> Option<Told<'_>> {
        self.parts.iter().find(|p| p.0 == kind).map(|(_, values)| Told { id: self.id, values })
    }
}
