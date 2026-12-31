//! Split, by hand and by call: a straight line of the figure cuts a part in two (K2f), one that is there or one through two places. Each half is a part with
//! its own name. Both keep the outline and name the line, so both solids follow the drawing, and one undo makes them one.

use crate::Command;
use crate::call::two;
use crate::combine::{NO_PART, live, of_outlines, outline, part, under, whole};
use crate::fields;
use crate::refs::{TOL, curves, segment};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown, unused};
use ludwig_book::Vec2;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Definition, Half, Item, ItemId, Part, PartId, Path};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Cuts a solid in two along a line of its figure, or through two places.",
    Entry::tool(&ludwig::SPLIT, tool, Call::new(call, r#"{"part":"part","by_line":"line"}"#)),
    &[
        fields::PART,
        (
            "by_line",
            r#"{"type":"string","minLength":1,"description":"The id of one straight line on the figure the part is made from. It cuts upright and goes on past its ends; both halves follow it."}"#,
        ),
        (
            "through",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"In place of by_line: two places on the part's figure. The line through them is drawn there, and cuts."}"##,
        ),
        (
            "keep",
            r#"{"enum":["left","right"],"description":"The side of the line, as it runs, that the part keeps: left when omitted. The other half is the new part, called name."}"#,
        ),
        fields::NAME,
    ],
);

const IN_USE: &str = "another part is made with this one: split that one";
const APART: &str = "a cut runs through two places that are apart";
const ELSEWHERE: &str = "places are picked on the drawing the part is made from: go there, or pick it in 3D";

/// What a part is split along.
enum Along {
    /// A line that is on its figure.
    Line(ItemId),
    /// A line through two places, which is drawn there.
    Places([Point2; 2]),
}

/// A line of the figure where it lies, when it is one straight line.
fn straight(item: &Item) -> Option<[Point2; 2]> {
    let Body::Path(path) = &item.body else { return None };
    if item.meta.deleted {
        return None;
    }
    Path::new(crate::cut::placed_path(item, &path.path).ok()?, path.scale).straight()
}

/// How far `p` is to the left of a line, as it runs; below zero on its right.
fn left_by([from, to]: [Point2; 2], p: Point2) -> f64 {
    (to - from).cross(p - from) / from.distance(to)
}

/// Whether the point is on the side of each of its lines that the part keeps, so of two halves the one there is picked.
pub(crate) fn keeps(cx: &Cx, def: &Definition, at: Point2) -> bool {
    let sheet = cx.book.sheet(&def.of);
    def.halves.iter().all(|half| {
        let line = sheet.and_then(|s| s.item(&half.line)).and_then(straight);
        line.is_none_or(|line| (left_by(line, at) >= 0.0) == half.left)
    })
}

/// Whether the outline reaches to both sides of the line.
pub(crate) fn crosses(outline: &Laid, line: [Point2; 2]) -> bool {
    let tol = TOL.mm();
    beside(outline, line).is_some_and(|[right, left]| right < -tol && left > tol)
}

/// From where to where the outline lies to the left of the line, as that runs; below zero on its right.
pub(crate) fn beside(outline: &Laid, [from, to]: [Point2; 2]) -> Option<[f64; 2]> {
    let along = (to - from) * (1.0 / from.distance(to));
    // Turned so the line lies along x, the boxes of its curves say how far it goes to each side.
    let turned = Motion::similar(along.x, -along.y, Vec2::new(0.0, 0.0)).ok()?.path(outline, TOL).ok()?;
    let height = along.cross(from - Point2::ORIGIN);
    let least = turned.curves().iter().map(|c| c.bbox().min.y).fold(f64::INFINITY, f64::min);
    let most = turned.curves().iter().map(|c| c.bbox().max.y).fold(f64::NEG_INFINITY, f64::max);
    Some([least - height, most - height])
}

/// The name and a number, the first that no part has.
fn next_name(cx: &Cx, name: &str) -> String {
    let taken = |n: &String| live(cx).any(|p| p.def.name == *n);
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// The part keeps the half on one side of the line, and a new part is the other.
fn split(cx: &mut Cx, of: &Part, along: &Along, left: bool, name: Option<String>) -> Result<Vec<Edit>, &'static str> {
    let had = &of.def;
    if live(cx).any(|p| p.def.with.iter().any(|w| w.part.0 == of.meta.id)) {
        return Err(IN_USE);
    }
    let at = match along {
        Along::Line(line) => {
            let item = cx.book.sheet(&had.of).and_then(|s| s.item(line));
            let at = item.and_then(straight).ok_or("that is no straight line of the part's figure")?;
            if had.halves.iter().any(|h| h.line == *line) {
                return Err("it is split by that line already");
            }
            at
        }
        Along::Places(_) if *cx.sheet != had.of => return Err(ELSEWHERE),
        Along::Places([a, b]) if a.distance(*b) <= TOL.mm() => return Err(APART),
        Along::Places(places) => *places,
    };
    let outline = cx.book.sheet(&had.of).and_then(|s| s.item(&had.outline)).and_then(crate::extrude::closed);
    if !outline.is_some_and(|o| crosses(&o, at)) {
        return Err("the line does not run through the part");
    }
    let (line, drawn) = match along {
        Along::Line(line) => (line.clone(), None),
        Along::Places([a, b]) => {
            let path = segment(*a, *b, TOL).map_err(|_| APART)?;
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            (id.clone(), Some(crate::call::add(cx, id, path)))
        }
    };
    let half = |name: String, left| {
        let mut def = Definition { name, ..had.clone() };
        def.halves.push(Half { line: line.clone(), left });
        def
    };
    let name = name.unwrap_or_else(|| next_name(cx, &had.name));
    cx.notes.push(format!(
        "splits {} in two: {name} is the half on the {}",
        had.name,
        if left { "right" } else { "left" }
    ));
    let halves = [
        Edit::SetPart { id: of.id(), def: half(had.name.clone(), left) },
        Edit::AddPart { id: cx.ids.part(cx.book), def: half(name, !left) },
    ];
    Ok(drawn.into_iter().chain(halves).collect())
}

/// `{"part": id, "by_line": item id}`, or `"through"` two places in place of the line: the part keeps the half on the line's left, as it runs, or the one `"keep"` says. The
/// other is a new part, called `"name"`.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let of: String = fields.req("part").map_err(|e| e.to_string())?;
    let line = fields.opt::<String>("by_line").map_err(|e| e.to_string())?;
    let along = match (line, matches!(fields.get("through"), Ok(Some(_)))) {
        (Some(line), false) => Along::Line(ItemId(line)),
        (None, true) => Along::Places(two(&fields, &curves(cx), "through").map_err(|e| e.to_string())?),
        _ => return Err("say one of `by_line` or `through`: a line of the figure, or two places".into()),
    };
    let name = fields.opt::<String>("name").map_err(|e| e.to_string())?;
    let left = match fields.opt::<String>("keep").map_err(|e| e.to_string())?.as_deref() {
        None | Some("left") => true,
        Some("right") => false,
        Some(_) => return Err("`keep` is left or right".into()),
    };
    let of = part(cx, &of)?;
    split(cx, of, &along, left, name).map_err(|why| format!("{}: {why}", of.def.name))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Split { of: None, from: None })
}

/// The part is picked, then a straight line, or two places the cut runs through. The half on the side where the part was picked keeps its name and its id.
struct Split {
    of: Option<(PartId, Option<Point2>)>,
    /// The first of two places.
    from: Option<Point2>,
}

/// The straight line nearest the pointer, within its reach.
fn line_at(cx: &Cx, at: Point2) -> Option<(ItemId, [Point2; 2])> {
    let far = |[a, b]: [Point2; 2]| {
        let t = ((at - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
        (a + (b - a) * t).distance(at)
    };
    let lines = cx.active()?.live().filter_map(|i| Some((ItemId(i.meta.id.clone()), straight(i)?)));
    let near = lines.map(|(id, line)| (far(line), id, line)).min_by(|a, b| a.0.total_cmp(&b.0))?;
    (near.0 <= cx.aperture()).then_some((near.1, near.2))
}

impl Split {
    fn show(&self, cx: &Cx, more: Vec<paint::Part>) -> Outcome {
        let of = self.of.as_ref().and_then(|(id, _)| cx.book.part(id));
        shown(None, of.map_or_else(Vec::new, |p| outline(cx, p)).into_iter().chain(more))
    }

    /// What a pick there splits along: a line within reach, or from the first place to here; none, and it is the first place.
    fn along(&self, cx: &Cx, at: Point2) -> Option<(Along, [Point2; 2])> {
        match self.from {
            Some(from) => Some((Along::Places([from, at]), [from, at])),
            None => line_at(cx, at).map(|(line, run)| (Along::Line(line), run)),
        }
    }

    fn cut(&mut self, of: &Part, side: Option<Point2>, at: Point2, cx: &mut Cx) -> Outcome {
        let Some((along, run)) = self.along(cx, at) else {
            if *cx.sheet != of.def.of {
                return Outcome::refusal(ELSEWHERE);
            }
            self.from = Some(at);
            return self.show(cx, Vec::new());
        };
        self.from = None;
        let left = side.is_none_or(|p| left_by(run, p) >= 0.0);
        match split(cx, of, &along, left, None) {
            Ok(edits) => {
                self.of = None;
                let new =
                    edits.iter().find_map(|e| if let Edit::AddPart { def, .. } = e { Some(&def.name) } else { None });
                let said = new.map(|name| format!("{name} is made: {}", crate::extrude::IN_3D)).unwrap_or_default();
                Outcome::commit(edits).saying(said)
            }
            Err(why) => Outcome::refusal(why),
        }
    }
}

const ONE: &str = "one part is split at a time: pick it";

impl Steps for Split {
    fn picks_solids(&self) -> bool {
        self.of.is_none()
    }

    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.of.is_some() { Takes::Place(self.from) } else { Takes::Side }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let of = self.of.clone().and_then(|(id, side)| Some((live(cx).find(|p| p.meta.id == id.0)?, side)));
        match (of, take) {
            (Some((of, side)), true) => self.cut(of, side, at, cx),
            (Some(_), false) => {
                let line = self.along(cx, at).and_then(|(_, [a, b])| segment(a, b, TOL).ok());
                self.show(cx, line.map(|line| drawn(cx, line)).into_iter().chain(mark).collect())
            }
            (None, true) => match under(cx, at, None) {
                Ok(part) => {
                    self.of = Some((part.id(), Some(at)));
                    self.show(cx, Vec::new())
                }
                Err(why) => Outcome::refusal(why),
            },
            (None, false) => {
                let hover = under(cx, at, None).map_or_else(|_| Vec::new(), |p| outline(cx, p));
                self.show(cx, hover)
            }
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        match &of_outlines(cx, &items)[..] {
            [one] => {
                self.of = Some((one.clone(), None));
                self.show(cx, Vec::new())
            }
            [] => unused(&items, NO_PART),
            _ => Outcome::refusal(ONE),
        }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        let id = match act {
            Act::Part(id, _) => id,
            Act::Parts(parts) => match &whole(parts)[..] {
                [one] => &one.clone(),
                _ => return Heard::Done(Outcome::refusal(ONE)),
            },
            _ => return Heard::Not,
        };
        let Some(picked) = live(cx).find(|p| p.meta.id == id.0) else { return Heard::Not };
        self.of = Some((picked.id(), None));
        Heard::Done(self.show(cx, Vec::new()))
    }

    fn forget(&mut self) {
        (self.of, self.from) = (None, None);
    }

    fn back(&mut self) {
        if self.from.take().is_none() {
            self.forget();
        }
    }

    fn locks(&self) -> bool {
        self.from.is_some()
    }

    fn begun(&self) -> bool {
        self.of.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.of.is_some()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(match self.of {
            _ if self.from.is_some() => "Pick the second place the cut runs through",
            None if at.solids => "Pick the part to change",
            None => "Pick the outline of the part to change",
            Some(_) => "Pick a straight line across it, or two places · Esc ends",
        })
    }
}
