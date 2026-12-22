//! The look a page prints in, in the session (V121, P2): what the sheet's settings show of the looks, the commands that
//! change them, and what a touch on the page says of how a thing prints. The pad's Sketch has none: its sheets print as
//! drawn.

use super::Pad;
use super::command::PadError;
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Named, Out, ToJson};
use ludwig_book::layer::{Layer, LayerId};
use ludwig_book::model::SheetId;
use ludwig_book::placed;
use ludwig_book::prints::{Base, But, How, Of, Print, PrintDef};
use ludwig_ops::modes::Mode;

/// The look a new page has, and the one that is grey when it is made.
pub(super) const BLACK: &str = "Black";
const GREY: &str = "Grey";

/// How far from a line a touch still finds it, screen px.
const REACH_PX: f64 = 6.0;

/// The print looks as the page lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintsView {
    /// In the order they were made; each line with the name of what it is about.
    pub list: Vec<(Print, Vec<String>)>,
    /// The layer last touched on the active page, and how it prints there.
    pub touched: Option<Touched>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Touched {
    pub layer: String,
    pub said: String,
}

/// What a command changes of a look; what is absent stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reprint {
    pub name: Option<String>,
    pub rest: Option<Base>,
    pub line: Option<(Of, How)>,
}

impl Pad {
    /// Prints a page in the look of that name, or as drawn. One not there yet is made as the page's own is, or black; a
    /// new Grey is grey.
    pub(super) fn print_in(&mut self, sheet: &str, look: Option<String>) -> Result<(), PadError> {
        let sheet = self.live_sheet(sheet)?.id();
        let Some(name) = look else {
            return self.commit_or_refuse(vec![Edit::PrintIn { sheet, print: None }]);
        };
        let mut edits = Vec::new();
        let print = match self.book.print_named(&name, None) {
            Some(print) => print.id(),
            None => {
                let own = self.book.print_on(&sheet).map(|p| p.def.clone());
                let mut def = own.unwrap_or(PrintDef { name: String::new(), base: Base::Black, but: Vec::new() });
                if [BLACK, GREY].contains(&&*name) {
                    def =
                        PrintDef { base: if name == GREY { Base::Grey } else { Base::Black }, but: Vec::new(), ..def };
                }
                def.name = name.trim().to_owned();
                let id = self.ids.print(&self.book);
                edits.push(Edit::AddPrint { id: id.clone(), def });
                id
            }
        };
        edits.push(Edit::PrintIn { sheet, print: Some(print) });
        self.commit_or_refuse(edits)
    }

    pub(super) fn set_print(&mut self, look: &str, change: Reprint) -> Result<(), PadError> {
        let Some(print) = self.book.live_prints().find(|p| p.meta.id == look) else {
            return Err(PadError::Invalid("no such print look"));
        };
        let (id, mut def) = (print.id(), print.def.clone());
        if let Some(name) = change.name {
            def.name = name.trim().to_owned();
            if self.book.print_named(&def.name, Some(&id)).is_some() {
                return Err(PadError::Invalid("another print look has that name"));
            }
        }
        def.base = change.rest.unwrap_or(def.base);
        if let Some((of, how)) = change.line {
            def.say(of, how);
        }
        if def == print.def {
            return Ok(());
        }
        self.commit_or_refuse(vec![Edit::SetPrint { id, def }])
    }

    /// Asks how what lies at a point of the screen prints, on the active page.
    pub(super) fn touch_print(&mut self, at: Point2) {
        let (p, reach) = (self.view.to_sheet(at), REACH_PX / self.view.px_per_unit);
        let item = self.book.sheet(&self.sheet).and_then(|s| placed::at(&self.book, s, p, reach));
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
        if self.mode == Mode::Sketch {
            return None;
        }
        let names = |def: &PrintDef| def.but.iter().map(|b| self.about(&b.of)).collect();
        let list = self.book.live_prints().map(|p| (p.clone(), names(&p.def))).collect();
        Some(PrintsView { list, touched: self.touched.as_ref().and_then(|(on, layer)| self.told(on, layer)) })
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
        out.obj().field("list", &list).field("touched", &self.touched);
    }
}
