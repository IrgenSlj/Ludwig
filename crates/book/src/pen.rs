//! How a mark is made: the medium, the nib size, the line's dash and an optional colour.
//!
//! These are values: tools make marks with a [`Pen`], items store its parts, and [`crate::paint`] turns them into
//! colours and geometry.

use crate::burn::Burn;
use crate::json::{self, Error, FromJson, Out, ToJson, Value, names};
use crate::light::Light;

/// A drawing medium: how input becomes a line, and the ink it draws in unless the pen is given a colour. Its numbers
/// are one record each in [`crate::media`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Medium {
    /// Pencil: pressure sets width, tilt widens it. Graphite unless given a colour. Thinking; proposals in ochre,
    /// corrections in red.
    #[default]
    Pencil,
    /// Ballpoint: thin, slight pressure. Notes to the team.
    Pen,
    /// Technical pen: constant width. Clean notes, hand dimensions.
    TechnicalPen,
    /// Pressure and speed set width, sharp taper. Emphasis.
    Brush,
    /// Broad and steady. Zones.
    Marker,
    /// A stick of chalk: it stays on the peaks of the paper, and the harder it is pressed the more of them it finds.
    Chalk,
    /// A stick of soft pastel: thick, it fills the paper and covers what is there.
    Pastel,
    /// A stick of charcoal: thin and dark, it goes on in one breath.
    Charcoal,
    /// Ink thinned with water, on a wet brush: washes run together while they are wet, and dry with a dark rim.
    InkWash,
    /// Coffee, on the same brush.
    Coffee,
    /// Watercolour, on the same brush: of a colour that the palette mixed.
    Watercolour,
    /// A can of spray paint: the longer it stays the more it leaves, and its size is how far away it is held.
    Spray,
    /// Oil, thick and wet: what is laid over it mixes with it.
    Oil,
    /// Acrylic: thinner, and dry when the next stroke comes.
    Acrylic,
    /// Oil from the blade of a palette knife, which also moves what lies there.
    Knife,
    /// Ink from a brush of soft hair, which spreads under the hand.
    Hair,
    /// Ink from a flat brush of stiff bristles.
    Bristle,
}

impl Medium {
    pub const ALL: [Medium; 17] = [
        Medium::Pencil,
        Medium::Pen,
        Medium::TechnicalPen,
        Medium::Brush,
        Medium::Marker,
        Medium::Chalk,
        Medium::Pastel,
        Medium::Charcoal,
        Medium::InkWash,
        Medium::Coffee,
        Medium::Watercolour,
        Medium::Spray,
        Medium::Oil,
        Medium::Acrylic,
        Medium::Knife,
        Medium::Hair,
        Medium::Bristle,
    ];
}

names!(Medium {
    Pencil: "pencil",
    Pen: "pen",
    TechnicalPen: "technical_pen",
    Brush: "brush",
    Marker: "marker",
    Chalk: "chalk",
    Pastel: "pastel",
    Charcoal: "charcoal",
    InkWash: "ink_wash",
    Coffee: "coffee",
    Watercolour: "watercolour",
    Spray: "spray",
    Oil: "oil",
    Acrylic: "acrylic",
    Knife: "knife",
    Hair: "hair",
    Bristle: "bristle"
});

/// The colour pencil's own ink, red, while it was a medium of its own.
const RED: Colour = Colour(0xa8_4a2c);

/// A medium as former books named it, some of which were a colour of another medium. The colour pencil was a medium
/// until it folded into the pencil (E4); its lines read as the pencil's in their colour.
const FORMER: [(&str, Medium, Option<Colour>); 6] = [
    ("graphite", Medium::Pencil, None),
    ("fineliner", Medium::TechnicalPen, None),
    ("blue_pen", Medium::Pen, None),
    ("ochre", Medium::Pencil, Some(Colour(0x8f_661a))),
    ("red_pencil", Medium::Pencil, Some(RED)),
    ("colour_pencil", Medium::Pencil, Some(RED)),
];

/// A medium as a book names it, with the colour a former name implied. Read through this, a book written before the
/// media were renamed draws as it did (a colour pencil line as the pencil's, 7% wider); it is written back under the
/// current names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredMedium(pub Medium, pub Option<Colour>);

impl StoredMedium {
    /// The medium and the colour to draw in: the item's own colour wins over one its former name implied.
    pub fn with(self, colour: Option<Colour>) -> (Medium, Option<Colour>) {
        (self.0, colour.or(self.1))
    }
}

impl FromJson for StoredMedium {
    fn read(v: &Value) -> Result<Self, Error> {
        if let Ok(m) = Medium::read(v) {
            return Ok(StoredMedium(m, None));
        }
        let name = String::read(v)?;
        FORMER
            .iter()
            .find(|(n, ..)| *n == name)
            .map(|&(_, m, c)| StoredMedium(m, c))
            .ok_or_else(|| Error::new("not a medium"))
    }
}

/// A nib's size: a factor on its medium's width, kept in thousandths so a pen stays `Eq`. Written as the factor;
/// the three sizes it once was read as their factors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Size(u32);

impl Size {
    pub const FINE: Size = Size(550);
    pub const MEDIUM: Size = Size(1000);
    pub const BOLD: Size = Size(1900);
    /// The stops a size steps through: quarter octaves (2^(k/4) for k = -12..=16, rounded to thousandths) from
    /// an eighth of the medium's width to sixteen times it. Any size in that range is kept as given, and a wheel turns
    /// through them all ([`Size::at`]).
    pub const LADDER: [Size; 29] = [
        Size(125),
        Size(149),
        Size(177),
        Size(210),
        Size(250),
        Size(297),
        Size(354),
        Size(420),
        Size(500),
        Size(595),
        Size(707),
        Size(841),
        Size(1000),
        Size(1189),
        Size(1414),
        Size(1682),
        Size(2000),
        Size(2378),
        Size(2828),
        Size(3364),
        Size(4000),
        Size(4757),
        Size(5657),
        Size(6727),
        Size(8000),
        Size(9514),
        Size(11314),
        Size(13454),
        Size(16000),
    ];

    /// The size of a factor, rounded to thousandths; none outside the ladder's range.
    pub fn new(factor: f64) -> Option<Size> {
        let (lo, hi) = (Self::LADDER[0].0, Self::LADDER[Self::LADDER.len() - 1].0);
        let milli = (factor * 1000.0).round();
        (milli >= f64::from(lo) && milli <= f64::from(hi)).then_some(Size(milli as u32))
    }

    pub fn factor(self) -> f64 {
        f64::from(self.0) / 1000.0
    }

    /// Where this size stands on the ladder, in stops from its thin end: between two stops, as far on as it is wider.
    pub fn place(self) -> f64 {
        let l = &Self::LADDER;
        let above = l.partition_point(|s| *s <= self).min(l.len() - 1);
        let (a, b) = (l[above - 1].0, l[above].0);
        (above - 1) as f64 + f64::from(self.0 - a) / f64::from(b - a)
    }

    /// The size at a place on the ladder ([`Size::place`]); past an end, the end.
    pub fn at(place: f64) -> Size {
        let l = &Self::LADDER;
        let place = place.max(0.0).min((l.len() - 1) as f64);
        let below = (place as usize).min(l.len() - 2);
        let (a, b) = (f64::from(l[below].0), f64::from(l[below + 1].0));
        Size((a + (b - a) * (place - below as f64)).round() as u32)
    }

    /// The next ladder stop above (`up`) or below this size; past the end, the end.
    pub fn step(self, up: bool) -> Size {
        let l = &Self::LADDER;
        let next = if up { l.iter().find(|s| **s > self) } else { l.iter().rev().find(|s| **s < self) };
        *next.unwrap_or(if up { &l[l.len() - 1] } else { &l[0] })
    }

    /// A quantity the three former sizes set, at any size: straight lines through its values at fine, medium and
    /// bold, carried on past them.
    pub fn through(self, fine: f64, medium: f64, bold: f64) -> f64 {
        let (f, b, x) = (Size::FINE.factor(), Size::BOLD.factor(), self.factor());
        if x <= 1.0 {
            medium + (x - 1.0) * (medium - fine) / (1.0 - f)
        } else {
            medium + (x - 1.0) * (bold - medium) / (b - 1.0)
        }
    }
}

impl Default for Size {
    fn default() -> Self {
        Size::MEDIUM
    }
}

impl ToJson for Size {
    fn write(&self, out: &mut Out) {
        out.float(self.factor());
    }
}

impl FromJson for Size {
    fn read(v: &Value) -> Result<Self, Error> {
        if let Value::Str(name) = v {
            return [("fine", Size::FINE), ("medium", Size::MEDIUM), ("bold", Size::BOLD)]
                .iter()
                .find(|(n, _)| n == name)
                .map(|&(_, s)| s)
                .ok_or_else(|| Error::new("a size is a number, or fine, medium or bold"));
        }
        Size::new(f64::read(v)?).ok_or_else(|| Error::new("a size is from 0.125 to 16"))
    }
}

/// A mark's opacity, 10 to 100 percent. A translucent mark covers its paper once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Opacity(u8);

impl Default for Opacity {
    fn default() -> Self {
        Self::FULL
    }
}

impl Opacity {
    pub const FULL: Opacity = Opacity(100);

    /// From a fraction, to the nearest percent: `None` outside 0.1 to 1.
    pub fn new(fraction: f64) -> Option<Opacity> {
        let percent = fraction * 100.0 + 0.5;
        (10.0..101.0).contains(&percent).then_some(Opacity(percent as u8))
    }

    pub fn fraction(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// The mark's alpha channel.
    pub fn alpha(self) -> u8 {
        ((255 * u32::from(self.0) + 50) / 100) as u8
    }
}

impl ToJson for Opacity {
    fn write(&self, out: &mut Out) {
        out.float(self.fraction());
    }
}

impl FromJson for Opacity {
    fn read(v: &Value) -> Result<Self, Error> {
        Opacity::new(f64::read(v)?).ok_or_else(|| Error::new("an opacity is from 0.1 to 1"))
    }
}

/// How a line is broken. Lengths follow the line's width, so a dash looks the same at any size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
    /// One with lengths of its own (V240), in hundredths of the line's width: a line of 0 is none, between gaps with or
    /// without a dot. [`Dash::with`] makes it, and gives one of the others where the lengths are theirs.
    Own {
        line: u16,
        gap: u16,
        dot: bool,
    },
    /// One made by hand of a few pieces, each as strong as one likes (V282).
    Made(crate::dash::Made),
}

impl Dash {
    /// Those with their usual lengths.
    pub const ALL: [Dash; 4] = [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::DashDot];

    pub fn is_solid(&self) -> bool {
        *self == Dash::Solid
    }
}

/// An opaque colour as `0xRRGGBB`, written `"#rrggbb"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour(pub u32);

impl Colour {
    /// Parses `#rrggbb` (the `#` optional).
    pub fn parse(s: &str) -> Option<Colour> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16).ok().map(Colour)
    }
}

impl std::fmt::Display for Colour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.0 & 0xff_ffff)
    }
}

impl ToJson for Colour {
    fn write(&self, out: &mut Out) {
        out.str(&self.to_string());
    }
}

impl FromJson for Colour {
    fn read(v: &Value) -> Result<Self, Error> {
        let s = String::read(v)?;
        Colour::parse(&s).ok_or_else(|| Error::new("a colour is written #rrggbb"))
    }
}

/// What a hatch draws on its boundary (H10): nothing, or a line at the pen's size in the medium's own colour
/// (`Ink(None)`) or another; `Alone` is such a line round a hatch without a fill, so that neither fill nor outline is no
/// state there is (V281). Written `"none"`, `"medium"` or `"#rrggbb"`, and `"alone medium"`. Only a hatch keeps one
/// ([`crate::model::Body::keeps`]); its fill is the pen's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Outline {
    #[default]
    None,
    Ink(Option<Colour>),
    Alone(Option<Colour>),
}

impl Outline {
    /// The colour of the line, where there is one.
    pub fn line(self) -> Option<Option<Colour>> {
        match self {
            Outline::None => None,
            Outline::Ink(c) | Outline::Alone(c) => Some(c),
        }
    }

    /// The same with its line in `colour`, or without a line; a hatch without a fill keeps its line.
    fn drawn(self, to: Outline) -> Outline {
        match (self, to) {
            (Outline::Alone(_), Outline::Ink(c)) => Outline::Alone(c),
            (Outline::Alone(_), Outline::None) => self,
            _ => to,
        }
    }
}

/// What an outline without a fill says before its colour.
const ALONE: &str = "alone ";

impl ToJson for Outline {
    fn write(&self, out: &mut Out) {
        match self {
            Outline::None => out.str("none"),
            Outline::Ink(None) => out.str("medium"),
            Outline::Ink(Some(c)) => c.write(out),
            Outline::Alone(None) => out.str("alone medium"),
            Outline::Alone(Some(c)) => out.str(&[ALONE, &c.to_string()].concat()),
        }
    }
}

impl FromJson for Outline {
    fn read(v: &Value) -> Result<Self, Error> {
        let said = String::read(v)?;
        let (alone, line) = said.strip_prefix(ALONE).map_or((false, said.as_str()), |line| (true, line));
        let colour = match line {
            "none" if !alone => return Ok(Outline::None),
            "medium" => None,
            s => Some(Colour::parse(s).ok_or_else(|| Error::new("an outline is none, medium or #rrggbb"))?),
        };
        Ok(if alone { Outline::Alone(colour) } else { Outline::Ink(colour) })
    }
}

/// Everything about how a new mark is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    pub medium: Medium,
    pub size: Size,
    pub dash: Dash,
    /// Replaces the medium's colour; a hatch's fill.
    pub colour: Option<Colour>,
    pub opacity: Opacity,
    /// A hatch's outline.
    pub outline: Outline,
    /// A line that is a tube or a strip of light.
    pub light: Option<Light>,
    /// A line or a solid area that a laser cuts, scores or engraves.
    pub burn: Option<Burn>,
    /// A stroke of a rubber: it takes away the paint of the sticks below it on its layer, and leaves none.
    pub rubs: bool,
}

/// One change to a pen: what a value key or a shortcut sets, and what a selection takes from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Colour(Option<Colour>),
    Opacity(Opacity),
    Outline(Outline),
    /// No fill, so that what lies under a hatch shows; one without an outline gets one in the colour it was filled with.
    Bare,
    /// The fill and the outline trade colours (X); with no outline there is nothing to trade.
    Swap,
    /// The medium's own colour for the fill and an outline (D).
    Defaults,
}

impl Change {
    pub fn apply(self, pen: Pen) -> Pen {
        match self {
            Change::Colour(colour) => {
                let outline = if let Outline::Alone(line) = pen.outline { Outline::Ink(line) } else { pen.outline };
                Pen { colour, outline, ..pen }
            }
            Change::Bare => Pen { outline: Outline::Alone(pen.outline.line().unwrap_or(pen.colour)), ..pen },
            Change::Opacity(opacity) => Pen { opacity, ..pen },
            Change::Outline(outline) => Pen { outline: pen.outline.drawn(outline), ..pen },
            Change::Swap => match pen.outline {
                Outline::Ink(c) => Pen { colour: c, outline: Outline::Ink(pen.colour), ..pen },
                Outline::Alone(c) => Pen { colour: c, outline: Outline::None, ..pen },
                Outline::None => pen,
            },
            Change::Defaults => Pen { colour: None, outline: Outline::Ink(None), ..pen },
        }
    }
}

impl ToJson for Pen {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("medium", &self.medium)
            .field("size", &self.size)
            .field("dash", &self.dash)
            .field("colour", &self.colour)
            .field_if(self.opacity != Opacity::FULL, "opacity", &self.opacity)
            .field_if(self.outline != Outline::None, "outline", &self.outline)
            .field_if(self.light.is_some(), "light", &self.light)
            .field_if(self.burn.is_some(), "burn", &self.burn)
            .field_if(self.rubs, "rubs", &self.rubs);
    }
}

impl FromJson for Pen {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = json::Fields::of(v)?;
        let (medium, colour) = f.req::<StoredMedium>("medium")?.with(f.opt("colour")?);
        Ok(Self {
            medium,
            size: f.req("size")?,
            dash: f.or("dash", Dash::Solid)?,
            colour,
            opacity: f.or("opacity", Opacity::FULL)?,
            outline: f.or("outline", Outline::None)?,
            light: f.opt("light")?,
            burn: f.opt("burn")?,
            rubs: f.or("rubs", false)?,
        })
    }
}

/// Text height on screen at the zoom the note is made, px: 13, 18 and 28 at the three former sizes, never under 6.
pub fn em_px(size: Size) -> f64 {
    size.through(13.0, 18.0, 28.0).max(6.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hatch_without_a_fill_always_has_its_outline() {
        let red = Some(Colour(0xa8_4a2c));
        let filled = Pen { colour: red, ..Pen::default() };
        let bare = Change::Bare.apply(filled);
        assert_eq!(bare.outline, Outline::Alone(red), "one that had none gets it in the colour of the fill");
        assert_eq!(Change::Bare.apply(Pen { outline: Outline::Ink(None), ..filled }).outline, Outline::Alone(None));
        assert_eq!(Change::Outline(Outline::None).apply(bare), bare, "neither fill nor outline is no hatch");
        assert_eq!(Change::Outline(Outline::Ink(None)).apply(bare).outline, Outline::Alone(None));
        let again = Change::Colour(None).apply(bare);
        assert_eq!((again.colour, again.outline), (None, Outline::Ink(red)), "a colour fills it again");
        assert_eq!(Change::Swap.apply(bare), filled, "X: the line's colour is the fill's");
    }

    #[test]
    fn x_trades_fill_and_outline_and_d_sets_the_medium_colour_to_both() {
        let red = Some(Colour(0xa8_4a2c));
        let pen = Pen { colour: red, outline: Outline::Ink(None), ..Pen::default() };
        let swapped = Change::Swap.apply(pen);
        assert_eq!((swapped.colour, swapped.outline), (None, Outline::Ink(red)));
        assert_eq!(Change::Swap.apply(swapped), pen, "twice is no change");
        let bare = Pen { colour: red, ..Pen::default() };
        assert_eq!(Change::Swap.apply(bare), bare, "no outline, nothing to trade");
        let d = Change::Defaults.apply(bare);
        assert_eq!((d.colour, d.outline), (None, Outline::Ink(None)));
        for o in [Outline::None, Outline::Ink(None), Outline::Ink(red), Outline::Alone(None), Outline::Alone(red)] {
            assert_eq!(json::from_str::<Outline>(&json::to_string(&o)), Ok(o));
        }
    }

    #[test]
    fn colours_read_and_write_as_hex() {
        assert_eq!(Colour::parse("#A84A2C"), Some(Colour(0xa8_4a2c)));
        assert_eq!(Colour::parse("a84a2c"), Some(Colour(0xa8_4a2c)));
        assert_eq!(Colour::parse("#a84a2"), None);
        assert_eq!(Colour::parse("#a84a2g"), None);
        assert_eq!(json::to_string(&Colour(0x00_0a0b)), "\"#000a0b\"");
        assert_eq!(json::from_str::<Colour>("\"#2b4c8c\""), Ok(Colour(0x2b_4c8c)));
        assert!(json::from_str::<Colour>("\"blue\"").is_err());
    }

    #[test]
    fn sizes_climb_in_quarter_octaves_and_read_as_numbers_or_their_former_names() {
        let quarter = 2f64.sqrt().sqrt();
        let mut x = 0.125;
        for stop in Size::LADDER {
            assert_eq!(Size::new(x), Some(stop), "{x}");
            x *= quarter;
        }
        assert_eq!(Size::new(0.1), None);
        assert_eq!(Size::new(16.0004), Some(Size::LADDER[28]), "rounded to thousandths");
        assert_eq!(json::from_str::<Size>("1.5"), Ok(Size(1500)));
        assert_eq!(json::from_str::<Size>("2"), Ok(Size(2000)));
        assert_eq!(json::from_str::<Size>(r#""bold""#), Ok(Size::BOLD));
        assert!(json::from_str::<Size>("20").is_err());
        assert!(json::from_str::<Size>(r#""huge""#).is_err());
        assert_eq!(json::to_string(&Size::LADDER[13]), "1.189");
        assert_eq!(json::to_string(&Size::MEDIUM), "1.0");
    }

    #[test]
    fn every_size_has_its_place_between_two_stops() {
        for m in 125..=16_000 {
            assert_eq!(Size::at(Size(m).place()), Size(m));
        }
        for (i, stop) in Size::LADDER.into_iter().enumerate() {
            assert_eq!((stop.place(), Size::at(i as f64)), (i as f64, stop));
        }
        assert_eq!(Size::at(12.5), Size(1095), "as far on as it is wider");
        assert_eq!((Size::at(-3.0), Size::at(40.0)), (Size(125), Size(16_000)), "past an end, the end");
        assert_eq!(Size::at(f64::NAN), Size(125));
    }

    #[test]
    fn former_media_names_read_as_the_medium_and_colour_they_drew() {
        let pen = |s: &str| json::from_str::<Pen>(s).unwrap();
        let was = |m: &str| pen(&format!(r#"{{"medium":"{m}","size":"fine"}}"#));
        assert_eq!(was("graphite").size, Size::FINE);
        assert_eq!(was("graphite").medium, Medium::Pencil);
        assert_eq!((was("blue_pen").medium, was("blue_pen").colour), (Medium::Pen, None));
        assert_eq!((was("red_pencil").medium, was("red_pencil").colour), (Medium::Pencil, Some(RED)));
        assert_eq!((was("colour_pencil").medium, was("colour_pencil").colour), (Medium::Pencil, Some(RED)));
        assert_eq!((was("ochre").medium, was("ochre").colour), (Medium::Pencil, Some(Colour(0x8f_661a))));
        let own = pen(r##"{"medium":"ochre","size":"fine","colour":"#32a852"}"##);
        assert_eq!(own.colour, Some(Colour(0x32_a852)), "a colour of its own wins");
        assert_eq!(
            json::to_string(&was("fineliner")),
            r#"{"medium":"technical_pen","size":0.55,"dash":"solid","colour":null}"#
        );
        assert!(json::from_str::<Pen>(r#"{"medium":"crayon","size":"fine"}"#).is_err());
    }

    #[test]
    fn opacity_is_a_percent_written_only_when_not_full() {
        assert_eq!(Opacity::new(0.6), Some(Opacity(60)));
        assert_eq!(Opacity::new(0.096), Some(Opacity(10)), "to the nearest percent");
        assert_eq!((Opacity::new(0.09), Opacity::new(1.01), Opacity::new(f64::NAN)), (None, None, None));
        assert_eq!((Opacity(40).alpha(), Opacity::FULL.alpha()), (102, 255));
        let pen = Pen { opacity: Opacity(40), ..Pen::default() };
        let text = json::to_string(&pen);
        assert!(text.ends_with(r#","opacity":0.4}"#), "{text}");
        assert_eq!(json::from_str::<Pen>(&text), Ok(pen));
        assert!(!json::to_string(&Pen::default()).contains("opacity"));
        assert!(json::from_str::<Pen>(r#"{"medium":"pen","size":1,"opacity":0}"#).is_err());
    }
}
