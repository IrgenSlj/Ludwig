//! What the things a person has chosen have in common, and what sets it (G6b, V235): a row for each property that any of them
//! has, "several" where they differ, and the call that gives it to those that have it. The page paints the rows and knows
//! none of them; a program makes the same calls.

mod grid;

use crate::card::{self, Card};
use crate::facts;
use crate::group;
use crate::inspect::Shape;
use crate::json::Short;
use crate::json::{self, Named, Out, ToJson};
use crate::layer::{self, LayerDef, ruled};
use crate::loft::{Loft, Top};
use crate::model::{Along, Body, Book, CAPITAL, Fill, How, Item, ItemId, Note, Part, PartId, PlaceId, SheetId, View};
use crate::pen::{Dash, Outline, Pen};
use crate::placed::{is_block, is_figure};
use crate::simple::{Simple, simple};
use ludwig_material::catalogue::Material;
use ludwig_math::tol::Tol;
use ludwig_plane::build;

const TOL: Tol = Tol::RESOLUTION;

/// What a call is made for: its fields before the one that is set.
enum To {
    /// One call for all of them.
    Items(Vec<String>),
    /// A call for each.
    Item(String),
    Part(String, Option<PlaceId>),
    /// A grid of the building, by its name where there are several.
    Grid(Option<String>),
}

pub struct Row {
    of: card::Row,
    /// They differ: `said` is empty then.
    several: bool,
    /// What is typed here goes into the call as a number.
    number: bool,
    /// How long the lines and gaps of a broken line are, in line widths, where all of them have the same.
    lengths: Option<[f64; 2]>,
    /// The command that sets it; without one the row is only read.
    run: Option<&'static str>,
    to: Vec<To>,
}

/// What is chosen, told as one thing.
pub struct Chosen {
    /// `1 line`, `10 things`.
    title: String,
    /// Whether one of the solids stands in more than one place, so that what is said may be of all or of the chosen alone.
    places: bool,
    rows: Vec<Row>,
    /// The solids, for a property none of them has yet.
    solids: Vec<To>,
    /// What stays as it is, and why.
    stays: Option<String>,
    kinds: Vec<Kind>,
    /// The kind that alone is told and changed.
    only: Option<&'static str>,
    /// The drawing that the lines lie on, where that is not the one in hand.
    on: Option<SheetId>,
}

/// Things of one kind among those that are chosen.
struct Kind {
    name: &'static str,
    count: usize,
}

impl Kind {
    fn called(&self) -> String {
        if self.count == 1 { self.name.into() } else { many(self.name) }
    }
}

/// What some of them say: nothing, one thing or several.
enum Shared {
    None,
    One(String),
    Several,
}

fn shared(all: &mut dyn Iterator<Item = String>) -> Shared {
    let Some(one) = all.next() else { return Shared::None };
    for next in all {
        if next != one {
            return Shared::Several;
        }
    }
    Shared::One(one)
}

/// What a person calls a thing.
pub fn kind(item: &Item) -> &'static str {
    match &item.body {
        Body::Stroke(_) => "stroke",
        Body::Line(_) => "line",
        Body::Construction(_) => "construction line",
        Body::Path(p) if p.straight().is_some() => "line",
        Body::Path(p) if p.path.circle().is_some() => "circle",
        Body::Path(p) if p.path.closed() => "closed shape",
        Body::Path(_) => "open shape",
        Body::Hatch(_) => "hatch",
        Body::Note(Note { lettered: true, .. }) => "text",
        Body::Note(_) => "note",
        Body::Dimension(_) => "dimension",
        Body::Image(_) => "picture",
        Body::View(View { copy: true, .. }) => "block copy",
        Body::View(_) => "view",
    }
}

/// Several things of a kind.
pub(crate) fn many(kind: &str) -> String {
    match kind {
        "hatch" => "hatches".into(),
        "block copy" => "block copies".into(),
        "furniture" => kind.into(),
        _ => format!("{kind}s"),
    }
}

/// Whether it is drawn in a colour that can be another.
pub(crate) fn inked(item: &Item) -> bool {
    !matches!(item.body, Body::View(_) | Body::Image(_))
}

/// What a person calls a solid: by what it is in the building, where that is said.
pub fn solid_kind(book: &Book, part: &PartId, place: Option<PlaceId>) -> Option<&'static str> {
    let part = book.part(part).filter(|p| !p.meta.deleted)?;
    let at = place.and_then(|p| part.def.places.find(p));
    Some(facts::role(part, at).map_or("solid", |r| r.name()))
}

fn kinds(names: impl Iterator<Item = &'static str>) -> Vec<Kind> {
    let mut kinds: Vec<Kind> = Vec::new();
    for name in names {
        match kinds.iter_mut().find(|k| k.name == name) {
            Some(kind) => kind.count += 1,
            None => kinds.push(Kind { name, count: 1 }),
        }
    }
    kinds
}

/// `1 line` or `3 lines`; of several kinds `10 things`, and `3 of 10` where one of them is told alone.
fn title(kinds: &[Kind], only: Option<&str>) -> String {
    let all: usize = kinds.iter().map(|k| k.count).sum();
    match (kinds.iter().find(|k| Some(k.name) == only), kinds) {
        (Some(one), _) => format!("{} of {all}", one.count),
        (None, [one]) => format!("{} {}", one.count, one.called()),
        _ => format!("{all} things"),
    }
}

fn row(field: &'static str, label: &str, said: Shared, choices: Vec<(String, String)>) -> Option<Row> {
    let (said, several) = match said {
        Shared::None => return None,
        Shared::One(said) => (said, false),
        Shared::Several => (String::new(), true),
    };
    let of = card::Row { field, label: label.into(), said, usual: String::new(), choices };
    Some(Row { of, several, number: false, lengths: None, run: None, to: Vec::new() })
}

impl Row {
    fn set_by(self, run: &'static str, to: Vec<To>) -> Self {
        Self { run: Some(run), to, ..self }
    }

    fn number(self) -> Self {
        Self { number: true, ..self }
    }

    /// With the lengths of the one dash all of them have.
    fn broken(self, dash: Option<Dash>) -> Self {
        Self { lengths: dash.map(Dash::lengths).filter(|&[_, gap]| gap > 0.0), ..self }
    }
}

/// How high the capitals of a text are, in the sheet's units.
fn height(item: &Item) -> Option<f64> {
    match &item.body {
        Body::Note(note) if note.lettered => Some(note.em * CAPITAL * item.place.scale()),
        _ => None,
    }
}

/// The name of what fills it, and how it is read.
pub(crate) fn filled(item: &Item) -> Option<(String, String)> {
    let Body::Hatch(hatch) = &item.body else { return None };
    let twice = |name: &str| (name.to_owned(), name.to_owned());
    Some(match &hatch.fill {
        Fill::Section(s) => (s.material.clone(), String::new()),
        Fill::Pattern(p) => (p.name().into(), format!("Pattern {}", p.name())),
        Fill::Paper(_) => twice("Paper"),
        Fill::Screen(_) => twice("Screen print"),
        Fill::Tape(_) => twice(if hatch.holes.is_empty() { "Paper tape" } else { "Stencil" }),
    })
}

fn id(item: &Item) -> String {
    item.meta.id.clone()
}

fn dashes() -> Vec<(String, String)> {
    Dash::ALL.iter().map(|d| (d.name().to_owned(), card::capital(&d.name().replace('_', " ")))).collect()
}

/// The thicknesses on offer, and the `one` there is where that is another.
fn weights(one: Option<u32>) -> Vec<(String, String)> {
    let mut all = LayerDef::OFFERED.to_vec();
    if let Some(one) = one
        && let Err(at) = all.binary_search(&one)
    {
        all.insert(at, one);
    }
    all.iter().map(|w| (w.to_string(), layer::mm(*w))).collect()
}

/// The rows of the items of one sheet.
fn items(book: &Book, in_mm: bool, all: &[&Item]) -> Vec<Row> {
    let named = |which: &dyn Fn(&Item) -> bool| all.iter().filter(|i| which(i)).map(|i| id(i)).collect::<Vec<_>>();
    let lines = || all.iter().filter(|i| ruled(&i.body));
    let laid = |i: &Item| !matches!(i.body, Body::View(View { copy: false, .. }));
    let mut rows = Vec::new();

    let layer = |i: &Item| book.layer_of(i).map_or(String::new(), |l| l.def.name.clone());
    let mut layers = vec![(String::new(), "No layer".to_owned())];
    layers.extend(book.live_layers().map(|l| (l.def.name.clone(), l.def.name.clone())));
    let on = shared(&mut all.iter().filter(|i| laid(i)).map(|i| layer(i)));
    rows.extend(row("layer", "Layer", on, layers).map(|r| r.set_by("layer", vec![To::Items(named(&laid))])));

    let colour = |i: &Item| match book.pen(i) {
        Pen { outline: Outline::Alone(_), .. } => "none".to_owned(),
        pen => pen.colour.map_or_else(|| "medium".to_owned(), |c| c.to_string()),
    };
    let tone = shared(&mut all.iter().filter(|i| inked(i)).map(|i| colour(i)));
    rows.extend(row("colour", "Colour", tone, Vec::new()).map(|r| r.set_by("restyle", vec![To::Items(named(&inked))])));

    let line = || vec![To::Items(named(&|i| ruled(&i.body)))];
    // One made by hand is what it says: its name alone would give no line type back.
    let called = |d: Dash| if let Dash::Made(_) = d { d.said() } else { d.name().to_owned() };
    let dash = shared(&mut lines().map(|i| called(book.pen(i).dash)));
    let same = lines().next().map(|i| book.pen(i).dash).filter(|&d| lines().all(|i| book.pen(i).dash == d));
    let by_hand = same.filter(|d| matches!(d, Dash::Made(_))).map(|d| (d.said(), "Made by hand".to_owned()));
    let choices = dashes().into_iter().chain(by_hand).collect();
    rows.extend(row("dash", "Line", dash, choices).map(|r| r.broken(same).set_by("restyle", line())));

    let thick = shared(&mut lines().map(|i| layer::weight(book.pen(i)).to_string()));
    let one = lines().next().filter(|_| matches!(thick, Shared::One(_))).map(|i| layer::weight(book.pen(i)));
    let weights = weights(one);
    rows.extend(row("weight", "Thickness", thick, weights).map(|r| r.set_by("restyle", line())));

    let fills: Vec<_> = all.iter().filter_map(|i| filled(i)).collect();
    let fill = shared(&mut fills.iter().map(|f| f.0.clone()));
    let own = fills.first().filter(|(_, read)| !read.is_empty() && matches!(fill, Shared::One(_))).cloned();
    let materials = Material::ALL.iter().map(|m| (m.name().to_owned(), m.description().to_owned()));
    let hatches = || named(&|i| matches!(i.body, Body::Hatch(_))).into_iter().map(To::Item).collect();
    let fill = row("material", "Fill", fill, own.into_iter().chain(materials).collect());
    rows.extend(fill.map(|r| r.set_by("hatch", hatches())));

    let short = |n: f64| json::to_string(&Short(n));
    let high = shared(&mut all.iter().filter_map(|i| height(i)).map(short));
    let texts = || named(&|i| height(i).is_some()).into_iter().map(To::Item).collect();
    rows.extend(row("height", "Text size", high, Vec::new()).map(|r| r.number().set_by("text", texts())));

    // A rectangle has its two sides, and a circle its radius; of one that lies turned or larger in a copy, neither.
    let paths = all.iter().filter_map(|i| match &i.body {
        Body::Path(path) if i.place.is_identity() => Some((*i, &path.path)),
        _ => None,
    });
    let rectangles: Vec<_> = paths.clone().filter_map(|(i, path)| Some((i, build::sides(path, TOL)?))).collect();
    let circles: Vec<_> = paths.filter_map(|(i, path)| Some((i, [path.circle()?.radius(); 2]))).collect();
    let mut size = |field, label, run, of: &[(&Item, [f64; 2])], side: usize| {
        let said = shared(&mut of.iter().map(|(_, sizes)| short(sizes[side])));
        let to = of.iter().map(|(i, _)| To::Item(id(i))).collect();
        rows.extend(row(field, label, said, Vec::new()).map(|r| r.number().set_by(run, to)));
    };
    size("wide", "Width", "rectangle", &rectangles, 0);
    size("long", "Height", "rectangle", &rectangles, 1);
    size("radius", "Radius", "circle", &circles, 0);

    // Read only: how long the lines are together, where the sheet is in mm.
    if in_mm && lines().next().is_some() {
        let long: f64 =
            lines().filter_map(|i| Shape { body: &i.body, place: &i.place }.measure().ok()).map(|m| m.length).sum();
        let label = if lines().nth(1).is_some() { "Length, all" } else { "Length" };
        rows.extend(row("length", label, Shared::One(format!("{} mm", short(long))), Vec::new()));
    }
    rows
}

/// How far these solids go from their drawings, and how far those that are turned go round and rise; of simple shapes of one
/// kind their own sizes in place of that. It is of the whole solid, wherever it stands.
fn sizes(book: &Book, parts: &[&Part]) -> Vec<Row> {
    let size = |field, label, run, of: &dyn Fn(usize) -> Option<f64>| {
        let have = || parts.iter().enumerate().filter_map(|(i, p)| of(i).map(|n| (p, json::to_string(&Short(n)))));
        let to = have().map(|(p, _)| To::Part(p.meta.id.clone(), None)).collect();
        row(field, label, shared(&mut have().map(|(_, n)| n)), Vec::new()).map(|r| r.number().set_by(run, to))
    };
    let kinds: Vec<Simple> = parts.iter().map_while(|p| simple(book, p)).collect();
    let alike = kinds.len() == parts.len() && kinds.iter().all(|k| k.command() == kinds[0].command());
    let of_shape = kinds.first().filter(|_| alike).into_iter().flat_map(|kind| {
        let fields = kind.sizes().into_iter().enumerate();
        fields.filter_map(|(n, (field, label, _))| {
            size(field, label, kind.command(), &|i| kinds[i].sizes().get(n).map(|(.., value)| *value))
        })
    });
    let own: Vec<Row> = of_shape.collect();
    if alike && matches!(kinds.first(), Some(Simple::Turned(_) | Simple::Helix(_))) {
        return own;
    }
    let size = |field, label, run, of: fn(&How) -> Option<f64>| size(field, label, run, &|i| of(&parts[i].def.how));
    let depth = size("depth", "Depth, mm", "extrude", |how| if let How::Depth(n) = how { Some(*n) } else { None });
    let round =
        size("degrees", "Turned, °", "revolve", |how| if let How::Turn(t) = how { Some(t.degrees) } else { None });
    let rise = size("rise", "Rise, mm", "revolve", |how| if let How::Turn(t) = how { Some(t.rise) } else { None });
    let climb = size("climb", "Climb, mm", "sweep", |how| {
        if let How::Along(Along { climb, .. }) = how { Some(*climb) } else { None }
    });
    let height = size("height", "Height, mm", "loft", |how| if let How::Loft(l) = how { Some(l.height) } else { None });
    let lean = size("lean", "Leaning, °", "loft", |how| match how {
        How::Loft(Loft { top: Top::Lean(by), .. }) => Some(*by),
        _ => None,
    });
    let slope = size("slope", "Slope, °", "roof", |how| if let How::Roof(r) = how { Some(r.slope) } else { None });
    own.into_iter().chain([depth, round, rise, climb, height, lean, slope].into_iter().flatten()).collect()
}

/// The rows of all these cards as one.
fn merged(cards: Vec<(To, Card)>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let count = cards.len();
    let mut met: Vec<usize> = Vec::new();
    for (to, card) in cards {
        for of in card.rows {
            let same = |r: &Row| r.of.field == of.field && r.of.label == of.label;
            let to = to.again();
            let Some(at) = rows.iter().position(same) else {
                rows.push(Row {
                    of,
                    several: false,
                    number: false,
                    lengths: None,
                    run: Some("describe"),
                    to: vec![to],
                });
                met.push(1);
                continue;
            };
            let one = &mut rows[at];
            met[at] += 1;
            one.to.push(to);
            if one.of.said != of.said {
                one.several = true;
                one.of.said.clear();
            }
            if one.of.usual != of.usual {
                one.of.usual.clear();
                // Of `By its foot: Ground` only what is true of all.
                if let Some((_, none)) = one.of.choices.first_mut() {
                    none.truncate(none.find(':').unwrap_or(none.len()));
                }
            }
        }
    }
    // A property that only some have differs too.
    for (one, _) in rows.iter_mut().zip(met).filter(|(_, n)| *n < count) {
        one.several = true;
        one.of.said.clear();
    }
    rows
}

impl To {
    fn again(&self) -> Self {
        match self {
            Self::Items(ids) => Self::Items(ids.clone()),
            Self::Item(id) => Self::Item(id.clone()),
            Self::Part(id, place) => Self::Part(id.clone(), *place),
            Self::Grid(of) => Self::Grid(of.clone()),
        }
    }
}

impl Chosen {
    /// What `ids` on `sheet` and `solids` have in common, a solid by its part and the place it was picked at; `None` where none
    /// of them is there. `alone`: what is said of a solid is of the place alone.
    pub fn of(
        book: &Book,
        sheet: &SheetId,
        ids: &[ItemId],
        solids: &[(PartId, Option<PlaceId>)],
        alone: bool,
    ) -> Option<Self> {
        Self::of_kind(book, sheet, ids, solids, alone, None)
    }

    /// The same of those of one kind alone, `only`, where there are other kinds beside it.
    pub fn of_kind(
        book: &Book,
        sheet: &SheetId,
        ids: &[ItemId],
        solids: &[(PartId, Option<PlaceId>)],
        alone: bool,
        only: Option<&str>,
    ) -> Option<Self> {
        let on = book.sheet(sheet);
        let live = ids.iter().filter_map(|id| on?.item(id)).filter(|i| !i.meta.deleted).map(|i| kind(i));
        let kinds = kinds(live.chain(solids.iter().filter_map(|(part, place)| solid_kind(book, part, *place))));
        let only = kinds.iter().find(|k| kinds.len() > 1 && Some(k.name) == only).map(|k| k.name);
        let shown = |kind: Option<&str>| only.is_none() || kind == only;
        let ids: Vec<ItemId> =
            ids.iter().filter(|id| shown(on.and_then(|s| s.item(id)).map(|i| kind(i)))).cloned().collect();
        let solids = solids.iter().filter(|(part, place)| shown(solid_kind(book, part, *place)));
        let mut free = ids.clone();
        let stays = on.and_then(|s| group::free(book, s, &mut free));
        if free.is_empty() {
            free = ids.clone(); // the rows still tell; the book refuses a change, and says why
        }
        let there = |ids: &[ItemId]| -> Vec<&Item> {
            let live = ids.iter().filter_map(|id| on?.item(id));
            live.filter(|i| !i.meta.deleted).collect()
        };
        let (all, free) = (there(&ids), there(&free));

        let mut parts: Vec<(&PartId, Option<PlaceId>)> = Vec::new();
        for (part, place) in solids {
            let one = (part, place.filter(|_| alone));
            if !parts.contains(&one) {
                parts.push(one);
            }
        }
        let mut names = Vec::new();
        let mut whole = Vec::new();
        let mut cards = Vec::new();
        let mut places = false;
        for (part, place) in parts {
            let Some(card) = Card::of(book, part, place) else { continue };
            names.push(card.part.def.name.clone());
            places |= card.part.def.places.len() > 1;
            whole.extend(place.is_none().then_some(card.part));
            cards.push((To::Part(part.0.clone(), place), card));
        }
        if all.is_empty() && cards.is_empty() {
            return None;
        }

        let title = title(&kinds, only);
        let in_mm = on.is_some_and(|s| is_figure(s) || is_block(s) || s.head.anchor.paper_per_unit().is_some());
        let solids = cards.iter().map(|(to, _)| to.again()).collect();
        let mut rows = items(book, in_mm, &free);
        if let ([name], [(to, _)], false) = (&names[..], &cards[..], alone) {
            let name = row("name", "Name", Shared::One(name.clone()), Vec::new());
            rows.extend(name.map(|r| r.set_by("describe", vec![to.again()])));
        }
        rows.extend(sizes(book, &whole));
        rows.extend(merged(cards));
        Some(Self { title, places, rows, solids, stays, kinds, only, on: None })
    }

    /// The same of lines on a drawing that is not in hand: what changes them goes there.
    pub fn lies_on(self, sheet: SheetId) -> Self {
        Self { on: Some(sheet), ..self }
    }
}

impl ToJson for To {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Self::Items(ids) => o.field("items", ids),
            Self::Item(id) => o.field("item", id),
            Self::Part(id, place) => o.field("part", id).field_if(place.is_some(), "place", &place.map(|p| p.0)),
            Self::Grid(of) => o.field_if(of.is_some(), "grid", of),
        };
    }
}

impl ToJson for Row {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.of.fields(&mut o);
        o.field_if(self.number, "number", &true).field_if(self.lengths.is_some(), "lengths", &self.lengths);
        o.field_if(self.several, "several", &true).field_if(self.run.is_some(), "run", &self.run).field_if(
            self.run.is_some(),
            "to",
            &self.to,
        );
    }
}

impl ToJson for Kind {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("called", &card::capital(&self.called())).field("count", &self.count);
    }
}

impl ToJson for Chosen {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("title", &self.title)
            .field_if(self.places, "places", &true)
            .field("rows", &self.rows)
            .field_if(!self.solids.is_empty(), "solids", &self.solids)
            .field_if(self.stays.is_some(), "stays", &self.stays)
            .field_if(self.kinds.len() > 1, "kinds", &self.kinds)
            .field_if(self.only.is_some(), "only", &self.only)
            .field_if(self.on.is_some(), "on", &self.on.as_ref().map(|on| &on.0));
    }
}
