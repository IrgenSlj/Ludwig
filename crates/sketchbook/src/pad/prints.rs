//! The look a page prints in, in the session (V121, P2): what the sheet's settings show of the looks, and what a touch on
//! the page says of how a thing prints. The settings change a look by the row `print_look`, as a program does
//! ([`super::command::Command::Row`]). The pad's Sketch has none: its sheets print as drawn.

use super::Pad;
use crate::Point2;
use crate::taps::NEAR_PX;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::json::{Named, Out, ToJson};
use ludwig_book::layer::{Layer, LayerId};
use ludwig_book::legend;
use ludwig_book::model::SheetId;
use ludwig_book::placed;
use ludwig_book::prints::{Base, But, How, Of, Print, PrintDef};
use ludwig_book::starts::STARTS;
use ludwig_ops::modes::Mode;

/// The look a new page has.
pub(super) const BLACK: &str = STARTS[0];

/// The print looks as the page lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintsView {
    /// In the order they were made; each line with the name of what it is about.
    pub list: Vec<(Print, Vec<String>)>,
    /// The layer last touched on the active page, and how it prints there.
    pub touched: Option<Touched>,
    /// The layers of the active page that no longer tell apart in print, in words.
    pub alike: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Touched {
    pub layer: String,
    pub said: String,
}

impl Pad {
    /// Asks how what lies at a point of the screen prints, on the active page.
    pub(super) fn touch_print(&mut self, at: Point2) {
        let (p, px) = (self.view.to_sheet(at), 1.0 / self.view.px_per_unit);
        let sheet = self.book.sheet(&self.sheet);
        let within = |reach: f64| sheet.and_then(|s| placed::at(&self.book, s, p, reach * px));
        let item = within(NEAR_PX).or_else(|| within(self.places.hand().reach_px()));
        let layer = item.and_then(|i| self.book.layer_of(i)).map(Layer::id);
        if layer.is_none() {
            let why =
                if item.is_some() { "it lies on no layer, so it prints as the rest" } else { "nothing lies there" };
            self.refuse(why.into());
        }
        self.touched = layer.map(|layer| (self.sheet.clone(), layer));
        self.changed.chrome = true;
    }

    /// What the settings show; `None` in the pad.
    pub(super) fn prints_view(&self) -> Option<PrintsView> {
        if !LUDWIG || self.mode == Mode::Sketch {
            return None;
        }
        let names = |def: &PrintDef| def.but.iter().map(|b| self.about(&b.of)).collect();
        let list = self.book.live_prints().map(|p| (p.clone(), names(&p.def))).collect();
        let sheet = self.book.sheet(&self.sheet);
        let alike = sheet.zip(self.book.print_on(&self.sheet)).and_then(|(s, p)| legend::alike(&self.book, s, p));
        Some(PrintsView { list, alike, touched: self.touched.as_ref().and_then(|(on, layer)| self.told(on, layer)) })
    }

    fn about(&self, of: &Of) -> String {
        match of {
            Of::Layer(id) => self.book.layer(id).map_or_else(String::new, |l| l.def.name.clone()),
            Of::Kind(kind) => format!("Every {}", kind.name()),
        }
    }

    /// How a layer prints on the page, and what says so.
    fn told(&self, on: &SheetId, layer: &LayerId) -> Option<Touched> {
        let layer = self.book.live_layers().find(|l| l.meta.id == layer.0).filter(|_| *on == self.sheet)?;
        let name = &layer.def.name;
        let how = |colour: &Option<_>| if colour.is_some() { "in a colour of its own" } else { "as drawn" };
        let said = match self.book.print_on(on).map(|p| (&p.def, p.line(layer))) {
            None => format!("{name} prints as drawn, as all of the page does"),
            Some((_, Some(But { of: Of::Layer(_), colour }))) => {
                format!("{name} prints {}, by its own line", how(colour))
            }
            Some((_, Some(But { of, colour }))) => {
                format!("{name} prints {}, by the line {}", how(colour), self.about(of))
            }
            Some((def, None)) => {
                let base = match def.base {
                    Base::Black => "in black",
                    Base::Grey => "in grey",
                    Base::Drawn => "as drawn",
                };
                format!("{name} prints {base}, as the rest does")
            }
        };
        Some(Touched { layer: layer.meta.id.clone(), said })
    }
}

/// A look as the settings read it: `{"id", "name", "rest", "but": [{"layer" | "kind", "colour", "name"}]}`.
struct Look<'a>(&'a (Print, Vec<String>));
struct Line<'a>(&'a But, &'a String);

impl ToJson for Line<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match &self.0.of {
            Of::Layer(id) => o.field("layer", &id.0),
            Of::Kind(kind) => o.field("kind", kind),
        }
        .field("colour", &How(Some(self.0.colour)))
        .field("name", self.1);
    }
}

impl ToJson for Look<'_> {
    fn write(&self, out: &mut Out) {
        let (print, names) = self.0;
        let but: Vec<Line> = print.def.but.iter().zip(names).map(|(b, n)| Line(b, n)).collect();
        out.obj()
            .field("id", &print.meta.id)
            .field("name", &print.def.name)
            .field("rest", &print.def.base)
            .field("but", &but);
    }
}

impl ToJson for Touched {
    fn write(&self, out: &mut Out) {
        out.obj().field("layer", &self.layer).field("said", &self.said);
    }
}

impl ToJson for PrintsView {
    fn write(&self, out: &mut Out) {
        let list: Vec<Look> = self.list.iter().map(Look).collect();
        out.obj()
            .field("list", &list)
            .field("touched", &self.touched)
            .field("alike", &self.alike)
            .field("starts", &STARTS.to_vec());
    }
}
