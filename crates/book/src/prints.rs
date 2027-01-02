//! Print looks (V121): how the pages of a project print. A look has a base, black, grey or as drawn, and says which
//! layers or kinds of layer print otherwise. A sheet names the look it prints in, and is shown in it; the drawing keeps
//! its own colours. A layer's line beats its kind's, and a kind's beats the base, so there is no order to keep.

pub use crate::ids::PrintId;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value, names};
use crate::layer::{Kind, Layer, LayerId};
use crate::manner::Manner;
use crate::media;
use crate::model::{Body, Book, Item, Meta, SheetId};
use crate::pen::{Colour, Medium, Outline};
use crate::refused::EditError;

/// How all that a look does not name prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Base {
    #[default]
    Black,
    /// As light as the colour drawn, but a line no lighter than reads on white paper.
    Grey,
    /// In the colours drawn.
    Drawn,
}

names!(Base { Black: "black", Grey: "grey", Drawn: "drawn" });

/// What a line of a look is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    Layer(LayerId),
    Kind(Kind),
}

/// A line of a look: what prints otherwise, and in which colour; `None` is the one it is drawn in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct But {
    pub of: Of,
    pub colour: Option<Colour>,
}

/// What a print look is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintDef {
    pub name: String,
    pub base: Base,
    /// How it draws what a cut shows; `None` is as its lines and hatches have it.
    pub manner: Option<Manner>,
    pub but: Vec<But>,
}

/// A print look, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Print {
    pub meta: Meta,
    pub def: PrintDef,
}

/// The lightest grey a line prints in, of 255.
const LIGHTEST: u32 = 0xa0;

impl Print {
    pub fn id(&self) -> PrintId {
        PrintId(self.meta.id.clone())
    }

    /// The line that says how what lies on `layer` prints; `None` where the base does.
    pub fn line(&self, layer: &Layer) -> Option<&But> {
        let but = |of: &dyn Fn(&Of) -> bool| self.def.but.iter().find(|b| of(&b.of));
        but(&|of| matches!(of, Of::Layer(l) if l.0 == layer.meta.id))
            .or_else(|| but(&|of| matches!(of, Of::Kind(k) if Some(*k) == layer.def.kind)))
    }

    /// The colour that what is `drawn` in one prints in, by what is `said` of it or, if nothing is, by the base.
    fn inked(&self, said: Option<Option<Colour>>, drawn: Colour, area: bool) -> Colour {
        match (said, self.def.base) {
            (Some(Some(given)), _) => given,
            (Some(None), _) | (None, Base::Drawn) => drawn,
            (None, Base::Grey) => grey(drawn, area),
            (None, Base::Black) => Colour(0),
        }
    }

    /// The colour a layer's lines print in, by `line` or by the base.
    pub(crate) fn colour(&self, line: Option<&But>, layer: &Layer) -> Colour {
        self.inked(line.map(|l| l.colour), layer.def.colour.unwrap_or(media::of(Medium::TechnicalPen).ink), false)
    }

    /// `item`, drawn as its layer has it, in the look's manner and the colours it prints in. A line of the look beats the manner.
    pub(crate) fn dress(&self, book: &Book, item: &mut Item) {
        let given = self.def.manner.and_then(|m| m.draw(book, item));
        let line = book.layer_of(item).and_then(|l| self.line(l));
        let said = line.map(|l| l.colour).or(given.map(Some));
        if said.map_or(self.def.base == Base::Drawn, |colour| colour.is_none()) {
            return;
        }
        let (own, area) = (media::of(item.medium).ink, matches!(item.body, Body::Hatch(_)));
        let print = |drawn: Option<Colour>, area: bool| self.inked(said, drawn.unwrap_or(own), area);
        let mut pen = item.pen();
        pen.colour = Some(print(pen.colour, area));
        item.draw_with(pen);
        item.outline = match item.outline {
            Outline::None => Outline::None,
            Outline::Ink(edge) => Outline::Ink(Some(print(edge, false))),
            Outline::Alone(edge) => Outline::Alone(Some(print(edge, false))),
        };
    }
}

/// The grey as light as `colour` is to the eye; a line's is dark enough to read.
fn grey(colour: Colour, area: bool) -> Colour {
    let [_, r, g, b] = colour.0.to_be_bytes().map(u32::from);
    let light = (299 * r + 587 * g + 114 * b + 500) / 1000;
    Colour(light.min(if area { 255 } else { LIGHTEST }) * 0x01_0101)
}

/// How a line prints as a command gives it: `"#rrggbb"`, `"drawn"`, or null to print as the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct How(pub Option<Option<Colour>>);

impl PrintDef {
    /// Whether all prints the same in both, whatever they are called.
    pub fn prints_as(&self, other: &PrintDef) -> bool {
        (self.base, self.manner, &self.but) == (other.base, other.manner, &other.but)
    }

    /// Says how a layer or a kind prints. A line takes the place of the one that was there, so a list reads the same after.
    pub fn say(&mut self, of: Of, how: How) {
        let at = self.but.iter().position(|b| b.of == of);
        match (how.0, at) {
            (Some(colour), Some(at)) => self.but[at].colour = colour,
            (Some(colour), None) => self.but.push(But { of, colour }),
            (None, Some(at)) => drop(self.but.remove(at)),
            (None, None) => {}
        }
    }

    pub(crate) fn check(&self, book: &Book, before: Option<&PrintDef>) -> Result<(), EditError> {
        if self.name.trim().is_empty() {
            return Err(EditError::Invalid("a print look needs a name"));
        }
        for (i, but) in self.but.iter().enumerate() {
            if self.but[..i].iter().any(|b| b.of == but.of) {
                return Err(EditError::Invalid("a print look names a layer or a kind once"));
            }
            // One it named before may be gone since.
            if let Of::Layer(id) = &but.of
                && !before.is_some_and(|d| d.but.iter().any(|b| b.of == but.of))
                && book.live_layers().all(|l| l.meta.id != id.0)
            {
                return Err(EditError::NoLayer(id.clone()));
            }
        }
        Ok(())
    }
}

impl Book {
    /// The live print looks, in the order they were made.
    pub fn live_prints(&self) -> impl Iterator<Item = &Print> {
        self.prints.iter().filter(|p| !p.meta.deleted)
    }

    pub fn print(&self, id: &PrintId) -> Option<&Print> {
        self.prints.iter().find(|p| p.meta.id == id.0)
    }

    /// The live look of that name, whatever its case, `but` one.
    pub fn print_named(&self, name: &str, but: Option<&PrintId>) -> Option<&Print> {
        let name = name.trim();
        self.live_prints().find(|p| p.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != p.meta.id))
    }

    /// The look a sheet prints in; `None` for one that prints as drawn.
    pub fn print_on(&self, sheet: &SheetId) -> Option<&Print> {
        self.print(self.sheet(sheet)?.head.print.as_ref()?).filter(|p| !p.meta.deleted)
    }
}

impl ToJson for How {
    fn write(&self, out: &mut Out) {
        match self.0 {
            None => out.null(),
            Some(None) => out.str("drawn"),
            Some(Some(colour)) => colour.write(out),
        }
    }
}

impl FromJson for How {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(How(match Option::<String>::read(v)? {
            None => None,
            Some(drawn) if drawn == "drawn" => Some(None),
            Some(hex) => {
                Some(Some(Colour::parse(&hex).ok_or_else(|| Error::new("how it prints: #rrggbb, drawn, or null"))?))
            }
        }))
    }
}

impl ToJson for PrintId {
    fn write(&self, out: &mut Out) {
        self.0.write(out);
    }
}

impl FromJson for PrintId {
    fn read(v: &Value) -> Result<Self, Error> {
        String::read(v).map(Self)
    }
}

/// `{"layer": id, "colour": "#rrggbb"}` or `{"kind": "window"}`: no colour is the one drawn.
impl ToJson for But {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match &self.of {
            Of::Layer(id) => o.field("layer", &id.0),
            Of::Kind(kind) => o.field("kind", kind),
        }
        .field_if(self.colour.is_some(), "colour", &self.colour);
    }
}

impl FromJson for But {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let of = match (f.opt("layer")?, f.opt("kind")?) {
            (Some(id), None) => Of::Layer(LayerId(id)),
            (None, Some(kind)) => Of::Kind(kind),
            _ => return Err(Error::new("a line of a print look names a layer or a kind")),
        };
        Ok(But { of, colour: f.opt("colour")? })
    }
}

impl ToJson for Print {
    fn write(&self, out: &mut Out) {
        let PrintDef { name, base, manner, but } = &self.def;
        let mut o = out.obj();
        o.field("meta", &self.meta).field("name", name).field("base", base);
        o.field_if(manner.is_some(), "manner", manner).field_if(!but.is_empty(), "but", but);
    }
}

impl FromJson for Print {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (name, base, manner) = (f.req("name")?, f.req("base")?, f.opt("manner")?);
        let def = PrintDef { name, base, manner, but: f.or("but", Vec::new())? };
        Ok(Self { meta: f.req("meta")?, def })
    }
}
