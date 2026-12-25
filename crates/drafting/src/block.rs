//! Blocks (PLAN R3): made from picked items, placed many times, taken apart. A block is a figure of its own and a copy is a
//! view of it on another figure (decision "A block is a figure, and a copy is a view of it"), so what changes in the block
//! changes in every copy. What was drawn keeps its ids in the block, so a dimension on it goes on, read through the copy.

pub(crate) mod restore;

use crate::Command;
use crate::call::curves;
use crate::fields;
use crate::grid::explode::{exploded, said};
use crate::refs::{CurveRef, Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use crate::transform::carried_item;
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::family::Fit;
use ludwig_book::grid::{Grid, GridId, shown as drawn};
use ludwig_book::group;
use ludwig_book::hit::Window;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::layer::{Ink, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Dimension, Item, ItemId, Path, Place, Sheet, SheetId, SheetKind, View};
use ludwig_book::paint::{self, Geom, SELECT};
use ludwig_book::placed;
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool, under};

pub(crate) const MAKE_BLOCK_COMMAND: Command = Command::new(
    "Makes one block of items, to be placed many times.",
    Entry::tool(
        &ludwig::MAKE_BLOCK,
        make_tool,
        Call::new(make_call, r#"{"items":["frame","glass"],"base":[0,0],"name":"Window 1200"}"#),
    ),
    &[fields::ITEMS, fields::BASE, fields::NAME],
);

pub(crate) const PLACE_BLOCK_COMMAND: Command = Command::new(
    "Places a copy of a block, which follows it.",
    Entry::tool(
        &ludwig::PLACE_BLOCK,
        place_tool,
        Call::new(place_call, r#"{"block":"Door 900","at":[1000,0],"degrees":90,"mirrored":true}"#),
    ),
    &[
        (
            "block",
            r#"{"type":"string","minLength":1,"description":"The name or sheet id of the block to place. It is a figure of its own: open it to change every copy."}"#,
        ),
        fields::AT,
        fields::DEGREES,
        (
            "size",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How many times as large as drawn; 1 when left out."}"#,
        ),
        (
            "mirrored",
            r#"{"type":"boolean","description":"Mirrored across its own upright line first, then turned: a door that opens the other way."}"#,
        ),
        fields::TYPE,
        fields::VALUES,
    ],
);

pub(crate) const TAKE_APART_COMMAND: Command = Command::new(
    "Turns a copy of a block, or a grid, into plain items.",
    Entry::tool(&ludwig::TAKE_APART, apart_tool, Call::new(apart_call, r#"{"item":"door"}"#)),
    &[fields::ITEM, fields::GRID],
);

const NOT_A_FIGURE: &str = "a block is made and placed on a figure, in model mm; on paper, Place view shows one";
const NO_BLOCK: &str = "the book has no block to place here yet: Make block makes one from what is selected";
const NOTHING: &str = "select the lines, hatches or copies the block is made of";
const NO_COPY: &str = "pick a copy of a block, or a line of a grid";

fn figure<'a>(cx: &Cx<'a>) -> Result<&'a Sheet, &'static str> {
    cx.book.sheet(cx.sheet).filter(|s| placed::is_figure(s)).ok_or(NOT_A_FIGURE)
}

/// The edits that lay `item` on `sheet` under `id`, on its layer and as it is drawn.
pub(crate) fn lay(cx: &Cx, sheet: &SheetId, id: ItemId, item: Item) -> impl Iterator<Item = Edit> {
    let Ink { pen, layer } = cx.book.ink(&item);
    let place =
        (!item.place.is_identity()).then(|| Edit::Place { sheet: sheet.clone(), id: id.clone(), place: item.place });
    std::iter::once(Edit::Add { sheet: sheet.clone(), id, pen, layer, body: item.body }).chain(place)
}

/// An item carried through a motion, its spans called what they were.
fn carried(item: &Item, motion: &Motion) -> Result<Item, String> {
    let mut to = carried_item(item, motion, 0, TOL).map_err(|_| "an item goes beyond what a sheet holds")?;
    if let (Body::Path(to), Body::Path(Path { names, .. })) = (&mut to.body, &item.body) {
        to.names = names.clone();
    }
    Ok(to)
}

/// The dimensions of the sheet that stand on `through`, each taken off and laid again on what `now` gives for each curve
/// it names; one that names another curve too is left as it is.
fn again(
    cx: &mut Cx,
    sheet: &Sheet,
    was: Option<&ItemId>,
    through: Option<&ItemId>,
    now: impl Fn(&CurveRef) -> Option<CurveRef>,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    for item in sheet.live() {
        let Body::Dimension(d) = &item.body else { continue };
        let named = || d.on.iter().flatten().flat_map(|on| on.curves());
        if d.through.as_ref() != was || named().count() == 0 || named().any(|c| now(c).is_none()) {
            continue;
        }
        let on = d.on.each_ref().map(|on| on.as_ref().map(|on| on.map(|c| now(c).unwrap_or_else(|| c.clone()))));
        let d = Dimension { on: Box::new(on), through: through.cloned(), ..d.clone() };
        let id = cx.ids.item(Some(sheet));
        edits.push(Edit::Delete { sheet: sheet.id(), id: ItemId(item.meta.id.clone()) });
        edits.extend(lay(cx, &sheet.id(), id.clone(), Item { body: Body::Dimension(d), ..item.clone() }));
        edits.extend(group::kept(&sheet.id(), item, &id));
    }
    edits
}

/// The name asked for, when no sheet has it; else the first free one of its kind: `Block 1`.
pub(crate) fn named(cx: &Cx, kind: &str, name: Option<String>) -> Result<String, String> {
    let taken = |name: &str| cx.book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.name == name);
    match name.map(|n| n.trim().to_owned()) {
        Some(name) if name.is_empty() || taken(&name) => {
            Err(format!("a {} needs a name no sheet has", kind.to_ascii_lowercase()))
        }
        Some(name) => Ok(name),
        None => Ok((1..).map(|n| format!("{kind} {n}")).find(|n| !taken(n)).unwrap_or_default()),
    }
}

/// A block of the items, its origin at `base`, and a copy of it where they lay.
fn make(cx: &mut Cx, items: &[ItemId], base: Point2, name: Option<String>) -> Result<Vec<Edit>, String> {
    let sheet = figure(cx)?;
    let Anchor::View { frame, .. } = sheet.head.anchor else { return Err(NOT_A_FIGURE.into()) };
    let picked = |i: &&Item| items.iter().any(|id| id.0 == i.meta.id);
    if let Some(id) = items.iter().find(|id| sheet.item(id).is_none_or(|i| i.meta.deleted)) {
        return Err(format!("{} is not on this sheet", id.0));
    }
    let (goes, stays): (Vec<&Item>, Vec<&Item>) = (sheet.live().filter(picked))
        .partition(|i| matches!(&i.body, Body::Path(_) | Body::Hatch(_)) || placed::onto(i).is_some());
    if goes.is_empty() {
        return Err(NOTHING.into());
    }
    let name = named(cx, "Block", name)?;
    let (block, copy) = (SheetId(format!("sheet-{}", cx.ids.item(None).0)), cx.ids.item(Some(sheet)));
    let anchor = placed::block_anchor(&block, frame);
    let mut edits = vec![Edit::AddSheet { id: block.clone(), name, kind: SheetKind::Paper, anchor }];
    // Under all others: a book opens on the topmost sheet.
    edits.push(Edit::MoveSheet { sheet: block.clone(), above: None });
    let home = Motion::moved(Point2::ORIGIN - base);
    for item in &goes {
        let id = ItemId(item.meta.id.clone());
        edits.extend(lay(cx, &block, id.clone(), carried(item, &home)?));
        edits.extend(group::kept(&block, item, &id));
        edits.push(Edit::Delete { sheet: sheet.id(), id });
    }
    edits.extend(copied(cx, copy.clone(), &block, Laid { at: base, turn: 0.0, size: 1.0, mirrored: false }, None)?);
    // What was drawn of one group leaves the copy in it.
    if goes.iter().all(|i| i.tied == goes[0].tied) {
        edits.extend(group::kept(&sheet.id(), goes[0], &copy));
    }
    let moved = |c: &CurveRef| goes.iter().any(|i| i.meta.id == c.item.0).then(|| c.clone());
    edits.extend(again(cx, sheet, None, Some(&copy), moved));
    if !stays.is_empty() {
        cx.notes.push(format!("{} stays on the sheet: a block holds lines, hatches and copies", stays.len()));
    }
    Ok(edits)
}

/// How a copy lies: its block's origin at a point, turned by degrees, so many times as large.
#[derive(Clone, Copy)]
struct Laid {
    at: Point2,
    turn: f64,
    size: f64,
    mirrored: bool,
}

/// The view and its place that lay a copy so.
fn view(of: &SheetId, laid: Laid) -> Result<(View, Place), String> {
    let turn = angle::direction(laid.turn).ok_or("`degrees` is a finite angle")?;
    if !(laid.size.is_finite() && laid.size > 0.0) {
        return Err("`size` is a number above zero: 2 is twice as large".into());
    }
    let place = Place { a: turn.x(), b: turn.y(), t: laid.at.to_vec() };
    Ok((View { scale: 1.0 / laid.size, mirrored: laid.mirrored, ..View::copy(of.clone()) }, place))
}

fn copied(cx: &Cx, id: ItemId, of: &SheetId, laid: Laid, layer: Option<LayerId>) -> Result<Vec<Edit>, String> {
    let (view, place) = view(of, laid)?;
    let sheet = cx.sheet.clone();
    let pen = cx.style.pen;
    let add = Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer, body: Body::View(view) };
    Ok(vec![add, Edit::Place { sheet, id, place }])
}

/// The items of a copy's block laid on the sheet itself in its place, the copies in it as copies.
fn apart(cx: &mut Cx, id: &ItemId) -> Result<Vec<Edit>, String> {
    let sheet = figure(cx)?;
    let copy = sheet.item(id).filter(|i| !i.meta.deleted).ok_or(NO_COPY)?;
    let mut edits = vec![Edit::Delete { sheet: sheet.id(), id: id.clone() }];
    let mut ids: Vec<(String, ItemId)> = Vec::new();
    let items = placed::apart(cx.book, copy);
    for item in &items {
        let to = cx.ids.item(Some(sheet));
        ids.push((item.meta.id.clone(), to.clone()));
        edits.extend(lay(cx, &sheet.id(), to, carried(item, &Motion::IDENTITY)?));
    }
    // In the copy's group if it is in one, else in groups of their own as in the block.
    if copy.tied.is_some() {
        edits.extend(ids.iter().filter_map(|(_, to)| group::kept(&sheet.id(), copy, to)));
    } else {
        let made: Vec<_> = items.iter().zip(&ids).map(|(item, (_, to))| (item, to.clone())).collect();
        edits.extend(group::copied(&sheet.id(), &made));
    }
    if ids.is_empty() {
        return Err(NO_COPY.into());
    }
    let now = |c: &CurveRef| {
        let (_, item) = ids.iter().find(|(was, _)| *was == c.item.0)?;
        Some(CurveRef { item: item.clone(), ..c.clone() })
    };
    edits.extend(again(cx, sheet, Some(id), None, now));
    Ok(edits)
}

/// `{"items": [item id, ...], "base": ref, "name": text}`: the items become a block with its origin at the base, and a copy
/// of it lies where they were.
pub(crate) fn make_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let items: Vec<String> = f.req("items").map_err(|e| e.to_string())?;
    let base: Ref = f.req("base").map_err(|e| e.to_string())?;
    let name = f.opt::<String>("name").map_err(|e| e.to_string())?;
    let base = curves(cx).resolve(&base, TOL).ok_or("base does not resolve on the sheet's curves")?;
    make(cx, &items.into_iter().map(ItemId).collect::<Vec<_>>(), base, name)
}

/// `{"block": name or sheet id, "at": ref, "degrees", "size", "mirrored", "type", "values"}`: a copy, the block's origin at the point. Any
/// figure can be placed so, not only one made as a block.
pub(crate) fn place_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let name: String = f.req("block").map_err(|e| e.to_string())?;
    let at: Ref = f.req("at").map_err(|e| e.to_string())?;
    let read = || Ok::<_, json::Error>((f.or("degrees", 0.0)?, f.or("size", 1.0)?, f.or("mirrored", false)?));
    let (turn, size, mirrored) = read().map_err(|e| e.to_string())?;
    let fit = crate::family::fitted(&f, &Fit::default()).map_err(|e| e.to_string())?;
    figure(cx)?;
    let named = |s: &&Sheet| s.head.meta.id == name || s.head.name.eq_ignore_ascii_case(name.trim());
    let Some(block) = placed::figures(cx.book).find(named).map(Sheet::id) else {
        let known: Vec<&str> =
            placed::figures(cx.book).filter(|s| placed::is_block(s)).map(|s| &*s.head.name).collect();
        return Err(if known.is_empty() {
            NO_BLOCK.into()
        } else {
            format!("no block {name}; one of {}", known.join(", "))
        });
    };
    let at = curves(cx).resolve(&at, TOL).ok_or("at does not resolve on the sheet's curves")?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let mut edits = copied(cx, id.clone(), &block, Laid { at, turn, size, mirrored }, cx.layer.clone())?;
    if !fit.is_drawn() {
        edits.push(Edit::FitView { sheet: cx.sheet.clone(), id, fit });
    }
    Ok(edits)
}

/// `{"item": id}`: the copy gives way to items of the sheet's own, which follow the block no longer. `{"grid": name}`: so does a
/// grid, on every figure that shows it.
pub(crate) fn apart_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok((f.opt::<String>("item")?, f.opt::<String>("grid")?));
    match Fields::of(args).and_then(read).map_err(|e| e.to_string())? {
        (Some(id), None) => apart(cx, &ItemId(id)),
        (None, Some(name)) => {
            let grid = cx.book.grid_named(&name, None).ok_or_else(|| format!("no grid is called {name}"))?;
            let (edits, figures) = exploded(cx, grid);
            cx.notes.push(said(&grid.def.name, figures));
            Ok(edits)
        }
        _ => Err("say one: `item`, a copy of a block, or `grid`, by its name".into()),
    }
}

/// One pick gives the base; what is selected becomes the block.
struct Make(Vec<ItemId>);

pub(crate) fn make_tool() -> Box<dyn Tool> {
    hand(Make(Vec::new()))
}

impl Steps for Make {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if !take {
            return shown(mark, None);
        }
        match figure(cx).map(|_| make(cx, &self.0, at, None)) {
            Ok(Ok(edits)) => Outcome::done(edits),
            Ok(Err(_)) => Outcome::refusal(NOTHING),
            Err(why) => Outcome::refusal(why),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.0 = items;
        Outcome::clear()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.0.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.0.len(), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Pick the base: the point the block is placed by")
    }
}

/// Each pick places a copy; Tab takes the next block, a number turns it.
#[derive(Default)]
struct Placer {
    which: usize,
    count: usize,
    turn: f64,
}

pub(crate) fn place_tool() -> Box<dyn Tool> {
    hand(Placer::default())
}

impl Steps for Placer {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let book = cx.book;
        let fits: Vec<&Sheet> = placed::figures(book).filter(|s| placed::is_block(s)).collect();
        self.count = fits.len();
        self.which = self.which.checked_rem(self.count).unwrap_or(0);
        let block = figure(cx).and_then(|_| fits.get(self.which).map(|s| s.id()).ok_or(NO_BLOCK));
        let block = match block {
            Ok(block) => block,
            Err(why) if take => return Outcome::refusal(why),
            Err(_) => return Outcome::clear(),
        };
        let laid = Laid { at, turn: self.turn, size: 1.0, mirrored: false };
        if take {
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            return copied(cx, id, &block, laid, cx.layer.clone())
                .map_or_else(|_| Outcome::refusal(NO_BLOCK), Outcome::commit);
        }
        let copy = view(&block, laid).map(|(view, at)| placed::parts(book, cx.print(), &view, at, cx.style.pen, None));
        shown(mark, copy.unwrap_or_default())
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.turn = json::from_str::<f64>(text).ok().filter(|n| n.is_finite()).unwrap_or(0.0);
            }
            Act::Cycle => self.which += 1,
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.which, self.count]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let fits = placed::figures(at.book).filter(|s| placed::is_block(s));
        let names: Vec<String> = fits.map(|s| s.head.name.clone()).collect();
        if names.is_empty() {
            return Talk::new("No block yet: select some lines, then Make block");
        }
        Talk::new("Pick where the base of the block goes · the number turns it, in degrees")
            .of(&["block"], "Block", self.which % names.len(), names)
            .number(&["degrees"], "Turned", Number::angle(Some(self.turn)))
    }
}

/// A pick on a copy takes it apart. One on a line of a grid tells first what that ends, and the next does it.
#[derive(Default)]
struct Apart(Option<GridId>);

impl Apart {
    /// The grid that waits for the second pick, if it is still there.
    fn grid<'a>(&self, book: &'a Book) -> Option<&'a Grid> {
        book.live_grids().find(|g| self.0.as_ref().is_some_and(|id| g.meta.id == id.0))
    }

    fn explode(&mut self, cx: &mut Cx) -> Outcome {
        let Some(grid) = self.grid(cx.book) else { return Outcome::refusal(NO_COPY) };
        self.0 = None;
        let (edits, figures) = exploded(cx, grid);
        Outcome { said: Some(said(&grid.def.name, figures)), ..Outcome::commit(edits) }
    }
}

pub(crate) fn apart_tool() -> Box<dyn Tool> {
    hand(Apart::default())
}

impl Steps for Apart {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let copy = under(cx, at).into_iter().find(|id| {
            let item = cx.active().and_then(|s| s.item(id));
            matches!(item.map(|i| &i.body), Some(Body::View(v)) if v.copy)
        });
        match copy {
            Some(id) if take => apart(cx, &id).map_or_else(|_| Outcome::refusal(NO_COPY), Outcome::commit),
            Some(id) => {
                // Its box stands round what the pick will take apart.
                let bounds = cx.active().and_then(|s| s.item(&id)).and_then(|i| Derived::of(cx.book, i).bounds);
                let ring = bounds.map(|b| paint::window(&Window { from: b.min, to: b.max }, cx.units_per_px, SELECT));
                shown(None, ring)
            }
            None => {
                let under = cx.active().and_then(|s| drawn::at(cx.book, s, at, cx.reach()));
                if take {
                    if under.is_some() && under == self.0 {
                        return self.explode(cx);
                    }
                    self.0 = under.clone();
                    if self.0.is_none() {
                        return Outcome::refusal(NO_COPY);
                    }
                }
                // Its lines light up: the one that waits, else the one under the pointer.
                let lines = |id: &GridId| Some(drawn::lines(cx.book, cx.active()?, id));
                let segs = self.0.as_ref().or(under.as_ref()).and_then(lines);
                shown(
                    None,
                    segs.map(|segs| paint::Part {
                        geom: Geom::Lines { segs, width: 2.0 * cx.units_per_px },
                        colour: SELECT,
                    }),
                )
            }
        }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let Act::Grid(id) = act else { return Heard::Not };
        self.0 = Some(id.clone());
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.0.is_some().then(|| self.explode(cx))
    }

    fn begun(&self) -> bool {
        self.0.is_some()
    }

    fn forget(&mut self) {
        self.0 = None;
    }

    /// The copies among what was selected come apart at once.
    fn given(&mut self, mut items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let said = cx.free(&mut items);
        let edits: Vec<Edit> = items.iter().filter_map(|id| apart(cx, id).ok()).flatten().collect();
        if edits.is_empty() { unused(&items, NO_COPY) } else { Outcome { said, ..Outcome::commit(edits) } }
    }

    fn talk(&self, at: &Where) -> Talk {
        match self.grid(at.book) {
            Some(grid) => Talk::new(format!(
                "{} becomes plain lines on every plan, and nothing goes along with them: pick it again · Enter does it",
                grid.def.name
            )),
            None => Talk::new("Pick a copy of a block, or a grid: its lines become the sheet\u{2019}s own"),
        }
    }
}
