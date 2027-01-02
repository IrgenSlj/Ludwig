//! A list of parts on a page (K2g): the parts of one role, or all of them, with their size, how many stand in the model and
//! their properties. A sheet keeps only which parts and where; the rows are the parts' own, so none can be out of date.

use crate::about::{Role, Said};
use crate::beside::{MARGIN, Made};
pub use crate::extent::size;
use crate::facts::{self, Fact, Question};
use crate::json::{Error, Fields, FromJson, Named, Out, ToJson, Value};
use crate::model::{Body, Book, Item, Note, Part, PartId, PartPlace, Sheet};
use crate::pen::Size;
use crate::places::PlaceId;
use crate::{Point2, Vec2, scale};
use ludwig_material::catalogue::Material;

/// The parts a sheet of paper lists, and where the list's top left corner was put.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    /// Which parts, at which of their places. One that asks nothing lists them all.
    pub of: Question,
    pub at: Point2,
}

/// A list of one role writes the role alone, as it did before there were other questions.
impl ToJson for List {
    fn write(&self, out: &mut Out) {
        let (role, plain) = (self.of.role(), self.of.plain());
        out.obj()
            .field_if(plain && role.is_some(), "role", &role)
            .field_if(!plain, "of", &self.of)
            .field("at", &self.at);
    }
}

impl FromJson for List {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let of = f.opt("of")?.map_or_else(|| Ok(f.opt::<Role>("role")?.into()), Ok)?;
        Ok(Self { of, at: f.req("at")? })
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

/// What a list is called: its kind of part, and what else was asked.
pub fn heading(book: &Book, of: &Question) -> String {
    let (kind, wants) = (kind(of), of.read(book));
    if wants.is_empty() { kind.into() } else { format!("{kind}: {wants}") }
}

/// The kind of part it lists.
pub fn kind(of: &Question) -> &'static str {
    match of.role() {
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
        Some(Role::Ground) => "Ground",
        Some(Role::Water) => "Water",
        Some(Role::Plate) => "Plates",
        Some(Role::Fastener) => "Fasteners",
        Some(Role::Shading) => "Sun shading",
        Some(Role::Plant) => "Plants",
        Some(Role::Sanitary) => "Sanitary",
        Some(Role::Machine) => "Machines",
    }
}

/// What a page can list: all parts, then those of each role, each material and each level; nothing without a part.
pub fn kinds(book: &Book) -> Vec<Question> {
    let live = || book.parts.iter().filter(|p| !p.meta.deleted);
    let any = |of: &Question| live().any(|part| part.def.places.iter().any(|place| of.holds(book, part, Some(place))));
    let roles = Role::ALL.iter().map(|role| Some(*role));
    let says = |fact: Fact, name: &str| Question(vec![(fact, Some(Said::Text(name.to_owned())))]);
    let materials = Material::ALL.into_iter().map(|m| says(Fact::Material, m.name()));
    let materials = materials.chain(book.live_materials().map(|m| says(Fact::Material, &m.meta.id)));
    let levels = book.levels.iter().filter(|l| !l.meta.deleted).map(|l| says(Fact::Level, &l.meta.id));
    std::iter::once(None).chain(roles).map(Question::from).chain(materials).chain(levels).filter(any).collect()
}

/// A row of a list: what its cells say, and each place of a part that it counts. The captions count none.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: Vec<String>,
    pub of: Vec<(PartId, PlaceId)>,
}

impl ToJson for Row {
    fn write(&self, out: &mut Out) {
        let of: Vec<Counted<'_>> = self.of.iter().map(|(part, place)| Counted(part, *place)).collect();
        out.obj().field("cells", &self.cells).field_if(!of.is_empty(), "of", &of);
    }
}

struct Counted<'a>(&'a PartId, PlaceId);

impl ToJson for Counted<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.0.0).field("place", &self.1);
    }
}

/// What the rows of a list say ([`grouped`]).
pub fn rows(book: &Book, of: &Question) -> Vec<Vec<String>> {
    grouped(book, of).into_iter().map(|row| row.cells).collect()
}

/// The captions, then a row for each kind of part: places that say the same in every cell are one row, counted together. In
/// the project's order; empty where the book has no such part.
pub fn grouped(book: &Book, of: &Question) -> Vec<Row> {
    let listed = book.asked(of);
    let listed: Vec<(&Part, &PartPlace)> = listed
        .iter()
        .filter_map(|(id, places)| Some((book.part(id)?, places)))
        .flat_map(|(part, places)| places.iter().filter_map(move |place| Some((part, part.def.places.find(*place)?))))
        .collect();
    if listed.is_empty() {
        return Vec::new();
    }
    let say = |fact: &Fact, part, place| fact.of(book, part, Some(place)).map(|s| fact.read(book, &s));
    // What the question fixes is in the heading; what nobody says of any has no column.
    let fixed = |fact: &Fact| of.0.iter().any(|(f, wanted)| f == fact && wanted.is_some());
    let shown = |fact: &Fact| !fixed(fact) && listed.iter().any(|(part, place)| say(fact, part, place).is_some());
    let mut columns = vec![("Name".to_owned(), Cell::Says(Fact::Name)), ("Count".into(), Cell::Count)];
    columns.push(("Size in mm".into(), Cell::Size));
    if shown(&Fact::Number) {
        columns.insert(0, ("Number".into(), Cell::Says(Fact::Number)));
    }
    if of.role().is_none() {
        columns.push(("Kind".into(), Cell::Says(Fact::Role)));
    }
    for (caption, fact) in [("Material", Fact::Material), ("Level", Fact::Level)] {
        if shown(&fact) {
            columns.push((caption.into(), Cell::Says(fact)));
        }
    }
    for (part, place) in &listed {
        for name in facts::props(part, place) {
            let cell = Cell::Says(Fact::Prop(name.clone()));
            if !columns.iter().any(|(_, c)| *c == cell) && !fixed(&Fact::Prop(name.clone())) {
                columns.push((name.clone(), cell));
            }
        }
    }
    let captions = columns.iter().map(|(caption, _)| caption.clone()).collect();
    let mut out = vec![Row { cells: captions, of: vec![] }];
    let mut sized: Option<(&Part, String)> = None;
    for (part, place) in &listed {
        // The places of one part follow one another, and all have its size.
        if sized.as_ref().is_none_or(|(was, _)| !std::ptr::eq(*was, *part)) {
            sized = Some((part, said_size(book, part)));
        }
        let cell = |(_, cell): &(String, Cell)| match cell {
            Cell::Count => String::new(),
            Cell::Size => sized.as_ref().map_or(String::new(), |(_, size)| size.clone()),
            Cell::Says(fact) => say(fact, part, place).unwrap_or(NOTHING.into()),
        };
        let cells: Vec<String> = columns.iter().map(cell).collect();
        let counted = (part.id(), place.id);
        match out[1..].iter_mut().find(|row| row.cells == cells) {
            Some(row) => row.of.push(counted),
            None => out.push(Row { cells, of: vec![counted] }),
        }
    }
    let count = columns.iter().position(|(_, c)| *c == Cell::Count).unwrap_or(0);
    for row in &mut out[1..] {
        row.cells[count] = row.of.len().to_string();
    }
    out
}

/// What a column of a list tells of a place.
#[derive(PartialEq)]
enum Cell {
    Count,
    Size,
    Says(Fact),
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

/// A word of a list: where it begins, how high it is lettered, and what it says.
struct Word(f64, f64, f64, String);

/// One list set out, in mm from its top left corner.
struct Table {
    words: Vec<Word>,
    /// Where each column ends, the last of them with the list.
    columns: Vec<f64>,
    high: f64,
}

fn table(book: &Book, of: &Question) -> Table {
    let mut rows = rows(book, of);
    let captioned = !rows.is_empty();
    if !captioned {
        rows.push(vec!["None yet".into()]);
    }
    let wide = |text: &str, height: f64| Note::standing(text.to_owned(), Point2::ORIGIN, height).extent.x;
    // The heading is row 0; letters stand in the middle of their row.
    let base = |row: usize, height: f64| (row as f64 + 0.5) * ROW + height / 2.0;
    let head = heading(book, of);
    let mut words = vec![Word(INSET, base(0, HEADING), HEADING, head.clone())];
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
        *last = last.max(wide(&head, HEADING) + 2.0 * INSET);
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
        let Table { words, columns, high } = table(book, &list.of);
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
