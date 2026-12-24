//! Neon and LEDs, by hand and by call (PLAN A3). A line drawn by hand becomes a smooth tube, and a tap on a line that is
//! there, or on a label, lights it: a second tap puts it out. How it shines is the book's (`ludwig_book::light`).

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::light::{self, Light};
use ludwig_book::model::{self, Body, Item, ItemId, Note, Place};
use ludwig_book::paint;
use ludwig_book::pen::Pen;
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path;
use ludwig_plane::smooth::{smooth, telling};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry, Field};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool, under};

use crate::refs::{self, Ref, TOL};
use crate::tool::APERTURE_PX;

const GLOW: Field = (
    "glow",
    r#"{"enum":["red","ruby","gold","green","turquoise","blue","violet","pink","warm_white","cool_white"],"description":"The colour of the light; red is neon's own."}"#,
);

pub(crate) const NEON_COMMAND: Command = Command::new(
    "A glowing tube along a line.",
    Entry::tool(
        &ludwig::NEON,
        neon_tool,
        Call::new(neon_call, r#"{"refs":[[0,0],[1000,600],[2500,0]],"glow":"pink"}"#),
    )
    .controls(&[Control::Glow]),
    &[fields::REFS, fields::CLOSED, fields::ITEM, GLOW, fields::OFF],
);

pub(crate) const LEDS_COMMAND: Command = Command::new(
    "Lamps along a line, as a strip or one by one.",
    Entry::tool(&ludwig::LEDS, leds_tool, Call::new(leds_call, r#"{"item":"wall","glow":"warm_white"}"#))
        .controls(&[Control::Glow]),
    &[
        fields::REFS,
        fields::CLOSED,
        fields::ITEM,
        GLOW,
        ("apart", r#"{"type":"boolean","description":"Lamps one by one on a wire, not a strip."}"#),
        fields::OFF,
    ],
);

const NO_LINE: &str = "draw the tube, or tap a line or a label to light it";

/// How near a line's ends are for it to be closed, and how far a hand's line may stray from the tube, in screen px.
const CLOSE_PX: f64 = 14.0;
const STRAY_PX: f64 = 1.5;

/// Whether a light keeps to the item: it is a line, or a label in the lettering. Typed letters are ink on paper.
pub(crate) fn takes(item: &Item) -> bool {
    matches!(item.body, Body::Path(_) | Body::Line(_) | Body::Note(Note { lettered: true, typed: false, .. }))
}

/// The item with this light, or put out when it has it already.
fn switch(cx: &Cx, item: &Item, lamp: Pen) -> Edit {
    let was = cx.book.pen(item);
    let same = (was.light, was.colour) == (lamp.light, lamp.colour);
    let light = if same { None } else { lamp.light };
    // Letters keep their size, which is their height.
    let pen = if matches!(item.body, Body::Note(_)) {
        Pen { colour: lamp.colour, light, ..was }
    } else {
        Pen { light, ..lamp }
    };
    Edit::Restyle { sheet: cx.sheet.clone(), id: ItemId(item.meta.id.clone()), pen }
}

/// `{"refs": [ref, …], "closed"}` for a tube through those points, or `{"item": id}` to light what is there; `"glow"`,
/// `"off"`.
pub(crate) fn neon_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    lit(&fields, Light::Neon, cx)
}

/// As for neon; `"apart"` for lamps one by one.
pub(crate) fn leds_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let apart = fields.or("apart", false).map_err(|e| e.to_string())?;
    lit(&fields, if apart { Light::Lamps } else { Light::Strip }, cx)
}

fn lit(fields: &Fields, light: Light, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let lamp = fields.or("glow", cx.style.glow).map_err(|e| e.to_string())?.pen(light);
    let off = fields.or("off", false).map_err(|e| e.to_string())?;
    let closed = fields.or("closed", false).map_err(|e| e.to_string())?;
    let refs = fields.opt::<Vec<Ref>>("refs").map_err(|e| e.to_string())?;
    match (refs, fields.opt::<String>("item").map_err(|e| e.to_string())?) {
        (Some(refs), None) if !off => {
            let path = refs::smooth(&crate::call::curves(cx), &refs, closed, TOL).map_err(crate::call::why)?;
            Ok(vec![tube(path, lamp, cx)])
        }
        (None, Some(id)) => {
            let item = cx.book.sheet(cx.sheet).and_then(|s| s.item(&ItemId(id.clone())));
            let item = item.filter(|i| !i.meta.deleted && takes(i));
            let item = item.ok_or_else(|| format!("{id} is no line and no label of this sheet"))?;
            let was = cx.book.pen(item);
            let pen = if off { Pen { light: None, ..was } } else { lamp };
            if (was.light, was.colour) == (pen.light, pen.colour) {
                return Err(if off { "it gives no light" } else { "it is lit so already" }.into());
            }
            Ok(vec![if off {
                Edit::Restyle { sheet: cx.sheet.clone(), id: ItemId(id), pen }
            } else {
                switch(cx, item, pen)
            }])
        }
        _ => Err("give a tube's points as refs, or the item to light or put out".into()),
    }
}

fn tube(path: Path, lamp: Pen, cx: &mut Cx) -> Edit {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let body = Body::Path(model::Path::new(path, cx.nib()));
    Edit::Add { sheet: cx.sheet.clone(), id, pen: lamp, layer: cx.layer.clone(), body }
}

/// The smooth line through what a hand drew, closed where it comes back to its start.
pub(crate) fn bent(drawn: &[Point2], px: f64) -> Option<Path> {
    let (first, last) = (drawn.first()?, drawn.last()?);
    let long: f64 = drawn.windows(2).map(|w| w[0].distance(w[1])).sum();
    let closed = first.distance(*last) < CLOSE_PX * px && long > 3.0 * CLOSE_PX * px;
    let mut points = telling(drawn, STRAY_PX * px);
    if closed && points.len() > 3 {
        points.pop();
        return smooth(&points, true, TOL).ok();
    }
    smooth(&points, false, TOL).ok()
}

pub(crate) fn neon_tool() -> Box<dyn Tool> {
    Box::new(Lamp { leds: false, ..Lamp::default() })
}

pub(crate) fn leds_tool() -> Box<dyn Tool> {
    Box::new(Lamp { leds: true, ..Lamp::default() })
}

#[derive(Default)]
struct Lamp {
    leds: bool,
    /// Lamps one by one, not a strip.
    apart: bool,
    line: Vec<Point2>,
    /// Where the pointer was last.
    over: Option<Point2>,
}

impl Lamp {
    fn pen(&self, cx: &Cx) -> Pen {
        cx.style.glow.pen(match (self.leds, self.apart) {
            (false, _) => Light::Neon,
            (_, false) => Light::Strip,
            _ => Light::Lamps,
        })
    }

    /// The uppermost line or label under the pointer.
    fn at<'a>(p: Point2, cx: &mut Cx<'a>) -> Option<&'a Item> {
        let ids = under(cx, p, APERTURE_PX * cx.units_per_px);
        let (book, sheet) = (cx.book, cx.book.sheet(cx.sheet)?);
        ids.iter().filter_map(|id| sheet.item(id)).find(|i| takes(i) && !book.hides(i))
    }

    fn draft(&self, cx: &Cx) -> Outcome {
        let body = bent(&self.line, cx.units_per_px).map(|path| model::Path::new(path, cx.nib()));
        let parts = body.map_or(Vec::new(), |b| light::path(&b, self.pen(cx), Place::IDENTITY));
        Outcome::draft(Draft { parts, ..Draft::default() })
    }

    /// The thing under the pointer as a tap would leave it, over what is there.
    fn lit(&self, at: Point2, cx: &mut Cx) -> Outcome {
        let Some(item) = Self::at(at, cx) else { return Outcome::clear() };
        let Edit::Restyle { pen, .. } = switch(cx, item, self.pen(cx)) else { return Outcome::default() };
        let mut shown = item.clone();
        (shown.colour, shown.light) = (pen.colour, pen.light);
        (shown.medium, shown.size, shown.dash) = (pen.medium, pen.size, pen.dash);
        let parts = if pen.light.is_some() { paint::item(&shown, &[]) } else { Vec::new() };
        Outcome::draft(Draft { parts, ..Draft::default() })
    }
}

impl Tool for Lamp {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.line = vec![p.at];
                Outcome::default()
            }
            Event::Move { p } => {
                self.line.push(p.at);
                self.draft(cx)
            }
            Event::End { p, tap } => {
                let mut line = std::mem::take(&mut self.line);
                if tap.is_some() {
                    return match Self::at(p.at, cx) {
                        Some(item) => Outcome::commit(vec![switch(cx, item, self.pen(cx))]),
                        None => Outcome::refusal(NO_LINE),
                    };
                }
                line.push(p.at);
                match bent(&line, cx.units_per_px) {
                    Some(path) => Outcome::commit(vec![tube(path, self.pen(cx), cx)]),
                    None => Outcome { draft: Some(Draft::default()), ..Outcome::refusal(NO_LINE) },
                }
            }
            Event::Hover { p } => {
                self.line.clear();
                self.over = Some(p.at);
                self.lit(p.at, cx)
            }
            Event::Cancel => self.abort(),
            Event::Settled { .. } => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle || !self.leds {
            return Outcome::default();
        }
        self.apart = !self.apart;
        match self.over {
            Some(at) if self.line.is_empty() => self.lit(at, cx),
            _ => self.draft(cx),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.line.clear();
        Outcome::clear()
    }

    fn talk(&self, _at: &Where) -> Talk {
        if self.leds {
            let wants = "Draw a strip, or click a line or a label to light it";
            return Talk::new(wants).is(&["apart"], "Lamps apart", self.apart);
        }
        Talk::new("Draw a tube, or click a line or a label to light it")
    }

    fn latching(&self) -> bool {
        false
    }

    fn guided(&self) -> bool {
        true
    }

    fn status(&self) -> Status {
        Status { choice: self.leds.then_some([usize::from(self.apart), 2]), ..Status::default() }
    }
}
