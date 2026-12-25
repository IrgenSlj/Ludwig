//! DXF read in (D2c): the lines, arcs, circles, polylines and text of a file's model as items of a figure, in mm at true
//! size, with its blocks as blocks or laid out ([`blocks`], D2e, R3), its paragraphs line by line
//! ([`words`], D2h), its free curves ([`curves`]) and its filled areas ([`hatches`]).
//!
//! A drawing program's file holds much more than that, so nothing is passed over in silence: every kind of thing that
//! is not read is counted with its reason, and so is everything that is kept but changed. The unit is the one the file
//! states or the caller's word for it, never a guess. Site coordinates lie outside model space, so such a drawing is
//! moved near the origin by whole metres, and the move is told.

mod blocks;
mod curves;
mod hatches;
mod leaders;
mod words;

pub use super::drawing::{Answers, Ask, Block, Drawing, Drawn};

use super::{colours, own_type};
use crate::json::decimal;
use crate::keyed::Keyed;
use crate::layer::LayerDef;
use crate::model::{Body, Construction, Path, Place, SheetId, View};
use crate::pen::{Colour, Dash, Opacity};
use crate::{Point2, Vec2, placed, scale};
use blocks::{Kept, Layer, Layout, Look, Map, Thing, Weight};
use ludwig_math::num as maths;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::path::{self, Refused, Span};

/// Why a file is not read at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The format's packed form, which few programs write.
    Binary,
    /// Not a file of this format, from this line on.
    Broken { line: usize },
    /// It ends before its end mark.
    Cut,
    /// It does not say what its unit is.
    NoUnit,
    /// Its blocks draw more things than a drawing can hold.
    TooMuch,
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unread::Binary => f.write_str("this is a binary DXF: save it as text (ASCII) DXF"),
            Unread::Broken { line } => write!(f, "this is not a DXF file: line {line} is no group code"),
            Unread::Cut => f.write_str("this DXF file is cut short: its end mark is missing"),
            Unread::NoUnit => write!(f, "this file does not state its unit: say which one it is drawn in: {UNITS}"),
            Unread::TooMuch => f.write_str("the blocks of this file draw more than a million things"),
        }
    }
}

/// A file's bytes as text: UTF-8 as the format has it since 2007, else Windows 1252, the older files' usual set.
pub fn text(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    let one = |b: &u8| if (0x80..0xa0).contains(b) { HIGH[usize::from(b - 0x80)] } else { char::from(*b) };
    std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(one).collect(), str::to_owned)
}

/// The units [`unit`] knows.
const UNITS: &str = "mm, cm, m, in or ft";

/// The unit a person or a program names, in mm.
pub fn unit(name: &str) -> Option<f64> {
    Some(match name {
        "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => 25.4,
        "ft" => 304.8,
        _ => return None,
    })
}

/// The unit a file states by the format's number for it, in mm.
fn stated(code: &str) -> Option<f64> {
    Some(match code.trim() {
        "1" => 25.4,
        "2" => 304.8,
        "4" => 1.0,
        "5" => 10.0,
        "6" => 1000.0,
        "7" => 1e6,
        "10" => 914.4,
        "14" => 100.0,
        _ => return None,
    })
}

/// Reads the model of a file with what a call says of it; a refusal is in words.
pub fn asked(text: &str, answers: &Answers) -> Result<Drawing, String> {
    let unit = match &answers.unit {
        Some(name) => Some(self::unit(name).ok_or_else(|| format!("the unit is {UNITS}"))?),
        None => None,
    };
    weighed(text, unit, &answers.weights, true).map_err(|why| why.to_string())
}

/// Reads the model of a file with every block laid out in plain items; `unit`, in mm, stands before the one the file states.
pub fn read(text: &str, unit: Option<f64>) -> Result<Drawing, Unread> {
    weighed(text, unit, &[], false)
}

/// The weight of each colour's lines that state none.
type Weights = [(Option<Colour>, u32)];

/// Reads the model of a file; its blocks stay blocks where they can if `keep` says so.
fn weighed(text: &str, unit: Option<f64>, weights: &Weights, keep: bool) -> Result<Drawing, Unread> {
    let groups = groups(text)?;
    let records: Vec<Record> = groups.chunk_by(|_, next| next.0 != 0).map(Record).collect();
    if records.last().is_none_or(|r| r.kind() != "EOF") {
        return Err(Unread::Cut);
    }
    let section = |name: &'static str| {
        let from = records.iter().position(|r| r.kind() == "SECTION" && r.text(2) == Some(name));
        let all = from.map_or(&[][..], |i| &records[i..]);
        &all[..all.iter().position(|r| r.kind() == "ENDSEC").unwrap_or(all.len())]
    };
    // The header is a name and its value in turn, with no records of its own.
    let header = section("HEADER").first().map_or(&[][..], |r| r.0);
    let set = |name: &str| header.windows(2).find(|w| w[0] == (9, name)).map(|w| w[1].1);
    let unit = unit.or_else(|| set("$INSUNITS").and_then(stated)).ok_or(Unread::NoUnit)?;

    let tables = section("TABLES");
    let mut types: Keyed<&str, Dash> = Keyed::new();
    types.extend(tables.iter().filter(|r| r.kind() == "LTYPE").filter_map(|r| {
        let name = r.text(2)?;
        Some((name, own_type(name).unwrap_or_else(|| dash(r))))
    }));
    let layer = |r: &Record| Layer {
        frozen: r.int(70) & 1 != 0,
        off: r.int(62) < 0,
        locked: r.int(70) & 4 != 0,
        unprinted: r.text(290).is_some() && r.int(290) == 0,
        look: Look {
            weight: if let Weight::Is(own) = blocks::weight(r) { own } else { None },
            dash: r.text(6).and_then(|t| types.get(t)).copied().unwrap_or_default(),
            colour: if let colours::Said::Is(own) = colours::said(r) { own } else { None },
        },
    };
    let heads = leaders::Heads::of(tables, [set("$DIMASZ"), set("$DIMSCALE")]);
    let mut layers: Keyed<String, Layer> = Keyed::new();
    let rows = tables.iter().filter(|r| r.kind() == "LAYER");
    layers.extend(rows.filter_map(|r| Some((r.text(2)?.trim().to_ascii_lowercase(), layer(r)))));
    let old_set = set("$DWGCODEPAGE").filter(|s| !s.trim().eq_ignore_ascii_case("ANSI_1252")).is_some()
        && set("$ACADVER").is_some_and(|v| v < "AC1021");

    let mut layout = Layout::new(section("BLOCKS"), layers, types, (unit, keep));
    layout.model(section("ENTITIES").get(1..).unwrap_or_default())?;
    let Layout { things, unread, changed, layers, kept, .. } = layout;
    let moved = away(&things, &kept);
    let out = Drawing {
        items: vec![],
        layers: vec![],
        blocks: vec![],
        asks: vec![],
        notes: vec![],
        unread,
        changed,
        unit,
        moved,
    };
    let made = kept.iter().map(|_| None).collect();
    let mut reader = Reader { out, layers, weights, heads, old_set, unprinted: vec![], kept, made };
    let items = reader.all(things, moved);
    let Reader { mut out, unprinted, .. } = reader;
    out.items = items;
    if !unprinted.is_empty() {
        out.notes.push(format!("never printed from the file: {}", unprinted.join(", ")));
    }
    Ok(out)
}

/// What is laid out as items, one after another.
struct Reader<'a> {
    out: Drawing,
    /// The file's, by their names in lower case.
    layers: Keyed<String, Layer>,
    weights: &'a Weights,
    heads: leaders::Heads,
    /// Whether the file's letters are of a set we do not know.
    old_set: bool,
    /// The layers met that never print.
    unprinted: Vec<String>,
    kept: Vec<Kept<'a>>,
    /// Which of the drawing's blocks each kept one is, once it is asked for; none when nothing in it can be read.
    made: Vec<Option<Option<usize>>>,
}

impl<'a> Reader<'a> {
    /// The things as items, `moved` taken off where they lie.
    fn all(&mut self, things: Vec<Thing<'a>>, moved: Vec2) -> Vec<Drawn> {
        let mut out = Vec::new();
        for mut thing in things {
            thing.map.to = thing.map.to - moved;
            let (r, copy) = (thing.r, thing.copy);
            let read = match copy {
                Some(kept) => self.copy(kept, &thing.map).map(|one| vec![one]).unwrap_or_default(),
                None => match self.read(&mut thing) {
                    Ok(read) => read,
                    Err(why) => {
                        count(&mut self.out.unread, r, why);
                        continue;
                    }
                },
            };
            if !read.is_empty() {
                self.lay(&thing, read, &mut out);
            }
        }
        out
    }

    /// A copy of a block, which joins the drawing's with the first of its copies.
    fn copy(&mut self, kept: usize, map: &Map) -> Option<(Body, Place)> {
        let block = if let Some(made) = self.made[kept] {
            made
        } else {
            let things = std::mem::take(&mut self.kept[kept].things);
            let items = self.all(things, self.kept[kept].moved);
            let name = self.kept[kept].name.trim().trim_start_matches('*').to_owned();
            let made = (!items.is_empty()).then(|| {
                self.out.blocks.push(Block { name, items });
                self.out.blocks.len() - 1
            });
            self.made[kept] = Some(made);
            made
        }?;
        let (size, (mirrored, place)) = (map.scale, map.laid(self.kept[kept].moved));
        Some((Body::View(View { scale: 1.0 / size, mirrored, ..View::copy(SheetId(block.to_string())) }), place))
    }

    /// One thing as the items it makes, and what is changed about it told.
    fn read(&mut self, thing: &mut Thing<'a>) -> Result<Vec<(Body, Place)>, Why> {
        let r = thing.r;
        let entity = Entity { r, parts: std::mem::take(&mut thing.parts), map: thing.map };
        let changed = &mut self.out.changed;
        let read = match r.kind() {
            "MTEXT" => entity.paragraph(changed)?,
            "HATCH" => entity.hatch(changed)?,
            "LEADER" => entity.leader(&self.heads, changed)?,
            "MULTILEADER" | "MLEADER" => entity.leaders(changed)?,
            "SOLID" | "TRACE" => vec![entity.solid()?],
            _ => vec![entity.read(changed)?],
        };
        let lettered = |(body, _): &(Body, Place)| if let Body::Note(n) = body { Some(n.lettered) } else { None };
        let plain = |(body, _): &(Body, Place)| if let Body::Note(n) = body { n.text.is_ascii() } else { true };
        if read.first().and_then(lettered).is_some() {
            if r.kind() != "MTEXT" && r.int(71) != 0 || entity.plane().is_ok_and(|map| map.mirrors()) {
                count(changed, r, " written backwards or upside down, set straight");
            }
            if !entity.map.even {
                count(changed, r, " stretched, set in plain letters");
            }
            if read.iter().any(|one| lettered(one) == Some(false)) {
                count(changed, r, " with letters our lettering lacks, kept as a note");
            }
            if self.old_set && !read.iter().all(plain) {
                count(changed, r, " in an older character set, whose letters may be wrong");
            }
        }
        if [30, 38].iter().any(|&code| r.real(code).is_some_and(|z| z != 0.0)) {
            count(changed, r, " above the plane, laid on it");
        }
        Ok(read)
    }

    /// Lays what a thing makes on its layer, with its look.
    fn lay(&mut self, thing: &Thing, read: Vec<(Body, Place)>, all: &mut Vec<Drawn>) {
        let Thing { r, layer, look, mark, loose, .. } = *thing;
        let out = &mut self.out;
        let tone = matches!(r.kind(), "SOLID" | "TRACE") || r.kind() == "HATCH" && r.int(70) & 1 != 0;
        let opacity = if tone { colours::opacity(r) } else { Opacity::FULL };
        let given = |look: &Look| {
            let said = || self.weights.iter().find(|w| w.0 == look.colour).map(|w| w.1);
            look.weight.or_else(said).unwrap_or(LayerDef::USUAL)
        };
        let there = out.layers.iter().position(|l| l.name.eq_ignore_ascii_case(layer));
        let on = there.unwrap_or_else(|| {
            let of = self.layers.get(&layer.to_ascii_lowercase()).copied().unwrap_or_default();
            let Look { dash, colour, .. } = of.look;
            let (name, weight) = (layer.to_owned(), given(&of.look));
            if of.unprinted {
                self.unprinted.push(name.clone());
            }
            out.layers.push(LayerDef { weight, dash, colour, locked: of.locked, ..LayerDef::new(name) });
            out.layers.len() - 1
        });
        let (weight, Look { dash, colour, .. }) = (given(&look), look);
        if look.weight.is_none() && read.iter().any(|(body, _)| matches!(body, Body::Path(_))) {
            match out.asks.iter_mut().find(|a| a.colour == colour) {
                Some(ask) => ask.items += read.len(),
                None => out.asks.push(Ask { colour, items: read.len(), weight }),
            }
        }
        let drawn = |(body, place)| Drawn { body, place, layer: on, loose, weight, dash, colour, opacity, mark };
        all.extend(read.into_iter().map(drawn));
    }
}

/// One more of a kind. The kind is the file's word, so it is kept short and plain.
fn count(all: &mut Keyed<String, usize>, r: &Record, why: &str) {
    let kind: String = r.kind().chars().filter(char::is_ascii_graphic).take(32).collect();
    let kind = kind + why;
    *all.get_or_insert_with(kind.as_str(), || (kind.clone(), 0)) += 1;
}

/// How far to move the drawing: nothing, or its middle thing to the origin by whole metres when that lies in the outer
/// half of model space or beyond.
fn away(things: &[Thing], kept: &[Kept]) -> Vec2 {
    let at = |t: &Thing| match t.copy {
        Some(copy) => Some(t.map.point(Point2::ORIGIN + kept[copy].moved)),
        None => t.r.at(10).map(|p| t.map.point(p)),
    };
    let points: Vec<Point2> = things.iter().filter_map(at).collect();
    let middle = |of: fn(&Point2) -> f64| {
        let mut all: Vec<f64> = points.iter().map(of).collect();
        sort_by(&mut all, f64::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(0.0)
    };
    let (x, y) = (middle(|p| p.x), middle(|p| p.y));
    let far = x.abs().max(y.abs()) > EXTENT / 2.0;
    if far { Vec2::new((x / 1000.0).round() * 1000.0, (y / 1000.0).round() * 1000.0) } else { Vec2::ZERO }
}

/// A line type by its pattern, whatever its name: lengths drawn, gaps below zero, a dot 0. A dash much shorter than
/// the longest is a dot to us, as in a centre line.
fn dash(r: &Record) -> Dash {
    let steps: Vec<f64> = r.0.iter().filter(|g| g.0 == 49).filter_map(|g| number(g.1)).collect();
    let long = steps.iter().copied().fold(0.0, f64::max);
    let gap = steps.iter().any(|&l| l < 0.0);
    let dot = steps.iter().any(|&l| l >= 0.0 && l * 3.0 <= long);
    match (gap, long > 0.0, dot) {
        (false, ..) => Dash::Solid,
        (true, true, false) => Dash::Dashed,
        (true, true, true) => Dash::DashDot,
        (true, false, _) => Dash::Dotted,
    }
}

/// The file as its groups: a code on one line, its value on the next.
fn groups(text: &str) -> Result<Vec<(i32, &str)>, Unread> {
    if text.as_bytes().starts_with(b"AutoCAD Binary DXF") {
        return Err(Unread::Binary);
    }
    let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
    let mut out = Vec::new();
    while let Some((n, code)) = lines.next() {
        // Blank lines after the end mark are no groups.
        if out.last() == Some(&(0, "EOF")) {
            break;
        }
        let code = code.trim().parse().map_err(|_| Unread::Broken { line: n + 1 })?;
        let (_, value) = lines.next().ok_or(Unread::Cut)?;
        // Words keep their spaces: a long text is cut into groups 3 anywhere, and ends with a group 1.
        out.push((code, if matches!(code, 1 | 3) { value } else { value.trim() }));
    }
    Ok(out)
}

/// A number as the format writes it, by our own reader.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let text = text.strip_prefix('+').unwrap_or(text);
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exp) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let whole = whole.strip_prefix('-').unwrap_or(whole);
    let exp = exp.strip_prefix(['+', '-']).unwrap_or(exp);
    let ok = digits(whole) && digits(part) && digits(exp) && !(whole.is_empty() && part.is_empty()) && !exp.is_empty();
    if ok { decimal::parse(text) } else { None }
}

/// A thing in the file: the group with its kind, then its values.
#[derive(Clone, Copy)]
pub(super) struct Record<'a>(&'a [(i32, &'a str)]);

impl<'a> Record<'a> {
    fn kind(&self) -> &'a str {
        self.0.first().filter(|g| g.0 == 0).map_or("", |g| g.1)
    }

    pub(super) fn text(&self, code: i32) -> Option<&'a str> {
        self.0.iter().find(|g| g.0 == code).map(|g| g.1)
    }

    /// A flag or a count; 0 where there is none, as the format has it.
    pub(super) fn int(&self, code: i32) -> i64 {
        self.text(code).and_then(|t| t.trim().parse().ok()).unwrap_or(0)
    }

    fn real(&self, code: i32) -> Option<f64> {
        self.text(code).and_then(number)
    }

    /// The point in groups `code` and `code` + 10, in the file's units.
    fn at(&self, code: i32) -> Option<Point2> {
        Some(Point2::new(self.real(code)?, self.real(code + 10)?))
    }

    /// Whether its plane is the drawing's own turned over, which mirrors it left to right.
    fn mirrored(&self) -> Result<bool, Why> {
        let [x, y, z] = [210, 220, 230].map(|code| self.real(code));
        let small = |v: Option<f64>| v.unwrap_or(0.0).abs() < 1e-9;
        match z.unwrap_or(1.0) {
            z if small(x) && small(y) && z != 0.0 => Ok(z < 0.0),
            _ => Err(TILTED),
        }
    }
}

/// Why an entity is not read, after its kind.
type Why = &'static str;
const DAMAGED: Why = " with a value missing";
const TILTED: Why = " that does not lie flat";
const FAR: Why = " too far away or too wide";

/// An entity, a polyline of the old form with its vertices.
struct Entity<'a> {
    r: &'a Record<'a>,
    parts: Vec<&'a Record<'a>>,
    map: Map,
}

impl Entity<'_> {
    fn read(&self, changed: &mut Keyed<String, usize>) -> Result<(Body, Place), Why> {
        let r = self.r;
        let exact = |path| Ok(Outline { path: sound(path)?, near: false });
        if let "XLINE" | "RAY" = r.kind() {
            let (at, along) = (point(r, 10, &self.map)?, self.map.dir(r.at(11).ok_or(DAMAGED)?.to_vec()));
            let line = Construction::through(at, at + along, r.kind() == "XLINE").filter(|c| c.path().is_some());
            return Ok((Body::Construction(line.ok_or(FAR)?), Place::IDENTITY));
        }
        let line = match r.kind() {
            // A line's ends are the world's; the others lie in a plane of their own, which may face down.
            "LINE" => {
                let (a, b) = (point(r, 10, &self.map)?, point(r, 11, &self.map)?);
                if r.real(30).unwrap_or(0.0) != r.real(31).unwrap_or(0.0) {
                    return Err(TILTED);
                }
                exact(polyline(&[(a, 0.0), (b, 0.0)], false))
            }
            "LWPOLYLINE" => polyline_in(self.vertices()?, r.int(70) & 1 != 0, &self.plane()?),
            "POLYLINE" => {
                let map = if r.int(70) & 8 != 0 { self.map } else { self.plane()? };
                polyline_in(self.old_vertices()?, r.int(70) & 1 != 0, &map)
            }
            "CIRCLE" | "ARC" if !self.map.even => Outline::free(self.stretched()?),
            "CIRCLE" => exact(circle(point(r, 10, &self.plane()?)?, self.radius()?)),
            "ARC" => exact(self.arc()?),
            "ELLIPSE" => Outline::free(curves::ellipse(r, &self.map)?),
            "SPLINE" => Outline::free(curves::spline(r, &self.map)?),
            "TEXT" | "ATTRIB" | "ATTDEF" => return self.label(),
            _ => Err(""),
        }?;
        if line.near {
            drawn_as_arcs(changed, r);
        }
        // As wide on the figure's own sheet as on paper at the usual scale.
        Ok((Body::Path(Path::new(line.path, placed::PAPER * scale::USUAL)), Place::IDENTITY))
    }

    /// How things of its own plane lie in the model.
    fn plane(&self) -> Result<Map, Why> {
        Ok(self.map.over(self.r.mirrored()?))
    }

    fn radius(&self) -> Result<f64, Why> {
        self.r.real(40).map(|r| r * self.map.scale).ok_or(DAMAGED)
    }

    /// The vertices of a polyline, each with the bulge of the edge after it.
    fn vertices(&self) -> Result<Vec<(Point2, f64)>, Why> {
        let mut out: Vec<(Point2, f64)> = Vec::new();
        for &(code, value) in self.r.0 {
            if !matches!(code, 10 | 20 | 42) {
                continue;
            }
            let value = number(value).ok_or(DAMAGED)?;
            match (code, out.last_mut()) {
                (10, _) => out.push((Point2::new(value, 0.0), 0.0)),
                (20, Some(v)) => v.0.y = value,
                (_, Some(v)) => v.1 = value,
                _ => return Err(DAMAGED),
            }
        }
        Ok(out)
    }

    /// The same of the old form, whose vertices are entities of their own.
    fn old_vertices(&self) -> Result<Vec<(Point2, f64)>, Why> {
        let flags = self.r.int(70);
        if flags & (16 | 64) != 0 {
            return Err(" that is a mesh");
        }
        let solid = flags & 8 != 0;
        // A spline's frame is not on the curve.
        let on_it: Vec<_> = self.parts.iter().filter(|v| v.int(70) & 16 == 0).collect();
        let height = |v: &Record| v.real(30).unwrap_or(0.0);
        if solid && on_it.windows(2).any(|w| height(w[0]) != height(w[1])) {
            return Err(TILTED);
        }
        let bulge = |v: &Record| v.real(42).unwrap_or(0.0);
        on_it.into_iter().map(|v| Ok((v.at(10).ok_or(DAMAGED)?, bulge(v)))).collect()
    }

    /// Counter-clockwise from one angle to the other in its own plane; a whole turn is a circle.
    fn arc(&self) -> Result<Result<path::Path, Refused>, Why> {
        let map = self.plane()?;
        let (center, radius) = (point(self.r, 10, &map)?, self.radius()?);
        let (from, to) = (self.r.real(50).ok_or(DAMAGED)?, self.r.real(51).ok_or(DAMAGED)?);
        if (to - from) % 360.0 == 0.0 {
            return Ok(circle(center, radius));
        }
        let end = |degrees| center + map.dir(turned(degrees)) * radius;
        let span = Span::Arc { center, to: end(to), ccw: !map.mirrors() };
        Ok(path::Path::new(end(from), &[span], Tol::RESOLUTION))
    }

    /// A circle or an arc in a copy that makes an ellipse of it.
    fn stretched(&self) -> Result<curves::Drawn, Why> {
        let (map, r) = (self.plane()?, self.r.real(40).ok_or(DAMAGED)?);
        let whole = self.r.kind() == "CIRCLE";
        let angle = |code| if whole { Some(0.0) } else { self.r.real(code).map(f64::to_radians) };
        let (from, to) = (angle(50).ok_or(DAMAGED)?, angle(51).ok_or(DAMAGED)?);
        let center = point(self.r, 10, &map)?;
        curves::turned_part(center, map.far(Vec2::new(r, 0.0)), map.far(Vec2::new(0.0, r)), from, to)
    }
}

/// A path read, and whether arcs stand for some of it.
struct Outline {
    path: path::Path,
    near: bool,
}

impl Outline {
    fn free(curve: curves::Drawn) -> Result<Outline, Why> {
        Ok(Outline { path: sound(path::Path::new(curve.start, &curve.spans, Tol::RESOLUTION))?, near: curve.near })
    }
}

fn sound(path: Result<path::Path, Refused>) -> Result<path::Path, Why> {
    path.map_err(|fault| match fault.why {
        Refusal::Degenerate => " too small to draw",
        Refusal::OutOfSpace => FAR,
        Refusal::OffCircle => " whose ends are off its circle",
    })
}

fn drawn_as_arcs(changed: &mut Keyed<String, usize>, r: &Record) {
    count(changed, r, " drawn as arcs that lie within 0.01 mm of it");
}

/// A polyline's vertices as `map` lays them.
fn polyline_in(vertices: Vec<(Point2, f64)>, closed: bool, map: &Map) -> Result<Outline, Why> {
    if map.even || vertices.iter().all(|v| v.1 == 0.0) {
        Ok(Outline { path: sound(polyline(&laid(vertices, map)?, closed))?, near: false })
    } else {
        Outline::free(curves::polyline(&vertices, closed, map)?)
    }
}

/// The point in groups `code` and `code` + 10 of `r`, in the model.
fn point(r: &Record, code: i32, map: &Map) -> Result<Point2, Why> {
    placed_at(r.at(code).ok_or(DAMAGED)?, map)
}

fn placed_at(p: Point2, map: &Map) -> Result<Point2, Why> {
    let p = map.point(p);
    if p.x.is_finite() && p.y.is_finite() { Ok(p) } else { Err(FAR) }
}

/// Vertices with their bulges in the model: a mirror turns every arc the other way.
fn laid(mut vertices: Vec<(Point2, f64)>, map: &Map) -> Result<Vec<(Point2, f64)>, Why> {
    for (p, bulge) in &mut vertices {
        *p = placed_at(*p, map)?;
        if map.mirrors() {
            *bulge = -*bulge;
        }
    }
    Ok(vertices)
}

/// The direction `degrees` counter-clockwise from x, exact at every quarter turn.
fn turned(degrees: f64) -> Vec2 {
    let quarters = (degrees / 90.0).round();
    let rest = (degrees - quarters * 90.0).to_radians();
    let (x, y) = (maths::cos(rest), maths::sin(rest));
    match quarters.rem_euclid(4.0) as u8 {
        0 => Vec2::new(x, y),
        1 => Vec2::new(-y, x),
        2 => Vec2::new(-x, -y),
        _ => Vec2::new(y, -x),
    }
}

fn circle(center: Point2, radius: f64) -> Result<path::Path, Refused> {
    let circle = Circle::new(center, radius, Tol::RESOLUTION).map_err(|why| Refused { span: 0, why })?;
    path::Path::from_circle(circle, Tol::RESOLUTION)
}

/// Vertices end to end, each edge by its bulge, the tangent of a quarter of its sweep. A vertex on the one before it
/// draws nothing and is left out.
fn polyline(vertices: &[(Point2, f64)], closed: bool) -> Result<path::Path, Refused> {
    let Some(&(start, _)) = vertices.first() else {
        return Err(Refused { span: 0, why: Refusal::Degenerate });
    };
    let ends = vertices.iter().skip(1).map(|v| v.0).chain(closed.then_some(start));
    let (mut at, mut spans) = (start, Vec::new());
    for (&(_, bulge), to) in vertices.iter().zip(ends) {
        let chord = to - at;
        if chord.length() <= RESOLUTION {
            continue;
        }
        // An arc that rises less than the resolution over its chord is a line.
        let flat = (bulge * chord.length() / 2.0).abs() <= RESOLUTION;
        let center = at.midpoint(to) + Vec2::new(-chord.y, chord.x) * ((1.0 - bulge * bulge) / (4.0 * bulge));
        spans.push(if flat { Span::Line { to } } else { Span::Arc { center, to, ccw: bulge > 0.0 } });
        at = to;
    }
    // The last vertex may lie on the first already.
    if closed
        && at != start
        && let Some(Span::Line { to } | Span::Arc { to, .. }) = spans.last_mut()
    {
        *to = start;
    }
    path::Path::new(start, &spans, Tol::RESOLUTION)
}
