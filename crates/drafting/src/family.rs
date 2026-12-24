//! Named values and types of a block, and which of them a copy has (PLAN R5), by pick and by call. A value is measured from an
//! edge that stays to one that goes, and what goes along is worked out from the drawing: what lies past the middle slides, what
//! crosses it stretches, and a door's swing and its leaf grow. That is written down as plain rules in the block (decision "A
//! family is a block with named values"), so a person or a program can say each one otherwise.

use crate::cut::{nearest, placed_path};
use crate::fields;
use crate::look::Look;
use crate::refs::{CurveRef, Curves, TOL};
use crate::tool::APERTURE_PX;
use ludwig_book::edit::Edit;
use ludwig_book::family::{Family, Fit, Move, Named, Type, Values};
use ludwig_book::hit::Bounds;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::{Body, Book, Item, ItemId, Sheet, View};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::placed;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::{Curve, Seg};
use ludwig_plane::edge;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, GUIDE, Outcome, Status, Tool};

/// The command as it is offered.
pub(crate) const NAMED_VALUE_ENTRY: Entry = Entry::tool(
    &ludwig::NAMED_VALUE,
    tool,
    Call::new(
        value_call,
        r#"{"name":"width","across":[{"item":"frame","span":3},{"item":"frame","span":1}],"least":600,"most":1200}"#,
    ),
);

/// What a program writes to call `named_value`.
pub(crate) const NAMED_VALUE_TAKES: Takes = Takes {
    id: "named_value",
    fields: &[
        fields::NAME,
        (
            "across",
            r##"{"type":"array","minItems":1,"maxItems":2,"items":{"$ref":"#/$defs/curve"},"description":"What the value is measured on: two parallel straight edges of the open block, first the one that stays and then the one that goes, or one arc or circle for its radius."}"##,
        ),
        (
            "both",
            r#"{"type":"boolean","description":"Both edges go half the way each, so the middle stays, as a window about its middle."}"#,
        ),
        (
            "moves",
            r##"{"type":"array","minItems":1,"items":{"type":"object","properties":{"item":{"type":"string"},"span":{"type":"integer","minimum":0},"by":{"type":"number","description":"An edge: how far out of a closed path, or to the left of an open one, for each mm the value grows."},"end":{"enum":["first","last"],"description":"A free end of an open path."},"along":{"$ref":"#/$defs/point","description":"An end, or without one the whole item: how far it goes for each mm."}},"required":["item"],"additionalProperties":false},"description":"What goes along with the value. Leave it out to have it worked out from the drawing: what lies past the middle slides, what crosses it stretches, a door's swing and leaf grow."}"##,
        ),
        ("least", r#"{"type":["number","null"],"description":"The least a copy may have; null for no limit."}"#),
        ("most", r#"{"type":["number","null"],"description":"The most a copy may have; null for no limit."}"#),
        fields::RENAME,
        fields::REMOVE,
    ],
};

/// The command as it is offered.
pub(crate) const BLOCK_TYPE_ENTRY: Entry =
    Entry::program(&ludwig::BLOCK_TYPE, Call::new(type_call, r#"{"type":"800","values":[{"name":"width","to":800}]}"#));

/// What a program writes to call `block_type`.
pub(crate) const BLOCK_TYPE_TAKES: Takes =
    Takes { id: "block_type", fields: &[fields::TYPE, fields::VALUES, fields::RENAME, fields::REMOVE] };

/// The command as it is offered.
pub(crate) const COPY_TYPE_ENTRY: Entry =
    Entry::program(&ludwig::COPY_TYPE, Call::new(copy_call, r#"{"items":["door"],"type":"800"}"#));

/// What a program writes to call `copy_type`.
pub(crate) const COPY_TYPE_TAKES: Takes =
    Takes { id: "copy_type", fields: &[fields::ITEMS, fields::TYPE, fields::VALUES] };

type Vec2 = ludwig_math::vec::Vec2;

const NOT_A_BLOCK: &str = "named values are a block's: open the block first, or make one of what is selected";
const NO_WIDTH: &str = "pick two parallel edges, or one arc or circle";

fn block<'a>(cx: &Cx<'a>) -> Result<&'a Sheet, &'static str> {
    cx.book.sheet(cx.sheet).filter(|s| placed::is_block(s)).ok_or(NOT_A_BLOCK)
}

/// The way from the edge that stays to the one that goes, square to both, and how far.
struct Way {
    stay: Point2,
    go: Point2,
    along: Vec2,
    wide: f64,
}

/// `u` times 1 or -1, without the zeros below zero that a file would show.
fn turned(by: f64, u: Vec2) -> Vec2 {
    Vec2::new(u.x * by + 0.0, u.y * by + 0.0)
}

impl Way {
    fn new(stay: &Seg, go: &Seg) -> Option<Self> {
        let d = stay.b() - stay.a();
        // Divided once, so an upright or level edge gives 1 and 0 to the bit.
        let long = d.length();
        let u = Vec2::new(-d.y / long, d.x / long);
        let level = d.cross(go.b() - go.a()).abs() <= TOL.mm() * long;
        let off = (go.a() - stay.a()).dot(u);
        let along = turned(if off < 0.0 { -1.0 } else { 1.0 }, u);
        (level && off.abs() > TOL.mm()).then_some(Self { stay: stay.a(), go: go.a(), along, wide: off.abs() })
    }

    fn back(&self) -> Self {
        Self { stay: self.go, go: self.stay, along: turned(-1.0, self.along), wide: self.wide }
    }

    /// How far a point lies past the middle, below zero on the side that stays.
    fn off(&self, p: Point2) -> f64 {
        (p - self.go).dot(self.along) + self.wide * 0.5
    }

    fn past(&self, p: Point2) -> bool {
        self.off(p) > TOL.mm()
    }

    /// Whether an arc is the swing of a door as wide: about a hinge on the edge that stays.
    fn swings(&self, c: &Curve) -> bool {
        let Curve::Arc(a) = c else { return false };
        (a.center() - self.stay).dot(self.along).abs() <= TOL.mm() && (a.radius() - self.wide).abs() <= TOL.mm()
    }
}

/// A path of the block where it lies.
struct Drawn<'a> {
    item: &'a Item,
    path: Path,
    names: &'a ludwig_book::spans::SpanNames,
}

impl Drawn<'_> {
    fn id(&self) -> ItemId {
        ItemId(self.item.meta.id.clone())
    }

    fn edge(&self, span: usize, by: f64) -> Move {
        Move::Edge { edge: CurveRef { item: self.id(), span: self.names.name(span) }, by }
    }

    /// The rule that sends a straight edge the way of `to`; `None` when it lies along it.
    fn sent(&self, span: usize, s: &Seg, to: Vec2) -> Option<Move> {
        let d = s.b() - s.a();
        let long = d.length();
        let by = Vec2::new(-d.y / long, d.x / long).dot(to) * edge::outside(&self.path);
        (by.abs() * long > TOL.mm()).then(|| self.edge(span, by))
    }

    /// The rule by which an arc grows.
    fn grown(&self, span: usize, ccw: bool) -> Move {
        let left = if ccw { -1.0 } else { 1.0 };
        self.edge(span, left * edge::outside(&self.path))
    }

    /// The free ends where a straight span ends: whether it is the last, the span and the point.
    fn ends(&self) -> impl Iterator<Item = (bool, usize, Point2)> {
        let last = self.path.curves().len() - 1;
        let ends = [(false, 0, self.path.start()), (true, last, self.path.end())];
        let open = !self.path.closed();
        ends.into_iter().filter(move |(_, span, _)| open && matches!(self.path.curves()[*span], Curve::Seg(_)))
    }
}

/// The corners of the box a thing takes in the block.
fn corners(book: &Book, item: &Item, path: Option<&Drawn>) -> Vec<Point2> {
    let ring = |b: Bounds| b.ring().into_iter().collect::<Vec<_>>();
    match (&item.body, path) {
        (_, Some(d)) => d
            .path
            .curves()
            .iter()
            .flat_map(|c| {
                let b = c.bbox();
                ring(Bounds { min: b.min, max: b.max })
            })
            .collect(),
        (Body::Hatch(h), _) => h.boundary.iter().map(|p| item.place.apply(*p)).collect(),
        _ => placed::whole(book, item).map(ring).unwrap_or_default(),
    }
}

/// What goes along as the edge goes, by the drawing alone.
fn along(book: &Book, sheet: &Sheet, way: &Way) -> Vec<Move> {
    let (mut moves, mut crossed) = (Vec::new(), Vec::new());
    // Where a swing ends, and the way that end goes as it grows.
    let mut tips: Vec<(Point2, Vec2)> = Vec::new();
    for item in sheet.live() {
        let path = match &item.body {
            Body::Path(body) => match placed_path(item, &body.path) {
                Ok(path) => Some(Drawn { item, path, names: &body.names }),
                Err(_) => continue,
            },
            Body::Hatch(_) | Body::View(_) => None,
            _ => continue,
        };
        let corners = corners(book, item, path.as_ref());
        if !corners.is_empty() && corners.iter().all(|p| way.past(*p)) {
            moves.push(Move::Slide { item: ItemId(item.meta.id.clone()), along: way.along });
            continue;
        }
        // A small thing in the middle, as a catch or a bar, stays in the middle; when both edges go, the two halves cancel out.
        let least = corners.iter().map(|p| way.off(*p)).fold(f64::INFINITY, f64::min);
        let most = corners.iter().map(|p| way.off(*p)).fold(f64::NEG_INFINITY, f64::max);
        if (least + most).abs() <= TOL.mm() && most - least < way.wide * 0.5 {
            moves.push(Move::Slide { item: ItemId(item.meta.id.clone()), along: way.along * 0.5 });
            continue;
        }
        let Some(d) = path else { continue };
        let mut gone = Vec::new();
        for (span, c) in d.path.curves().iter().enumerate() {
            match c {
                Curve::Seg(s) if way.past(s.a()) && way.past(s.b()) => {
                    if let Some(rule) = d.sent(span, s, way.along) {
                        moves.push(rule);
                        gone.push(span);
                    }
                }
                Curve::Arc(a) if way.swings(c) => {
                    moves.push(d.grown(span, a.ccw()));
                    gone.push(span);
                    let tip = |p: Point2| (p, (p - a.center()) * (1.0 / a.radius()));
                    tips.extend([tip(a.start()), tip(a.end())].into_iter().filter(|(p, _)| !way.past(*p)));
                }
                _ => {}
            }
        }
        for (last, span, at) in d.ends() {
            if way.past(at) && !gone.contains(&span) {
                moves.push(Move::End { item: d.id(), last, along: way.along });
            }
        }
        crossed.push((d, gone));
    }
    // The leaf a swing ends on: its far edge, or the end of its line.
    for (d, gone) in &crossed {
        for (tip, to) in &tips {
            for (span, c) in d.path.curves().iter().enumerate().filter(|(span, _)| !gone.contains(span)) {
                let Curve::Seg(s) = c else { continue };
                let on = c.nearest(*tip).is_some_and(|(_, q)| q.distance(*tip) <= TOL.mm());
                if on {
                    moves.extend(d.sent(span, s, *to));
                }
            }
            for (last, span, at) in d.ends() {
                if at.distance(*tip) <= TOL.mm() && !gone.contains(&span) {
                    moves.push(Move::End { item: d.id(), last, along: *to });
                }
            }
        }
    }
    moves
}

/// A rule at half its size.
fn halved(m: Move) -> Move {
    match m {
        Move::Edge { edge, by } => Move::Edge { edge, by: by * 0.5 },
        Move::End { item, last, along } => Move::End { item, last, along: along * 0.5 },
        Move::Slide { item, along } => Move::Slide { item, along: along * 0.5 },
    }
}

/// What a value is measured on and what goes along with it, and what it would be called. With `both` the two edges go half
/// the way each, so the middle stays.
fn worked_out(
    book: &Book,
    sheet: &Sheet,
    across: Vec<CurveRef>,
    both: bool,
) -> Result<(Vec<CurveRef>, Vec<Move>, &'static str), &'static str> {
    let curves = Curves::of(sheet, TOL);
    match &across[..] {
        [one] => {
            let by = match curves.curve(one).ok_or(NO_WIDTH)? {
                Curve::Circle(_) => 1.0,
                Curve::Arc(a) => {
                    let Some(Body::Path(body)) = sheet.item(&one.item).map(|i| &i.body) else { return Err(NO_WIDTH) };
                    (if a.ccw() { -1.0 } else { 1.0 }) * edge::outside(&body.path)
                }
                Curve::Seg(_) | Curve::Free(_) => return Err(NO_WIDTH),
            };
            let moves = vec![Move::Edge { edge: one.clone(), by }];
            Ok((across, moves, "radius"))
        }
        [stay, go] => {
            let (Some(Curve::Seg(a)), Some(Curve::Seg(b))) = (curves.curve(stay), curves.curve(go)) else {
                return Err(NO_WIDTH);
            };
            let mut way = Way::new(&a, &b).ok_or(NO_WIDTH)?;
            // A door turns about its hinge, so the side of the hinge is the one that stays.
            let swings = |way: &Way| curves.iter().any(|(_, c)| way.swings(c));
            if !swings(&way) && swings(&way.back()) {
                way = way.back();
            }
            let mut moves = along(book, sheet, &way);
            if both {
                moves.extend(along(book, sheet, &way.back()));
                moves = moves.into_iter().map(halved).collect();
            }
            let name = if way.along.x.abs() >= way.along.y.abs() { "width" } else { "height" };
            Ok((across, moves, name))
        }
        _ => Err(NO_WIDTH),
    }
}

/// The first free name of its kind: `width`, `width 2`.
fn free(family: &Family, name: &str) -> String {
    let taken = |n: &str| family.value(n).is_some();
    if !taken(name) {
        return name.to_owned();
    }
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

fn set(sheet: &Sheet, family: Family) -> Vec<Edit> {
    let family = (!family.values.is_empty() || !family.types.is_empty()).then_some(family);
    if family == sheet.head.family { Vec::new() } else { vec![Edit::SetFamily { sheet: sheet.id(), family }] }
}

/// Whether a copy, on any sheet, has what `asks` looks for.
fn used(cx: &Cx, sheet: &Sheet, asks: impl Fn(&Fit) -> bool) -> bool {
    let of = |i: &Item| matches!(&i.body, Body::View(v) if v.of == sheet.id() && asks(&v.fit));
    cx.book.sheets.iter().filter(|s| !s.head.meta.deleted).any(|s| s.live().any(of))
}

/// A field that is left out, null, or given.
pub(crate) fn given<T: FromJson>(f: &Fields, key: &str) -> Result<Option<Option<T>>, Error> {
    Ok(if f.get(key)?.is_some() { Some(f.opt(key)?) } else { None })
}

/// `{"name": "width", "to": 900}`: a value given, or with null taken away. A list of them, as an agent's fields have fixed names.
struct Change {
    name: String,
    to: Option<f64>,
}

impl FromJson for Change {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, to: f.req("to")? })
    }
}

struct Changes(Vec<Change>);

impl FromJson for Changes {
    fn read(v: &Value) -> Result<Self, Error> {
        Vec::read(v).map(Self)
    }
}

impl Changes {
    fn to(self, values: &mut Values) {
        self.0.into_iter().for_each(|c| values.set(&c.name, c.to));
    }
}

/// `{"name": "width", "across": [stay, go], "both", "least", "most"}`: a new value of the open block, or another one under that
/// name. What goes along is worked out from the drawing unless `moves` says it. Without `across` the value of that name
/// changes in what is given; `rename` calls it otherwise, and `remove` takes it away.
pub(crate) fn value_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let sheet = block(cx)?;
    let read = || {
        let f = Fields::of(args)?;
        let shape = (f.opt::<Vec<CurveRef>>("across")?, f.or("both", false)?, f.opt::<Vec<Move>>("moves")?);
        let range = (given::<f64>(&f, "least")?, given::<f64>(&f, "most")?);
        Ok((f.opt::<String>("name")?, shape, range, f.opt::<String>("rename")?, f.or("remove", false)?))
    };
    let (name, (across, both, moves), (least, most), rename, remove) = read().map_err(|e: Error| e.to_string())?;
    let mut family = sheet.head.family.clone().unwrap_or_default();
    if let Some(across) = across {
        let (across, worked, kind) = match moves {
            Some(moves) => (across, moves, "value"),
            None => worked_out(cx.book, sheet, across, both)?,
        };
        let name = name.unwrap_or_else(|| free(&family, kind)).trim().to_owned();
        let was = family.values.iter().position(|v| v.name == name);
        let range = was.map_or((None, None), |at| (family.values[at].least, family.values[at].most));
        let range = (least.unwrap_or(range.0), most.unwrap_or(range.1));
        let value = Named { name, across, moves: worked, least: range.0, most: range.1 };
        match was {
            Some(at) => family.values[at] = value,
            None => family.values.push(value),
        }
        return Ok(set(sheet, family));
    }
    let name = name.ok_or("`name`: which value; or `across`: the edges a new one is measured on")?;
    let at = family.values.iter().position(|v| v.name == name);
    let at = at.ok_or_else(|| format!("{} has no value `{name}`", sheet.head.name))?;
    if (remove || rename.is_some()) && used(cx, sheet, |fit| fit.values.get(&name).is_some()) {
        return Err(format!("a copy has a {name} of its own: give it a type first"));
    }
    if remove {
        family.values.remove(at);
        family.types.iter_mut().for_each(|t| t.values.set(&name, None));
        return Ok(set(sheet, family));
    }
    let value = &mut family.values[at];
    value.least = least.unwrap_or(value.least);
    value.most = most.unwrap_or(value.most);
    value.moves = moves.unwrap_or_else(|| value.moves.clone());
    if let Some(new) = rename {
        value.name = new.trim().to_owned();
        for (called, _) in family.types.iter_mut().flat_map(|t| &mut t.values.0).filter(|(n, _)| *n == name) {
            *called = new.trim().to_owned();
        }
    }
    Ok(set(sheet, family))
}

/// `{"type": "800", "values": [{"name": "width", "to": 800}]}`: a type of the open block, made or changed; a value given as null is as drawn.
/// `rename` calls it otherwise and `remove` takes it away.
pub(crate) fn type_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let sheet = block(cx)?;
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.req::<String>("type")?, f.opt::<Changes>("values")?, f.opt::<String>("rename")?, f.or("remove", false)?))
    };
    let (name, values, rename, remove) = read().map_err(|e: Error| e.to_string())?;
    let name = name.trim();
    let mut family = sheet.head.family.clone().unwrap_or_default();
    let at = family.types.iter().position(|t| t.name == name);
    if (remove || rename.is_some()) && used(cx, sheet, |fit| fit.kind.as_deref() == Some(name)) {
        return Err(format!("a copy is of the type {name}: give it another one first"));
    }
    let at = match at {
        Some(at) if remove => {
            family.types.remove(at);
            return Ok(set(sheet, family));
        }
        Some(at) => at,
        None if remove || rename.is_some() => return Err(format!("{} has no type `{name}`", sheet.head.name)),
        None => {
            family.types.push(Type { name: name.to_owned(), values: Values::default() });
            family.types.len() - 1
        }
    };
    let made = &mut family.types[at];
    if let Some(values) = values {
        values.to(&mut made.values);
    }
    if let Some(new) = rename {
        made.name = new.trim().to_owned();
    }
    Ok(set(sheet, family))
}

/// `"type"` and `"values"` of a call, on what a copy has. A type given takes the place of the copy's own values.
pub(crate) fn fitted(f: &Fields, was: &Fit) -> Result<Fit, Error> {
    let mut fit = was.clone();
    if let Some(kind) = given::<String>(f, "type")? {
        fit = Fit { kind, values: Values::default() };
    }
    if let Some(values) = f.opt::<Changes>("values")? {
        values.to(&mut fit.values);
    }
    Ok(fit)
}

/// `{"items": [copy ids], "type": "800", "values": [{"name": "width", "to": 850}]}`: the copies are of that type, null as drawn, and have those
/// values of their own; one given as null is the type's again.
pub(crate) fn copy_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let items: Vec<String> = f.req("items").map_err(|e| e.to_string())?;
    let sheet = cx.active().ok_or("choose a visible, unlocked sheet")?;
    let mut edits = Vec::new();
    for id in items {
        let id = ItemId(id);
        let item = sheet.item(&id).filter(|i| !i.meta.deleted);
        let Some(Body::View(View { copy: true, fit: was, .. })) = item.map(|i| &i.body) else {
            return Err(format!("{} is not a copy of a block on this sheet", id.0));
        };
        let fit = fitted(&f, was).map_err(|e| e.to_string())?;
        if fit != *was {
            edits.push(Edit::FitView { sheet: cx.sheet.clone(), id, fit });
        }
    }
    Ok(edits)
}

/// Two picks: the edge that stays, then the one that goes. An arc or a circle picked first is a radius at once. Tab lets both
/// edges go, so the middle stays.
#[derive(Default)]
struct Measure {
    stay: Option<CurveRef>,
    both: bool,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Measure::default())
}

fn line(c: Option<Curve>, units_per_px: f64) -> Option<Part> {
    let Curve::Seg(s) = c? else { return None };
    Some(Part { geom: Geom::Lines { segs: vec![[s.a(), s.b()]], width: 3.0 * units_per_px }, colour: GUIDE })
}

impl Measure {
    fn point(&mut self, at: Point2, now: bool, cx: &mut Cx) -> Outcome {
        let sheet = match block(cx) {
            Ok(sheet) => sheet,
            Err(why) if now => return Outcome::refusal(why),
            Err(_) => return Outcome::clear(),
        };
        let look = Look::own(cx);
        let found = nearest(&look.curves, at, APERTURE_PX * cx.units_per_px).cloned();
        let marked = |key: &CurveRef| line(look.curves.curve(key), cx.units_per_px);
        if !now {
            let keys = self.stay.iter().chain(found.as_ref().ok());
            return Outcome::draft(Draft { parts: keys.filter_map(marked).collect(), hidden: Vec::new() });
        }
        let key = match found {
            Ok(key) => key,
            Err(why) => return Outcome::refusal(why),
        };
        let straight = matches!(look.curves.curve(&key), Some(Curve::Seg(_)));
        let across = match (self.stay.take(), straight) {
            (Some(stay), true) => vec![stay, key],
            (None, true) => {
                let parts = marked(&key).into_iter().collect();
                self.stay = Some(key);
                return Outcome::draft(Draft { parts, hidden: Vec::new() });
            }
            (_, false) => vec![key],
        };
        let mut family = sheet.head.family.clone().unwrap_or_default();
        match worked_out(cx.book, sheet, across, self.both) {
            Ok((across, moves, name)) => {
                let name = free(&family, name);
                family.values.push(Named { name, across, moves, least: None, most: None });
                Outcome::done(set(sheet, family))
            }
            Err(why) => Outcome::refusal(why),
        }
    }
}

impl Tool for Measure {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Hover { p } | Event::Move { p } => self.point(p.at, false, cx),
            Event::End { p, .. } => self.point(p.at, true, cx),
            Event::Cancel => {
                self.stay = None;
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, _cx: &mut Cx) -> Outcome {
        if let Act::Cycle = act {
            self.both = !self.both;
        }
        Outcome::default()
    }

    fn status(&self) -> Status {
        let choice = Some([usize::from(self.both), 2]);
        Status { selected: usize::from(self.stay.is_some()), choice, ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.stay {
            Some(_) => "Pick the edge that goes, parallel to it",
            None => "Pick the edge that stays, or an arc for its radius",
        };
        Talk::new(wants).is(&["both"], "About the middle", self.both)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
