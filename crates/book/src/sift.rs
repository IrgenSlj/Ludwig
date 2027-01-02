//! Things chosen by what they are (G7b, V234): each step keeps those that say one thing, as "lines 48, of these red 12, of these
//! dashed 5", and what is left tells what it could be narrowed by next, with how many each would leave. The things are the
//! items of a sheet or the solids; a person presses, and a program names the steps ([`crate::inspect`]). A step keeps those that
//! say one of several things, takes them out, or keeps what is from so long to so long; and all of them can be read off one thing (2.3).

use crate::card::capital;
use crate::card::joined;
use crate::chosen::{filled, inked, kind, many};
use crate::extent;
use crate::facts::Fact;
use crate::family::mm;
use crate::inspect::Shape;
use crate::json::{Error, Fields, FromJson, Key, Obj, Out, ToJson, Value};
use crate::layer::{self, Layer};
use crate::measure;
use crate::model::{Book, Item, Part, PartPlace, Sheet};
use crate::pen::Outline;

/// One of the things that are sifted.
#[derive(Clone, Copy)]
pub enum Thing<'a> {
    Item(&'a Item),
    Solid(&'a Part, &'a PartPlace),
}

/// What a thing may say of itself, by the field that a step names, and how the row is headed.
const OF_ITEMS: [(&str, &str); 7] = [
    ("kind", "Kind"),
    ("layer", "Layer"),
    ("colour", "Colour"),
    ("dash", "Line"),
    ("weight", "Size"),
    ("material", "Fill"),
    ("length", "Length"),
];
const OF_SOLIDS: [(&str, &str); 6] = [
    ("role", "Is a"),
    ("material", "Material"),
    ("level", "Level"),
    ("layer", "Layer"),
    ("length", "Length"),
    ("height", "Height"),
];
/// Those that are sizes, mm: of many there are as many as there are things, so few of them are offered, and the least and the most.
const SIZES: [&str; 2] = ["length", "height"];
const FEW: usize = 12;

/// What a step wants a thing to say.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// One of these.
    Any(Vec<String>),
    /// None of these: it says something else, or nothing.
    But(Vec<String>),
    /// From the one size to the other, both counted, mm.
    Within(Option<f64>, Option<f64>),
}

/// The steps, in order: what is asked, and what is to be said to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept(pub Vec<(String, Want)>);

/// Steps as they are asked for, which may start from those that one of the things gives: `{"as": "a", "layer": {"not": "walls"}}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    like: Option<String>,
    steps: Kept,
}

impl From<Kept> for Asked {
    fn from(steps: Kept) -> Self {
        Self { like: None, steps }
    }
}

impl Asked {
    /// The steps among these things: one of its own takes the place of what the thing says.
    pub fn of(&self, book: &Book, among: &[Thing]) -> Result<Kept, String> {
        let Some(id) = &self.like else { return Ok(self.steps.clone()) };
        let one = among.iter().find(|t| t.id() == id).ok_or(format!("nothing to choose here has the id `{id}`"))?;
        let mut steps = one.steps(book);
        for (by, want) in &self.steps.0 {
            match steps.0.iter_mut().find(|(is, _)| is == by) {
                Some(step) => step.1 = want.clone(),
                None => steps.0.push((by.clone(), want.clone())),
            }
        }
        Ok(steps)
    }
}

const AS: &str = "as";

impl FromJson for Asked {
    fn read(v: &Value) -> Result<Self, Error> {
        let fields = v.by_name().ok_or_else(|| Error::expected("what each says, by name", v))?;
        let steps = steps(fields.iter().filter(|(by, _)| **by != *AS))?;
        Ok(Self { like: Fields::of(v)?.opt(AS)?, steps })
    }
}

/// `{"kind": "line", "colour": "#C02020"}`, in the order they are made.
impl FromJson for Kept {
    fn read(v: &Value) -> Result<Self, Error> {
        steps(v.by_name().ok_or_else(|| Error::expected("what each says, by name", v))?.iter())
    }
}

fn steps<'a>(fields: impl Iterator<Item = &'a (Key, Value)>) -> Result<Kept, Error> {
    let mut steps = Vec::new();
    for (by, want) in fields {
        if !OF_ITEMS.iter().chain(&OF_SOLIDS).any(|(name, _)| **by == **name) {
            let mut names = OF_ITEMS.map(|(name, _)| name).to_vec();
            names.extend(
                OF_SOLIDS.map(|(name, _)| name).into_iter().filter(|name| !OF_ITEMS.iter().any(|(n, _)| n == name)),
            );
            return Err(Error::new(format!("no `{}` to choose by: {}", &**by, joined(&names, ", "))));
        }
        steps.push((by.to_string(), Want::read(want).map_err(|e| e.in_field(by))?));
    }
    Ok(Kept(steps))
}

/// `"line"`, `["line", "circle"]`, `{"not": "line"}`, or `{"from": 500, "to": "2 m"}`.
impl FromJson for Want {
    fn read(v: &Value) -> Result<Self, Error> {
        let words = |v: &Value| match v {
            Value::Arr(all) if !all.is_empty() => Vec::<String>::read(v),
            _ => Ok(vec![String::read(v)?]),
        };
        if v.by_name().is_none() {
            return Ok(Self::Any(words(v)?));
        }
        let f = Fields::of(v)?;
        if let Some(not) = f.get("not")? {
            return Ok(Self::But(words(not)?));
        }
        let size = |key: &str| {
            let read =
                |v: &Value| v.as_f64().or_else(|| measure::length(v.as_str()?)).ok_or(Error::expected("a length", v));
            f.get(key)?.map(read).transpose().map_err(|e| e.in_field(key))
        };
        match (size("from")?, size("to")?) {
            (None, None) => Err(Error::expected("a word, several, `not`, or `from` and `to`", v)),
            (from, to) => Ok(Self::Within(from, to)),
        }
    }
}

impl ToJson for Want {
    fn write(&self, out: &mut Out) {
        match self {
            Self::Any(one) if one.len() == 1 => out.str(&one[0]),
            Self::Any(all) => out.list(all),
            Self::But(all) => drop(out.obj().field("not", all)),
            Self::Within(from, to) => {
                out.obj().field_if(from.is_some(), "from", from).field_if(to.is_some(), "to", to);
            }
        }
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

    fn id(&self) -> &str {
        match self {
            Self::Item(item) => &item.meta.id,
            Self::Solid(part, _) => &part.meta.id,
        }
    }

    /// The rows that such a thing may answer.
    fn rows(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Item(_) => &OF_ITEMS,
            Self::Solid(..) => &OF_SOLIDS,
        }
    }

    /// All that it says of itself but its sizes, as steps: they keep what is like it.
    fn steps(&self, book: &Book) -> Kept {
        let rows = self.rows().iter().filter(|(by, _)| !SIZES.contains(by));
        Kept(rows.filter_map(|(by, _)| Some(((*by).to_owned(), Want::Any(vec![self.says(book, by)?.0])))).collect())
    }

    /// How big it is, mm, by a row that is a size.
    fn size(&self, book: &Book, by: &str) -> Option<f64> {
        match (self, by) {
            (Self::Item(item), "weight") if layer::ruled(&item.body) => {
                Some(f64::from(layer::weight(book.pen(item))) / 100.0)
            }
            (Self::Item(item), "length") => {
                Shape { body: &item.body, place: &item.place }.measure().ok().map(|m| m.length)
            }
            (Self::Solid(part, _), "length") => extent::size(book, part).map(|[long, _, deep]| long.max(deep.abs())),
            (Self::Solid(part, place), "height") => {
                extent::heights(book, part, place.pose).map(|[low, high]| high - low)
            }
            _ => None,
        }
    }

    /// Whether it or its layer is locked: a hand does not choose it.
    pub fn locked(&self, book: &Book) -> bool {
        match self {
            Self::Item(item) => book.locked(item),
            Self::Solid(part, place) => part.locked(book, place),
        }
    }

    /// Its answer, and how a person reads it; `None` where it has none.
    fn says(&self, book: &Book, by: &str) -> Option<(String, String)> {
        let on_none = || Some((String::new(), "No layer".to_owned()));
        let twice = |s: &str| Some((s.to_owned(), s.to_owned()));
        if SIZES.contains(&by) {
            let long = mm((self.size(book, by)? * 10.0).round() / 10.0);
            let read = format!("{long} mm");
            return Some((long, read));
        }
        match self {
            Self::Item(item) => match by {
                "kind" => Some((kind(item).to_owned(), capital(&many(kind(item))))),
                "layer" => book.layer_of(item).map_or_else(on_none, |l| twice(&l.def.name)),
                "colour" if matches!(item.outline, Outline::Alone(_)) => Some(("none".into(), "No colour".into())),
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
    sheet.live().filter(|i| !book.passes(sheet.head.left_out(), i)).map(Thing::Item).collect()
}

/// Every solid that shows, at each of its places.
pub fn solids(book: &Book) -> Vec<Thing<'_>> {
    let mut all = Vec::new();
    for part in book.parts.iter().filter(|p| !p.meta.deleted) {
        for place in part.def.places.iter() {
            if !part.hidden(book, place) && !part.on_layer(book, place).is_some_and(|l| l.def.faded) {
                all.push(Thing::Solid(part, place));
            }
        }
    }
    all
}

/// Those of `all` that say the same as one of `these`, by the first of `by` that such a thing may answer.
pub fn alike<'a>(book: &Book, mut all: Vec<Thing<'a>>, these: &[Thing], by: &[&str]) -> Vec<Thing<'a>> {
    let says = |t: &Thing| {
        let row = by.iter().find(|by| t.rows().iter().any(|(of, _)| of == *by))?;
        Some((*row, t.says(book, row)?.0))
    };
    let wanted: Vec<_> = these.iter().filter_map(says).collect();
    all.retain(|t| says(t).is_some_and(|said| wanted.contains(&said)));
    all
}

/// Those that say what every step wants.
pub fn left<'a>(book: &Book, mut things: Vec<Thing<'a>>, steps: &Kept) -> Vec<Thing<'a>> {
    for (by, want) in &steps.0 {
        keep(book, &mut things, by, want);
    }
    things
}

fn keep(book: &Book, things: &mut Vec<Thing<'_>>, by: &str, want: &Want) {
    let says = |t: &Thing, all: &[String]| {
        let one = |(said, read): (String, String)| {
            all.iter().any(|is| said.eq_ignore_ascii_case(is) || read.eq_ignore_ascii_case(is))
        };
        t.says(book, by).is_some_and(one)
    };
    things.retain(|t| match want {
        Want::Any(all) => says(t, all),
        Want::But(all) => !says(t, all),
        // Longer than a hair over the size is longer: what is drawn 2,000 mm long may measure a little more.
        Want::Within(from, to) => t
            .size(book, by)
            .is_some_and(|size| from.is_none_or(|from| size >= from - HAIR) && to.is_none_or(|to| size <= to + HAIR)),
    });
}

const HAIR: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
struct Step {
    by: String,
    want: Want,
    read: String,
    left: usize,
    /// How many there would be at the end if it were taken away.
    without: usize,
    /// What else it could want: all that those say that the other steps leave.
    offer: Option<Offer>,
}

#[derive(Clone, Debug, PartialEq)]
struct Offer {
    by: &'static str,
    label: &'static str,
    /// What some of them say, the most first.
    choices: Vec<Choice>,
    /// The least and the most, mm, where it is a size.
    reach: Option<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
struct Choice {
    is: String,
    read: String,
    /// How many say it.
    of: usize,
}

impl Offer {
    fn of(book: &Book, things: &[Thing], (by, label): (&'static str, &'static str)) -> Self {
        let mut choices: Vec<Choice> = Vec::new();
        for (is, read) in things.iter().filter_map(|t| t.says(book, by)) {
            match choices.iter_mut().find(|c| c.is == is) {
                Some(c) => c.of += 1,
                None => choices.push(Choice { is, read, of: 1 }),
            }
        }
        ludwig_math::sorted::sort_by(&mut choices, |a, b| b.of.cmp(&a.of));
        let reach = things.iter().filter_map(|t| t.size(book, by)).fold(None, |reach, size| {
            let [least, most] = reach.unwrap_or([size, size]);
            Some([least.min(size), most.max(size)])
        });
        Self { by, label, choices, reach }
    }

    /// Whether it divides them: what all of them say narrows nothing.
    fn divides(&self, things: usize) -> bool {
        self.choices.iter().any(|c| c.of < things)
    }

    fn few(mut self) -> Self {
        if SIZES.contains(&self.by) {
            self.choices.truncate(FEW);
        }
        self
    }
}

/// The steps with what each left, and what they could be followed by.
#[derive(Clone, Debug, PartialEq)]
pub struct Sifted {
    whole: usize,
    steps: Vec<Step>,
    offers: Vec<Offer>,
}

/// A step as a person reads it, by what the things say that it was made for.
fn read(book: &Book, things: &[Thing], by: &str, label: &str, want: &Want) -> String {
    let said = |all: &[String]| {
        let one = |is: &String| {
            let mut says = things.iter().filter_map(|t| t.says(book, by));
            let of = says.find(|(said, read)| said.eq_ignore_ascii_case(is) || read.eq_ignore_ascii_case(is));
            of.map_or_else(|| is.clone(), |(_, read)| read)
        };
        joined(&all.iter().map(one).collect::<Vec<_>>(), " or ")
    };
    match want {
        Want::Any(all) => said(all),
        Want::But(all) => format!("Not {}", said(all)),
        Want::Within(Some(from), Some(to)) => format!("{label} {} to {} mm", mm(*from), mm(*to)),
        Want::Within(Some(from), None) => format!("{label} from {} mm", mm(*from)),
        Want::Within(None, to) => format!("{label} up to {} mm", mm(to.unwrap_or_default())),
    }
}

impl Sifted {
    pub fn of(book: &Book, mut things: Vec<Thing<'_>>, steps: &Kept) -> Self {
        let whole = things.len();
        let all = things.clone();
        let rows = all.first().map_or(&OF_ITEMS[..], Thing::rows);
        let mut told = Vec::new();
        for (i, (by, want)) in steps.0.iter().enumerate() {
            let row = rows.iter().find(|(name, _)| name == by);
            let read = read(book, &all, by, row.map_or("", |(_, label)| label), want);
            keep(book, &mut things, by, want);
            let mut others = steps.clone();
            others.0.remove(i);
            let others = left(book, all.clone(), &others);
            let offer = row.map(|row| Offer::of(book, &others, *row).few());
            told.push(Step {
                by: by.clone(),
                want: want.clone(),
                read,
                left: things.len(),
                without: others.len(),
                offer,
            });
        }
        let open = rows.iter().filter(|(by, _)| !steps.0.iter().any(|(done, _)| done == by));
        let offers = open.map(|row| Offer::of(book, &things, *row)).filter(|o| o.divides(things.len()));
        let offers = offers.map(Offer::few).collect();
        Self { whole, steps: told, offers }
    }

    /// With the likeliest choices of each alone, as a program reads it.
    pub fn short(mut self) -> Self {
        self.offers.iter_mut().for_each(|o| o.choices.truncate(FEW));
        self.steps.iter_mut().for_each(|s| s.offer = None);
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
            .field("is", &self.want)
            .field("said", &self.read)
            .field("left", &self.left)
            .field("without", &self.without)
            .field_if(self.offer.is_some(), "offer", &self.offer);
    }
}

impl ToJson for Offer {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("by", &self.by).field("label", &self.label).field("choices", &self.choices);
        if let Some([least, most]) = &self.reach {
            o.field("least", least).field("most", most);
        }
    }
}

impl ToJson for Choice {
    fn write(&self, out: &mut Out) {
        out.obj().field("is", &self.is).field("said", &self.read).field("of", &self.of);
    }
}
