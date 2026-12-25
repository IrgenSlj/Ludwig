//! Take apart: a copy of a block, or a grid, becomes plain items of the sheet, by a pick and by call. What each is turned into
//! its own module says ([`crate::block`], [`crate::grid::explode`]); [`crate::restore`] is the way back.

use crate::block::apart;
use crate::grid::explode::{exploded, said};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use crate::{Command, fields};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::grid::{Grid, GridId, shown as drawn};
use ludwig_book::hit::Window;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Book, ItemId};
use ludwig_book::paint::{self, Geom, SELECT};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Tool, under};

pub(crate) const COMMAND: Command = Command::new(
    "Turns a copy of a block, or a grid, into plain items.",
    Entry::tool(&ludwig::TAKE_APART, tool, Call::new(call, r#"{"item":"door"}"#)),
    &[fields::ITEM, fields::GRID],
);

const NO_COPY: &str = "pick a copy of a block, or a line of a grid";

/// `{"item": id}`: the copy gives way to items of the sheet's own, which follow the block no longer. `{"grid": name}`: so does a
/// grid, on every figure that shows it.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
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

fn tool() -> Box<dyn Tool> {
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
                let lines = cx.active().map(|s| drawn::lines_at(cx.book, s, at, cx.reach())).unwrap_or_default();
                let under = lines.into_iter().next().map(|end| end.grid);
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
                let lines = |id: &GridId| Some(drawn::lines(cx.book, cx.active()?, id, &[]));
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
        let Act::Grid(id, _) = act else { return Heard::Not };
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
