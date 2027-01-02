//! A sheet's paper as the layers panel sets it: stock, size, edge, veil, and a page's scale. Each change is one undo
//! step, and the look a sheet is given becomes how the next sheet of its kind is cut. A new sheet lies in the frame
//! of the one under it, so a trace laid over a 1:50 plan measures at 1:50.

use super::Pad;
use super::command::PadError;
use super::prefs::{Blank, SKETCH_VEIL};
use super::prints::BLACK;
use crate::Point2;
use crate::tool::{Cx, Ids};
use ludwig_book::edit::{self, Edit};
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Anchor, Body, Book, Edge, Image, Rect, Sheet, SheetHead, SheetId, SheetKind};
use ludwig_book::paper::{Format, Stock};
use ludwig_book::pen::Pen;
use ludwig_book::placed::is_figure;
use ludwig_book::prints::{Base, Print, PrintDef};
use ludwig_book::views::TOP;
use ludwig_ops::modes::LUDWIG;

/// A change to a sheet's paper; absent fields stay as they are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restyle {
    /// Turns the sheet into paper or into a trace. The two take their stock from different lists, so it gets the
    /// one last given to that kind.
    pub kind: Option<SheetKind>,
    pub paper: Option<Stock>,
    pub veil: Option<f64>,
    pub edge: Option<Edge>,
    /// A paper size by name, or [`ENDLESS`].
    pub format: Option<String>,
    pub landscape: Option<bool>,
}

/// The size that is no size: the sheet covers the view.
pub const ENDLESS: &str = "endless";
/// A sheet whose extent is no standard size.
pub const CUSTOM: &str = "custom";

/// The paper size a sheet is cut to, and whether it lies landscape.
pub(super) fn cut_of(head: &SheetHead) -> (Option<Format>, bool) {
    let (Some(r), Some(k)) = (head.rect, head.anchor.paper_per_unit()) else { return (None, false) };
    Format::of((r.max - r.min) * k).map_or((None, false), |(f, l)| (Some(f), l))
}

/// The name of a sheet's size: a format, [`ENDLESS`] or [`CUSTOM`].
pub(super) fn size_name(head: &SheetHead) -> &'static str {
    match (head.rect, cut_of(head).0) {
        (None, _) => ENDLESS,
        (Some(_), Some(f)) => f.name,
        (Some(_), None) => CUSTOM,
    }
}

/// Where paper is cut.
#[derive(Clone, Copy)]
pub(super) enum Cut {
    /// A page of a set: its lower left corner at 0, 0.
    AtNought,
    /// A sheet of the pad: about this point.
    About(Point2),
}

/// A paper size laid out there, where the sheet's units are paper mm.
fn sized(anchor: &Anchor, cut: Cut, f: Format, landscape: bool) -> Option<Rect> {
    let half = f.size(landscape) * (0.5 / anchor.paper_per_unit()?);
    Some(match cut {
        Cut::AtNought => Rect { min: Point2::ORIGIN, max: Point2::ORIGIN + half * 2.0 },
        Cut::About(centre) => Rect { min: centre - half, max: centre + half },
    })
}

fn restyle_edit(head: &SheetHead, fallback_centre: Point2, r: Restyle) -> Result<Edit, PadError> {
    let (now, lies) = cut_of(head);
    let centre = head.rect.map_or(fallback_centre, |r| r.min.lerp(r.max, 0.5));
    let cut = if head.in_set() { Cut::AtNought } else { Cut::About(centre) };
    let landscape = r.landscape.unwrap_or(lies);
    let size =
        |f: Format| sized(&head.anchor, cut, f, landscape).ok_or(PadError::Invalid("only paper has a paper size"));
    let rect = match r.format.as_deref() {
        Some(ENDLESS) => None,
        Some(name) => Some(size(Format::find(name).ok_or(PadError::Invalid(
            "no such paper size: A4, A3, A2, A1, A0, a roll such as Roll 420, or endless",
        ))?)?),
        None => match now {
            Some(f) if landscape != lies => Some(size(f)?),
            _ => head.rect,
        },
    };
    let paper = r.paper.or(head.paper);
    // An opaque paper lies on a sketch as it is, until one thins it; tracing paper lets half of what is under it through again.
    let opaque = |p: Stock| !p.look().trace;
    let veil = match paper {
        Some(p) if head.kind == SheetKind::Trace && opaque(p) != opaque(head.stock()) => {
            if opaque(p) {
                1.0
            } else {
                SKETCH_VEIL
            }
        }
        _ => head.veil,
    };
    Ok(Edit::StyleSheet {
        sheet: SheetId(head.meta.id.clone()),
        paper,
        veil: r.veil.unwrap_or_else(|| veil.min(paper.unwrap_or_else(|| head.stock()).most_veil())),
        edge: r.edge.unwrap_or(head.edge),
        rect,
    })
}

/// Set the active page's paper and scale in one batch, independently of the current view. A scale left out stays, and
/// null is a page without one.
pub(crate) fn setup_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if matches!(args, Value::Obj(keys) if keys.iter().any(|(key, _)| !matches!(&**key, "format" | "landscape" | "scale")))
    {
        return Err("expected format, scale and optional landscape".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let format = fields.req("format").map_err(|e| e.to_string())?;
    let landscape = fields.opt("landscape").map_err(|e| e.to_string())?;
    let scale = fields.opt("scale").map_err(|e| e.to_string())?;
    let sheet = cx.active().ok_or("no sheet is open")?;
    let look = Restyle { format: Some(format), landscape, ..Restyle::default() };
    let size = restyle_edit(&sheet.head, Point2::new(0.0, 0.0), look).map_err(|e| e.to_string())?;
    let scaled = args.get("scale").is_some().then(|| Edit::ScaleSheet { sheet: sheet.id(), scale });
    Ok([size].into_iter().chain(scaled).collect())
}

/// A page of Ludwig's is to be issued, so it has a size from the start: this one where none is given (V114d).
const PAGE: (&str, bool) = ("A3", true);

/// It prints in black until it is told otherwise (V121).
fn in_black(book: &Book, ids: &mut Ids, sheet: &SheetId) -> Vec<Edit> {
    let mut edits = Vec::new();
    let print = book.print_named(BLACK, None).map(Print::id).unwrap_or_else(|| {
        let id = ids.print(book);
        let def = PrintDef { name: BLACK.into(), base: Base::Black, manner: None, but: Vec::new() };
        edits.push(Edit::AddPrint { id: id.clone(), def });
        id
    });
    edits.push(Edit::PrintIn { sheet: sheet.clone(), print: Some(print) });
    edits
}

/// A new page by a call: as the hand's is made, and of its first one's size where the call names none.
pub fn new_page(
    name: String,
    format: Option<String>,
    landscape: Option<bool>,
    cx: &mut Cx,
) -> Result<Vec<Edit>, String> {
    let (id, anchor) = (SheetId(format!("sheet-{}", cx.ids.item(None).0)), Anchor::PAGE);
    let (size, lies) = PAGE;
    let format = format.unwrap_or_else(|| size.into());
    if Format::find(&format).is_none() {
        return Err(format!("no paper size {format}"));
    }
    let blank =
        Blank { format: Some(format), landscape: landscape.unwrap_or(lies), ..Blank::for_kind(SheetKind::Paper) };
    let cut = cut(id.clone(), &anchor, &blank, Cut::AtNought);
    let mut edits = vec![Edit::AddSheet { id: id.clone(), name, kind: SheetKind::Paper, anchor }, cut];
    edits.extend(in_black(cx.book, cx.ids, &id));
    Ok(edits)
}

/// A new sketch by a call: tracing paper over the sheet of the call, in its units, as the hand lays one, but without an end: a
/// program sees no window to fit it in.
pub fn new_sketch(name: String, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let anchor = cx.active().ok_or("no sheet is open")?.head.anchor.clone();
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let cut = cut(id.clone(), &anchor, &Blank::for_kind(SheetKind::Trace), Cut::AtNought);
    let above = over(cx.book, cx.sheet, &anchor);
    let mut edits = vec![Edit::AddSheet { id: id.clone(), name, kind: SheetKind::Trace, anchor }, cut];
    if above.is_some() {
        edits.push(Edit::MoveSheet { sheet: id, above });
    }
    Ok(edits)
}

/// The sheet that a sketch over `on` lies directly on: it lies on what shows, so over a view of the model or a page of a set it
/// goes under the next one above.
fn over(book: &Book, on: &SheetId, anchor: &Anchor) -> Option<SheetId> {
    let own = matches!(anchor, Anchor::View { .. }) || book.page_of(on).is_some();
    book.shown(on).last().map(Sheet::id).filter(|_| own)
}

/// The plan of the modelling space, seen from above, 0,0,0 its origin.
fn plan() -> Anchor {
    Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) }
}

impl Pad {
    /// Restyles a sheet's paper, and remembers it as how the next sheet of its kind is cut; not when the sheet
    /// turns into the other kind.
    pub(super) fn restyle(&mut self, sheet: &str, r: Restyle) -> Result<(), PadError> {
        let mut head = self.live_sheet(sheet)?.head.clone();
        let mut edits = Vec::new();
        if let Some(kind) = r.kind {
            if kind == head.kind && r == (Restyle { kind: r.kind, ..Restyle::default() }) {
                return Ok(());
            }
            if kind != head.kind {
                // Opaque paper stays what it is when a sketch on it becomes a drawing.
                let stays = kind != SheetKind::Trace && !head.stock().look().trace;
                let stock = if stays { head.stock() } else { self.blank(kind).stock };
                (head.kind, head.paper) = (kind, Some(stock));
                edits.push(Edit::TurnSheet { sheet: SheetId(head.meta.id.clone()), kind });
            }
        }
        let turned = !edits.is_empty();
        edits.push(restyle_edit(&head, self.view.centre, r)?);
        self.commit_or_refuse(edits)?;
        if turned {
            return Ok(());
        }
        let after = &self.live_sheet(sheet)?.head;
        // A figure has no paper size, so it says nothing of the next page's.
        let (format, landscape) = if after.anchor.paper_per_unit().is_some() {
            let (format, landscape) = cut_of(after);
            (format.map(|f| f.name.to_owned()), landscape)
        } else {
            let was = self.blank(head.kind);
            (was.format.clone(), was.landscape)
        };
        // The next sketch is tracing paper again: one laid by drawing over the model must not hide it.
        let was = self.blank(head.kind);
        let traced = head.kind != SheetKind::Trace || after.stock().look().trace;
        let (stock, veil) = if traced { (after.stock(), after.veil) } else { (was.stock, was.veil) };
        let blank = Blank { stock, format, landscape, edge: after.edge, veil };
        self.keep_blank(head.kind, blank);
        Ok(())
    }

    /// A page's scale, N in 1:N, or not to scale.
    pub(super) fn rescale(&mut self, sheet: &str, scale: Option<f64>) -> Result<(), PadError> {
        let sheet = self.live_sheet(sheet)?.id();
        self.commit_or_refuse(vec![Edit::ScaleSheet { sheet, scale }])
    }

    /// Adds a sheet on top, cut as the last sheet of its kind was, and makes it active. It lies on what the active
    /// sheet lies on, but paper asked for on a figure is a page, to show the figure on.
    pub(super) fn new_sheet(&mut self, kind: SheetKind, name: String) -> Result<(), PadError> {
        let name = match kind {
            SheetKind::Trace => self.or_next(name, "Sketch", |s| s.head.kind == SheetKind::Trace),
            _ => self.or_next(name, "Sheet", |s| s.head.kind != SheetKind::Trace && !is_figure(s)),
        };
        let anchor = match self.book.sheet(&self.sheet) {
            Some(s) if kind == SheetKind::Trace || !is_figure(s) => s.head.anchor.clone(),
            _ => Anchor::PAGE,
        };
        self.put_down();
        self.add_sheet(kind, name, anchor, None)
    }

    /// Lays a sketch over the sheet in hand while a press that draws on it goes on: the contact is not ended.
    pub(super) fn lay_sketch(&mut self, holds: Point2) -> Result<(), PadError> {
        let anchor = self.book.sheet(&self.sheet).map_or(Anchor::PAGE, |s| s.head.anchor.clone());
        let name = self.or_next(String::new(), "Sketch", |s| s.head.kind == SheetKind::Trace);
        self.add_sheet(SheetKind::Trace, name, anchor, Some(holds))
    }

    /// The sheet a book without one gets, not a step to undo: paper on the pad, as one needs something to draw on, and
    /// in Ludwig the view from above that every project has, in the modelling space.
    pub(super) fn first_sheet(&mut self) {
        // A new id where a loaded book has a removed sheet of that name.
        let taken = !self.book.sheets.is_empty();
        self.sheet =
            if taken { SheetId(format!("sheet-{}", self.ids.item(None).0)) } else { SheetId("sheet-1".into()) };
        let id = self.sheet.clone();
        let add = if std::ptr::eq(self.program, &LUDWIG) {
            TOP.made(id, TOP.name.into())
        } else {
            vec![Edit::AddSheet { id, name: "Sheet 1".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE }]
        };
        let stamp = self.stamp();
        // Not `expect`: its message would link the edit error's Debug, and with it string escaping, into the pad.
        let made = edit::commit(&mut self.book, &mut self.history, add, stamp);
        assert!(made.is_ok(), "a new book takes its first sheet");
        self.history = Default::default();
    }

    /// Adds a figure on top, on the plan, and makes it active.
    pub(super) fn new_figure(&mut self, name: String) -> Result<(), PadError> {
        let own = |s: &Sheet| s.head.kind != SheetKind::Trace && is_figure(s) && s.head.stands.is_none();
        let name = self.or_next(name, "Drawing", own);
        self.put_down();
        self.add_sheet(SheetKind::Paper, name, plan(), None)
    }

    /// The name given, or else its kind and number: the third page is `Sheet 3`, or the next number that is free.
    pub(super) fn or_next(&self, name: String, word: &str, alike: fn(&Sheet) -> bool) -> String {
        if !name.trim().is_empty() {
            return name;
        }
        let live = || self.book.sheets.iter().filter(|s| !s.head.meta.deleted);
        let mut n = live().filter(|s| alike(s)).count() + 1;
        while live().any(|s| s.head.name == format!("{word} {n}")) {
            n += 1;
        }
        format!("{word} {n}")
    }

    /// A sketch without a size of its own covers what one sees, and `holds` if a mark begins there.
    fn add_sheet(
        &mut self,
        kind: SheetKind,
        name: String,
        anchor: Anchor,
        holds: Option<Point2>,
    ) -> Result<(), PadError> {
        let id = SheetId(format!("sheet-{}", self.ids.item(None).0));
        let page = std::ptr::eq(self.program, &LUDWIG) && kind == SheetKind::Paper && anchor.paper_per_unit().is_some();
        let mut blank = self.blank(kind).clone();
        if page && blank.format.is_none() {
            (blank.format, blank.landscape) = (Some(PAGE.0.into()), PAGE.1);
        }
        let place = if page { Cut::AtNought } else { Cut::About(self.view.centre) };
        let mut cut = cut(id.clone(), &anchor, &blank, place);
        if let Edit::StyleSheet { rect: rect @ None, .. } = &mut cut
            && kind == SheetKind::Trace
            && std::ptr::eq(self.program, &LUDWIG)
        {
            *rect = Some(self.sketch_size(holds));
        }
        let over = if kind == SheetKind::Trace { over(&self.book, &self.sheet, &anchor) } else { None };
        let mut edits = vec![Edit::AddSheet { id: id.clone(), name, kind, anchor }, cut];
        if over.is_some() {
            edits.push(Edit::MoveSheet { sheet: id.clone(), above: over });
        }
        if page {
            edits.extend(in_black(&self.book, &mut self.ids, &id));
        }
        self.commit_or_refuse(edits)?;
        self.turn_to(id);
        Ok(())
    }

    /// Keeps a picture where the screen shows it (N6c): an endless paper sheet at the bottom of the stack, where a
    /// shared screen shows, holding the picture alone. The active sheet stays; one undo takes it all back. In Ludwig it is a
    /// sketch with the picture behind it, as no picture of a screen is a drawing (V284).
    pub(super) fn keep(&mut self, image: Image, at: Point2, across: f64, name: String) -> Result<(), PadError> {
        if !(at.is_finite() && across.is_finite() && across > 0.0) {
            return Err(PadError::Invalid("a kept picture lies at a finite point, some px across"));
        }
        self.put_down();
        let place = self.view.lay(at, across, image.w.max(1));
        let sheet = SheetId(format!("sheet-{}", self.ids.item(None).0));
        let anchor = self.book.sheet(&self.sheet).map_or(Anchor::PAGE, |s| s.head.anchor.clone());
        // Directly under the sheet we draw on, so the latest picture is the one traced; older ones lie below it.
        let live: Vec<SheetId> = self.book.sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.id()).collect();
        let under = live.iter().position(|s| *s == self.sheet).and_then(|i| i.checked_sub(1)).map(|i| live[i].clone());
        let kind = if self.is_ludwig() { SheetKind::Trace } else { SheetKind::Paper };
        let mut edits = vec![
            Edit::AddSheet { id: sheet.clone(), name: name.clone(), kind, anchor },
            Edit::MoveSheet { sheet: sheet.clone(), above: under },
        ];
        if kind == SheetKind::Trace {
            edits.extend(self.lay_behind(sheet, &name, image, place));
        } else {
            let (id, pen, body) = (self.ids.item(None), Pen::default(), Body::Image(image));
            edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: None, body });
            edits.push(Edit::Place { sheet, id, place });
        }
        self.commit_or_refuse(edits)
    }
}

/// The edit that cuts a sheet from a blank.
pub(super) fn cut(sheet: SheetId, anchor: &Anchor, b: &Blank, at: Cut) -> Edit {
    let format = b.format.as_deref().and_then(Format::find);
    let rect = format.and_then(|f| sized(anchor, at, f, b.landscape));
    Edit::StyleSheet { sheet, paper: Some(b.stock), veil: b.veil, edge: b.edge, rect }
}
