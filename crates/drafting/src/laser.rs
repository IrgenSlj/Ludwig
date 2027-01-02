//! The laser, by hand and by call (A6): a line or a label that is there is cut, scored or engraved by a tap, a second tap
//! takes the beam off again; a line drawn by hand is burnt as it is drawn; and a closed shape is engraved from within.
//! How it looks is the book's (`ludwig_book::burn`).

use crate::Command;
use crate::fields;
use ludwig_book::burn::Burn;
use ludwig_book::edit::Edit;
use ludwig_book::hatch::{self, Pattern};
use ludwig_book::json::{Fields, Named, Value};
use ludwig_book::light;
use ludwig_book::model::{self, Body, Fill, Hatch, Item, ItemId, Place};
use ludwig_book::paint::{self, Geom, Part, Rgba};
use ludwig_book::pen::{Outline, Pen, Size};
use ludwig_ops::table::ludwig;
use ludwig_plane::snip::{self, Ring};
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool, under};
use ludwig_sketchbook::{Point2, Vec2};

use crate::lamp;
use crate::paper::shape;
use crate::refs::{self, Ref, TOL};

pub(crate) const COMMAND: Command = Command::new(
    "Cuts, scores or engraves a line or area by laser.",
    Entry::tool(&ludwig::LASER, tool, Call::new(call, r#"{"refs":[[0,0],[1000,600],[2500,0]],"job":"score"}"#))
        .controls(&[Control::Size]),
    &[
        fields::ITEM,
        fields::REFS,
        fields::CLOSED,
        fields::AT,
        (
            "job",
            r#"{"type":"string","enum":["cut","score","engrave"],"description":"Cut is through, along the line; score is a thin line into the face; engrave burns an area away, or a line."}"#,
        ),
        (
            "engraving",
            r#"{"type":"string","enum":["shallow","medium","deep"],"description":"How deep an engraving goes. Power and speed are set at the machine."}"#,
        ),
        fields::OFF,
    ],
);

const NO_LINE: &str = "tap a line or a label, or draw one";
const NO_AREA: &str = "tap in a closed shape, on a line or a label, or draw one";

/// Whether the beam can do this to the item: an area is engraved, and only that.
fn takes(item: &Item, burn: Burn) -> bool {
    match &item.body {
        Body::Hatch(h) => {
            let filled = hatch::families(h).is_empty() && !matches!(item.outline, Outline::Alone(_));
            burn == Burn::Engrave && filled && matches!(h.fill, Fill::Pattern(_))
        }
        _ => lamp::takes(item),
    }
}

/// The item burnt so, or as it was before when it is already.
fn switch(cx: &Cx, item: &Item, beam: Pen) -> Edit {
    let was = cx.book.pen(item);
    let same = (was.burn, was.size) == (beam.burn, beam.size) || was.burn == beam.burn && !sized(item);
    let burn = if same { None } else { beam.burn };
    let size = if sized(item) && burn.is_some() { beam.size } else { was.size };
    restyle(cx, item, Pen { burn, size, ..was })
}

/// Whether the pen's size is the burn's own: letters have their height by it.
fn sized(item: &Item) -> bool {
    !matches!(item.body, Body::Note(_))
}

fn restyle(cx: &Cx, item: &Item, pen: Pen) -> Edit {
    Edit::Restyle { sheet: cx.sheet.clone(), id: ItemId(item.meta.id.clone()), pen }
}

/// The area within these rings, to be engraved.
fn floor(rings: Vec<Ring>, cx: &Cx) -> Hatch {
    let mut rings = rings.into_iter().map(|r| r.into_iter().map(|(p, _)| p).collect());
    Hatch {
        fill: Fill::Pattern(Pattern::Solid),
        boundary: rings.next().unwrap_or_default(),
        holes: rings.collect(),
        spans: Vec::new(),
        scale: cx.fine(),
    }
}

fn add(body: Body, pen: Pen, cx: &mut Cx) -> Edit {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Edit::Add { sheet: cx.sheet.clone(), id, pen, layer: cx.layer.clone(), body }
}

/// `{"job": "cut" | "score" | "engrave"}` with `"item"`, or `"refs"` and `"closed"` for a new smooth line, or `"at"` in a closed
/// shape to engrave it; `"engraving"` is how deep one goes; `"off"` takes the beam off an item.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let read = |e: ludwig_book::json::Error| e.to_string();
    let deep = match fields.opt::<String>("engraving").map_err(read)?.as_deref() {
        Some("shallow") => Size::FINE,
        None | Some("medium") => Size::MEDIUM,
        Some("deep") => Size::BOLD,
        Some(other) => return Err(format!("engraving is shallow, medium or deep, not {other}")),
    };
    let burn = fields.or("job", Burn::Cut).map_err(read)?;
    let pen = burn.pen(deep);
    let off = fields.or("off", false).map_err(read)?;
    let refs = fields.opt::<Vec<Ref>>("refs").map_err(read)?;
    let item = fields.opt::<String>("item").map_err(read)?;
    let at = fields.opt::<Ref>("at").map_err(read)?;
    match (item, refs, at) {
        (Some(id), None, None) => {
            let item = cx.book.sheet(cx.sheet).and_then(|s| s.item(&ItemId(id.clone())));
            let item = item.filter(|i| !i.meta.deleted && (off || takes(i, burn)));
            let item = item.ok_or_else(|| format!("{id} is nothing on this sheet to {}", burn.name()))?;
            let was = cx.book.pen(item);
            if off && was.burn.is_none() {
                return Err("no beam is on it".into());
            }
            if off {
                return Ok(vec![restyle(cx, item, Pen { burn: None, ..was })]);
            }
            match switch(cx, item, pen) {
                Edit::Restyle { pen: Pen { burn: None, .. }, .. } => Err("that is its job already".into()),
                edit => Ok(vec![edit]),
            }
        }
        (None, Some(refs), None) if !off => {
            let closed = fields.or("closed", false).map_err(read)?;
            let path = refs::smooth(&crate::refs::curves(cx), &refs, closed, TOL).map_err(crate::call::why)?;
            let body = Body::Path(model::Path::new(path, cx.nib()));
            Ok(vec![add(body, pen, cx)])
        }
        (None, None, Some(at)) if !off && burn == Burn::Engrave => {
            let at = crate::refs::curves(cx).resolve(&at, TOL).ok_or("reference at does not resolve")?;
            let rings = shape(cx, at, false).ok_or("no closed shape lies round that point")?;
            let body = Body::Hatch(floor(rings, cx));
            Ok(vec![add(body, pen, cx)])
        }
        _ => {
            Err("give the item, or a new line's points as refs, or for engrave a point in a closed shape as at".into())
        }
    }
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Laser::default())
}

#[derive(Default)]
struct Laser {
    /// Which of [`Burn::ALL`].
    job: usize,
    line: Vec<Point2>,
    /// Where the pointer was last.
    over: Option<Point2>,
}

impl Laser {
    fn burn(&self) -> Burn {
        Burn::ALL[self.job]
    }

    fn pen(&self, cx: &Cx) -> Pen {
        self.burn().pen(cx.style.pen.size)
    }

    /// The uppermost thing under the pointer that this job is for: a line before the area it lies on.
    fn at<'a>(&self, p: Point2, cx: &mut Cx<'a>) -> Option<&'a Item> {
        let ids = under(cx, p);
        let (book, sheet) = (cx.book, cx.book.sheet(cx.sheet)?);
        let all: Vec<&Item> = ids
            .iter()
            .filter_map(|id| sheet.item(id))
            .filter(|i| takes(i, self.burn()) && !book.passes(sheet.head.left_out(), i))
            .collect();
        all.iter().find(|i| !matches!(i.body, Body::Hatch(_))).or(all.first()).copied()
    }

    /// What a line drawn by hand becomes: an area where an engraving comes round, else a smooth line.
    fn body(&self, cx: &Cx) -> Option<Body> {
        let path = lamp::bent(&self.line, cx.units_per_px)?;
        if self.burn() == Burn::Engrave && path.closed() {
            let ring = snip::outline(&self.line)?.into_iter().map(|p| (p, false)).collect();
            return Some(Body::Hatch(floor(vec![ring], cx)));
        }
        Some(Body::Path(model::Path::new(path, cx.nib())))
    }

    /// What a tap would burn, or the line so far, under the head of the machine.
    fn draft(&self, p: Point2, cx: &mut Cx) -> Outcome {
        let pen = self.pen(cx);
        let mut parts = Vec::new();
        if self.line.len() > 1 {
            match self.body(cx) {
                Some(Body::Path(path)) => parts = light::path(&path, pen, Place::IDENTITY),
                Some(Body::Hatch(h)) => parts = paint::hatch(&h, pen, &|p| p, 1.0),
                _ => {}
            }
        } else if let Some(item) = self.at(p, cx) {
            if let Edit::Restyle { pen, .. } = switch(cx, item, pen)
                && pen.burn.is_some()
            {
                let mut shown = item.clone();
                (shown.size, shown.burn, shown.light) = (pen.size, pen.burn, None);
                parts = paint::item(&shown, &[]);
            }
        } else if self.burn() == Burn::Engrave
            && let Some(rings) = shape(cx, p, false)
        {
            parts = paint::hatch(&floor(rings, cx), pen, &|p| p, 1.0);
        }
        parts.extend(head(p, cx.units_per_px, self.line.len()));
        Outcome::draft(Draft { parts, ..Draft::default() })
    }
}

/// The head of the machine on its rail, with the red dot where it burns; `on` counts the steps the beam has been on, for sparks.
fn head(p: Point2, px: f64, on: usize) -> Vec<Part> {
    let to = |x: f64, y: f64| p + Vec2::new(x, y) * px;
    let ring = |points: &[(f64, f64)]| Geom::Rings(vec![points.iter().map(|&(x, y)| to(x, y)).collect()]);
    let block = |x: f64, y: f64, w: f64, h: f64| ring(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
    let dot = |x, y, r: f64, colour| Part { geom: Geom::Dots { at: vec![to(x, y)], r: r * px }, colour: Rgba(colour) };
    let mut out = vec![
        Part { geom: block(-3000.0, 46.0, 6000.0, 9.0), colour: Rgba(0xb9bf_c8c0) },
        Part { geom: block(-3000.0, 49.5, 6000.0, 2.0), colour: Rgba(0x6d74_7ec0) },
        Part { geom: block(-15.0, 34.0, 30.0, 32.0), colour: Rgba(0x3b3f_47ff) },
        Part { geom: block(-11.0, 57.0, 22.0, 4.0), colour: Rgba(0xd4a2_45ff) },
        Part { geom: ring(&[(-9.0, 34.0), (9.0, 34.0), (3.5, 18.0), (-3.5, 18.0)]), colour: Rgba(0x8d95_a0ff) },
        Part { geom: ring(&[(-1.2, 18.0), (1.2, 18.0), (0.4, 0.0), (-0.4, 0.0)]), colour: Rgba(0xff3b_2a90) },
        dot(0.0, 0.0, 4.5, 0xff3b_2a48),
        dot(0.0, 0.0, 2.0, 0xff3b_2aff),
    ];
    if on > 0 {
        out.push(dot(0.0, 0.0, 7.0, 0xffb3_4060));
        out.push(dot(0.0, 0.0, 1.4, 0xffff_e0ff));
        for i in 0..5 {
            let [u, v, w] = [37, 101, 173].map(|n| ((on * 5 + i) * n % 61) as f64 / 60.0);
            out.push(dot(24.0 * (u - 0.5), 4.0 + 14.0 * v, 0.6 + 0.9 * w, 0xffa5_2ce0));
        }
    }
    out
}

impl Tool for Laser {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        if let Event::Hover { p } | Event::Move { p } = ev {
            self.over = Some(p.at);
        }
        match *ev {
            Event::Begin { p, .. } => {
                self.line = vec![p.at];
                self.draft(p.at, cx)
            }
            Event::Move { p } => {
                self.line.push(p.at);
                self.draft(p.at, cx)
            }
            Event::End { p, tap } => {
                let area = self.burn() == Burn::Engrave;
                let refused =
                    Outcome { draft: Some(Draft::default()), ..Outcome::refusal(if area { NO_AREA } else { NO_LINE }) };
                if tap.is_some() {
                    self.line.clear();
                    if let Some(item) = self.at(p.at, cx) {
                        let edit = switch(cx, item, self.pen(cx));
                        let burnt = matches!(&edit, Edit::Restyle { pen, .. } if pen.burn.is_some());
                        return Outcome::commit(vec![edit]).saying(match self.burn() {
                            _ if !burnt => "It is not burnt any more",
                            Burn::Engrave => "It is to be engraved",
                            Burn::Score => "It is to be scored",
                            Burn::Cut => "It is to be cut through",
                        });
                    }
                    let Some(rings) = area.then(|| shape(cx, p.at, false)).flatten() else { return refused };
                    let body = Body::Hatch(floor(rings, cx));
                    return Outcome::commit(vec![add(body, self.pen(cx), cx)]);
                }
                self.line.push(p.at);
                let body = self.body(cx);
                self.line.clear();
                match body {
                    Some(body) => Outcome::commit(vec![add(body, self.pen(cx), cx)]),
                    None => refused,
                }
            }
            Event::Hover { p } => {
                self.line.clear();
                self.draft(p.at, cx)
            }
            Event::Cancel => self.abort(),
            Event::Settled { .. } => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle {
            return Outcome::default();
        }
        self.job = (self.job + 1) % Burn::ALL.len();
        self.over.map_or_else(Outcome::default, |at| self.draft(at, cx))
    }

    fn abort(&mut self) -> Outcome {
        self.line.clear();
        Outcome::clear()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = "Tap a line, a label or, to engrave, in a closed shape; or draw · Tab for the next job";
        Talk::new(wants).way(&["job"], "Job", self.job, &["Cut", "Score", "Engrave"])
    }

    fn latching(&self) -> bool {
        false
    }

    /// A ruler on the desk guides the head as it does a pen.
    fn guided(&self) -> bool {
        true
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.job, Burn::ALL.len()]), ..Status::default() }
    }
}
