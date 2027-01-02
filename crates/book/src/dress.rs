//! What the solids are dressed in where 3D shows them (V153, V164, V620): as the model is, white, in X-ray, which with no faces is the full
//! wireframe, or coloured by element, which goes by any fact of a part. In the look of the model a part has its own colour, where it was given
//! one, else that of its material (V375). A style says what the faces, the edges, those behind
//! and the shade on the ground are; the painter knows no style, only what is given here. What is of glass is seen through in
//! each of them.

use crate::about::Said;
use crate::facts::{self, Fact};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value, names};
use crate::model::{Book, Part, PartPlace};
use crate::pen::Colour;
use crate::shine::{Kind, Shine};
use ludwig_material::look::Look;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Model,
    White,
    /// Seen through, as [`Dress::xray`] says: with no faces all its lines are there, those behind as strong as those before.
    Xray,
    /// Coloured by what a part says.
    Element,
}

names!(Style { Model: "model", White: "white", Xray: "x-ray", Element: "element" });

impl Style {
    /// What a style is now that had this name before V620, and how much X-ray has of its faces then.
    pub fn was(name: &str) -> Option<(Style, f64)> {
        match name {
            "paper" => Some((Style::Model, XRAY[0])),
            "see-through" => Some((Style::Xray, XRAY[0])),
            "lines" => Some((Style::Xray, 0.0)),
            _ => None,
        }
    }
}

/// What X-ray has of its own, percent: how much there is of each face, 0 for a wireframe; how white they are, from smoke; and how much thinner
/// and fainter what lies farthest off is than what lies nearest (V620).
pub const XRAY: [f64; 3] = [5.0, 0.0, 50.0];
/// From so much of a face on the edges behind it are as faint as they get, percent; with less of it they come forward, up to the wireframe.
const SMOKY: f64 = 5.0;

/// A style, the fact the colours of [`Style::Element`] go by, the light, and whether the drawn figures stand among the solids.
#[derive(Clone, Debug, PartialEq)]
pub struct Dress {
    pub style: Style,
    pub by: Fact,
    /// Seen in a style whose solids cast a shade ([`Dress::shines`]).
    pub light: Shine,
    /// How wide its lines are, px, where it has not the widths of its style: round the solids, where 0 is no wider than within, and within them, where 0
    /// is none (V586).
    pub lines: Option<[f64; 2]>,
    /// How much there is of the faces in [`Style::Xray`], how white they are, and how what lies farther off fades, percent ([`XRAY`]).
    pub xray: [f64; 3],
    /// Whether what is drawn on the views of the building is seen in its place ([`crate::figures`]).
    pub figures: bool,
}

/// The widest line of a look, px.
pub const WIDEST: f64 = 8.0;
/// A line of this width, px, or less is as thin as the screen has.
pub const THIN: f32 = 0.5;

impl Default for Dress {
    fn default() -> Self {
        Self { style: Style::Model, by: Fact::Role, light: Shine::default(), lines: None, xray: XRAY, figures: false }
    }
}

/// What a view paints all its solids with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// How wide the edges are, px; [`THIN`] is as thin as the screen has, and with 0 there are none.
    pub line: f32,
    /// How strong the edges behind a face are, from 0, not there, to 1.
    pub behind: f32,
    /// How wide the edges are, px, past which something lies much further away, or nothing; 0 is as any other edge.
    pub outline: f32,
    /// The shade they cast on the ground, and the soft light from above that goes with it.
    pub shade: bool,
    /// How much of the farthest of it is gone, from 0, none, to 1.
    pub fades: f32,
}

/// What one place of a part is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub colour: Colour,
    /// How much of it there is, from 0, nothing, to 1, all.
    pub cover: f32,
    /// Whether the edges behind it are hidden or faint; those behind glass are as any other.
    pub hides: bool,
    /// How it shines in a light, from 0, matt, to 1, a mirror, and whether as a metal does.
    pub gloss: f32,
    pub metal: bool,
}

const PAPER: Colour = Colour(0xfc_fbf7);
const WHITE: Colour = Colour(0xff_ffff);
const GLASS: Tone = Tone { colour: Colour(0xa9_c6d1), cover: 0.22, hides: false, gloss: 0.0, metal: false };
const SMOKE: Tone = Tone { colour: Colour(0x7f_8a94), cover: 0.05, hides: true, gloss: 0.0, metal: false };
/// Of what lies on a hidden layer: less than none, for a style may show a face by its edges alone.
const UNSEEN: Tone = Tone { colour: WHITE, cover: -1.0, hides: false, gloss: 0.0, metal: false };

/// So much of the way from a colour to white.
fn paler(Colour(colour): Colour, much: f64) -> Colour {
    let part = |shift: u32| {
        let n = f64::from(colour >> shift & 0xff);
        ((n + (255.0 - n) * much).round() as u32) << shift
    };
    Colour(part(16) | part(8) | part(0))
}

/// How much of a part is there that lies on a faded layer.
const FADED: f32 = 0.3;

/// The colours of elements, one for each kind of part: soft, and next to each other as unlike as soft ones go.
const SOFT: [Colour; 12] = [
    Colour(0xc4_d8f2),
    Colour(0xf8_d9b8),
    Colour(0xcf_e6bd),
    Colour(0xfb_edb0),
    Colour(0xe6_cff0),
    Colour(0xf8_c9c6),
    Colour(0xbc_e8e2),
    Colour(0xe2_d5bd),
    Colour(0xae_bfd4),
    Colour(0xe6_eba6),
    Colour(0xd8_dde3),
    Colour(0xf3_b99b),
];

/// The facts that elements can be coloured by beside the properties, and what each is called.
const LABELS: [(Fact, &str); 4] =
    [(Fact::Role, "Kind"), (Fact::Material, "Material"), (Fact::Layer, "Layer"), (Fact::Level, "Level")];

impl Dress {
    pub fn drawn(&self) -> Drawn {
        let own = match self.style {
            Style::Model | Style::Element => Drawn { line: THIN, behind: 0.0, outline: 2.0, shade: true, fades: 0.0 },
            Style::White => Drawn { line: THIN, behind: 0.0, outline: 0.0, shade: true, fades: 0.0 },
            Style::Xray => {
                let [faces, _, fades] = self.xray;
                let smoke = (faces / SMOKY).min(1.0) as f32;
                let (line, behind) = (1.5 + (THIN - 1.5) * smoke, 1.0 + (0.18 - 1.0) * smoke);
                Drawn { line, behind, outline: 0.0, shade: false, fades: fades as f32 / 100.0 }
            }
        };
        let Some([outline, line]) = self.lines.map(|px| px.map(|n| n as f32)) else { return own };
        // Without a shade the lines are all there is to see.
        Drawn { outline, line: if own.shade { line } else { line.max(THIN) }, ..own }
    }

    /// Whether no face is painted: then none hides what lies behind it from a hand (V448).
    pub fn bare(&self) -> bool {
        self.style == Style::Xray && self.xray[0] == 0.0
    }

    /// The light that is seen: a style without shades has the soft one.
    pub fn shines(&self) -> Shine {
        if self.drawn().shade { self.light } else { Shine { kind: Kind::Soft, ..self.light } }
    }

    /// What each place of `part` is painted with, in their order; `key` is what [`Dress::key`] gave.
    pub fn tones(&self, book: &Book, part: &Part, key: &[(Said, Colour)]) -> Vec<Tone> {
        self.tones_with(book, part, key, |_, place| {
            let layer = part.on_layer(book, place);
            (part.hidden(book, place), layer.is_some_and(|l| l.def.faded))
        })
    }

    /// Like [`Dress::tones`], with the hidden and faded flags already resolved by the caller.
    pub fn tones_with(
        &self,
        book: &Book,
        part: &Part,
        key: &[(Said, Colour)],
        flags: impl Fn(usize, &PartPlace) -> (bool, bool),
    ) -> Vec<Tone> {
        let solid = |colour| Tone { colour, cover: 1.0, hides: true, gloss: 0.0, metal: false };
        let on_paper = |place: &PartPlace, look: Option<Look>| {
            let own = facts::colour(part, Some(place)).or(look.map(|l| Colour(l.colour)));
            let through = look.map_or(0.0, |l| l.clear);
            let (gloss, metal) = look.map_or((0.0, false), |l| (l.gloss as f32, l.metal));
            Tone { colour: own.unwrap_or(PAPER), cover: (1.0 - through) as f32, hides: through == 0.0, gloss, metal }
        };
        let tone = |place: &PartPlace, hidden: bool| match self.style {
            _ if hidden => UNSEEN,
            Style::Xray => {
                let [faces, white, _] = self.xray.map(|n| n / 100.0);
                let colour = paler(SMOKE.colour, white);
                Tone { colour, cover: faces as f32, hides: !part.clear(book, place), ..SMOKE }
            }
            Style::Model => on_paper(place, facts::look(book, part, place)),
            Style::White if part.clear(book, place) => Tone { colour: WHITE, ..GLASS },
            Style::White => solid(WHITE),
            _ if part.clear(book, place) => GLASS,
            Style::Element => {
                let said = self.by.of(book, part, Some(place));
                solid(key.iter().find(|(of, _)| Some(of) == said.as_ref()).map_or(PAPER, |(_, colour)| *colour))
            }
        };
        let paint = |(i, place)| {
            let (hidden, faded) = flags(i, place);
            let t = tone(place, hidden);
            if faded { Tone { cover: t.cover * FADED, hides: false, ..t } } else { t }
        };
        part.def.places.iter().enumerate().map(paint).collect()
    }

    /// Whether a solid that stands in both books has another colour in `now` that is seen in the look of the model and not in this.
    pub fn hides(&self, was: &Book, now: &Book) -> bool {
        let paper = Self::default();
        let (before, after) = (self.key(was), self.key(now));
        let other =
            |dress: &Self, then: &Part, part: &Part| dress.tones(was, then, &before) != dress.tones(now, part, &after);
        let stood: HashMap<&str, &Part> = was.parts.iter().map(|p| (&*p.meta.id, p)).collect();
        let live = now.parts.iter().filter(|p| !p.meta.deleted);
        live.filter_map(|p| Some((*stood.get(&*p.meta.id)?, p)))
            .any(|(then, part)| !other(self, then, part) && other(&paper, then, part))
    }

    /// What the parts say of the fact the colours go by, each with its colour, in the order it is first said: so a part
    /// that is added changes no colour. What is seen through has none. Empty in a style without them.
    pub fn key(&self, book: &Book) -> Vec<(Said, Colour)> {
        let mut key: Vec<(Said, Colour)> = Vec::new();
        if self.style != Style::Element {
            return key;
        }
        for part in book.parts.iter().filter(|p| !p.meta.deleted) {
            let painted = part.def.places.iter().filter(|place| !part.clear(book, place));
            for (place, said) in painted.filter_map(|p| Some((p, self.by.of(book, part, Some(p))?))) {
                if !key.iter().any(|(of, _)| *of == said) {
                    // A material looks as it does, and a layer has a colour already where it was given one.
                    let own = match self.by {
                        Fact::Material => facts::look(book, part, place).map(|look| Colour(look.colour)),
                        Fact::Layer => part.on_layer(book, place).and_then(|l| l.def.colour),
                        _ => None,
                    };
                    key.push((said, own.unwrap_or(SOFT[key.len() % SOFT.len()])));
                }
            }
        }
        key
    }
}

/// The facts of a book's parts that elements can be coloured by, as [`Fact::name`] has each and as a person reads it.
pub fn labels(book: &Book) -> Vec<(String, String)> {
    let live = || book.parts.iter().filter(|p| !p.meta.deleted);
    let mut all: Vec<(String, String)> = LABELS.iter().map(|(f, name)| (f.name().into(), (*name).into())).collect();
    for name in live().flat_map(|p| p.def.places.iter().flat_map(move |place| facts::props(p, place))) {
        if !all.iter().any(|(id, _)| id == name) {
            all.push((name.clone(), name.clone()));
        }
    }
    all
}

/// `{"style": "element", "by": "material", "light": "sun", "sun": [200, 45], "shadows": [150, 20], "lines": [2, 0.5], "xray": [5, 0, 50], "figures": true}`; `by` is a fact,
/// or else the name of a property. Before V620 the style was `paper`, `see-through` or `lines`, which are read as what they are now.
impl ToJson for Dress {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        // Beside a style without colours of its own it is kept too, for when the elements are coloured again.
        let by = self.style == Style::Element || self.by != Fact::Role;
        o.field("style", &self.style).field_if(by, "by", &self.by.name());
        let (light, usual) = (&self.light, Shine::default());
        o.field_if(light.kind != usual.kind, "light", &light.kind);
        o.field_if(light.kind == Kind::Sun || light.sun != usual.sun, "sun", &light.sun);
        o.field_if(light.shadows != usual.shadows, "shadows", &light.shadows);
        o.field_if(self.lines.is_some(), "lines", &self.lines.unwrap_or_default());
        o.field_if(self.xray != XRAY, "xray", &self.xray);
        o.field_if(self.figures, "figures", &self.figures);
    }
}

impl FromJson for Dress {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let by = f.opt::<String>("by")?.map_or(Fact::Role, |name| Fact::named(&name));
        let was = f.opt::<String>("style").ok().flatten().and_then(|name| Style::was(&name));
        let (style, usual) = match was {
            Some((style, faces)) => (style, [faces, XRAY[1], XRAY[2]]),
            None => (f.or("style", Style::Model)?, XRAY),
        };
        let (light, xray) = (Shine::read(&f)?, f.or("xray", usual)?);
        if xray.iter().any(|n| !(0.0..=100.0).contains(n)) {
            return Err(Error::new("`xray` is [faces, white, depth], each from 0 to 100 percent"));
        }
        let lines = f.opt::<[f64; 2]>("lines")?;
        if lines.is_some_and(|px| px.iter().any(|n| !(0.0..=WIDEST).contains(n))) {
            return Err(Error::new("`lines` is [outline, edges] in px, each from 0 to 8"));
        }
        Ok(Self { style, by, light, lines, xray, figures: f.or("figures", false)? })
    }
}
