//! Array by pick and by call: copies of the selection in rows and columns, or round a centre (`docs/PLANE.md` M10). A solid
//! is not copied: it stands once more in each place.

use crate::call::why;
use crate::grid::crossings;
use crate::operator::carry_selection;
use crate::refs::{self, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use crate::transform::carried_item;
use crate::{Command, extrude, fields, solids};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::model::{Book, ItemId, Part, SheetId};
use ludwig_book::paint::{self, Geom};
use ludwig_ops::table::ludwig;
use ludwig_plane::array::{self, Fault, MOST};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, GUIDE, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const COMMAND: Command = Command::new(
    "Repeats items or a solid in rows and columns or round a point.",
    Entry::tool(
        &ludwig::ARRAY,
        tool,
        Call::new(call, r#"{"items":["wall"],"columns":4,"rows":3,"spacing":[1200,900]}"#),
    ),
    &[
        fields::ITEMS,
        fields::PART,
        ("columns", r#"{"type":"integer","minimum":1,"description":"Places along x, the original's included."}"#),
        ("rows", r#"{"type":"integer","minimum":1,"description":"Places along y, the original's included."}"#),
        (
            "spacing",
            r#"{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"From one column to the next along x, then from one row to the next along y, in the sheet's units. One row or one column alone follows both as a slanted line."}"#,
        ),
        fields::BASE,
        fields::COUNT,
        fields::DEGREES,
        CROSSINGS,
    ],
);

const CROSSINGS: Field = (
    "crossings",
    r#"{"type":"boolean","description":"With `part`: the solid stands on every crossing of the building's grid, its middle on each."}"#,
);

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

/// The part, on the figure in hand, stands once more through every motion, from each place it has. Its first place stays the
/// first: a part made with others is made as they stand there.
fn stood(cx: &mut Cx, part: &Part, motions: Result<Vec<Motion>, Fault>) -> Result<Edit, &'static str> {
    let (_, figure) = extrude::figure(cx)?;
    let motions = motions.map_err(refusal)?;
    let mut def = part.def.clone();
    let from: Vec<Frame> = def.places.iter().map(|p| p.frame).collect();
    if (motions.len() + 1) * from.len() > MOST {
        return Err("a solid stands in at most 10,000 places");
    }
    for (by, at) in motions.iter().flat_map(|m| from.iter().map(move |at| (m, at))) {
        def.places.add(solids::carried(at, &figure, by).ok_or("the solid cannot stand there")?);
    }
    cx.notes.push(format!("stands {} in {} places", def.name, def.places.len()));
    Ok(Edit::SetPart { id: part.id(), def })
}

/// `{"items": ids, "columns": n, "rows": n, "spacing": [x, y]}`, or round a centre
/// `{"items": ids, "base": ref, "count": n, "degrees": number}`, a full turn when `degrees` is left out. With `"part": id` for
/// the items the solid stands again so, on the plane of its figure, which is the sheet; with `"crossings": true`, on every crossing
/// of the grid.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let (items, part) = (f.opt::<Vec<String>>("items")?, f.opt::<String>("part")?);
        if items.is_some() == part.is_some() {
            return Err(Error::new("give `items`, or `part` for a solid"));
        }
        let crossings = f.or("crossings", false)?;
        let has = |keys: &[&str]| keys.iter().any(|k| matches!(f.get(k), Ok(Some(_))));
        let motions = match (has(&["columns", "rows", "spacing"]), has(&["base", "count", "degrees"])) {
            (false, false) if crossings && part.is_some() => None,
            _ if crossings => return Err(Error::new("`crossings` goes with `part` and nothing else")),
            (true, false) => {
                let [x, y]: [f64; 2] = f.req("spacing")?;
                Some(array::grid(f.req("columns")?, f.req("rows")?, Vec2::new(x, y), TOL))
            }
            (false, true) => {
                let centre = crate::call::curves(cx).resolve(&f.req("base")?, TOL);
                let centre = centre.ok_or_else(|| Error::new("reference does not resolve").in_field("base"))?;
                Some(array::ring(centre, f.req("count")?, f.or("degrees", 360.0)?))
            }
            _ => return Err(Error::new("give columns, rows and spacing, or base and count with degrees if need be")),
        };
        Ok::<_, Error>((items.unwrap_or_default().into_iter().map(ItemId).collect::<Vec<_>>(), part, motions))
    };
    let (items, part, motions) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    if let Some(id) = part {
        let part = crate::combine::part(cx, &id)?;
        if part.def.of != *cx.sheet {
            return Err(format!("{} is repeated on its own figure: open {}", part.def.name, part.def.of.0));
        }
        return match motions {
            Some(motions) => stood(cx, part, motions).map(|edit| vec![edit]).map_err(Into::into),
            None => crossings::stood(cx, part).map_err(|fault| fault.words()),
        };
    }
    let motions = motions.unwrap_or(Err(Fault::Alone));
    solids::tell(cx, &items, "array takes `part` for a solid");
    copies(cx, &items, motions).map_err(|refused| match refused {
        Refused::Numbers(fault) => refusal(fault).into(),
        Refused::Item(fault) => why(fault),
    })
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(ArrayTool { items: vec![], way: 0, numbers: [[Some(3.0), Some(2.0)], [Some(6.0), Some(360.0)]], base: None })
}

/// In rows and columns, pick a base point, then where the nearest copy across and up puts it. Round a centre, pick
/// the centre.
struct ArrayTool {
    items: Vec<ItemId>,
    /// Which of [`WAYS`].
    way: usize,
    /// Columns and rows, then places and degrees, as typed; nothing where what is typed is no number.
    numbers: [[Option<f64>; 2]; 2],
    base: Option<Point2>,
}

/// From the third on the solids made from what is selected stand again, and no line is copied.
const WAYS: &[&str] = &["Grid", "Ring", "Solids in a grid", "Solids in a ring", "Solids on every crossing"];
const ON_CROSSINGS: usize = 4;

impl ArrayTool {
    /// How many of the ways there are for what is selected.
    fn ways(&self, book: &Book, sheet: &SheetId) -> usize {
        match (solids::of(book, sheet, &self.items).is_empty(), book.live_grid().is_some()) {
            (true, _) => 2,
            (false, there) => ON_CROSSINGS + usize::from(there),
        }
    }

    fn round(&self) -> bool {
        self.way % 2 == 1
    }

    /// The copies with the pointer at `at`; `None` before the base point is picked.
    fn motions(&self, at: Point2) -> Option<Result<Vec<Motion>, Fault>> {
        let whole = |n: f64| if n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n) { n as u32 } else { 0 };
        let [a, b] = self.numbers[usize::from(self.round())].map(Option::unwrap_or_default);
        if self.round() {
            return Some(array::ring(at, whole(a), b));
        }
        self.base.map(|base| array::grid(whole(a), whole(b), at - base, TOL))
    }

    fn draft(&self, at: Point2, cx: &Cx) -> Draft {
        let mut draft = Draft::default();
        if self.way == ON_CROSSINGS {
            let Ok((_, plan)) = extrude::figure(cx) else { return draft };
            let all = solids::of(cx.book, cx.sheet, &self.items);
            let segs = all.into_iter().flat_map(|part| crossings::seen(cx, part, &plan)).collect();
            draft.parts.push(paint::Part { geom: Geom::Lines { segs, width: cx.units_per_px }, colour: GUIDE });
            return draft;
        }
        let (Some(Ok(motions)), Some(sheet)) = (self.motions(at), cx.active()) else {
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

impl Steps for ArrayTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.base)
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take && self.way == ON_CROSSINGS {
            let mut edits = Vec::new();
            for part in solids::of(cx.book, cx.sheet, &self.items) {
                match crossings::stood(cx, part) {
                    Ok(more) => edits.extend(more),
                    Err(fault) => return Outcome::refusal(fault.short()),
                }
            }
            return Outcome::done(edits);
        }
        if take {
            let Some(motions) = self.motions(at) else {
                self.base = Some(at);
                return shown(mark, self.draft(at, cx).parts);
            };
            let items = self.items.clone();
            if self.way >= 2 {
                let all = solids::of(cx.book, cx.sheet, &items);
                let edits: Result<Vec<_>, _> = all.into_iter().map(|part| stood(cx, part, motions.clone())).collect();
                return edits.map_or_else(Outcome::refusal, Outcome::done);
            }
            return match copies(cx, &items, motions) {
                Ok(edits) => Outcome::done(edits),
                Err(Refused::Numbers(fault)) => Outcome::refusal(refusal(fault)),
                Err(Refused::Item(_)) => Outcome::refusal("a copy leaves model space"),
            };
        }
        shown(mark, self.draft(at, cx).parts)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.numbers[usize::from(self.round())] = json::from_str(text).unwrap_or_default()
            }
            Act::Cycle => {
                self.way = (self.way + 1) % self.ways(cx.book, cx.sheet);
                self.base = None;
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        self.items = items;
        Outcome::clear()
    }

    fn forget(&mut self) {
        self.base = None;
    }

    fn begun(&self) -> bool {
        self.base.is_some()
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), choice: Some([usize::from(self.round()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let ways = &WAYS[..self.ways(at.book, at.sheet)];
        let [a, b] = self.numbers[usize::from(self.round())];
        if self.way == ON_CROSSINGS {
            return Talk::new("Click to stand it on every crossing of the grid").way(
                &["crossings"],
                "Way",
                self.way,
                ways,
            );
        }
        if self.round() {
            return Talk::new("Pick the centre")
                .number(&["count"], "Places", Number::count(a, 2))
                .number(&["degrees"], "Degrees", Number::angle(b))
                .way(&["base", "count"], "Way", self.way, ways);
        }
        Talk::new("Pick a base point, then the place of the next copy across and up")
            .number(&["columns"], "Columns", Number::count(a, 1))
            .number(&["rows"], "Rows", Number::count(b, 1))
            .way(&["spacing", "base"], "Way", self.way, ways)
    }
}
