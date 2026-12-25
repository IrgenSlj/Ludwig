//! Things chosen by what they are (G7b, V234): each step keeps those that say one thing, as "lines 48, of these red 12, of these
//! dashed 5", and what is left tells what it could be narrowed by next, with how many each would leave. The things are the
//! items of a sheet or the solids; a person presses, and a program names the steps ([`crate::inspect`]).

use crate::card::capital;
use crate::card::joined;
use crate::chosen::{filled, inked, kind, many};
use crate::facts::Fact;
use crate::json::{Error, FromJson, Obj, Out, ToJson, Value};
use crate::layer::{self, Layer};
use crate::model::{Book, Item, Part, PartPlace, Sheet};

/// One of the things that are sifted.
#[derive(Clone, Copy)]
pub enum Thing<'a> {
    Item(&'a Item),
    Solid(&'a Part, &'a PartPlace),
}

/// What a thing may say of itself, by the field that a step names, and how the row is headed.
const OF_ITEMS: [(&str, &str); 6] = [
    ("kind", "Kind"),
    ("layer", "Layer"),
    ("colour", "Colour"),
    ("dash", "Line"),
    ("weight", "Size"),
    ("material", "Fill"),
];
const OF_SOLIDS: [(&str, &str); 4] =
    [("role", "Is a"), ("material", "Material"), ("level", "Level"), ("layer", "Layer")];

/// The steps, in order: what is asked, and what is to be said to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept(pub Vec<(String, String)>);

/// `{"kind": "line", "colour": "#C02020"}`, in the order they are made.
impl FromJson for Kept {
    fn read(v: &Value) -> Result<Self, Error> {
        let fields = v.by_name().ok_or_else(|| Error::expected("what each says, by name", v))?;
        let mut steps = Vec::new();
        for (by, is) in fields {
            if !OF_ITEMS.iter().chain(&OF_SOLIDS).any(|(name, _)| **by == **name) {
                let names = joined(&OF_ITEMS.map(|(name, _)| name), ", ");
                return Err(Error::new(format!("no `{}` to choose by: {names}", &**by)));
            }
            let is = is.as_str().ok_or_else(|| Error::expected("a string", is).in_field(by))?;
            steps.push((by.to_string(), is.to_owned()));
        }
        Ok(Self(steps))
    }
}

impl Thing<'_> {
    /// The layer it lies on.
    pub fn layer<'a>(&self, book: &'a Book) -> Option<&'a Layer> {
        match self {
            Self::Item(item) => book.layer_of(item),
            Self::Solid(part, place) => part.on_layer(book, place),
        }
    }

    /// Whether its layer is locked: a hand does not choose it.
    pub fn locked(&self, book: &Book) -> bool {
        self.layer(book).is_some_and(|l| l.def.locked)
    }

    /// Its answer, and how a person reads it; `None` where it has none.
    fn says(&self, book: &Book, by: &str) -> Option<(String, String)> {
        let on_none = || Some((String::new(), "No layer".to_owned()));
        let twice = |s: &str| Some((s.to_owned(), s.to_owned()));
        match self {
            Self::Item(item) => match by {
                "kind" => Some((kind(item).to_owned(), capital(&many(kind(item))))),
                "layer" => book.layer_of(item).map_or_else(on_none, |l| twice(&l.def.name)),
                "colour" if inked(item) => match book.pen(item).colour {
                    Some(colour) => twice(&colour.to_string()),
                    None => Some(("medium".into(), "The pen's own".into())),
                },
                "dash" if layer::ruled(&item.body) => {
                    let name = book.pen(item).dash.name();
                    Some((name.to_owned(), capital(&name.replace('_', " "))))
                }
                "weight" if layer::ruled(&item.body) => {
                    let weight = layer::weight(book.pen(item));
                    Some((weight.to_string(), layer::mm(weight)))
                }
                "material" => filled(item).map(|(said, read)| {
                    let read = if read.is_empty() { said.clone() } else { read };
                    (said, read)
                }),
                _ => None,
            },
            Self::Solid(part, place) => {
                let fact = Fact::named(by);
                match fact.of(book, part, Some(place)) {
                    Some(said) => {
                        let read = fact.read(book, &said);
                        Some((said.shown(), if fact == Fact::Role { capital(&read) } else { read }))
                    }
                    None if fact == Fact::Layer => on_none(),
                    None => None,
                }
            }
        }
    }
}

/// The things of a sheet that a click could choose.
pub fn on<'a>(book: &'a Book, sheet: &'a Sheet) -> Vec<Thing<'a>> {
    sheet.live().filter(|i| !book.passes(i)).map(Thing::Item).collect()
}

/// Every solid that shows, at each of its places.
pub fn solids(book: &Book) -> Vec<Thing<'_>> {
    let mut all = Vec::new();
    for part in book.parts.iter().filter(|p| !p.meta.deleted) {
        for place in part.def.places.iter() {
            if !part.on_layer(book, place).is_some_and(|l| l.def.passed()) {
                all.push(Thing::Solid(part, place));
            }
        }
    }
    all
}

/// Those that say what every step wants.
pub fn left<'a>(book: &Book, mut things: Vec<Thing<'a>>, steps: &Kept) -> Vec<Thing<'a>> {
    for (by, is) in &steps.0 {
        keep(book, &mut things, by, is);
    }
    things
}

fn keep(book: &Book, things: &mut Vec<Thing<'_>>, by: &str, is: &str) {
    things.retain(|t| {
        t.says(book, by).is_some_and(|(said, read)| [said, read].iter().any(|s| s.eq_ignore_ascii_case(is)))
    });
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    by: String,
    is: String,
    read: String,
    left: usize,
    /// How many there would be at the end if it were taken away.
    without: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Offer {
    by: &'static str,
    label: &'static str,
    /// What some of them say, the most first.
    choices: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq)]
struct Choice {
    is: String,
    read: String,
    /// How many say it.
    of: usize,
}

/// The steps with what each left, and what they could be followed by.
#[derive(Clone, Debug, PartialEq)]
pub struct Sifted {
    whole: usize,
    steps: Vec<Step>,
    offers: Vec<Offer>,
}

impl Sifted {
    pub fn of(book: &Book, mut things: Vec<Thing<'_>>, steps: &Kept) -> Self {
        let whole = things.len();
        let all = things.clone();
        let without = |i: usize| {
            let mut others = steps.clone();
            others.0.remove(i);
            left(book, all.clone(), &others).len()
        };
        let mut told = Vec::new();
        for (i, (by, is)) in steps.0.iter().enumerate() {
            keep(book, &mut things, by, is);
            // As it is read, where any is left to read it from.
            let read = things.first().and_then(|t| t.says(book, by)).map_or_else(|| is.clone(), |(_, read)| read);
            told.push(Step { by: by.clone(), is: is.clone(), read, left: things.len(), without: without(i) });
        }
        let rows = match things.first() {
            Some(Thing::Solid(..)) => &OF_SOLIDS[..],
            _ => &OF_ITEMS[..],
        };
        let mut offers = Vec::new();
        for (by, label) in rows {
            if steps.0.iter().any(|(done, _)| done == by) {
                continue;
            }
            let mut choices: Vec<Choice> = Vec::new();
            for (is, read) in things.iter().filter_map(|t| t.says(book, by)) {
                match choices.iter_mut().find(|c| c.is == is) {
                    Some(c) => c.of += 1,
                    None => choices.push(Choice { is, read, of: 1 }),
                }
            }
            // One that all of them say narrows nothing.
            if choices.iter().any(|c| c.of < things.len()) {
                ludwig_math::sorted::sort_by(&mut choices, |a, b| b.of.cmp(&a.of));
                offers.push(Offer { by, label, choices });
            }
        }
        Self { whole, steps: told, offers }
    }

    /// With the likeliest choices of each alone, as a program reads it.
    pub fn short(mut self) -> Self {
        self.offers.iter_mut().for_each(|o| o.choices.truncate(12));
        self
    }

    pub fn fields(&self, o: &mut Obj) {
        o.field("whole", &self.whole).field("steps", &self.steps).field("offers", &self.offers);
    }
}

impl ToJson for Sifted {
    fn write(&self, out: &mut Out) {
        self.fields(&mut out.obj());
    }
}

impl ToJson for Step {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("by", &self.by)
            .field("is", &self.is)
            .field("said", &self.read)
            .field("left", &self.left)
            .field("without", &self.without);
    }
}

impl ToJson for Offer {
    fn write(&self, out: &mut Out) {
        out.obj().field("by", &self.by).field("label", &self.label).field("choices", &self.choices);
    }
}

impl ToJson for Choice {
    fn write(&self, out: &mut Out) {
        out.obj().field("is", &self.is).field("said", &self.read).field("of", &self.of);
    }
}
