//! Recipes (3.3, V463): steps kept under a name, to be run again at another place. A step is a call as a program writes it, and its
//! numbers stay as they were drawn. A named value says which of them go along when it changes and by what share of the change, as a value
//! of a block does for its edges ([`crate::family`]); so at its drawn values a recipe gives its own steps, to the bit. Here only
//! its shape is checked: what a step does, and whether it can, the command it names says when it is run.

use crate::Point2;
use crate::card::joined;
use crate::family::{Values, mm, outside, own_names};
pub use crate::ids::RecipeId;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Book, Meta, SheetId};
use crate::placed::is_block;
use crate::refused::EditError;

/// The id of the command that runs one: a step with it runs another recipe.
pub const RUN: &str = "recipe";
/// The id of the command that keeps one, which no recipe has among its steps.
pub const KEEP: &str = "keep_recipe";
/// How many steps one runs with those of the recipes in it, and how deep they lie in one another, at most.
const MOST: usize = 10_000;
const DEEPEST: usize = 16;
/// How many values one has at most: it is tried at both ends of each before it is kept.
const VALUES: usize = 64;

/// A recipe of the project, versioned as a layer is.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub meta: Meta,
    pub def: RecipeDef,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecipeDef {
    /// Its own among the recipes.
    pub name: String,
    /// What it makes, in a sentence.
    pub text: String,
    pub varies: Vec<Input>,
    /// The point of its steps that comes to the place where it is run.
    pub base: Point2,
    /// Each as in a call of several rows: `{"row": "extrude", "args": {"outline": "step:0", …}, "layer": …}`.
    pub steps: Vec<Value>,
}

/// A value that may change from one run to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub name: String,
    /// What it is in the steps as they stand.
    pub drawn: f64,
    pub least: Option<f64>,
    pub most: Option<f64>,
    pub goes: Vec<Goes>,
}

/// One number of a step that goes along with a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Goes {
    pub step: usize,
    /// Where in the step's arguments it is, dots between: `corners.1.0` is the first number of the second corner.
    pub at: String,
    /// How far it goes for each 1 of the change.
    pub by: f64,
}

impl Recipe {
    pub fn id(&self) -> RecipeId {
        RecipeId(self.meta.id.clone())
    }
}

impl Book {
    /// Its recipes in order, without the deleted ones.
    pub fn live_recipes(&self) -> impl Iterator<Item = &Recipe> {
        self.recipes.iter().filter(|r| !r.meta.deleted)
    }

    /// One by its id, deleted or not.
    pub fn recipe(&self, id: &RecipeId) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.meta.id == id.0)
    }

    /// The live one of this name, in any case, but for `but`.
    pub fn recipe_named(&self, name: &str, but: Option<&RecipeId>) -> Option<&Recipe> {
        self.live_recipes().find(|r| r.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != r.meta.id))
    }

    /// The project as a recipe is run in it on `sheet`: nothing is drawn or built but the blocks that it may place, so it makes the
    /// same wherever it runs. What is hidden keeps its id, which no new thing gets.
    pub fn cleared(&self, sheet: &SheetId) -> Self {
        let mut book = self.clone();
        for s in book.sheets.iter_mut().filter(|s| !is_block(s) || s.id() == *sheet) {
            s.items.iter_mut().for_each(|item| item.meta.deleted = true);
        }
        book.parts.iter_mut().for_each(|part| part.meta.deleted = true);
        book
    }

    /// Refuses to take the name away from a recipe that another one runs.
    pub(crate) fn nobody_runs(&self, recipe: &Recipe) -> Result<(), EditError> {
        let name = &recipe.def.name;
        let runs = |r: &&Recipe| r.meta.id != recipe.meta.id && r.def.runs().any(|n| n.eq_ignore_ascii_case(name));
        self.live_recipes().find(runs).map_or(Ok(()), |by| {
            Err(EditError::Breaks(format!("{} runs {name}: change or delete that one first", by.def.name)))
        })
    }
}

impl Goes {
    /// The number it names among the steps.
    fn find<'a>(&self, steps: &'a mut [Value]) -> Option<&'a mut Value> {
        let Value::Obj(step) = steps.get_mut(self.step)? else { return None };
        let args = &mut step.iter_mut().find(|(key, _)| **key == *"args")?.1;
        let found = self.at.split('.').try_fold(args, |v, key| match v {
            Value::Obj(fields) => fields.iter_mut().find(|(k, _)| **k == *key).map(|(_, v)| v),
            Value::Arr(all) => all.get_mut(key.parse::<usize>().ok()?),
            _ => None,
        })?;
        found.as_f64().is_some().then_some(found)
    }

    fn said(&self) -> String {
        format!("`{}` of step {}", self.at, self.step)
    }
}

/// A number moved on. One that was written whole and stays whole is written so again, for a count takes no other.
fn moved(was: &Value, by: f64) -> Value {
    let to = was.as_f64().unwrap_or(0.0) + by;
    let whole = !matches!(was, Value::Float(_)) && to.trunc() == to && to.abs() < 1e15;
    match whole {
        true if to >= 0.0 => Value::Uint(to as u64),
        true => Value::Int(to as i64),
        false => Value::Float(to),
    }
}

impl Input {
    /// What it is drawn at, where that is not said (not a number): the first number that goes along whole.
    pub fn find_drawn(&mut self, steps: &mut [Value]) -> Result<(), String> {
        if self.drawn.is_nan() {
            let whole = self.goes.iter().find(|goes| goes.by == 1.0);
            let found = whole.and_then(|goes| goes.find(steps)?.as_f64());
            self.drawn =
                found.ok_or_else(|| format!("say what {} is `drawn` at: no number goes along whole", self.name))?;
        }
        Ok(())
    }

    /// Whether it can be `n`.
    pub fn takes(&self, n: f64) -> bool {
        outside(&self.name, n, self.least, self.most, "any").is_none()
    }

    /// Whether it says what it can be and which numbers go along, each there in the steps.
    fn check(&self, steps: &mut [Value]) -> Result<(), String> {
        let name = &self.name;
        if !self.takes(self.drawn) || [self.least, self.most].iter().flatten().any(|end| !end.is_finite()) {
            return Err(format!("the range of {name} holds the {} it is drawn at", mm(self.drawn)));
        }
        if self.goes.is_empty() {
            return Err(format!("{name} takes no number along"));
        }
        for goes in &self.goes {
            if goes.find(steps).is_none() {
                return Err(format!("{name} goes to {}, which is no number there", goes.said()));
            }
            if !goes.by.is_finite() || goes.by == 0.0 {
                return Err(format!("{name} goes to {} by nothing", goes.said()));
            }
        }
        Ok(())
    }
}

impl RecipeDef {
    /// Its steps with these values in them; what is not named is as drawn.
    pub fn steps_at(&self, values: &Values) -> Result<Vec<Value>, String> {
        let mut steps = self.steps.clone();
        for (name, value) in &values.0 {
            let Some(input) = self.varies.iter().find(|input| input.name == *name) else {
                let names = joined(&self.varies.iter().map(|input| &*input.name).collect::<Vec<_>>(), ", ");
                let has = if names.is_empty() { "none" } else { &names };
                return Err(format!("{} has no value `{name}`: it has {has}", self.name));
            };
            if let Some(why) = outside(name, *value, input.least, input.most, "any") {
                return Err(why);
            }
            let change = value - input.drawn;
            for goes in input.goes.iter().filter(|_| change != 0.0) {
                if let Some(number) = goes.find(&mut steps) {
                    *number = moved(number, goes.by * change);
                }
            }
        }
        Ok(steps)
    }

    /// The names of the recipes it runs.
    pub fn runs(&self) -> impl Iterator<Item = &str> {
        let run = |step: &&Value| step.get("row").and_then(Value::as_str) == Some(RUN);
        self.steps.iter().filter(run).filter_map(|step| step.at("args.name")?.as_str())
    }

    /// Whether it runs the one of this name, itself or through others.
    pub fn runs_ever(&self, book: &Book, name: &str) -> bool {
        let mut known: Vec<&str> = Vec::new();
        let mut next: Vec<&str> = self.runs().collect();
        while let Some(one) = next.pop() {
            if one.eq_ignore_ascii_case(name) {
                return true;
            }
            // A file may come from anywhere, and with a circle.
            if !known.iter().any(|known| known.eq_ignore_ascii_case(one)) {
                known.push(one);
                next.extend(book.recipe_named(one, None).into_iter().flat_map(|r| r.def.runs()));
            }
        }
        false
    }

    /// Whether `book` can take it, in the place of `but` where it is changed.
    pub fn check(&self, book: &Book, but: Option<&RecipeId>) -> Result<(), EditError> {
        own_names([&self.name], "a recipe").map_err(EditError::Breaks)?;
        if book.recipe_named(&self.name, but).is_some() {
            return Err(EditError::Invalid("another recipe has that name"));
        }
        if self.steps.is_empty() {
            return Err(EditError::Invalid("a recipe needs a step"));
        }
        for (n, step) in self.steps.iter().enumerate() {
            match step.get("row").and_then(Value::as_str) {
                None => return Err(EditError::Breaks(format!("step {n} names no command"))),
                Some(KEEP) => return Err(EditError::Breaks(format!("step {n} keeps a recipe, which none can do"))),
                Some(RUN) if step.at("args.use").is_some() => {
                    return Err(EditError::Breaks(format!(
                        "step {n} changes what a recipe made: a step runs one by its name"
                    )));
                }
                Some(_) => {}
            }
        }
        if self.varies.len() > VALUES {
            return Err(EditError::Breaks(format!("a recipe has {VALUES} values at most")));
        }
        own_names(self.varies.iter().map(|input| &input.name), "a value").map_err(EditError::Breaks)?;
        let mut steps = self.steps.clone();
        for input in &self.varies {
            input.check(&mut steps).map_err(EditError::Breaks)?;
        }
        self.reach(book, but, &mut Vec::new(), &mut Vec::new()).map(|_| ()).map_err(EditError::Breaks)
    }

    /// Whether it can be run: no recipe is missing, none runs itself, and there are not too many. Asked before each run too, for a file
    /// may come from anywhere.
    pub fn can_run(&self, book: &Book) -> Result<(), String> {
        self.in_all(book).map(|_| ())
    }

    /// How many steps it runs, with those of the recipes in it.
    pub fn in_all(&self, book: &Book) -> Result<usize, String> {
        self.reach(book, None, &mut Vec::new(), &mut Vec::new()).map(|[_, steps]| steps)
    }

    /// How deep the recipes lie in one another from here on, and how many steps they are in all, its own counted. `within` are those
    /// that run it, the outermost first; `known` has those that were looked at, so that many ways to one cost no more than one.
    fn reach<'a>(
        &'a self,
        book: &'a Book,
        but: Option<&RecipeId>,
        within: &mut Vec<&'a str>,
        known: &mut Vec<(&'a str, [usize; 2])>,
    ) -> Result<[usize; 2], String> {
        within.push(&self.name);
        let (mut under, mut steps) = (0, self.steps.len());
        for name in self.runs() {
            let same = |other: &str| other.eq_ignore_ascii_case(name);
            if let Some(from) = within.iter().position(|other| same(other)) {
                let first = within[from];
                let way = joined(&within[from..], ", ");
                let way = if from + 1 == within.len() { String::new() } else { format!(": {way}, {first}") };
                return Err(format!("{first} would run itself{way}"));
            }
            let [deep, more] = match known.iter().find(|(other, _)| same(other)) {
                Some((_, reach)) => *reach,
                None => match book.recipe_named(name, but) {
                    Some(inner) => inner.def.reach(book, but, within, known)?,
                    None => return Err(format!("{} runs `{name}`, and no recipe has that name", self.name)),
                },
            };
            (under, steps) = (under.max(deep), steps.saturating_add(more));
        }
        let name = &self.name;
        if under >= DEEPEST {
            return Err(format!("recipes lie {DEEPEST} deep in one another at most, and {name} would be deeper"));
        }
        if steps > MOST {
            return Err(format!(
                "{name} would run {steps} steps with those of the recipes in it, and {MOST} is the most"
            ));
        }
        within.pop();
        known.push((name, [under + 1, steps]));
        Ok([under + 1, steps])
    }
}

impl ToJson for Recipe {
    fn write(&self, out: &mut Out) {
        out.obj().field("meta", &self.meta).field("def", &self.def);
    }
}

impl FromJson for Recipe {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { meta: f.req("meta")?, def: f.req("def")? })
    }
}

impl ToJson for RecipeDef {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("name", &self.name)
            .field("text", &self.text)
            .field_if(!self.varies.is_empty(), "varies", &self.varies)
            .field_if(self.base != Point2::ORIGIN, "base", &self.base)
            .field("steps", &self.steps);
    }
}

impl FromJson for RecipeDef {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (name, text) = (f.req("name")?, f.or("text", String::new())?);
        let (varies, base) = (f.or("varies", Vec::new())?, f.or("base", Point2::ORIGIN)?);
        Ok(Self { name, text, varies, base, steps: f.req("steps")? })
    }
}

impl ToJson for Input {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("name", &self.name)
            .field("drawn", &self.drawn)
            .field_if(self.least.is_some(), "least", &self.least)
            .field_if(self.most.is_some(), "most", &self.most)
            .field("goes", &self.goes);
    }
}

impl FromJson for Input {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (name, drawn, goes) = (f.req("name")?, f.req("drawn")?, f.req("goes")?);
        Ok(Self { name, drawn, least: f.opt("least")?, most: f.opt("most")?, goes })
    }
}

/// `{"step": 0, "at": "corners.1.0", "by": 0.5}`; without `by`, as far as the value.
impl ToJson for Goes {
    fn write(&self, out: &mut Out) {
        out.obj().field("step", &(self.step as u64)).field("at", &self.at).field_if(self.by != 1.0, "by", &self.by);
    }
}

impl FromJson for Goes {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { step: f.req::<u32>("step")? as usize, at: f.req("at")?, by: f.or("by", 1.0)? })
    }
}
