//! Place view by pick and by call: a figure shown on the page at 1:N, its middle where it is put (PLAN L3). A figure
//! is a sheet on a plane, in model mm (decision "The project is a book, and a page shows a figure through a placed
//! view"); the view only names it, so each view of it follows every change.

use crate::refs::{Ref, TOL};
use crate::tool::{picked, target};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{Body, Sheet, SheetId, View};
use ludwig_book::placed;
use ludwig_book::scale::USUAL;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

const NO_FIGURE: &str = "the book has no figure yet: a sheet drawn in model mm";
const NOT_PAPER: &str = "a view lies on paper with no scale of its own, as the scale is the view's";
const NO_SCALE: &str = "type the scale: the N of 1:N, above zero";

/// The view and its place, on one undo step.
fn edits(cx: &mut Cx, figure: &Sheet, scale: f64, at: Point2) -> Vec<Edit> {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let body = Body::View(View { of: figure.id(), scale, without: vec![] });
    let place = placed::centred(figure, scale, at);
    vec![
        Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen: cx.style.pen, layer: cx.layer.clone(), body },
        Edit::Place { sheet: cx.sheet.clone(), id, place },
    ]
}

fn on_paper(cx: &Cx) -> Result<(), &'static str> {
    cx.active().filter(|s| placed::holds_views(&s.head.anchor)).map(drop).ok_or(NOT_PAPER)
}

/// `{"figure": sheet id, "scale": N, "middle": ref}`: the figure at 1:N, the middle of what it shows at a point.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let name: String = fields.req("figure").map_err(|e| e.to_string())?;
    let scale: f64 = fields.req("scale").map_err(|e| e.to_string())?;
    let middle: Ref = fields.req("middle").map_err(|e| e.to_string())?;
    on_paper(cx)?;
    let book = cx.book;
    let figure = placed::figures(book).find(|s| s.id() == SheetId(name.clone())).ok_or_else(|| {
        let known: Vec<String> = placed::figures(book).map(|s| s.id().0).collect();
        if known.is_empty() { NO_FIGURE.into() } else { format!("{name} is not a figure; one of {}", known.join(", ")) }
    })?;
    if !(scale.is_finite() && scale > 0.0) {
        return Err(NO_SCALE.into());
    }
    let at = crate::call::curves(cx).resolve(&middle, TOL).ok_or("middle does not resolve on the sheet's curves")?;
    Ok(edits(cx, figure, scale, at))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(PlaceView { which: 0, count: 0, scale: Some(USUAL), hover: None })
}

/// One pick puts the figure's middle on the page; Tab takes the next figure, a number its scale.
struct PlaceView {
    /// The figure to show, by its place among the book's; how many there were when last looked.
    which: usize,
    count: usize,
    scale: Option<f64>,
    hover: Option<Point2>,
}

impl PlaceView {
    fn choose(&mut self, at: Point2, place: bool, cx: &mut Cx) -> Outcome {
        self.count = placed::figures(cx.book).count();
        self.which = self.which.checked_rem(self.count).unwrap_or(0);
        let book = cx.book;
        let ready = on_paper(cx)
            .and_then(|()| placed::figures(book).nth(self.which).ok_or(NO_FIGURE))
            .and_then(|figure| self.scale.map(|n| (figure, n)).ok_or(NO_SCALE));
        let (figure, scale) = match ready {
            Ok(ready) => ready,
            Err(message) if place => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let (curves, hit) = target(at, cx, None, &[]);
        let (at, _) = picked(at, &curves, hit.as_ref());
        if place {
            return Outcome::commit(edits(cx, figure, scale, at));
        }
        let view = View { of: figure.id(), scale, without: vec![] };
        let mut parts = placed::parts(book, &view, placed::centred(figure, scale, at), cx.style.pen, None);
        parts.extend(hit.map(|s| crate::mark::mark(&s, cx.units_per_px)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Tool for PlaceView {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => {
                self.hover = None;
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Text { text, .. } => {
                self.scale = json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n > 0.0);
            }
            Act::Cycle => {
                self.count = placed::figures(cx.book).count();
                self.which = (self.which + 1).checked_rem(self.count).unwrap_or(0);
            }
            _ => return Outcome::default(),
        }
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.which, self.count]), ..Status::default() }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
