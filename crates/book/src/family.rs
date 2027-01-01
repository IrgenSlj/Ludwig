//! Families (R5): a block with named values, such as a door with a width. It stays one block, drawn once at the values it is
//! drawn at. A named value is measured on the block's own edges, so it is never kept beside the drawing, and it says what goes
//! along as it changes: an edge by a share of the change, or the free end of a line, or a whole item, along a direction. That is
//! all a rule is. Rules run one way, from the values to the block's own named edges, and never from one block to another.
//!
//! A type is a named set of values. A copy keeps which type it is and the values it has of its own, and what it shows is
//! derived ([`crate::placed`]). [`Family::check`] draws the block at every type and at the ends of every range before the book
//! keeps it, and names what breaks.

use crate::card::joined;
use crate::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Body, Item, ItemId, Place, Sheet};
use crate::placed;
use crate::refs::CurveRef;
use crate::spans::SpanNames;
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Curve, Refusal};
use ludwig_plane::edge::{self, Fault};
use ludwig_plane::place::Motion;
use std::borrow::Cow;

const TOL: Tol = Tol::RESOLUTION;
/// The longest name of a value or a type, in bytes, and how many of each a block has at most.
const LONGEST: usize = 64;
const MOST: usize = 64;

/// The named values of a block, and its named sets of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Family {
    pub values: Vec<Named>,
    pub types: Vec<Type>,
}

/// A named value: a length the block is drawn at, and what goes along when a copy has another.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    /// What it is measured on: two parallel straight edges, their distance, or one arc or circle, its radius.
    pub across: Vec<CurveRef>,
    pub moves: Vec<Move>,
    /// The range a copy's value lies in, where it has one.
    pub least: Option<f64>,
    pub most: Option<f64>,
}

/// What goes along with a value.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    /// The edge goes `by` times the change out of its closed path, or to the left of an open one as it runs, as
    /// [`edge::moved`] moves it.
    Edge { edge: CurveRef, by: f64 },
    /// A free end of an open path goes this far for each mm of the change: its first, or its last.
    End { item: ItemId, last: bool, along: Vec2 },
    /// The whole item goes this far for each mm of the change.
    Slide { item: ItemId, along: Vec2 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Type {
    pub name: String,
    pub values: Values,
}

/// Values by name, in mm; one that is not named is as drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(pub Vec<(String, f64)>);

impl Values {
    pub fn get(&self, name: &str) -> Option<f64> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    /// Gives a value, or takes it away; the others keep their order.
    pub fn set(&mut self, name: &str, value: Option<f64>) {
        match (self.0.iter_mut().find(|(n, _)| n == name), value) {
            (Some(at), Some(value)) => at.1 = value,
            (None, Some(value)) => self.0.push((name.to_owned(), value)),
            (_, None) => self.0.retain(|(n, _)| n != name),
        }
    }
}

/// What a copy has of its block's values: the type it is, and before that its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fit {
    pub kind: Option<String>,
    pub values: Values,
}

impl Fit {
    pub fn is_drawn(&self) -> bool {
        self.kind.is_none() && self.values.0.is_empty()
    }
}

/// A block's values and types as a page and a program read them: each value with what it is drawn at, `None` when an edge it
/// is measured on is gone. How a value moves the block is its record's ([`Named`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// The name, then what it is drawn at and the ends of its range.
    pub values: Vec<(String, [Option<f64>; 3])>,
    pub types: Vec<Type>,
}

impl Told {
    pub fn of(block: &Sheet) -> Option<Self> {
        let family = block.head.family.as_ref()?;
        let told = |v: &Named| (v.name.clone(), [v.drawn(block), v.least, v.most]);
        Some(Self { values: family.values.iter().map(told).collect(), types: family.types.clone() })
    }
}

/// The values that change on a copy, each by how much.
pub(crate) type Shift<'a> = Vec<(&'a Named, f64)>;

impl Family {
    pub fn value(&self, name: &str) -> Option<&Named> {
        self.values.iter().find(|v| v.name == name)
    }

    /// What a copy asks for of the value called `name`; `None` leaves it as drawn.
    pub fn asked(&self, fit: &Fit, name: &str) -> Option<f64> {
        let of_type = || self.types.iter().find(|t| fit.kind.as_ref() == Some(&t.name))?.values.get(name);
        fit.values.get(name).or_else(of_type)
    }

    fn shift(&self, block: &Sheet, fit: &Fit) -> Shift<'_> {
        let by = |v: &'_ Named| Some(self.asked(fit, &v.name)? - v.drawn(block)?);
        self.values.iter().filter_map(|v| Some((v, by(v)?))).filter(|(_, by)| *by != 0.0).collect()
    }

    /// Whether the block can be drawn at all it is said to be: each type, and the ends of each range alone and together.
    /// What breaks is named.
    pub(crate) fn check(&self, block: &Sheet) -> Result<(), String> {
        if self.values.len() > MOST || self.types.len() > MOST {
            return Err(format!("a block has at most {MOST} named values and {MOST} types"));
        }
        own_names(self.values.iter().map(|v| &v.name), "a value")?;
        own_names(self.types.iter().map(|t| &t.name), "a type")?;
        let drawn = self.values.iter().map(|v| v.check(block)).collect::<Result<Vec<f64>, _>>()?;
        for t in &self.types {
            self.fits(block, &Fit { kind: Some(t.name.clone()), values: Values::default() }, &t.name)?;
        }
        for end in [|v: &Named| v.least, |v: &Named| v.most] {
            let ends = self.values.iter().zip(&drawn).filter_map(|(v, is)| Some((v.name.clone(), end(v)?, *is)));
            let ends: Vec<(String, f64)> =
                ends.filter(|(_, to, is)| to != is).map(|(name, to, _)| (name, to)).collect();
            for one in &ends {
                self.fits(block, &Fit { kind: None, values: Values(vec![one.clone()]) }, "")?;
            }
            if ends.len() > 1 {
                self.fits(block, &Fit { kind: None, values: Values(ends) }, "")?;
            }
        }
        Ok(())
    }

    /// Whether the block can be drawn at what `fit` asks for, and each value then measures what it should.
    pub(crate) fn fits(&self, block: &Sheet, fit: &Fit, called: &str) -> Result<(), String> {
        if let Some(kind) = &fit.kind
            && self.types.iter().all(|t| t.name != *kind)
        {
            return Err(format!("{} has no type `{kind}`", block.head.name));
        }
        let given = self.types.iter().find(|t| fit.kind.as_ref() == Some(&t.name)).map(|t| &t.values);
        for (name, value) in given.into_iter().chain([&fit.values]).flat_map(|v| &v.0) {
            let named = self.value(name).ok_or_else(|| format!("{} has no value `{name}`", block.head.name))?;
            // A size is above zero, which is what the least reads as.
            let least = named.least.or(Some(f64::MIN_POSITIVE));
            if let Some(why) = outside(name, *value, least, named.most, "any size") {
                return Err(why);
            }
        }
        let asked = |v: &Named| self.asked(fit, &v.name);
        let at = || {
            let all: Vec<String> =
                self.values.iter().filter_map(|v| Some(format!("{} {}", v.name, mm(asked(v)?)))).collect();
            let all = joined(&all, ", ");
            if called.is_empty() { all } else { format!("type {called} ({all})") }
        };
        let shift = self.shift(block, fit);
        let mut items = Vec::new();
        for item in block.live().filter(placed::drawn) {
            items.push(shaped(item, &shift).map_err(|why| format!("at {}: {why}", at()))?);
        }
        let find = |key: &CurveRef| curve(items.iter().find(|i| i.meta.id == key.item.0)?, key);
        for v in &self.values {
            let (Some(is), got) = (asked(v).or_else(|| v.drawn(block)), v.measured(&find)) else { continue };
            if got.is_none_or(|got| (got - is).abs() > TOL.mm()) {
                let got = got.map_or("nothing".to_owned(), mm);
                return Err(format!(
                    "at {}: {} measures {got} and not {}, so its rules do not hold",
                    at(),
                    v.name,
                    mm(is)
                ));
            }
        }
        Ok(())
    }
}

impl Move {
    pub fn item(&self) -> &ItemId {
        match self {
            Move::Edge { edge, .. } => &edge.item,
            Move::End { item, .. } | Move::Slide { item, .. } => item,
        }
    }
}

impl Named {
    /// How long it is where `find` gives the edges it is measured on.
    fn measured(&self, find: &dyn Fn(&CurveRef) -> Option<Curve>) -> Option<f64> {
        match &self.across[..] {
            [one] => match find(one)? {
                Curve::Arc(arc) => Some(arc.radius()),
                Curve::Circle(circle) => Some(circle.radius()),
                Curve::Seg(_) | Curve::Free(_) => None,
            },
            [one, two] => {
                let (Curve::Seg(a), Curve::Seg(b)) = (find(one)?, find(two)?) else { return None };
                let (u, v) = (a.tangent(0.0).vec(), b.tangent(0.0).vec());
                let level = u.cross(v).abs() * a.length().max(b.length()) <= TOL.mm();
                let off = (b.a() - a.a()).dot(u.perp()).abs();
                (level && off > TOL.mm()).then_some(off)
            }
            _ => None,
        }
    }

    /// How long it is as the block is drawn; `None` when an edge it is measured on is gone, or two are parallel no more.
    pub fn drawn(&self, block: &Sheet) -> Option<f64> {
        self.measured(&|key| curve(live(block, &key.item)?, key))
    }

    fn check(&self, block: &Sheet) -> Result<f64, String> {
        let name = &self.name;
        let drawn = self.drawn(block).ok_or_else(|| {
            format!("{name} is measured between two parallel edges of the block, or on one arc or circle")
        })?;
        if self.moves.is_empty() {
            return Err(format!("{name} moves nothing: name the edges or items that go along with it"));
        }
        for m in &self.moves {
            let id = m.item();
            let item = live(block, id).ok_or_else(|| format!("{name} moves `{}`, which is not in the block", id.0))?;
            let ok = match m {
                Move::Edge { edge, by } => curve(item, edge).is_some() && by.is_finite() && *by != 0.0,
                Move::End { along, .. } => {
                    let open = matches!(&item.body, Body::Path(p) if !p.path.closed());
                    open && along.is_finite() && *along != Vec2::ZERO
                }
                Move::Slide { along, .. } => placed::drawn(&item) && along.is_finite() && *along != Vec2::ZERO,
            };
            if !ok {
                return Err(format!("{name} moves `{}`, which has no such edge or end, or by nothing", id.0));
            }
        }
        let range = [self.least, self.most];
        if range.iter().flatten().any(|e| !(e.is_finite() && *e > 0.0))
            || self.least.is_some_and(|least| least > drawn)
            || self.most.is_some_and(|most| most < drawn)
        {
            return Err(format!("the range of {name} is above zero and holds the {} it is drawn at", mm(drawn)));
        }
        Ok(drawn)
    }
}

fn live<'a>(sheet: &'a Sheet, id: &ItemId) -> Option<&'a Item> {
    sheet.item(id).filter(|i| !i.meta.deleted)
}

/// Refuses a name that is empty, too long, has room around it or comes twice; `what` is what it names.
pub(crate) fn own_names<'a>(names: impl IntoIterator<Item = &'a String>, what: &str) -> Result<(), String> {
    let mut before: Vec<&String> = Vec::new();
    for name in names {
        if name.trim() != name.as_str() || name.is_empty() || name.len() > LONGEST || before.contains(&name) {
            return Err(format!("{what} needs a name of its own, of at most {LONGEST} bytes: `{name}`"));
        }
        before.push(name);
    }
    Ok(())
}

/// Why a named value cannot be this: it is no number, or not in its range, whose open ends are said as `any`.
pub(crate) fn outside(name: &str, value: f64, least: Option<f64>, most: Option<f64>, any: &str) -> Option<String> {
    let within = least.is_none_or(|least| value >= least) && most.is_none_or(|most| value <= most);
    let end = |end: Option<f64>| end.map_or(any.to_owned(), mm);
    let why = || format!("{name} {} is not in its range, {} to {}", mm(value), end(least), end(most));
    (!(value.is_finite() && within)).then(why)
}

/// A length as a person reads it, to a thousandth of a mm. Not by `format!`, which brings a writer of its own for numbers.
pub fn mm(length: f64) -> String {
    let text = json::to_string(&((length * 1e3).round() / 1e3));
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// The edge a name names, where its item lies.
fn curve(item: &Item, key: &CurveRef) -> Option<Curve> {
    let Body::Path(body) = &item.body else { return None };
    let at = body.index(key.span)?;
    let c = body.path.circle().map_or_else(|| body.path.curves()[at], Curve::Circle);
    if item.place.is_identity() {
        return Some(c);
    }
    let motion = Motion::similar(item.place.a, item.place.b, item.place.t).ok()?;
    motion.curve(&c, TOL).ok()
}

/// What a copy's values change from what its block is drawn at.
pub(crate) fn shift<'a>(block: &'a Sheet, fit: &Fit) -> Shift<'a> {
    let family = block.head.family.as_ref().filter(|_| !fit.is_drawn());
    family.map_or_else(Vec::new, |family| family.shift(block, fit))
}

/// The values that change, as they come out: two copies with the same show the same.
pub(crate) fn given(shift: &Shift, block: &Sheet) -> Values {
    Values(shift.iter().filter_map(|(v, by)| Some((v.name.clone(), v.drawn(block)? + by))).collect())
}

/// An item of the block as a copy has it, or why it cannot be.
fn shaped<'a>(item: &'a Item, shift: &Shift) -> Result<Cow<'a, Item>, String> {
    let mut slid = Vec2::ZERO;
    let mut ends = [Vec2::ZERO; 2];
    let mut edges: Vec<f64> = Vec::new();
    let moves = shift.iter().flat_map(|(value, change)| value.moves.iter().map(move |m| (m, *change)));
    for (m, change) in moves.filter(|(m, _)| m.item().0 == item.meta.id) {
        match (m, &item.body) {
            (Move::Slide { along, .. }, _) => slid += *along * change,
            (Move::End { last, along, .. }, Body::Path(_)) => {
                let end = &mut ends[usize::from(*last)];
                *end += *along * change;
            }
            (Move::Edge { edge, by }, Body::Path(body)) => {
                let Some(at) = body.index(edge.span) else { continue };
                edges.resize(body.path.curves().len(), 0.0);
                // The path moves in its own coordinates, and goes on lying as it lies.
                let left = by * change * edge::outside(&body.path) / item.place.scale();
                if body.path.circle().is_some() {
                    edges.iter_mut().for_each(|by| *by += left);
                } else {
                    edges[at] += left;
                }
            }
            _ => {}
        }
    }
    if slid == Vec2::ZERO && ends == [Vec2::ZERO; 2] && edges.is_empty() {
        return Ok(Cow::Borrowed(item));
    }
    let mut to = item.clone();
    if let Body::Path(body) = &mut to.body {
        let named = |fault, names: &SpanNames| {
            let (what, span) = why(fault);
            format!("edge {} of `{}` {what}", names.name(span), item.meta.id)
        };
        if !edges.is_empty() {
            body.path = edge::moved(&body.path, &edges, TOL).map_err(|fault| named(fault, &body.names))?;
        }
        if ends != [Vec2::ZERO; 2] {
            let own = Place { t: Vec2::ZERO, ..item.place };
            let [start, end] = ends.map(|v| own.unapply(Point2::ORIGIN + v).map_or(v, Point2::to_vec));
            body.path = edge::stretched(&body.path, start, end, TOL).map_err(|fault| named(fault, &body.names))?;
        }
    }
    to.place.t += slid;
    Ok(Cow::Owned(to))
}

/// The same, and as drawn where it cannot be: the block may have been drawn again since its rules were checked.
pub(crate) fn seen<'a>(item: &'a Item, shift: &Shift) -> Cow<'a, Item> {
    shaped(item, shift).unwrap_or(Cow::Borrowed(item))
}

/// Why edges of a path cannot move, said of one of its edges, and the index of that edge.
pub fn why(fault: Fault) -> (&'static str, usize) {
    match fault {
        Fault::InLine { span } => ("runs on in line with the edge that moves; move both", span),
        Fault::Parts { span } => ("would no longer reach the next one", span),
        Fault::Folds { span } => ("would fold over", span),
        Fault::Meets { span, .. } => ("would run into another edge of the path", span),
        Fault::Refused(r) => match r.why {
            Refusal::OutOfSpace => ("leaves model space", r.span),
            Refusal::Degenerate => ("would be at or below model resolution", r.span),
            Refusal::OffCircle => ("would not meet its arc", r.span),
        },
    }
}

/// `{"width": 900}`, in the order given.
impl ToJson for Values {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        for (name, value) in &self.0 {
            o.field(name, value);
        }
    }
}

impl FromJson for Values {
    fn read(v: &Value) -> Result<Self, Error> {
        let fields = v.by_name().ok_or_else(|| Error::expected("values by name", v))?;
        let mut values = Vec::new();
        for (i, (name, value)) in fields.iter().enumerate() {
            if fields[..i].iter().any(|(n, _)| n == name) {
                return Err(Error::new("named twice").in_field(name));
            }
            values.push((name.to_string(), f64::read(value).map_err(|e| e.in_field(name))?));
        }
        Ok(Values(values))
    }
}

/// `{"item": id, "span": n, "by": share}`; `{"item": id, "end": "first" or "last", "along": [x, y]}`; without an end, the whole
/// item.
impl ToJson for Move {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Move::Edge { edge, by } => {
                o.field("item", &edge.item.0).field_if(edge.span != 0, "span", &edge.span).field("by", by)
            }
            Move::End { item, last, along } => {
                o.field("item", &item.0).field("end", if *last { &"last" } else { &"first" }).field("along", along)
            }
            Move::Slide { item, along } => o.field("item", &item.0).field("along", along),
        };
    }
}

impl FromJson for Move {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let item = ItemId(f.req("item")?);
        let end = f.get("end")?.map(|end| json::read_name(end, &["first", "last"]).map_err(|e| e.in_field("end")));
        Ok(match (f.opt("along")?, end.transpose()?) {
            (Some(along), None) => Move::Slide { item, along },
            (Some(along), Some(end)) => Move::End { item, last: end == 1, along },
            (None, Some(_)) => return Err(Error::missing("along")),
            (None, None) => Move::Edge { edge: CurveRef::read(v)?, by: f.or("by", 1.0)? },
        })
    }
}

impl ToJson for Named {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("name", &self.name)
            .field("across", &self.across)
            .field("moves", &self.moves)
            .field_if(self.least.is_some(), "least", &self.least)
            .field_if(self.most.is_some(), "most", &self.most);
    }
}

impl FromJson for Named {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (name, across, moves) = (f.req("name")?, f.req("across")?, f.req("moves")?);
        Ok(Self { name, across, moves, least: f.opt("least")?, most: f.opt("most")? })
    }
}

impl ToJson for Type {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("values", &self.values);
    }
}

impl FromJson for Type {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, values: f.req("values")? })
    }
}

impl ToJson for Family {
    fn write(&self, out: &mut Out) {
        out.obj().field("values", &self.values).field_if(!self.types.is_empty(), "types", &self.types);
    }
}

impl FromJson for Family {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { values: f.req("values")?, types: f.or("types", Vec::new())? })
    }
}

impl ToJson for Told {
    fn write(&self, out: &mut Out) {
        struct Row<'a>(&'a (String, [Option<f64>; 3]));
        impl ToJson for Row<'_> {
            fn write(&self, out: &mut Out) {
                let (name, [drawn, least, most]) = self.0;
                let mut o = out.obj();
                o.field("name", name).field("drawn", drawn);
                o.field_if(least.is_some(), "least", least).field_if(most.is_some(), "most", most);
            }
        }
        let values: Vec<Row> = self.values.iter().map(Row).collect();
        out.obj().field("values", &values).field("types", &self.types);
    }
}
