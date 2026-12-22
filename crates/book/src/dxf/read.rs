//! DXF read in (D2c): the lines, arcs, circles, polylines and text of a file's model as items of a figure, in mm at
//! true size, with its blocks laid out ([`blocks`], D2e).
//!
//! A drawing program's file holds much more than that, so nothing is passed over in silence: every kind of thing that
//! is not read is counted with its reason, and so is everything that is kept but changed. The unit is the one the file
//! states or the caller's word for it, never a guess. Site coordinates lie outside model space, so such a drawing is
//! moved near the origin by whole metres, and the move is told.

mod blocks;

use crate::hit::{Bounds, path_bounds};
use crate::json::decimal;
use crate::keyed::Keyed;
use crate::model::{BASELINE, Body, CAPITAL, Note, Path, Place};
use crate::pen::Dash;
use crate::{Point2, Vec2, placed, scale};
use blocks::{Layer, Layout, Map, Thing};
use ludwig_math::num as maths;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::letter;
use ludwig_plane::path::{self, Refused, Span};

/// What a file's model holds that a figure can.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// In the file's order.
    pub items: Vec<Drawn>,
    /// What is not read, by its kind and why, and how many.
    pub unread: Keyed<String, usize>,
    /// What is read and changed, the same way.
    pub changed: Keyed<String, usize>,
    /// Millimetres to a unit of the file.
    pub unit: f64,
    /// Taken off every coordinate, in mm.
    pub moved: Vec2,
}

impl Drawing {
    /// How wide and high its lines are, in mm; `None` when it has none.
    pub fn size(&self) -> Option<Vec2> {
        let bounds =
            |item: &Drawn| if let Body::Path(p) = &item.body { path_bounds(&p.path, item.place) } else { None };
        Bounds::of(self.items.iter().filter_map(bounds).flat_map(|b| [b.min, b.max])).map(|b| b.max - b.min)
    }
}

/// One thing read.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub body: Body,
    pub place: Place,
    pub dash: Dash,
}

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
            Unread::NoUnit => f.write_str("this file does not state its unit: say which one it is drawn in"),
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

/// Reads the model of a file; `unit`, in mm, stands before the one the file states.
pub fn read(text: &str, unit: Option<f64>) -> Result<Drawing, Unread> {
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
    types.extend(tables.iter().filter(|r| r.kind() == "LTYPE").filter_map(|r| Some((r.text(2)?, dash(r)))));
    let layer = |r: &Record| Layer {
        frozen: r.int(70) & 1 != 0,
        off: r.int(62) < 0,
        dash: r.text(6).and_then(|t| types.get(t)).copied().unwrap_or_default(),
    };
    let mut layers: Keyed<&str, Layer> = Keyed::new();
    layers.extend(tables.iter().filter(|r| r.kind() == "LAYER").filter_map(|r| Some((r.text(2)?, layer(r)))));
    let old_set = set("$DWGCODEPAGE").filter(|s| !s.eq_ignore_ascii_case("ANSI_1252")).is_some()
        && set("$ACADVER").is_some_and(|v| v < "AC1021");

    let mut layout = Layout::new(section("BLOCKS"), layers, types);
    layout.model(section("ENTITIES").get(1..).unwrap_or_default(), unit)?;
    let Layout { things, unread, .. } = layout;
    let moved = away(&things);
    let mut out = Drawing { items: Vec::new(), unread, changed: Keyed::new(), unit, moved };
    for Thing { r, parts, mut map, dash } in things {
        map.to = map.to - moved;
        let entity = Entity { r, parts, map };
        let (body, place) = match entity.read() {
            Ok(read) => read,
            Err(why) => {
                count(&mut out.unread, r, why);
                continue;
            }
        };
        if let Body::Note(n) = &body {
            if r.int(71) != 0 || entity.plane().is_ok_and(|map| map.mirrors()) {
                count(&mut out.changed, r, " written backwards or upside down, set straight");
            }
            if !map.even {
                count(&mut out.changed, r, " stretched, set in plain letters");
            }
            if !n.lettered {
                count(&mut out.changed, r, " with letters our lettering lacks, kept as a note");
            }
            if old_set && !n.text.is_ascii() {
                count(&mut out.changed, r, " in an older character set, whose letters may be wrong");
            }
        }
        if [30, 38].iter().any(|&code| r.real(code).is_some_and(|z| z != 0.0)) {
            count(&mut out.changed, r, " above the plane, laid on it");
        }
        out.items.push(Drawn { body, place, dash });
    }
    Ok(out)
}

/// One more of a kind. The kind is the file's word, so it is kept short and plain.
fn count(all: &mut Keyed<String, usize>, r: &Record, why: &str) {
    let kind: String = r.kind().chars().filter(char::is_ascii_graphic).take(32).collect();
    let kind = kind + why;
    *all.get_or_insert_with(kind.as_str(), || (kind.clone(), 0)) += 1;
}

/// How far to move the drawing: nothing, or its middle thing to the origin by whole metres when that lies in the outer
/// half of model space or beyond.
fn away(things: &[Thing]) -> Vec2 {
    let points: Vec<Point2> = things.iter().filter_map(|t| t.r.at(10).map(|p| t.map.point(p))).collect();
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
        out.push((code, if code == 1 { value } else { value.trim() }));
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
struct Record<'a>(&'a [(i32, &'a str)]);

impl<'a> Record<'a> {
    fn kind(&self) -> &'a str {
        self.0.first().filter(|g| g.0 == 0).map_or("", |g| g.1)
    }

    fn text(&self, code: i32) -> Option<&'a str> {
        self.0.iter().find(|g| g.0 == code).map(|g| g.1)
    }

    /// A flag or a count; 0 where there is none, as the format has it.
    fn int(&self, code: i32) -> i64 {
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
const STRETCHED: Why = " stretched into an ellipse";
const FAR: Why = " too far away or too wide";

/// An entity, a polyline of the old form with its vertices.
struct Entity<'a> {
    r: &'a Record<'a>,
    parts: Vec<&'a Record<'a>>,
    map: Map,
}

impl Entity<'_> {
    fn read(&self) -> Result<(Body, Place), Why> {
        let r = self.r;
        let path = match r.kind() {
            // A line's ends are the world's; the others lie in a plane of their own, which may face down.
            "LINE" => {
                let (a, b) = (point(r, 10, &self.map)?, point(r, 11, &self.map)?);
                if r.real(30).unwrap_or(0.0) != r.real(31).unwrap_or(0.0) {
                    return Err(TILTED);
                }
                polyline(&[(a, 0.0), (b, 0.0)], false)
            }
            "LWPOLYLINE" => polyline(&self.vertices()?, r.int(70) & 1 != 0),
            "POLYLINE" => polyline(&self.old_vertices()?, r.int(70) & 1 != 0),
            "CIRCLE" => circle(point(r, 10, &self.plane()?)?, self.radius()?),
            "ARC" => self.arc()?,
            "TEXT" | "ATTRIB" | "ATTDEF" => return self.label(),
            _ => return Err(""),
        };
        let path = path.map_err(|fault| match fault.why {
            Refusal::Degenerate => " too small to draw",
            Refusal::OutOfSpace => FAR,
            Refusal::OffCircle => " whose ends are off its circle",
        })?;
        // As wide on the figure's own sheet as on paper at the usual scale.
        Ok((Body::Path(Path::new(path, placed::PAPER * scale::USUAL)), Place::IDENTITY))
    }

    /// How things of its own plane lie in the model.
    fn plane(&self) -> Result<Map, Why> {
        Ok(self.map.over(self.r.mirrored()?))
    }

    fn radius(&self) -> Result<f64, Why> {
        if !self.map.even {
            return Err(STRETCHED);
        }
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
        laid(out, &self.plane()?)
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
        let read = on_it.into_iter().map(|v| Ok((v.at(10).ok_or(DAMAGED)?, bulge(v)))).collect::<Result<_, _>>()?;
        laid(read, &if solid { self.map } else { self.plane()? })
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

    /// A line of text as a label, its base line where the file has it.
    fn label(&self) -> Result<(Body, Place), Why> {
        let r = self.r;
        let map = self.plane()?;
        let text = decoded(r.text(1).unwrap_or_default());
        let text = text.trim_end();
        if text.trim_start().is_empty() {
            return Err(" that is empty");
        }
        if text.len() > crate::edit::MAX_NOTE {
            return Err(" that is too long");
        }
        let height = r.real(40).map(|h| h * map.height()).filter(|h| *h > RESOLUTION).ok_or(DAMAGED)?;
        let em = height / CAPITAL;
        // Where it stands: by its left end on the base line, or as it says, by its second point.
        // An attribute has its height above the line elsewhere than a text.
        let (across, up) = (r.int(72), r.int(if r.kind() == "TEXT" { 73 } else { 74 }));
        let placed = (across, up) != (0, 0) && !matches!(across, 3 | 5) && r.text(11).is_some();
        let at = point(r, if placed { 11 } else { 10 }, &map)?;
        let width = letter::width(text, height);
        let wide = width.unwrap_or(text.chars().count() as f64 * 0.56 * em);
        let back = match across {
            1 | 4 if placed => wide / 2.0,
            2 if placed => wide,
            _ => 0.0,
        };
        // In a mirror the letters would run backwards from the other end: they fill the same place, the right way round.
        let mut along = map.dir(turned(r.real(50).unwrap_or(0.0)));
        along = along * (1.0 / along.length());
        let back = if map.mirrors() { wide - back } else { back };
        if map.mirrors() {
            along = along * -1.0;
        }
        let rise = match up {
            _ if placed && across == 4 => -height / 2.0,
            1 if placed => em - height,
            2 if placed => -height / 2.0,
            3 if placed => -height,
            _ => 0.0,
        };
        let margin = Note::margin(None) * em;
        let from_base = Vec2::new(-back - margin, rise + BASELINE * em + margin);
        let note = |at| match width {
            Ok(_) => Note::label(text.to_owned(), at, em),
            Err(_) => Note::sized(text.to_owned(), at, em, None, None),
        };
        if along == Vec2::new(1.0, 0.0) {
            return Ok((Body::Note(note(at + from_base)), Place::IDENTITY));
        }
        let place = Place { a: along.x, b: along.y, t: at.to_vec() };
        Ok((Body::Note(note(Point2::ORIGIN + from_base)), place))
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
    if !map.even && vertices.iter().any(|v| v.1 != 0.0) {
        return Err(STRETCHED);
    }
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

/// A line of text without the format's codes: `%%c` is Ø, `%%d` °, `%%p` ±, `%%%` a percent sign, `%%u` and `%%o` lines
/// under and over it, which are dropped; `\U+` and four digits a character; `^` a control character.
fn decoded(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let hex = |t: &str| t.get(3..7).and_then(|h| u32::from_str_radix(h, 16).ok());
        let next = |n: usize| rest.as_bytes().get(n).copied().unwrap_or_default();
        let (kept, taken) = match c {
            '%' if next(1) == b'%' => match next(2).to_ascii_lowercase() {
                b'c' => (Some('Ø'), 3),
                b'd' => (Some('°'), 3),
                b'p' => (Some('±'), 3),
                b'%' => (Some('%'), 3),
                b'u' | b'o' | b'k' => (None, 3),
                _ => (Some('%'), 1),
            },
            '\\' if matches!(next(1), b'U' | b'u') && next(2) == b'+' => match hex(rest) {
                Some(n) => (char::from_u32(n).or(Some('\u{fffd}')), 7),
                None => (Some(c), 1),
            },
            '^' if next(1) == b' ' => (Some('^'), 2),
            '^' if next(1).is_ascii_uppercase() => (Some(' '), 2),
            c if c.is_control() => (None, c.len_utf8()),
            c => (Some(c), c.len_utf8()),
        };
        out.extend(kept);
        rest = rest.get(taken..).unwrap_or_default();
    }
    out
}
