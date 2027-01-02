//! What can be known of a part (G2, V156), each fact read in one place, and the one question asked of them. A list, a look, a
//! hatch, a check and a program all ask it, so they mean the same by "all concrete columns".
//!
//! A place of a part answers first, where it says something of its own, then the part. What nobody said and the drawing
//! tells is read from the drawing: a part lies on the layer its outline lies on, and stands on the level under its foot.

use crate::about::{About, Role, Said};
use crate::card::joined;
use crate::ids::LevelId;
use crate::json::{Error, Fields, FromJson, Key, Named, Out, ToJson, Value};
use crate::layer::{Layer, LayerId};
use crate::matter::{MadeOf, MatterId};
use crate::model::{Book, Item, ItemId, Part, PartId, PartPlace, PlaceId, SheetId};
use crate::part::Definition;
use crate::pen::Colour;
use ludwig_material::catalogue::Material;
use ludwig_material::look::Look;
use std::collections::HashMap;

/// One thing that can be known of a part.
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Name,
    Number,
    Role,
    /// By its own name in the project, or a kind by its name in the catalogue.
    Material,
    /// By its name.
    Layer,
    /// By its name.
    Level,
    /// A property, by its name.
    Prop(String),
}

/// What of the parts a question wants: each fact with what it has to say, or `None` where it has to say nothing. Without
/// any it finds every part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question(pub Vec<(Fact, Option<Said>)>);

impl Fact {
    /// The fact of that name, else the property.
    pub fn named(name: &str) -> Self {
        NAMES.iter().find(|(of, _)| *of == name).map_or_else(|| Fact::Prop(name.to_owned()), |(_, fact)| fact.clone())
    }

    pub fn name(&self) -> &str {
        match self {
            Fact::Prop(name) => name,
            known => NAMES.iter().find(|(_, f)| f == known).map_or("", |(name, _)| name),
        }
    }

    /// What it says of a part at one of its places, or of the part in general.
    pub fn of(&self, book: &Book, part: &Part, place: Option<&PartPlace>) -> Option<Said> {
        let text = |s: &str| Some(Said::Text(s.to_owned()));
        match self {
            Fact::Name => text(&part.def.name),
            Fact::Number => said(part, place, |a| a.number.as_ref()).and_then(|n| text(n)),
            Fact::Role => role(part, place).and_then(|r| text(r.name())),
            Fact::Material => material(part, place).and_then(|m| text(m.name(book)?)),
            Fact::Layer => layer(book, part, place, None).and_then(|l| text(&l.def.name)),
            Fact::Level => book.level_of(part, place).and_then(|l| text(&l.def.name)),
            Fact::Prop(name) => said(part, place, |a| a.props.get(name)).cloned(),
        }
    }

    /// What it says as a person reads it: a material as it is called, a layer and a level by its name.
    pub fn read(&self, book: &Book, said: &Said) -> String {
        let called = match (self, said) {
            (Fact::Material, Said::Text(name)) => {
                let kind = Material::ALL.into_iter().find(|m| m.name() == name).map(|m| m.description().to_owned());
                kind.or_else(|| book.matter(&MatterId(name.clone())).map(|m| m.def.name.clone()))
            }
            (Fact::Layer, Said::Text(id)) => book.layer(&LayerId(id.clone())).map(|l| l.def.name.clone()),
            (Fact::Level, Said::Text(id)) => book.level(&LevelId(id.clone())).map(|l| l.def.name.clone()),
            _ => None,
        };
        called.unwrap_or_else(|| said.shown())
    }
}

/// What was said of a part at one of its places: there, or else of the part. All that reads a part's record reads it here, or a
/// place that differs is forgotten (`crates/qualify/tests/qualify/facts.rs` holds the rest to it).
fn said<'a, T>(part: &'a Part, place: Option<&'a PartPlace>, of: impl Fn(&'a About) -> Option<&'a T>) -> Option<&'a T> {
    place.and_then(|p| of(&p.about)).or_else(|| of(&part.def.about))
}

/// What a part is of at one of its places.
pub(crate) fn material<'a>(part: &'a Part, place: Option<&'a PartPlace>) -> Option<&'a MadeOf> {
    said(part, place, |a| a.material.as_ref())
}

/// What kind of material that is.
pub(crate) fn kind(book: &Book, part: &Part, place: Option<&PartPlace>) -> Option<Material> {
    material(part, place)?.kind(book)
}

/// What that looks like in 3D.
pub(crate) fn look(book: &Book, part: &Part, place: &PartPlace) -> Option<Look> {
    material(part, Some(place))?.look(book)
}

pub(crate) fn role(part: &Part, place: Option<&PartPlace>) -> Option<Role> {
    said(part, place, |a| a.role.as_ref()).copied()
}

/// The colour of its own.
pub(crate) fn colour(part: &Part, place: Option<&PartPlace>) -> Option<Colour> {
    said(part, place, |a| a.colour.as_ref()).copied()
}

/// The level that was said, else none.
pub(crate) fn level<'a>(part: &'a Part, place: Option<&'a PartPlace>) -> Option<&'a LevelId> {
    said(part, place, |a| a.level.as_ref())
}

/// The names of the properties that are said at one of its places, the part's first; one that both say comes twice.
pub(crate) fn props<'a>(part: &'a Part, place: &'a PartPlace) -> impl Iterator<Item = &'a String> {
    part.def.about.props.0.iter().chain(&place.about.props.0).map(|(name, _)| name)
}

impl Part {
    /// Whether one sees through it where it stands at `place`: its material tells.
    pub fn clear(&self, book: &Book, place: &PartPlace) -> bool {
        look(book, self, place).is_some_and(|look| look.clear > 0.0)
    }

    /// Whether it was let loose at `place` from the grid and the levels.
    pub fn loose(&self, place: &PartPlace) -> bool {
        said(self, Some(place), |a| a.loose.as_ref()).copied().unwrap_or(false)
    }

    /// What it is in the building at `place`.
    pub fn role(&self, place: &PartPlace) -> Option<Role> {
        role(self, Some(place))
    }

    /// Whether its level was said at `place`, and is not told by its foot.
    pub fn level_said(&self, place: &PartPlace) -> bool {
        level(self, Some(place)).is_some()
    }

    /// The layer it lies on at `place`.
    pub fn on_layer<'a>(&self, book: &'a Book, place: &PartPlace) -> Option<&'a Layer> {
        layer(book, self, Some(place), None)
    }

    /// Whether it is hidden there, by itself or with that layer.
    pub fn hidden(&self, book: &Book, place: &PartPlace) -> bool {
        place.mark.off.hidden || self.on_layer(book, place).is_some_and(|l| l.def.hidden)
    }

    /// Whether it may not change there.
    pub fn locked(&self, book: &Book, place: &PartPlace) -> bool {
        place.mark.off.locked || self.on_layer(book, place).is_some_and(|l| l.def.locked)
    }
}

/// How a solid looks where it stands: what it is of, the colour of its own, and its layer. Match gives it to another (V402).
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    material: Option<MadeOf>,
    colour: Option<Colour>,
    layer: Option<LayerId>,
}

impl Worn {
    /// The look of `part` at one of its places, or in general.
    pub fn of(book: &Book, part: &Part, place: Option<PlaceId>) -> Self {
        let at = place.and_then(|id| part.def.places.find(id));
        let layer = layer(book, part, at, None).map(Layer::id);
        Self { material: material(part, at).cloned(), colour: colour(part, at), layer }
    }

    /// `part` with this look: at one of its places alone, or wherever it stands. Of what it has already nothing is said again.
    pub fn onto(&self, book: &Book, part: &Part, place: Option<PlaceId>) -> Definition {
        let mut def = part.def.clone();
        let place = place.filter(|_| def.places.iter().count() > 1);
        let Some(is) = place.map(|id| Self::of(book, part, Some(id))) else {
            let ids: Vec<PlaceId> = def.places.iter().map(|p| p.id).collect();
            if ids.iter().all(|id| Self::of(book, part, Some(*id)) == *self) {
                return def;
            }
            for id in ids {
                if let Some(about) = def.places.about(id) {
                    (about.material, about.colour, about.layer) = (None, None, None);
                }
            }
            self.said(&mut def.about, &Self::of(book, part, None));
            return def;
        };
        if let Some(about) = place.and_then(|id| def.places.about(id)) {
            self.said(about, &is);
        }
        def
    }

    fn said(&self, about: &mut About, is: &Self) {
        if self.material != is.material {
            about.material.clone_from(&self.material);
        }
        if self.colour != is.colour {
            about.colour = self.colour;
        }
        if self.layer != is.layer {
            about.layer.clone_from(&self.layer);
        }
    }
}

impl Definition {
    /// What the part is in the building, wherever no place of it says otherwise.
    pub fn role(&self) -> Option<Role> {
        self.about.role
    }

    /// Lays one of its places on `layer`. Without `one` the whole part goes by its outline again, wherever it stands.
    pub fn lay(&mut self, one: Option<PlaceId>, layer: Option<&LayerId>) {
        let ids: Vec<PlaceId> =
            self.places.iter().map(|p| p.id).filter(|id| one.is_none_or(|one| one == *id)).collect();
        for id in ids {
            if let Some(about) = self.places.about(id) {
                about.layer = one.and(layer.cloned());
            }
        }
        if one.is_none() {
            self.about.layer = None;
        }
    }
}

/// Live paths and construction lines can be shared by many parts on one figure.
/// Borrow the book so the index cannot survive an edit.
pub struct FigureItems<'a> {
    book: &'a Book,
    sheet: &'a str,
    items: HashMap<&'a str, &'a Item>,
}

impl Book {
    pub fn figure_items(&self, id: &SheetId) -> Option<FigureItems<'_>> {
        let sheet = self.sheet(id).filter(|s| !s.head.meta.deleted)?;
        let items = sheet.live().map(|item| (item.meta.id.as_str(), item)).collect();
        Some(FigureItems { book: self, sheet: &sheet.head.meta.id, items })
    }
}

impl<'a> FigureItems<'a> {
    pub fn get(&self, id: &ItemId) -> Option<&'a Item> {
        self.items.get(id.0.as_str()).copied()
    }

    /// The same layer as `Part::on_layer`. Item names are local to a sheet.
    pub fn layer_of(&self, part: &Part, place: &PartPlace) -> Option<&'a Layer> {
        let figure = (part.def.of.0 == self.sheet).then_some(self);
        layer(self.book, part, Some(place), figure)
    }
}

/// The layer a part lies on at one of its places: the one that was said, or that of its outline.
fn layer<'a>(
    book: &'a Book,
    part: &Part,
    place: Option<&PartPlace>,
    figure: Option<&FigureItems>,
) -> Option<&'a Layer> {
    let live = |id| book.layer(id).filter(|l| !l.meta.deleted);
    said(part, place, |a| a.layer.as_ref()).and_then(live).or_else(|| {
        let outline = figure.and_then(|items| items.get(&part.def.outline));
        book.layer_of(outline.or_else(|| book.sheet(&part.def.of)?.item(&part.def.outline))?)
    })
}

/// All parts of a role, or without one every part.
impl From<Option<Role>> for Question {
    fn from(role: Option<Role>) -> Self {
        Self(role.map(|r| (Fact::Role, Some(Said::Text(r.name().to_owned())))).into_iter().collect())
    }
}

impl Question {
    /// The role it wants, where it wants one.
    pub fn role(&self) -> Option<Role> {
        let (_, said) = self.0.iter().find(|(fact, _)| *fact == Fact::Role)?;
        Role::ALL.iter().copied().find(|r| *said == Some(Said::Text(r.name().to_owned())))
    }

    /// The same with its materials, layers and levels by id, so it still finds them under another name.
    pub fn kept(mut self, book: &Book) -> Self {
        for (fact, wanted) in &mut self.0 {
            let Some(Said::Text(name)) = wanted else { continue };
            let id = match fact {
                Fact::Layer => book.layer_named(name, None).map(|l| l.id().0),
                Fact::Level => book.level_named(name, None).map(|l| l.id().0),
                Fact::Material => book.matter_named(name, None).map(|m| m.id().0),
                _ => None,
            };
            if let Some(id) = id {
                *name = id;
            }
        }
        self
    }

    /// What it wants beside a role, as a person reads it: `Concrete, Ground, no Fire rating`.
    pub fn read(&self, book: &Book) -> String {
        let wants = self.0.iter().filter(|(fact, _)| *fact != Fact::Role).map(|(fact, wanted)| match (fact, wanted) {
            (_, None) => format!("no {}", fact.name()),
            (Fact::Prop(name), Some(said)) => format!("{name} {}", said.shown()),
            (_, Some(said)) => fact.read(book, said),
        });
        joined(&wants.collect::<Vec<_>>(), ", ")
    }

    /// Whether it wants a role or nothing, and no more.
    pub fn plain(&self) -> bool {
        *self == Self::from(self.role())
    }

    /// Whether a part answers it at one of its places.
    pub fn holds(&self, book: &Book, part: &Part, place: Option<&PartPlace>) -> bool {
        self.0.iter().all(|(fact, wanted)| {
            let said = fact.of(book, part, place);
            // A program knows a layer and a level by its id, a person by its name. A material answers by both, and by its kind.
            let id = || match fact {
                Fact::Material => material(part, place).and_then(|m| match m {
                    MadeOf::Own(id) if *wanted == Some(Said::Text(id.0.clone())) => wanted.clone(),
                    own => own.kind(book).map(|kind| Said::Text(kind.name().to_owned())),
                }),
                Fact::Layer => layer(book, part, place, None).map(|l| Said::Text(l.id().0)),
                Fact::Level => book.level_of(part, place).map(|l| Said::Text(l.id().0)),
                _ => None,
            };
            match (&said, wanted) {
                (Some(said), Some(wanted)) => said.means(wanted) || id().as_ref() == Some(wanted),
                _ => said == *wanted,
            }
        })
    }
}

impl Book {
    /// The parts a question finds, in the project's order, each with those of its places that answer it.
    pub fn asked(&self, question: &Question) -> Vec<(PartId, Vec<PlaceId>)> {
        let at = |part: &Part| {
            let places = part.def.places.iter().filter(|p| question.holds(self, part, Some(p)));
            let places: Vec<PlaceId> = places.map(|p| p.id).collect();
            (!places.is_empty()).then(|| (part.id(), places))
        };
        self.parts.iter().filter(|p| !p.meta.deleted).filter_map(at).collect()
    }
}

const NAMES: [(&str, Fact); 6] = [
    ("name", Fact::Name),
    ("number", Fact::Number),
    ("role", Fact::Role),
    ("material", Fact::Material),
    ("layer", Fact::Layer),
    ("level", Fact::Level),
];

/// `{"role": "column", "material": "LW-CONCRETE", "props": {"Fire rating": null}}`: null is a fact that says nothing.
/// A program may list the properties, `[{"name": "Fire rating", "to": "30 min"}]`, as its fields have fixed names.
impl ToJson for Question {
    fn write(&self, out: &mut Out) {
        struct Props<'a>(&'a Question);
        impl ToJson for Props<'_> {
            fn write(&self, out: &mut Out) {
                let mut o = out.obj();
                for (fact, said) in &self.0.0 {
                    if let Fact::Prop(name) = fact {
                        o.field(name, said);
                    }
                }
            }
        }
        let mut o = out.obj();
        for (name, of) in &NAMES {
            for (_, said) in self.0.iter().filter(|(fact, _)| fact == of) {
                o.field(name, said);
            }
        }
        o.field_if(self.0.iter().any(|(fact, _)| matches!(fact, Fact::Prop(_))), "props", &Props(self));
    }
}

impl FromJson for Question {
    fn read(v: &Value) -> Result<Self, Error> {
        fn fields(v: &Value) -> Result<&[(Key, Value)], Error> {
            v.by_name().ok_or_else(|| Error::expected("facts by name", v))
        }
        let said = |name: &str, v: &Value| <Option<Said>>::read(v).map_err(|e| e.in_field(name));
        let mut asked = Vec::new();
        for (key, v) in fields(v)? {
            let key = &**key;
            if let ("props", Value::Arr(props)) = (key, v) {
                for prop in props {
                    let f = Fields::of(prop).map_err(|e| e.in_field(key))?;
                    f.need("to")?;
                    let to = match f.opt::<Said>("to")? {
                        Some(Said::Text(typed)) => Said::typed(&typed),
                        to => to,
                    };
                    asked.push((Fact::Prop(f.req("name")?), to));
                }
                continue;
            }
            if key == "props" {
                for (name, v) in fields(v).map_err(|e| e.in_field(key))? {
                    asked.push((Fact::Prop(name.to_string()), said(name, v)?));
                }
                continue;
            }
            // Passed over, a fact that is misspelt would find every part.
            let known = NAMES.iter().find(|(name, _)| *name == key);
            let (_, fact) = known.ok_or_else(|| Error::new(format!("no part is asked for its `{key}`")))?;
            asked.push((fact.clone(), said(key, v)?));
        }
        // In one order, however it was written.
        let place = |fact: &Fact| NAMES.iter().position(|(_, of)| of == fact).unwrap_or(NAMES.len());
        ludwig_math::sorted::sort_by(&mut asked, |a, b| place(&a.0).cmp(&place(&b.0)));
        Ok(Self(asked))
    }
}
