//! Recipes by hand: each pick says to the row where, and with which values, as a program does, so both make the same.

use super::{point, row_args};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::{extrude, solids};
use ludwig_book::cache::Derived;
use ludwig_book::drawn::Part as Ink;
use ludwig_book::figures;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Value};
use ludwig_book::model::{Book, ItemId, PartId, Sheet};
use ludwig_book::places::PlaceId;
use ludwig_book::recipe::{Recipe, RecipeId};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, InSpace, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Point3, Vec2};

const NOTHING: &str = "pick the lines and the solids that the recipe is to make";
const NONE: &str = "No recipe yet: ask the agent for one, or pick what you drew, then Keep recipe";
const WHERE: &str = "Pick where its base goes";
/// How many steps of a recipe are run to show what it would make: 100 boxes take the page 20 ms, 45 in a project of 400 solids
/// (2027-01-01). Of a longer one only the place shows.
const SEEN: usize = 100;

/// Tab takes the next recipe, and numbers give its values.
#[derive(Default)]
struct Runner {
    /// The one in hand; the first where it is none, or gone.
    of: Option<RecipeId>,
    /// Its place among them, and how many there are.
    choice: [usize; 2],
    /// What its values were set to, in their order; none as drawn.
    values: Vec<Option<f64>>,
    turn: f64,
    rise: f64,
    ghost: Ghost,
}

/// What follows the pointer: the recipe as it would stand at its own base, run once for as long as nothing of it changes.
#[derive(Default)]
struct Ghost {
    /// The arguments it was run with, and the version of the recipe.
    of: Option<(Value, [u32; 2])>,
    parts: Vec<Ink>,
    edges: Vec<[Point3; 2]>,
    /// From the base to where the pointer is, and how high that lies.
    by: Vec2,
    high: f64,
}

impl Ghost {
    fn shown(&self, mark: Option<Ink>, cx: &Cx) -> Outcome {
        let out = shown(mark, self.parts.iter().map(|part| part.moved(self.by)));
        let Some((_, Frame::Plane { u, v, .. })) = extrude::figure(cx).ok() else { return out };
        let by = u * self.by.x + v * self.by.y + u.cross(v) * self.high;
        let edges = self.edges.iter().map(|edge| edge.map(|p| p + by)).collect();
        out.in_space(InSpace { edges, ..InSpace::default() })
    }
}

pub(crate) fn run_tool() -> Box<dyn Tool> {
    hand(Runner::default())
}

impl Runner {
    /// The one in hand and its place among them.
    fn recipe<'a>(&self, book: &'a Book) -> Option<(usize, &'a Recipe)> {
        let mut all = book.live_recipes().enumerate();
        all.find(|(_, r)| self.of.as_ref().is_some_and(|of| of.0 == r.meta.id))
            .or_else(|| book.live_recipes().enumerate().next())
    }

    /// Has this one in hand, with the values that were set if it was there before.
    fn hold(&mut self, recipe: &Recipe) {
        if self.of.as_ref() != Some(&recipe.id()) {
            self.values.clear();
        }
        self.of = Some(recipe.id());
        self.values.resize(recipe.def.varies.len(), None);
    }

    /// What each value of it is now, by its name.
    fn now<'a>(&'a self, recipe: &'a Recipe) -> impl Iterator<Item = (&'a str, f64)> {
        let held = self.of.as_ref().is_some_and(|of| of.0 == recipe.meta.id);
        let set = move |i: usize| self.values.get(i).copied().flatten().filter(|_| held);
        recipe.def.varies.iter().enumerate().map(move |(i, input)| (&*input.name, set(i).unwrap_or(input.drawn)))
    }

    /// What the row is told, to make the recipe there as it is set.
    fn args(&self, recipe: &Recipe, at: Point2, high: f64) -> Value {
        let changed = recipe.def.varies.iter().zip(self.now(recipe)).filter(|(input, (_, now))| *now != input.drawn);
        let values = changed
            .map(|(_, (name, to))| row_args(vec![("name", Value::Str(name.to_owned())), ("to", Value::Float(to))]));
        row_args(vec![
            ("name", Value::Str(recipe.def.name.clone())),
            ("at", point(at)),
            ("degrees", Value::Float(self.turn)),
            ("rise", Value::Float(self.rise + high)),
            ("values", Value::Arr(values.collect())),
        ])
    }

    /// Takes numbers as they are typed: one for each value, then the turn and the rise. One that a value cannot be leaves it as it was.
    fn set(&mut self, numbers: &[Option<f64>], recipe: &Recipe) {
        self.hold(recipe);
        let varies = &recipe.def.varies;
        for ((value, input), to) in self.values.iter_mut().zip(varies).zip(numbers) {
            if to.is_some_and(|to| input.takes(to)) {
                *value = *to;
            }
        }
        for (i, own) in [&mut self.turn, &mut self.rise].into_iter().enumerate() {
            if let Some(to) = numbers.get(varies.len() + i).copied().flatten() {
                *own = to;
            }
        }
    }
}

impl Steps for Runner {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Some((which, recipe)) = self.recipe(cx.book) else {
            return if take { Outcome::refusal(NONE) } else { Outcome::clear() };
        };
        self.hold(recipe);
        self.choice = [which, cx.book.live_recipes().count()];
        let high = cx.high.unwrap_or(0.0);
        if take {
            return Outcome { runs: Some(self.args(recipe, at, high)), ..Outcome::clear() };
        }
        let of = Some((self.args(recipe, recipe.def.base, 0.0), [recipe.meta.version, recipe.meta.nonce]));
        let anew = self.ghost.of != of;
        if anew {
            self.ghost = Ghost { of, ..Ghost::default() };
        }
        (self.ghost.by, self.ghost.high) = (at - recipe.def.base, high);
        let out = self.ghost.shown(mark, cx);
        let small = || recipe.def.in_all(cx.book).is_ok_and(|steps| steps <= SEEN);
        let tries = self.ghost.of.as_ref().filter(|_| anew && small()).map(|(args, _)| args.clone());
        Outcome { tries, ..out }
    }

    fn tried(&mut self, cx: &mut Cx) -> Outcome {
        let parts = cx.active().into_iter().flat_map(Sheet::own);
        self.ghost.parts = parts.flat_map(|item| Derived::on(cx.book, cx.drawn_on(), item).parts).collect();
        let solids = cx.book.parts.iter().filter(|part| !part.meta.deleted);
        self.ghost.edges = solids.flat_map(|part| solids::edges(cx, (part, None), None)).collect();
        let lines = figures::drawn(cx.book, false);
        self.ghost.edges.extend(lines.into_iter().flat_map(|line| line.edges));
        self.ghost.shown(None, cx)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                let Some((_, recipe)) = self.recipe(cx.book) else { return Heard::Not };
                self.set(&json::from_str::<Vec<Option<f64>>>(text).unwrap_or_default(), recipe);
            }
            Act::Cycle => {
                let all: Vec<&Recipe> = cx.book.live_recipes().collect();
                let next = self.recipe(cx.book).and_then(|(i, _)| all.get((i + 1) % all.len()));
                let Some(next) = next else { return Heard::Not };
                self.hold(next);
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn status(&self) -> Status {
        Status { choice: Some(self.choice), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let Some((which, recipe)) = self.recipe(at.book) else { return Talk::new(NONE) };
        let names: Vec<String> = at.book.live_recipes().map(|recipe| recipe.def.name.clone()).collect();
        let talk = Talk::new(WHERE).of(&["name"], "Recipe", which, names);
        // They are this recipe's own, so the next one does not begin with them.
        let value = |talk: Talk, ((name, now), least): ((&str, f64), Option<f64>)| {
            talk.number(&["values"], name.to_owned(), Number { least, ..Number::offset(Some(now)).once() })
        };
        let least = recipe.def.varies.iter().map(|input| input.least);
        let talk = self.now(recipe).zip(least).fold(talk, value);
        talk.number(&["degrees"], "Turned", Number::angle(Some(self.turn))).number(
            &["rise"],
            "Rise",
            Number::offset(Some(self.rise)),
        )
    }
}

/// One pick gives the base; what is in hand becomes the recipe.
#[derive(Default)]
struct Keeper {
    items: Vec<ItemId>,
    parts: Vec<(PartId, Option<PlaceId>)>,
}

pub(crate) fn keep_tool() -> Box<dyn Tool> {
    hand(Keeper::default())
}

impl Steps for Keeper {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if !take {
            return shown(mark, None);
        }
        if self.items.is_empty() && self.parts.is_empty() {
            return Outcome::refusal(NOTHING);
        }
        let name = (1..).map(|n| format!("Recipe {n}")).find(|name| cx.book.recipe_named(name, None).is_none());
        let name = name.unwrap_or_default();
        let ids = |all: &mut dyn Iterator<Item = &String>| Value::Arr(all.cloned().map(Value::Str).collect());
        let args = vec![
            ("name", Value::Str(name.clone())),
            ("items", ids(&mut self.items.iter().map(|id| &id.0))),
            ("parts", ids(&mut self.parts.iter().map(|(id, _)| &id.0))),
            ("base", point(at)),
        ];
        Outcome { runs: Some(row_args(args)), ..Outcome::done(Vec::new()).saying(format!("Kept as {name}")) }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Part(id, place) => {
                let Some(part) = cx.book.part(id).filter(|p| !p.meta.deleted) else { return Heard::Not };
                solids::pick(&mut self.parts, part, *place, cx.book);
            }
            Act::Parts(parts) => {
                solids::join(&mut self.parts, parts, &mut self.items, cx);
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        self.parts.clear();
        Outcome::clear()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        Some(self.parts.clone())
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Pick the base: the point that comes to the place where the recipe goes")
    }
}
