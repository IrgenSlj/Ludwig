//! References: a point as a value or as a snap's construction on the sheet's exact curves.
//!
//! A construction names its curves the sheet's way, an item and a span ([`CurveRef`]), so it stays meaningful
//! after the sheet changes, can be typed by a program and is kept in the file with the point it made (a
//! dimension's, M12). [`Curves`] reads the sheet's paths where they lie (each through its item's place) and
//! resolves a reference again, bit for bit as the snap made it.
//!
//! In JSON a reference is `[x, y]` or `{"on": kind, ...}` with the kind's fields, a curve `{"item": id, "span": n}`
//! (span 0 left out) and a guide `{"through": [x, y], "deg": d}`.

use crate::Point2;
use crate::family::{self, Shift};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Body, Book, Item, ItemId, Place, Sheet, View};
use crate::placed::Source;
use crate::section;
use crate::spans::SpanNames;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::guide::Guide;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_plane::snap::On;

/// A span of a path item: the name a construction keeps for a curve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveRef {
    pub item: ItemId,
    /// The span's name ([`SpanNames`]): its index in the path as drawn, whatever was cut since.
    pub span: usize,
}

/// A point: typed as a value, or made from the sheet's curves the way a snap made it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ref {
    At(Point2),
    On(On<CurveRef>),
}

fn name(key: &CurveRef) -> (&str, usize) {
    (&key.item.0, key.span)
}

/// The sheet's exact curves where they lie, in sheet units, each with its name.
#[derive(Clone, Debug, Default)]
pub struct Curves {
    keys: Vec<CurveRef>,
    curves: Vec<Curve>,
    /// The keys' indices in the order of their names, where many names are asked for ([`Curves::sort`]).
    sorted: Vec<usize>,
}

impl Curves {
    /// The curves of the sheet's live path items, each through its item's place.
    pub fn of(sheet: &Sheet, tol: Tol) -> Self {
        Self::those(sheet, tol, |_| true)
    }

    /// Those that show on their own sheet: a layer that is hidden has none to pick or snap to.
    pub fn shown(book: &Book, sheet: &Sheet, tol: Tol) -> Self {
        Self::those(sheet, tol, |item| !book.passes(sheet.head.left_out(), item))
    }

    /// Those shown that are drawn, without the construction lines: of all heights, as the drawing shows them, or those that lie so `high`.
    pub fn drawn(book: &Book, sheet: &Sheet, high: Option<f64>, tol: Tol) -> Self {
        let is = |item: &Item| !book.passes(sheet.head.left_out(), item) && matches!(item.body, Body::Path(_));
        Self::those(sheet, tol, |item| is(item) && section::lies(sheet, item, high))
    }

    /// Those of the figure that `view` shows.
    pub fn through(book: &Book, view: &View, figure: &Sheet, tol: Tol) -> Self {
        let mut out = Self::default();
        let shift = family::shift(figure, &view.fit);
        figure.live().filter(|item| !view.leaves_out(book, item)).for_each(|item| out.item(item, &shift, tol));
        out
    }

    /// The curves of a path item or a construction line, as a copy that changes its block by `shift` has them.
    pub(crate) fn item(&mut self, item: &Item, shift: &Shift, tol: Tol) {
        let item = family::seen(item, shift);
        let id = || ItemId(item.meta.id.clone());
        match &item.body {
            Body::Path(p) => self.add(&id(), &p.path, &p.names, &item.place, tol),
            Body::Construction(c) => {
                if let Some(path) = c.placed(&item.place).path() {
                    self.add(&id(), &path, &SpanNames::default(), &Place::IDENTITY, tol);
                }
            }
            _ => {}
        }
    }

    fn those(sheet: &Sheet, tol: Tol, shows: impl Fn(&Item) -> bool) -> Self {
        let mut out = Self::default();
        sheet.live().filter(|i| shows(i)).for_each(|item| out.item(item, &Vec::new(), tol));
        out
    }

    /// All of them where a dimension reads them.
    pub(crate) fn read(from: &Source, tol: Tol) -> Self {
        let (mut out, shift) = (Self::default(), from.shift());
        from.sheet.live().for_each(|item| out.item(item, &shift, tol));
        out
    }

    /// The curves of the live path items `names` name where a dimension reads them, for finding many by name.
    pub(crate) fn named(from: &Source, mut names: Vec<&str>, tol: Tol) -> Self {
        let mut out = Self::default();
        if names.is_empty() {
            return out;
        }
        sort_by(&mut names, |a, b| a.cmp(b));
        let shift = from.shift();
        let asked = |item: &&Item| names.binary_search(&item.meta.id.as_str()).is_ok();
        from.sheet.live().filter(asked).for_each(|item| out.item(item, &shift, tol));
        out.sort();
        out
    }

    /// Has them by their names from now on, for finding many: one by one that is a walk through all of them for each.
    pub(crate) fn sort(&mut self) {
        self.sorted = (0..self.keys.len()).collect();
        let keys = &self.keys;
        sort_by(&mut self.sorted, |&a, &b| name(&keys[a]).cmp(&name(&keys[b])));
    }

    /// Where the curve a name names is kept.
    fn find(&self, key: &CurveRef) -> Option<usize> {
        if self.sorted.is_empty() {
            return self.keys.iter().position(|k| k == key);
        }
        self.sorted.binary_search_by(|&i| name(&self.keys[i]).cmp(&name(key))).ok().map(|at| self.sorted[at])
    }

    /// Adds a path's spans, or its single circle, by the names they have. Curves that the place invalidates are left out.
    pub fn add(&mut self, item: &ItemId, path: &Path, names: &SpanNames, place: &Place, tol: Tol) {
        let motion = if place.is_identity() {
            None
        } else {
            let Ok(motion) = Motion::similar(place.a, place.b, place.t) else { return };
            Some(motion)
        };
        let full = path.circle().map(Curve::Circle);
        let curves = full.as_ref().map_or_else(|| path.curves(), std::slice::from_ref);
        for (i, c) in curves.iter().enumerate() {
            if let Some(c) = motion.map_or(Some(*c), |m| m.curve(c, tol).ok()) {
                self.keys.push(CurveRef { item: item.clone(), span: names.name(i) });
                self.curves.push(c);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.curves.len()
    }

    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    /// The curves with their indices, for [`ludwig_plane::snap::snap`].
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Curve)> {
        self.curves.iter().enumerate()
    }

    pub fn key(&self, i: usize) -> Option<&CurveRef> {
        self.keys.get(i)
    }

    /// The curve a name names, where it lies now.
    pub fn curve(&self, key: &CurveRef) -> Option<Curve> {
        self.find(key).map(|i| self.curves[i])
    }

    /// The point a construction makes on the curves as they are; `None` when a curve it names is gone or no
    /// longer has such a point.
    pub fn locate(&self, on: &On<CurveRef>, tol: Tol) -> Option<Point2> {
        let on = on.map(|key| self.find(key));
        on.locate(|k| k.and_then(|i| self.curves.get(i)), None, tol)
    }

    /// The point a reference makes on the curves as they are; `None` as for [`Curves::locate`].
    pub fn resolve(&self, r: &Ref, tol: Tol) -> Option<Point2> {
        match r {
            Ref::At(p) => Some(*p),
            Ref::On(on) => self.locate(on, tol),
        }
    }
}

impl FromJson for CurveRef {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(CurveRef { item: ItemId(f.req("item")?), span: f.or("span", 0u32)? as usize })
    }
}

impl ToJson for CurveRef {
    fn write(&self, out: &mut Out) {
        out.obj().field("item", &self.item.0).field_if(self.span != 0, "span", &self.span);
    }
}

/// The construction kinds a program types, by their names in JSON. A grid node is not among them: it names no
/// curve, resolves only with a grid, and is never kept.
pub const KINDS: [&str; 11] = [
    "end",
    "intersection",
    "middle",
    "centre",
    "quadrant",
    "perpendicular",
    "tangent",
    "nearest",
    "guides",
    "guide_curve",
    "along",
];

fn kind(on: &On<CurveRef>) -> &'static str {
    KINDS[match on {
        On::End { .. } => 0,
        On::Intersection { .. } => 1,
        On::Middle { .. } => 2,
        On::Centre { .. } => 3,
        On::Quadrant { .. } => 4,
        On::Perpendicular { .. } => 5,
        On::Tangent { .. } => 6,
        On::Nearest { .. } => 7,
        On::Guides { .. } => 8,
        On::GuideCurve { .. } => 9,
        On::Along { .. } => 10,
        On::Grid { .. } => return "grid",
    }]
}

impl FromJson for Ref {
    fn read(v: &Value) -> Result<Self, Error> {
        if v.as_array().is_some() {
            return FromJson::read(v).map(Ref::At);
        }
        let f = Fields::of(v)?;
        let guide = |key: &str| f.need(key).and_then(guide).map_err(|e| e.in_field(key));
        let tag: String = f.req("on")?;
        let i = KINDS.iter().position(|k| *k == tag);
        let i = i.ok_or_else(|| Error::new(format!("no construction `{tag}`")).in_field("on"))?;
        Ok(Ref::On(match i {
            0 => On::End { curve: f.req("curve")?, t: f.req("t")? },
            1 => On::Intersection { a: f.req("a")?, b: f.req("b")?, t1: f.req("t1")?, t2: f.req("t2")? },
            2 => On::Middle { curve: f.req("curve")? },
            3 => On::Centre { curve: f.req("curve")? },
            4 => On::Quadrant { curve: f.req("curve")?, quarter: quarter(f.req("quarter")?)? },
            5 => On::Perpendicular { curve: f.req("curve")?, from: f.req("from")?, t: f.req("t")? },
            6 => On::Tangent { curve: f.req("curve")?, from: f.req("from")?, t: f.req("t")? },
            7 => On::Nearest { curve: f.req("curve")?, t: f.req("t")? },
            8 => On::Guides { a: guide("a")?, b: guide("b")? },
            9 => On::GuideCurve { guide: guide("guide")?, curve: f.req("curve")?, t: f.req("t")? },
            _ => On::Along { guide: guide("guide")?, d: f.req("d")? },
        }))
    }
}

impl ToJson for Ref {
    fn write(&self, out: &mut Out) {
        let on = match self {
            Ref::At(p) => return p.write(out),
            Ref::On(on) => on,
        };
        let mut o = out.obj();
        o.field("on", &kind(on));
        match on {
            On::End { curve, t } | On::Nearest { curve, t } => o.field("curve", curve).field("t", t),
            On::Intersection { a, b, t1, t2 } => o.field("a", a).field("b", b).field("t1", t1).field("t2", t2),
            On::Middle { curve } | On::Centre { curve } => o.field("curve", curve),
            On::Quadrant { curve, quarter } => o.field("curve", curve).field("quarter", &u32::from(*quarter)),
            On::Perpendicular { curve, from, t } | On::Tangent { curve, from, t } => {
                o.field("curve", curve).field("from", from).field("t", t)
            }
            On::Guides { a, b } => o.field("a", &GuideJson(*a)).field("b", &GuideJson(*b)),
            On::GuideCurve { guide, curve, t } => {
                o.field("guide", &GuideJson(*guide)).field("curve", curve).field("t", t)
            }
            On::Along { guide, d } => o.field("guide", &GuideJson(*guide)).field("d", d),
            // Never kept (the edit check refuses a construction that names no curve), so never read back.
            On::Grid { i, j } => o.field("i", &(*i as f64)).field("j", &(*j as f64)),
        };
    }
}

struct GuideJson(Guide);

impl ToJson for GuideJson {
    fn write(&self, out: &mut Out) {
        out.obj().field("through", &self.0.through).field("deg", &self.0.deg);
    }
}

fn guide(v: &Value) -> Result<Guide, Error> {
    let f = Fields::of(v)?;
    Ok(Guide { through: f.req("through")?, deg: f.req("deg")? })
}

fn quarter(q: u32) -> Result<u8, Error> {
    u8::try_from(q).ok().filter(|&q| q < 4).ok_or_else(|| Error::new("a quarter is 0 to 3").in_field("quarter"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn curve(item: &str, span: usize) -> CurveRef {
        CurveRef { item: ItemId(item.into()), span }
    }

    #[test]
    fn every_kind_of_reference_reads_back_as_written() {
        let g = |x: f64, deg: i32| Guide { through: Point2::new(x, 1.0), deg };
        let p = Point2::new(2.0, -3.5);
        let all = [
            Ref::At(p),
            Ref::On(On::End { curve: curve("wall", 0), t: 1.0 }),
            Ref::On(On::Intersection { a: curve("a", 2), b: curve("b", 0), t1: 0.25, t2: 0.5 }),
            Ref::On(On::Middle { curve: curve("m", 1) }),
            Ref::On(On::Centre { curve: curve("c", 0) }),
            Ref::On(On::Quadrant { curve: curve("q", 0), quarter: 3 }),
            Ref::On(On::Perpendicular { curve: curve("p", 4), from: p, t: 0.75 }),
            Ref::On(On::Tangent { curve: curve("t", 0), from: p, t: 0.125 }),
            Ref::On(On::Nearest { curve: curve("n", 0), t: 0.5 }),
            Ref::On(On::Guides { a: g(0.0, 90), b: g(4.0, 15) }),
            Ref::On(On::GuideCurve { guide: g(1.0, -45), curve: curve("gc", 1), t: 0.5 }),
            Ref::On(On::Along { guide: g(2.0, 0), d: 1200.0 }),
        ];
        for r in all {
            let text = json::to_string(&r);
            assert_eq!(json::from_str::<Ref>(&text).unwrap(), r, "{text}");
        }
        let end = json::to_string(&Ref::On(On::End { curve: curve("wall", 0), t: 1.0 }));
        assert_eq!(end, r#"{"on":"end","curve":{"item":"wall"},"t":1.0}"#, "span 0 is left out");
    }
}
