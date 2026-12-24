//! Array by pick and by call: copies of the selection in rows and columns, or round a centre (`docs/PLANE.md` M10).

use crate::call::why;
use crate::fields;
use crate::mark;
use crate::operator::carry_selection;
use crate::refs::{self, TOL};
use crate::tool::{picked, target};
use crate::transform::carried_item;
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::model::ItemId;
use ludwig_ops::table::ludwig;
use ludwig_plane::array::{self, Fault, MOST};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

/// The command as it is offered.
pub(crate) const ENTRY: Entry = Entry::tool(
    &ludwig::ARRAY,
    tool,
    Call::new(call, r#"{"items":["wall"],"columns":4,"rows":3,"spacing":[1200,900]}"#),
);

/// What a program writes to call `array`.
pub(crate) const TAKES: Takes = Takes {
    id: "array",
    fields: &[
        fields::ITEMS,
        ("columns", r#"{"type":"integer","minimum":1,"description":"Places along x, the original's included."}"#),
        ("rows", r#"{"type":"integer","minimum":1,"description":"Places along y, the original's included."}"#),
        (
            "spacing",
            r#"{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"From one column to the next along x, then from one row to the next along y, in the sheet's units. One row or one column alone follows both as a slanted line."}"#,
        ),
        fields::BASE,
        fields::COUNT,
        fields::DEGREES,
    ],
};

/// The preview draws this many items at most; the array still makes them all.
const SHOWN: usize = 1_000;

fn refusal(fault: Fault) -> &'static str {
    match fault {
        Fault::Alone => "an array needs two places or more",
        Fault::Many => "an array makes at most 10,000 items",
        Fault::Together => "the copies would lie on each other: columns need a spacing across, rows one up or down",
        Fault::Turn => "turn by at most 360 degrees",
    }
}

/// Why nothing was made: the numbers, or an item that cannot be copied so.
enum Refused {
    Numbers(Fault),
    Item(refs::Fault),
}

/// The copies of every item through every motion, each under a new name.
fn copies(cx: &mut Cx, items: &[ItemId], motions: Result<Vec<Motion>, Fault>) -> Result<Vec<Edit>, Refused> {
    let motions = motions.map_err(Refused::Numbers)?;
    if motions.len() * items.len() > MOST {
        return Err(Refused::Numbers(Fault::Many));
    }
    let mut edits = Vec::new();
    for motion in &motions {
        edits.extend(carry_selection(cx, items, motion, true).map_err(Refused::Item)?);
    }
    Ok(edits)
}

/// `{"items": ids, "columns": n, "rows": n, "spacing": [x, y]}`, or round a centre
/// `{"items": ids, "base": ref, "count": n, "degrees": number}`, a full turn when `degrees` is left out.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let items: Vec<String> = f.req("items")?;
        let has = |keys: &[&str]| keys.iter().any(|k| matches!(f.get(k), Ok(Some(_))));
        let motions = match (has(&["columns", "rows", "spacing"]), has(&["base", "count", "degrees"])) {
            (true, false) => {
                let [x, y]: [f64; 2] = f.req("spacing")?;
                array::grid(f.req("columns")?, f.req("rows")?, Vec2::new(x, y), TOL)
            }
            (false, true) => {
                let centre = crate::call::curves(cx).resolve(&f.req("base")?, TOL);
                let centre = centre.ok_or_else(|| Error::new("reference does not resolve").in_field("base"))?;
                array::ring(centre, f.req("count")?, f.or("degrees", 360.0)?)
            }
            _ => return Err(Error::new("give columns, rows and spacing, or base and count with degrees if need be")),
        };
        Ok::<_, Error>((items.into_iter().map(ItemId).collect::<Vec<_>>(), motions))
    };
    let (items, motions) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    copies(cx, &items, motions).map_err(|refused| match refused {
        Refused::Numbers(fault) => refusal(fault).into(),
        Refused::Item(fault) => why(fault),
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(ArrayTool {
        items: vec![],
        round: false,
        numbers: [[Some(3.0), Some(2.0)], [Some(6.0), Some(360.0)]],
        base: None,
        at: None,
    })
}

/// In rows and columns, pick a base point, then where the nearest copy across and up puts it. Round a centre, pick
/// the centre.
struct ArrayTool {
    items: Vec<ItemId>,
    round: bool,
    /// Columns and rows, then places and degrees, as typed; nothing where what is typed is no number.
    numbers: [[Option<f64>; 2]; 2],
    base: Option<Point2>,
    at: Option<Point2>,
}

impl ArrayTool {
    /// The copies with the pointer at `at`; `None` before the base point is picked.
    fn motions(&self, at: Point2) -> Option<Result<Vec<Motion>, Fault>> {
        let whole = |n: f64| if n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n) { n as u32 } else { 0 };
        let [a, b] = self.numbers[usize::from(self.round)].map(Option::unwrap_or_default);
        if self.round {
            return Some(array::ring(at, whole(a), b));
        }
        self.base.map(|base| array::grid(whole(a), whole(b), at - base, TOL))
    }

    fn draft(&self, cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        let (Some(Some(Ok(motions))), Some(sheet)) = (self.at.map(|at| self.motions(at)), cx.active()) else {
            return draft;
        };
        let items: Vec<_> = self.items.iter().filter_map(|id| sheet.item(id).filter(|i| !i.meta.deleted)).collect();
        let every = motions.iter().flat_map(|m| items.iter().enumerate().map(move |(i, item)| (m, i, *item)));
        for (motion, index, item) in every.take(SHOWN) {
            let Ok(placed) = carried_item(item, motion, index, TOL) else { return Draft::default() };
            draft.parts.extend(Derived::on(cx.book, cx.print(), &placed).parts);
        }
        draft
    }
}

impl Tool for ArrayTool {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            _ => return Outcome::default(),
        };
        let (curves, hit) = target(p, cx, self.base, &[]);
        let (at, _) = picked(p, &curves, hit.as_ref());
        self.at = Some(at);
        if pick {
            match self.motions(at) {
                Some(motions) => {
                    let items = self.items.clone();
                    return match copies(cx, &items, motions) {
                        Ok(edits) => Outcome::done(edits),
                        Err(Refused::Numbers(fault)) => Outcome::refusal(refusal(fault)),
                        Err(Refused::Item(_)) => Outcome::refusal("a copy leaves model space"),
                    };
                }
                None => self.base = Some(at),
            }
        }
        let mut draft = self.draft(cx);
        if let Some(s) = hit {
            draft.parts.push(mark::mark(&s, cx.units_per_px));
        }
        Outcome::draft(draft)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Text { text, .. } => self.numbers[usize::from(self.round)] = json::from_str(text).unwrap_or_default(),
            Act::Cycle => {
                self.round = !self.round;
                self.base = None;
            }
            _ => return Outcome::default(),
        }
        Outcome::draft(self.draft(cx))
    }

    fn hand(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        Outcome::clear()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), choice: Some([usize::from(self.round), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let ways = &["Grid", "Ring"];
        let [a, b] = self.numbers[usize::from(self.round)];
        if self.round {
            return Talk::new("Pick the centre")
                .number(&["count"], "Places", Number::count(a, 2))
                .number(&["degrees"], "Degrees", Number::angle(b))
                .way(&["base", "count"], "Way", 1, ways);
        }
        Talk::new("Pick a base point, then the place of the next copy across and up")
            .number(&["columns"], "Columns", Number::count(a, 1))
            .number(&["rows"], "Rows", Number::count(b, 1))
            .way(&["spacing", "base"], "Way", 0, ways)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
