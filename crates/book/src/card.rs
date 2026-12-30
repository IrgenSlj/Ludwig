//! What a person reads and sets beside a part that is picked (K2e, G2): a row for each fact, with what is said here, what
//! holds where nothing is, and what there is to choose from. The page paints the rows and knows none of them.

use crate::about::{About, Role, Said};
use crate::facts::Fact;
use crate::grid::Binds;
use crate::json::{Named, Obj, Out, ToJson};
use crate::model::{Book, Part, PartId, PartPlace, PlaceId};
use crate::pen::Colour;
use ludwig_material::catalogue::Material;
use ludwig_material::look::LIBRARY;

pub struct Row {
    /// The field of the row `describe` that says it; a property is one of `about`, by its label.
    pub field: &'static str,
    pub label: String,
    /// Said here itself: of the part, or of the one place. A choice by its value.
    pub said: String,
    /// What holds when nothing is said here, as it is read; empty for nothing.
    pub usual: String,
    /// Each as its value and how it is read; the first is none made. Without any, the row is typed.
    pub choices: Vec<(String, String)>,
}

pub struct Card<'a> {
    pub(crate) part: &'a Part,
    place: Option<PlaceId>,
    pub(crate) rows: Vec<Row>,
}

/// The words with `by` between them. The library's own `join` is compiled once more for each kind of text, at 1 KB of every page.
pub fn joined(words: &[impl AsRef<str>], by: &str) -> String {
    let mut out = String::new();
    for (i, word) in words.iter().enumerate() {
        out.push_str(if i == 0 { "" } else { by });
        out.push_str(word.as_ref());
    }
    out
}

/// A name in small letters as a heading.
pub(crate) fn capital(name: &str) -> String {
    let mut all = name.chars();
    all.next().map_or(String::new(), |first| std::iter::once(first.to_ascii_uppercase()).chain(all).collect())
}

fn read(said: Option<Said>) -> String {
    said.map_or(String::new(), |s| s.shown())
}

impl<'a> Card<'a> {
    /// The card of a live part, or of one of its places; `None` where there is no such one.
    pub fn of(book: &'a Book, id: &PartId, place: Option<PlaceId>) -> Option<Self> {
        let part = book.part(id).filter(|p| !p.meta.deleted)?;
        let one = match place {
            Some(place) => Some(part.def.places.find(place)?),
            None => None,
        };
        Some(Self { part, place, rows: rows(book, part, one) })
    }
}

/// What a part can be made of: the project's materials, those of the library it has none of yet, and the kinds.
fn materials(book: &Book) -> Vec<(String, String)> {
    let twice = |name: &str| (name.to_owned(), name.to_owned());
    let new = LIBRARY.iter().filter(|k| book.matter_named(k.name, None).is_none()).map(|k| twice(k.name));
    let kinds = Material::ALL.iter().map(|m| (m.name().to_owned(), m.description().to_owned()));
    book.live_materials().map(|m| twice(&m.def.name)).chain(new).chain(kinds).collect()
}

fn rows(book: &Book, part: &Part, one: Option<&PartPlace>) -> Vec<Row> {
    let all = &part.def.about;
    let own: &About = one.map_or(all, |p| &p.about);
    // What holds without the words that are said here.
    let mut bare = part.clone();
    let mut alone = one.cloned();
    match &mut alone {
        Some(place) => place.about = place.about.bare(),
        None => bare.def.about = all.bare(),
    }
    let else_ = |fact: Fact| read(fact.of(book, &bare, alone.as_ref()));

    let chosen = |field, label: &str, said: Option<&str>, usual: String, none: &str, all: Vec<(String, String)>| {
        let none = match (one.is_some() && matches!(field, "role" | "material"), usual.as_str()) {
            (_, "") => none.to_owned(),
            (true, usual) => format!("As its part: {usual}"),
            (false, usual) => format!("{none}: {usual}"),
        };
        let choices = std::iter::once((String::new(), none)).chain(all).collect();
        Row { field, label: label.into(), said: said.unwrap_or("").into(), usual, choices }
    };
    let typed = |field, label: &str, said: String, usual: String| Row {
        field,
        label: label.into(),
        said,
        usual,
        choices: Vec::new(),
    };
    let of_part = |usual: Option<String>| one.and(usual).unwrap_or_default();
    let twice = |name: &str| (name.to_owned(), name.to_owned());

    let role = |r: Role| capital(r.name());
    let layer = own.layer.as_ref().and_then(|id| book.layer(id)).filter(|l| !l.meta.deleted);
    let level = own.level.as_ref().and_then(|id| book.level(id)).filter(|l| !l.meta.deleted);
    let mut rows = vec![
        typed("number", "Number", own.number.clone().unwrap_or_default(), of_part(all.number.clone())),
        chosen(
            "role",
            "Is a",
            own.role.map(|r| r.name()),
            of_part(all.role.map(role)),
            "Not said",
            Role::ALL.iter().map(|r| (r.name().to_owned(), role(*r))).collect(),
        ),
        chosen(
            "material",
            "Material",
            own.material.as_ref().and_then(|m| m.name(book)),
            of_part(all.material.as_ref().and_then(|m| m.called(book)).map(str::to_owned)),
            "Not said",
            materials(book),
        ),
        chosen(
            "layer",
            "Layer",
            layer.map(|l| &*l.def.name),
            else_(Fact::Layer),
            if one.is_some() && all.layer.is_some() { "As its part" } else { "As drawn" },
            book.live_layers().map(|l| twice(&l.def.name)).collect(),
        ),
        chosen(
            "on_level",
            "Level",
            level.map(|l| &*l.def.name),
            else_(Fact::Level),
            if one.is_some() && all.level.is_some() { "As its part" } else { "By its foot" },
            book.live_levels().map(|l| twice(&l.def.name)).collect(),
        ),
    ];
    let hex = |c: Colour| c.to_string();
    rows.push(typed("colour", "Colour", own.colour.map_or("medium".into(), hex), of_part(all.colour.map(hex))));
    if let Some(place) = one.or(part.def.places.first())
        && (book.live_grid().is_some() || book.live_levels().next().is_some())
    {
        rows.push(along(book, part, place, one.is_some()));
    }
    let mut names: Vec<&String> = all.props.0.iter().map(|(name, _)| name).collect();
    for (name, _) in &own.props.0 {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for name in names {
        let usual = of_part(all.props.get(name).map(Said::shown));
        rows.push(typed("about", name, read(own.props.get(name).cloned()), usual));
    }
    rows
}

/// Whether it goes along with the line of the grid and the level it stands on (V236), here at `one` place or as the part.
fn along(book: &Book, part: &Part, place: &PartPlace, one: bool) -> Row {
    let own = if one { &place.about } else { &part.def.about }.loose;
    let as_part = one && part.def.about.loose == Some(true);
    let none = match book.live_grid().map_or(Binds::default(), |g| g.def.binds) {
        _ if as_part => "As its part: stays",
        Binds::None => "No: the grid takes nothing along",
        Binds::Roles if part.role(place).is_none() => "No: it is not said what it is",
        _ => WITH,
    };
    let mut choices = vec![(String::new(), none.to_owned()), ("true".into(), "No: let loose".into())];
    choices.extend(as_part.then(|| ("false".to_owned(), WITH.to_owned())));
    let said = own.map_or(String::new(), |loose| loose.to_string());
    Row { field: "loose", label: "Goes along".into(), said, usual: String::new(), choices }
}

const WITH: &str = "With its line and floor";

impl Row {
    pub(crate) fn fields(&self, out: &mut Obj) {
        struct Choice<'a>(&'a (String, String));
        impl ToJson for Choice<'_> {
            fn write(&self, out: &mut Out) {
                [&self.0.0, &self.0.1].write(out);
            }
        }
        out.field("field", &self.field)
            .field("label", &self.label)
            .field("said", &self.said)
            .field("usual", &self.usual)
            .field_if(!self.choices.is_empty(), "choices", &self.choices.iter().map(Choice).collect::<Vec<_>>());
    }
}

impl ToJson for Row {
    fn write(&self, out: &mut Out) {
        self.fields(&mut out.obj());
    }
}

impl ToJson for Card<'_> {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.part.meta.id)
            .field("name", &self.part.def.name)
            .field("place", &self.place.map(|p| p.0))
            .field("places", &self.part.def.places.iter().map(|p| p.id.0).collect::<Vec<_>>())
            .field("rows", &self.rows);
    }
}
