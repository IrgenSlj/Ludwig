//! Place view by pick and by call: a figure shown on the page at 1:N, its middle where it is put (PLAN L3). A figure
//! is a sheet on a plane, in model mm (decision "The project is a book, and a page shows a figure through a placed
//! view"); the view only names it, so each view of it follows every change. It may show a part of the figure alone: a box
//! dragged over a placed one, or `within` in the call.

use crate::fields;
use crate::refs::{Ref, TOL};
use crate::tool::{picked, target};
use ludwig_book::edit::Edit;
use ludwig_book::family::mm;
use ludwig_book::hit::{Bounds, Window};
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{Body, Item, ItemId, Rect, Sheet, SheetId, View};
use ludwig_book::paint::{self, SELECT};
use ludwig_book::placed;
use ludwig_book::scale::USUAL;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::PLACE_VIEW, tool, Call::new(call, r#"{"figure":"plan","scale":50,"middle":[105,150]}"#));

/// What a program writes to call `place_view`.
pub(crate) const TAKES: Takes = Takes {
    id: "place_view",
    fields: &[
        (
            "figure",
            r#"{"type":"string","minLength":1,"description":"The id of a sheet whose units are model_mm. The view shows it and follows its changes."}"#,
        ),
        fields::SCALE,
        fields::MIDDLE,
        (
            "within",
            r#"{"type":["array","null"],"items":{"type":"number"},"minItems":4,"maxItems":4,"description":"Only this part of the figure: a box [least x, least y, most x, most y] in its model mm, as a measurement gives it. With view, given alone with it: that placed view shows this part, null all of it again."}"#,
        ),
        (
            "titled",
            r#"{"type":"boolean","description":"Whether the figure's name and the scale are written under what the view shows, and follow both. Omit for true on a new view."}"#,
        ),
        fields::VIEW,
    ],
};

const NO_FIGURE: &str = "the book has no figure yet: a sheet drawn in model mm";
const NOT_PAPER: &str = "a view lies on paper with no scale of its own, as the scale is the view's; edit_paper with the scale null makes a page so";
const NO_SCALE: &str = "type the scale: the N of 1:N, above zero";

/// The view and its place, on one undo step.
fn edits(cx: &mut Cx, figure: &Sheet, view: View, at: Point2) -> Vec<Edit> {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let place = placed::centred(cx.book, figure, &view, at);
    vec![
        Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen: cx.style.pen, layer: None, body: Body::View(view) },
        Edit::Place { sheet: cx.sheet.clone(), id, place },
    ]
}

/// What to say of a view that does not lie on its page whole: whoever places it by a call does not see it.
fn off_paper(cx: &Cx, figure: &Sheet, view: &View, at: Point2) -> Option<String> {
    let page = cx.active()?.head.rect?;
    let page = Bounds { min: page.min, max: page.max };
    let view = placed::shown(cx.book, figure, view, placed::centred(cx.book, figure, view, at))?;
    let how = match (page.contains(&view), page.overlaps(&view)) {
        (true, _) => return None,
        (_, true) => "partly off",
        _ => "off",
    };
    let said = |b: &Bounds| [b.min.x, b.min.y, b.max.x, b.max.y].map(mm).join(", ");
    Some(format!("the view lies {how} the page: it takes [{}] and the page is [{}]", said(&view), said(&page)))
}

fn on_paper(cx: &Cx) -> Result<(), &'static str> {
    cx.active().filter(|s| placed::holds_views(&s.head.anchor)).map(drop).ok_or(NOT_PAPER)
}

/// `{"figure": sheet id, "scale": N, "middle": ref, "within": [x0, y0, x1, y1], "titled": false}`: the figure at 1:N, or
/// only the part in that box of its own model mm, the middle of what it shows at a point, its name and scale under it unless
/// that is false. `{"view": id, "within", "titled"}` changes the part a placed one shows, where null shows all of it
/// again, and whether it has its title.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let within = fields.opt::<[f64; 4]>("within").map_err(|e| e.to_string())?.map(Rect::from);
    let titled = fields.opt::<bool>("titled").map_err(|e| e.to_string())?;
    if let Some(id) = fields.opt::<String>("view").map_err(|e| e.to_string())? {
        if ["figure", "scale", "middle"].iter().any(|k| args.get(k).is_some()) {
            return Err("`view` is given alone with `within` and `titled`".into());
        }
        let (sheet, id) = (cx.sheet.clone(), ItemId(id));
        let title = titled.map(|titled| Edit::TitleView { sheet: sheet.clone(), id: id.clone(), titled });
        let part = args.get("within").is_some() || title.is_none();
        return Ok(part.then_some(Edit::ShowWithin { sheet, id, within }).into_iter().chain(title).collect());
    }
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
    let view = View { within, titled: titled.unwrap_or(true), ..View::whole(figure.id(), scale) };
    let off = off_paper(cx, figure, &view, at);
    cx.notes.extend(off);
    Ok(edits(cx, figure, view, at))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(PlaceView { which: 0, count: 0, scale: Some(USUAL), hover: None, framing: None })
}

/// One pick puts the figure's middle on the page; Tab takes the next figure, a number its scale. A box dragged from a
/// placed one leaves only that part of it.
struct PlaceView {
    /// The figure to show, by its place among the book's; how many there were when last looked.
    which: usize,
    count: usize,
    scale: Option<f64>,
    hover: Option<Point2>,
    /// Where a press began on a placed view, and which: a drag from there frames it.
    framing: Option<(Point2, ItemId)>,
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
        let view = View { titled: true, ..View::whole(figure.id(), scale) };
        if place {
            return Outcome::commit(edits(cx, figure, view, at));
        }
        let mut parts =
            placed::parts(book, cx.print(), &view, placed::centred(book, figure, &view, at), cx.style.pen, None);
        parts.extend(hit.map(|s| crate::mark::mark(&s, cx.units_per_px)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }

    /// The box from where the press began, all of the figure shown under it until it is let go.
    fn frame(&self, to: Point2, keep: bool, cx: &mut Cx) -> Option<Outcome> {
        let (from, id) = self.framing.as_ref()?;
        let item = cx.active()?.item(id)?;
        if keep {
            let there = placed::onto(item).and_then(|onto| Some([onto.unapply(*from)?, onto.unapply(to)?]));
            let within = there.and_then(Bounds::of).map(|b| Rect { min: b.min, max: b.max });
            return Some(Outcome::commit(vec![Edit::ShowWithin { sheet: cx.sheet.clone(), id: id.clone(), within }]));
        }
        let Body::View(view) = &item.body else { return None };
        let whole = View { within: None, ..view.clone() };
        let mut parts = placed::parts(cx.book, cx.print(), &whole, item.place, cx.book.pen(item), None);
        parts.push(paint::window(
            &Window { from: *from, to: Point2::new(to.x.max(from.x), to.y) },
            cx.units_per_px,
            SELECT,
        ));
        Some(Outcome::draft(Draft { parts, hidden: vec![id.clone()] }))
    }
}

/// The topmost placed view whose figure lies at a point, seen there or not.
fn under(at: Point2, cx: &Cx) -> Option<ItemId> {
    let views = cx.active().map(placed::views).unwrap_or_default();
    let there = |item: &&Item| placed::whole(cx.book, item).is_some_and(|b| b.contains(&Bounds { min: at, max: at }));
    views.into_iter().rev().find(there).map(|item| ItemId(item.meta.id.clone()))
}

impl Tool for PlaceView {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.framing = under(p.at, cx).map(|id| (p.at, id));
                Outcome::default()
            }
            Event::End { p, tap } => {
                let framed = tap.is_none().then(|| self.frame(p.at, true, cx)).flatten();
                self.framing = None;
                framed.unwrap_or_else(|| self.choose(p.at, true, cx))
            }
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.frame(p.at, false, cx).unwrap_or_else(|| self.choose(p.at, false, cx))
            }
            Event::Cancel => {
                (self.hover, self.framing) = (None, None);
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

    fn talk(&self, at: &Where) -> Talk {
        let names: Vec<String> = placed::figures(at.book).map(|s| s.head.name.clone()).collect();
        if names.is_empty() {
            return Talk::new("No figure to show yet: New figure, in the sheets, makes one");
        }
        Talk::new("Pick where the middle of the figure goes · the number is the N of 1:N · drag a box over a placed one to show only that part")
            .of(&["figure"], "Figure", self.which.min(names.len() - 1), names)
            .number(&["scale"], "Scale", Number::scale(self.scale))
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
