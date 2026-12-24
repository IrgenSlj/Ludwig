//! Split, by two picks and by call: a straight line of the figure cuts a part in two (PLAN K2f). Each half is a part with
//! its own name. Both keep the outline and name the line, so both solids follow the drawing, and one undo makes them one.

use crate::fields;
use ludwig_book::Vec2;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Definition, Half, Item, ItemId, Part, PartId, Path, Place};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

use crate::combine::{live, outline, part, under};
use crate::tool::APERTURE_PX;

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::SPLIT, tool, Call::new(call, r#"{"part":"part","by_line":"line"}"#));

/// What a program writes to call `split`.
pub(crate) const TAKES: Takes = Takes {
    id: "split",
    fields: &[
        fields::PART,
        (
            "by_line",
            r#"{"type":"string","minLength":1,"description":"The id of one straight line on the figure the part is made from. It cuts upright and goes on past its ends; both halves follow it."}"#,
        ),
        (
            "keep",
            r#"{"enum":["left","right"],"description":"The side of the line, as it runs, that the part keeps: left when omitted. The other half is the new part, called name."}"#,
        ),
        fields::NAME,
    ],
};

const IN_USE: &str = "another part is made with this one: split that one";
const NO_LINE: &str = "pick one straight line across the part: Line draws it";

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
pub(crate) fn crosses(outline: &Laid, [from, to]: [Point2; 2]) -> bool {
    let along = (to - from) * (1.0 / from.distance(to));
    // Turned so the line lies along x, the boxes of its curves say how far it goes to each side.
    let Ok(turn) = Motion::similar(along.x, -along.y, Vec2::new(0.0, 0.0)) else { return false };
    let Ok(turned) = turn.path(outline, crate::refs::TOL) else { return false };
    let (height, tol) = (along.cross(from - Point2::ORIGIN), crate::refs::TOL.mm());
    let boxes = || turned.curves().iter().map(|c| c.bbox());
    boxes().any(|b| b.min.y < height - tol) && boxes().any(|b| b.max.y > height + tol)
}

/// The name and a number, the first that no part has.
fn next_name(cx: &Cx, name: &str) -> String {
    let taken = |n: &String| live(cx).any(|p| p.def.name == *n);
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// The part keeps the half on one side of the line, and a new part is the other.
fn split(cx: &mut Cx, of: &Part, line: &ItemId, left: bool, name: Option<String>) -> Result<Vec<Edit>, &'static str> {
    let had = &of.def;
    if live(cx).any(|p| p.def.with.iter().any(|w| w.part.0 == of.meta.id)) {
        return Err(IN_USE);
    }
    let item = cx.book.sheet(&had.of).and_then(|s| s.item(line));
    let at = item.and_then(straight).ok_or("that is no straight line of the part's figure")?;
    if had.halves.iter().any(|h| h.line == *line) {
        return Err("it is split by that line already");
    }
    let outline = cx.book.sheet(&had.of).and_then(|s| s.item(&had.outline)).and_then(crate::extrude::closed);
    if !outline.is_some_and(|o| crosses(&o, at)) {
        return Err("the line does not run through the part");
    }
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
    Ok(vec![
        Edit::SetPart { id: of.id(), def: half(had.name.clone(), left) },
        Edit::AddPart { id: cx.ids.part(cx.book), def: half(name, !left) },
    ])
}

/// `{"part": id, "by_line": item id}`: the part keeps the half on the line's left, as it runs, or the one `"keep"` says. The
/// other is a new part, called `"name"`.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let of: String = fields.req("part").map_err(|e| e.to_string())?;
    let line: String = fields.req("by_line").map_err(|e| e.to_string())?;
    let name = fields.opt::<String>("name").map_err(|e| e.to_string())?;
    let left = match fields.opt::<String>("keep").map_err(|e| e.to_string())?.as_deref() {
        None | Some("left") => true,
        Some("right") => false,
        Some(_) => return Err("`keep` is left or right".into()),
    };
    let of = part(cx, &of)?;
    split(cx, of, &ItemId(line), left, name).map_err(|why| format!("{}: {why}", of.def.name))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Split { of: None })
}

/// The part is picked, then the line. The half on the side where the part was picked keeps its name and its id.
struct Split {
    of: Option<(PartId, Option<Point2>)>,
}

/// The straight line nearest the pointer, within its reach.
fn line_at(cx: &Cx, at: Point2) -> Option<(ItemId, [Point2; 2])> {
    let far = |[a, b]: [Point2; 2]| {
        let t = ((at - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
        (a + (b - a) * t).distance(at)
    };
    let lines = cx.active()?.live().filter_map(|i| Some((ItemId(i.meta.id.clone()), straight(i)?)));
    let near = lines.map(|(id, line)| (far(line), id, line)).min_by(|a, b| a.0.total_cmp(&b.0))?;
    (near.0 <= APERTURE_PX * cx.units_per_px).then_some((near.1, near.2))
}

impl Split {
    fn drawn(&self, cx: &Cx, hover: Option<&Part>) -> Draft {
        let of = self.of.as_ref().and_then(|(id, _)| cx.book.part(id));
        Draft { parts: of.into_iter().chain(hover).filter_map(|p| outline(cx, p)).collect(), hidden: Vec::new() }
    }

    fn cut(&mut self, of: &Part, side: Option<Point2>, at: Point2, cx: &mut Cx) -> Outcome {
        let Some((line, run)) = line_at(cx, at) else { return Outcome::refusal(NO_LINE) };
        let left = side.is_none_or(|p| left_by(run, p) >= 0.0);
        match split(cx, of, &line, left, None) {
            Ok(edits) => {
                self.of = None;
                Outcome { draft: Some(Draft::default()), ..Outcome::commit(edits) }
            }
            Err(why) => Outcome::refusal(why),
        }
    }
}

impl Tool for Split {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let of = self.of.clone().and_then(|(id, side)| Some((live(cx).find(|p| p.meta.id == id.0)?, side)));
        match *ev {
            Event::End { p, .. } => match (of, under(cx, p.at, None)) {
                (Some((of, side)), _) => self.cut(of, side, p.at, cx),
                (None, Ok(part)) => {
                    self.of = Some((part.id(), Some(p.at)));
                    Outcome::draft(self.drawn(cx, None))
                }
                (None, Err(why)) => Outcome::refusal(why),
            },
            Event::Move { p } | Event::Hover { p } => {
                if of.is_none() {
                    let hover = under(cx, p.at, None).ok();
                    return Outcome::draft(self.drawn(cx, hover));
                }
                let mut draft = self.drawn(cx, None);
                let line = line_at(cx, p.at).and_then(|(_, [a, b])| crate::refs::segment(a, b, crate::refs::TOL).ok());
                draft.parts.extend(line.map(|l| paint::path(&Path::new(l, cx.nib()), cx.style.pen, Place::IDENTITY)));
                Outcome::draft(draft)
            }
            Event::Cancel => Outcome::draft(self.drawn(cx, None)),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let Act::Part(id) = act else { return Outcome::default() };
        let Some(picked) = live(cx).find(|p| p.meta.id == id.0) else { return Outcome::default() };
        self.of = Some((picked.id(), None));
        Outcome::draft(self.drawn(cx, None))
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.of = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.of.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.of.is_some()), 2]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        Talk::new(match self.of {
            None if at.solids => "Pick the part to change",
            None => "Pick the outline of the part to change",
            Some(_) => "Pick one straight line across it · Esc ends",
        })
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
