//! A list of parts on a page (K2g): the parts of one role, or all of them, with their size, how many stand in the model and
//! their properties. A sheet keeps only which parts and where; the rows are the parts' own, so none can be out of date.

use crate::about::{Role, Said};
use crate::beside::{MARGIN, Made};
use crate::json::{Error, Fields, FromJson, Named, Out, ToJson, Value};
use crate::model::{Body, Book, How, Item, ItemId, Note, Part, Sheet};
use crate::part::By;
use crate::pen::Size;
use crate::{Point2, Vec2, scale};
use ludwig_math::curve::Line2;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Curve;
use ludwig_plane::hit::{Hit, line_hits};
use ludwig_plane::path::Path;

/// The parts a sheet of paper lists, and where the list's top left corner was put.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    /// `None` lists every part, with its role.
    pub role: Option<Role>,
    pub at: Point2,
}

impl ToJson for List {
    fn write(&self, out: &mut Out) {
        out.obj().field_if(self.role.is_some(), "role", &self.role).field("at", &self.at);
    }
}

impl FromJson for List {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { role: f.opt("role")?, at: f.req("at")? })
    }
}

/// In mm: from one row to the next, how high words, captions and the heading are lettered, and the space in a cell.
const ROW: f64 = 6.0;
const LETTERS: f64 = 2.5;
const CAPTION: f64 = 1.8;
const HEADING: f64 = 3.5;
const INSET: f64 = 2.0;
/// What a cell says that has nothing to say.
const NOTHING: &str = "–";

/// What a list is called.
pub fn heading(role: Option<Role>) -> &'static str {
    match role {
        None => "Parts",
        Some(Role::Wall) => "Walls",
        Some(Role::Slab) => "Slabs",
        Some(Role::Roof) => "Roofs",
        Some(Role::Column) => "Columns",
        Some(Role::Beam) => "Beams",
        Some(Role::Stair) => "Stairs",
        Some(Role::Railing) => "Railings",
        Some(Role::Door) => "Doors",
        Some(Role::Window) => "Windows",
        Some(Role::Opening) => "Openings",
        Some(Role::Covering) => "Coverings",
        Some(Role::Furniture) => "Furniture",
    }
}

/// The parts of a role, or all of them, in the project's order.
fn listed(book: &Book, role: Option<Role>) -> Vec<&Part> {
    let mut out = Vec::new();
    for part in &book.parts {
        if !part.meta.deleted && (role.is_none() || part.def.about.role == role) {
            out.push(part);
        }
    }
    out
}

/// What a page can list: all parts, then each role the book has a part of; nothing without a part.
pub fn kinds(book: &Book) -> Vec<Option<Role>> {
    let all = listed(book, None);
    let mut out = Vec::new();
    if !all.is_empty() {
        out.push(None);
    }
    for role in Role::ALL {
        if all.iter().any(|p| p.def.about.role == Some(*role)) {
            out.push(Some(*role));
        }
    }
    out
}

/// The captions, then a row for each kind of part: parts that say the same in every cell are one row, counted together. In
/// the project's order; empty where the book has no such part.
pub fn rows(book: &Book, role: Option<Role>) -> Vec<Vec<String>> {
    let parts = listed(book, role);
    if parts.is_empty() {
        return Vec::new();
    }
    let mut captions: Vec<String> = Vec::new();
    for word in ["Name", "Count", "Size in mm", "Kind"] {
        captions.push(word.into());
    }
    if role.is_some() {
        captions.pop();
    }
    let own = captions.len();
    for part in &parts {
        for (name, _) in &part.def.about.props.0 {
            if !captions[own..].contains(name) {
                captions.push(name.clone());
            }
        }
    }
    let mut out = vec![captions];
    let mut counts = vec![0];
    for part in parts {
        let mut row = vec![part.def.name.clone(), String::new(), said_size(book, part)];
        if role.is_none() {
            row.push(part.def.about.role.map_or(NOTHING, |r| r.name()).into());
        }
        for name in &out[0][own..] {
            row.push(match part.def.about.props.get(name) {
                None => NOTHING.into(),
                Some(Said::Text(text)) => text.clone(),
                Some(Said::Number(n)) => {
                    let n = crate::json::to_string(n);
                    n.strip_suffix(".0").unwrap_or(&n).to_owned()
                }
                Some(Said::Yes(yes)) => if *yes { "yes" } else { "no" }.into(),
            });
        }
        match (1..out.len()).find(|&i| out[i] == row) {
            Some(i) => counts[i] += part.def.places.len(),
            None => {
                out.push(row);
                counts.push(part.def.places.len());
            }
        }
    }
    for i in 1..out.len() {
        out[i][1] = counts[i].to_string();
    }
    out
}

fn said_size(book: &Book, part: &Part) -> String {
    let Some(size) = size(book, part) else { return NOTHING.into() };
    let mut said = String::new();
    for (i, mm) in size.into_iter().enumerate() {
        if i > 0 {
            said.push_str(" × ");
        }
        said.push_str(&scale::tenth(mm));
    }
    said
}

/// A line a part is split by: a point of it, its direction, and its normal to the side that is kept.
struct Side {
    at: Point2,
    along: Vec2,
    kept: Vec2,
}

impl Side {
    /// How far along a line from `from` this one is met; no number where the two are parallel.
    fn meets(&self, from: Point2, along: Vec2) -> f64 {
        (self.at - from).dot(self.kept) / along.dot(self.kept)
    }
}

/// How long, how thick and how deep a part is as it is drawn: its outline along its longest straight side and across it,
/// then its depth. What a line splits off is left out. `None` where the drawing gives no such size: a part joined with others
/// or left with what they have in common, one that is turned about a line, or one whose outline is gone.
pub fn size(book: &Book, part: &Part) -> Option<[f64; 3]> {
    let def = &part.def;
    let How::Depth(depth) = def.how else { return None };
    if def.with.iter().any(|w| w.by != By::Cut) {
        return None;
    }
    let figure = book.sheet(&def.of).filter(|s| !s.head.meta.deleted)?;
    let drawn = |id: &ItemId| match figure.item(id).filter(|i| !i.meta.deleted).map(|i| &i.body) {
        Some(Body::Path(p)) => Some(p),
        _ => None,
    };
    let outline = &drawn(&def.outline)?.path;
    let mut sides = Vec::new();
    for half in &def.halves {
        let [at, to] = drawn(&half.line)?.straight()?;
        let along = Dir2::new(to - at)?.vec();
        sides.push(Side { at, along, kept: if half.left { along.perp() } else { -along.perp() } });
    }
    let mut long = Vec2::ZERO;
    for curve in outline.curves() {
        // As good as equal goes to the first, so a rectangle's size does not hang on rounding.
        if let Curve::Seg(s) = curve
            && s.length() > long.length() + RESOLUTION
        {
            long = s.b() - s.a();
        }
    }
    let u = Dir2::new(long).map_or(Vec2::new(1.0, 0.0), Dir2::vec);
    let ends = ends(outline, &sides, u);
    let across = |d: Vec2| {
        let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &ends {
            if sides.iter().all(|s| (*p - s.at).dot(s.kept) >= -RESOLUTION) {
                let x = p.to_vec().dot(d);
                (least, most) = (least.min(x), most.max(x));
            }
        }
        Some(most - least).filter(|w| *w > RESOLUTION)
    };
    let (a, b) = (across(u)?, across(u.perp())?);
    Some([a.max(b), a.min(b), depth])
}

/// Where an outline can be widest along `u` or across it once it is split: at a corner, where an arc turns back, where a
/// line meets it, or where two lines meet in it.
fn ends(outline: &Path, sides: &[Side], u: Vec2) -> Vec<Point2> {
    let mut ends = Vec::new();
    for curve in outline.curves() {
        if let Some((a, b)) = curve.ends() {
            ends.push(a);
            ends.push(b);
        }
        let (centre, r) = match curve {
            Curve::Seg(s) => {
                for side in sides {
                    let t = side.meets(s.a(), s.b() - s.a());
                    if (0.0..=1.0).contains(&t) {
                        ends.push(s.a() + (s.b() - s.a()) * t);
                    }
                }
                continue;
            }
            Curve::Arc(a) => (a.center(), a.radius()),
            Curve::Circle(c) => (c.center(), c.radius()),
            Curve::Free(f) => {
                ends.extend([u, u.perp()].iter().flat_map(|d| f.turns(*d)).map(|t| f.at(t)));
                for side in sides {
                    let line = Dir2::new(side.along).map(|dir| Line2 { origin: side.at, dir });
                    let hits = line.map(|line| line_hits(&line, curve, Tol::RESOLUTION));
                    ends.extend(hits.into_iter().flatten().map(|hit| match hit {
                        Hit::Cross { at, .. } | Hit::Touch { at, .. } => at,
                        Hit::Overlap { at, .. } => at[0],
                    }));
                }
                continue;
            }
        };
        let mut there = |p: Point2| {
            if curve.nearest(p).is_some_and(|(_, q)| q.distance(p) <= RESOLUTION) {
                ends.push(p);
            }
        };
        for d in [u, u.perp()] {
            there(centre + d * r);
            there(centre - d * r);
        }
        for side in sides {
            let off = (side.at - centre).dot(side.kept);
            if off.abs() <= r {
                let (foot, half) = (centre + side.kept * off, side.along * (r * r - off * off).sqrt());
                there(foot + half);
                there(foot - half);
            }
        }
    }
    for (i, a) in sides.iter().enumerate() {
        for b in &sides[..i] {
            let t = b.meets(a.at, a.along);
            if t.is_finite() && outline.holds(a.at + a.along * t) {
                ends.push(a.at + a.along * t);
            }
        }
    }
    ends
}

/// A word of a list: where it begins, how high it is lettered, and what it says.
struct Word(f64, f64, f64, String);

/// One list set out, in mm from its top left corner.
struct Table {
    words: Vec<Word>,
    /// Where each column ends, the last of them with the list.
    columns: Vec<f64>,
    high: f64,
}

fn table(book: &Book, role: Option<Role>) -> Table {
    let mut rows = rows(book, role);
    let captioned = !rows.is_empty();
    if !captioned {
        rows.push(vec!["None yet".into()]);
    }
    let wide = |text: &str, height: f64| Note::standing(text.to_owned(), Point2::ORIGIN, height).extent.x;
    // The heading is row 0; letters stand in the middle of their row.
    let base = |row: usize, height: f64| (row as f64 + 0.5) * ROW + height / 2.0;
    let head = heading(role);
    let mut words = vec![Word(INSET, base(0, HEADING), HEADING, head.into())];
    let (mut columns, mut left) = (Vec::new(), INSET);
    for column in 0..rows[0].len() {
        let mut right = left;
        for (i, row) in rows.iter().enumerate() {
            let height = if i == 0 && captioned { CAPTION } else { LETTERS };
            right = f64::max(right, left + wide(&row[column], height));
            words.push(Word(left, base(i + 1, height), height, row[column].clone()));
        }
        columns.push(right + INSET);
        left = right + 2.0 * INSET;
    }
    if let Some(last) = columns.last_mut() {
        *last = last.max(wide(head, HEADING) + 2.0 * INSET);
    }
    Table { words, columns, high: ROW * (1.0 + rows.len() as f64) }
}

/// The lists of `sheet` as items on it; none on a sheet that is no paper with a size. A list that would leave the paper is
/// moved in from its edges, and one that has no room on it is drawn smaller.
pub fn items(book: &Book, sheet: &Sheet) -> Vec<Item> {
    let head = &sheet.head;
    let Some(rect) = head.rect.filter(|_| head.anchor.paper_per_unit() == Some(1.0)) else { return Vec::new() };
    let inset = Vec2::new(MARGIN, MARGIN);
    let (min, max) = (rect.min + inset, rect.max - inset);
    let mut out = Vec::new();
    for (n, list) in head.lists.iter().enumerate() {
        let Table { words, columns, high } = table(book, list.role);
        let wide = columns.last().copied().unwrap_or(0.0);
        let k = ((max.x - min.x) / wide).min((max.y - min.y) / high).min(1.0);
        if k <= 0.0 {
            continue;
        }
        let left = list.at.x.min(max.x - k * wide).max(min.x);
        let top = list.at.y.max(min.y + k * high).min(max.y);
        let on = |x: f64, y: f64| Point2::new(left + k * x, top - k * y);
        let mut made = Made::new("parts", &[n as f64, left, top, k, wide, high]);
        made.line(Size::BOLD, k, [on(0.0, 0.0), on(wide, 0.0), on(wide, high), on(0.0, high), on(0.0, 0.0)]);
        for y in [ROW, 2.0 * ROW] {
            if y < high {
                made.line(Size::FINE, k, [on(0.0, y), on(wide, y)]);
            }
        }
        for x in &columns[..columns.len() - 1] {
            made.line(Size::FINE, k, [on(*x, ROW), on(*x, high)]);
        }
        for Word(x, y, height, text) in words {
            made.add(Size::FINE, Body::Note(Note::standing(text.clone(), on(x, y), height * k)), &text);
        }
        for mut item in made.out {
            item.meta.id = format!("{}/{n}", item.meta.id);
            out.push(item);
        }
    }
    out
}
