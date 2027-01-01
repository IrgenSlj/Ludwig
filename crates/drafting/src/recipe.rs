//! Recipes by call (3.3, V463): `recipe` runs one that is kept, at a place and with values of its own, and `keep_recipe` keeps steps
//! as one. The session runs the steps ([`Rows`]): here is only which they are, and what they are tried at before they are kept.

mod again;
mod hand;
mod moved;
mod weigh;

use crate::call::TURN;
use crate::family::Changes;
use crate::refs::{Ref, TOL, curves};
use crate::sizes::Carry;
use crate::transform::rotation;
use crate::written::{self, Written, told};
use crate::{Command, fields, solids};
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::family::{Values, mm};
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::Book;
use ludwig_book::places::Pose;
use ludwig_book::recipe::{Input, Recipe, RecipeDef};
use ludwig_book::used::{UseDef, UseId};
use ludwig_book::{placed, section};
use ludwig_ops::table::ludwig;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Over, Rows};

pub(crate) const COMMAND: Command = Command::new(
    "Runs a kept recipe at a place, or gives what it made other values.",
    Entry::tool(
        &ludwig::RECIPE,
        hand::run_tool,
        Call::rows(run, r#"{"name":"Bay","at":[8000,0],"values":[{"name":"height","to":2800}]}"#),
    ),
    &[
        fields::NAME,
        fields::AT,
        fields::DEGREES,
        fields::RISE,
        fields::VALUES,
        (
            "use",
            r#"{"type":"string","description":"In place of name: any thing that a run made, by its id. What it made changes in place to the `values`; the others stay as they are. What a person changed since stays too, and the answer names it."}"#,
        ),
        (
            "take",
            r#"{"type":"array","items":{"type":"string"},"description":"With use: things of it that a person changed or took away, by their ids, to have them as the recipe makes them."}"#,
        ),
    ],
);

pub(crate) const KEEP_COMMAND: Command = Command::new(
    "Keeps steps as a recipe, with values that may change.",
    Entry::tool(
        &ludwig::KEEP_RECIPE,
        hand::keep_tool,
        Call::rows(
            keep,
            r#"{"name":"Post","text":"A square post.","steps":[{"row":"rectangle","args":{"corners":[[0,0],[300,300]]}},{"row":"extrude","args":{"outline":"step:0","depth":3000}}],"varies":[{"name":"height","least":2000,"goes":[{"step":1,"at":"depth"}]}]}"#,
        ),
    ),
    &[
        fields::NAME,
        fields::TEXT,
        (
            "steps",
            r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"row":{"type":"string"},"args":{"type":"object"},"layer":{"type":"string"},"look":{"type":"object"},"sheet":{"type":"string"}},"required":["row"],"additionalProperties":false},"description":"The rows it runs, each as in `then`; the first is step 0. One may be a `recipe`."}"#,
        ),
        (
            "varies",
            r#"{"type":"array","items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"drawn":{"type":"number","description":"What it is in the steps; left out, the first number that goes along whole."},"least":{"type":"number"},"most":{"type":"number"},"shown":{"type":"number","description":"In place of goes, once the recipe is kept: what it is now, as you changed the items and parts you name. The numbers that changed go along."},"goes":{"type":"array","minItems":1,"description":"The numbers that go along; left out, as they are kept.","items":{"type":"object","properties":{"step":{"type":"integer","minimum":0},"at":{"type":"string","description":"Where in its args the number is, as depth or corners.1.0."},"by":{"type":"number","description":"How far it goes for each 1 of the value; 1 when left out."}},"required":["step","at"],"additionalProperties":false}}},"required":["name"],"additionalProperties":false},"description":"The values that may change, and the numbers of the steps that go along. Each is tried at its least and its most."}"#,
        ),
        fields::ITEMS,
        fields::PARTS,
        fields::BASE,
        fields::RENAME,
        fields::REMOVE,
    ],
);

/// The recipe of this name.
fn named<'a>(book: &'a Book, name: &str) -> Result<&'a Recipe, String> {
    book.recipe_named(name, None).ok_or_else(|| {
        let all: Vec<&str> = book.live_recipes().map(|r| &*r.def.name).collect();
        let there =
            if all.is_empty() { "the project has none".into() } else { format!("there are {}", joined(&all, ", ")) };
        format!("no recipe `{name}`: {there}")
    })
}

/// A row that takes what the steps made.
fn row(id: &str, args: Vec<(&str, Value)>) -> Value {
    row_args(vec![("row", Value::Str(id.into())), ("args", row_args(args))])
}

fn row_args(args: Vec<(&str, Value)>) -> Value {
    Value::Obj(args.into_iter().map(|(key, v)| (key.into(), v)).collect())
}

fn point(p: Point2) -> Value {
    Value::Arr(vec![Value::Float(p.x), Value::Float(p.y)])
}

/// `{"name": "Bay", "at": [8000, 0], "degrees": 90, "rise": 3000, "values": [{"name": "height", "to": 2800}]}`, or [`again::again`].
fn run(args: &Value, cx: &mut Cx) -> Result<Rows, String> {
    if args.get("use").is_some() {
        return again::again(&Fields::of(args).map_err(|e| e.to_string())?, cx);
    }
    let read = |f: Fields| {
        let at = (f.opt::<Ref>("at")?, f.or("degrees", 0.0)?, f.or("rise", 0.0)?);
        Ok::<_, Error>((f.req::<String>("name")?, at, f.opt::<Changes>("values")?))
    };
    let (name, (at, degrees, rise), changes) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let recipe = named(cx.book, &name)?;
    let def = &recipe.def;
    def.can_run(cx.book)?;
    let at = match at {
        Some(at) => curves(cx).resolve(&at, TOL).ok_or("`at` does not resolve")?,
        None => Point2::ORIGIN,
    };
    let mut values = Values::default();
    if let Some(changes) = changes {
        changes.to(&mut values);
    }
    let steps = def.steps_at(&values)?;
    let used = UseDef { recipe: recipe.id(), values, on: cx.sheet.clone(), at, degrees, rise, made: Vec::new() };
    Ok(Rows::Run { called: def.name.clone(), steps, over: over(cx.book, def.base, &used)?, used })
}

/// What takes all that a recipe makes, where its steps draw it, to where a run has it.
fn over(book: &Book, base: Point2, run: &UseDef) -> Result<Vec<Over>, String> {
    let UseDef { ref on, at, degrees, rise, .. } = *run;
    let figure = book.sheet(on).filter(|s| placed::is_figure(s)).and_then(section::zero);
    // By the same motion as the solids, to the bit.
    let over = |row: Value, by: Carry| {
        let plane = move |frame: &Frame| by.pose(Pose::from(frame), figure.as_ref()?).map(|at| at.frame);
        Over { row, plane: Box::new(plane) }
    };
    let mut all = Vec::new();
    if at != base || rise != 0.0 {
        let to = vec![("base", point(base)), ("target", point(at)), ("rise", Value::Float(rise))];
        all.push(over(row("move", to), Carry { motion: Motion::moved(at - base), rise }));
    }
    if degrees != 0.0 {
        let turn = vec![("base", point(at)), ("degrees", Value::Float(degrees))];
        all.push(over(row("rotate", turn), rotation(at, degrees).ok_or(TURN)?.into()));
    }
    Ok(all)
}

/// A value as a call says it: what it is drawn at may be left out where a number goes along whole. In place of what goes along, what
/// it is `shown` at, where the things that are picked were changed to that.
struct Varies {
    /// It goes to nothing where the call does not say to what.
    input: Input,
    shown: Option<f64>,
}

impl FromJson for Varies {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (name, drawn, shown) = (f.req("name")?, f.or("drawn", f64::NAN)?, f.opt("shown")?);
        let goes = f.or("goes", Vec::new())?;
        Ok(Self { input: Input { name, drawn, least: f.opt("least")?, most: f.opt("most")?, goes }, shown })
    }
}

/// The value that was shown, with the numbers that went along; the others of the recipe stay. What it is to be tried at.
fn shown(def: &mut RecipeDef, mut varies: Vec<Varies>, now: &Written) -> Result<(String, Vec<Value>), String> {
    let (Some(Varies { mut input, shown: Some(to) }), true) = (varies.pop(), varies.is_empty()) else {
        return Err("show one value at a time: change what hangs on it and nothing else".into());
    };
    let (name, by) = (input.name.clone(), to - input.drawn);
    if !by.is_finite() || by == 0.0 {
        return Err(format!("say what {name} is `drawn` at, and another number that it is `shown` at"));
    }
    input.goes = told::gone_along(&def.steps, &now.steps, by)?;
    def.varies.retain(|other| other.name != name);
    def.varies.push(input);
    let steps = def.steps_at(&Values(vec![(name.clone(), to)]))?;
    Ok((format!("{} with {name} {}", def.name, mm(to)), steps))
}

/// `{"name": "Post", "text": "…", "steps": [{"row", "args", …}], "varies": [{"name": "height", "least": 2000, "goes": [{"step": 1,
/// "at": "depth"}]}], "base": [0, 0]}`; `{"name": "Post", "remove": true}` alone takes it away, and
/// `"rename"` gives it another name.
fn keep(args: &Value, cx: &mut Cx) -> Result<Rows, String> {
    let read = |f: Fields| {
        let shape = (f.opt::<String>("text")?, f.opt::<Vec<Value>>("steps")?, f.opt::<Vec<Varies>>("varies")?);
        let picked = (f.or("items", Vec::<String>::new())?, f.or("parts", Vec::<String>::new())?);
        let name = (f.req::<String>("name")?, f.opt::<String>("rename")?);
        Ok::<_, Error>((name, shape, picked, f.opt::<Ref>("base")?, f.or("remove", false)?))
    };
    let ((name, rename), (text, steps, mut varies), (items, parts), base, remove) =
        Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    if remove {
        let recipe = named(cx.book, name.trim())?;
        let uses: Vec<UseId> =
            cx.book.live_uses().filter(|(_, of)| of.meta.id == recipe.meta.id).map(|(u, _)| u.id()).collect();
        let edits = [let_go(cx, recipe, uses), vec![Edit::DeleteRecipe { id: recipe.id() }]].concat();
        return Ok(Rows::Try { each: Vec::new(), edits, proof: None });
    }
    let old = match rename {
        Some(_) => Some(named(cx.book, name.trim())?),
        None => cx.book.recipe_named(name.trim(), None),
    };
    let mut def = old.map(|r| r.def.clone()).unwrap_or_else(|| RecipeDef {
        name: String::new(),
        text: String::new(),
        varies: Vec::new(),
        base: Point2::ORIGIN,
        steps: Vec::new(),
    });
    def.name = rename.as_deref().unwrap_or(&name).trim().to_owned();
    def.text = text.unwrap_or(def.text);
    if let Some(at) = base {
        def.base = curves(cx).resolve(&at, TOL).ok_or("`base` does not resolve")?;
    }
    let (mut proof, mut as_shown) = (None, None);
    if let Some(steps) = steps {
        def.steps = steps;
    } else if !(items.is_empty() && parts.is_empty()) {
        let parts = if parts.is_empty() { Vec::new() } else { solids::named(cx, &parts)? };
        let written = written::written(cx, &items, &parts)?;
        proof = Some(written.proof(cx.book));
        if varies.as_ref().is_some_and(|all| all.iter().any(|v| v.shown.is_some())) {
            as_shown = Some(shown(&mut def, varies.take().unwrap_or_default(), &written)?);
        } else {
            def.steps = written.steps;
        }
    }
    if let Some(varies) = varies {
        if varies.iter().any(|v| v.shown.is_some()) {
            return Err("name the `items` and the `parts` that were changed to show it".into());
        }
        let mut inputs: Vec<Input> = varies.into_iter().map(|v| v.input).collect();
        for input in inputs.iter_mut().filter(|input| input.goes.is_empty()) {
            let Some(was) = def.varies.iter().find(|was| was.name == input.name) else { continue };
            input.goes.clone_from(&was.goes);
            if input.drawn.is_nan() && old.is_some_and(|old| old.def.steps == def.steps) {
                input.drawn = was.drawn;
            }
        }
        def.varies = inputs;
        for input in &mut def.varies {
            input.find_drawn(&mut def.steps)?;
        }
    }
    let id = old.map(Recipe::id);
    def.check(cx.book, id.as_ref()).map_err(|e| e.to_string())?;
    // What was shown comes first, for it is held against the things as they are now.
    let mut each: Vec<_> = as_shown.into_iter().collect();
    // What runs as it did was tried when it was kept.
    if old.is_none_or(|old| (&old.def.steps, &old.def.varies) != (&def.steps, &def.varies)) {
        each.extend(tries(&def)?);
    }
    let edits = match old {
        Some(old) => {
            let uses = cx.book.let_go(old, &def);
            [let_go(cx, old, uses), vec![Edit::SetRecipe { id: old.id(), def }]].concat()
        }
        None => vec![Edit::AddRecipe { id: cx.ids.recipe(cx.book), def }],
    };
    Ok(Rows::Try { each, edits, proof })
}

/// What these runs made stays as it is, and no value of theirs changes it any more.
fn let_go(cx: &mut Cx, recipe: &Recipe, uses: Vec<UseId>) -> Vec<Edit> {
    if !uses.is_empty() {
        let (name, times) =
            (&recipe.def.name, if uses.len() == 1 { "once".into() } else { format!("{} times", uses.len()) });
        cx.notes
            .push(format!("{name} is placed {times}: what is there stays as it is, and follows the recipe no more"));
    }
    uses.into_iter().map(|id| Edit::DeleteUse { id }).collect()
}

/// What it is tried at before it is kept: as drawn, then each value at its least and its most alone, then all at once.
fn tries(def: &RecipeDef) -> Result<Vec<(String, Vec<Value>)>, String> {
    let mut all = vec![Values::default()];
    for end in [|input: &Input| input.least, |input: &Input| input.most] {
        let ends =
            def.varies.iter().filter_map(|input| Some((input.name.clone(), end(input).filter(|e| *e != input.drawn)?)));
        let ends: Vec<(String, f64)> = ends.collect();
        all.extend(ends.iter().map(|one| Values(vec![one.clone()])));
        if ends.len() > 1 {
            all.push(Values(ends));
        }
    }
    let tried = |values: &Values| {
        let said: Vec<String> = values.0.iter().map(|(name, v)| format!("{name} {}", mm(*v))).collect();
        let with = if said.is_empty() { String::new() } else { format!(" with {}", joined(&said, ", ")) };
        Ok((format!("{}{with}", def.name), def.steps_at(values)?))
    };
    all.iter().map(tried).collect()
}
