//! Screen print, by hand and by call (PLAN A5). A closed shape on the sheet is the stencil: pull the squeegee across it, or tap in
//! it; a straight pull that starts beside one takes it as it comes to it. On bare paper a line drawn round is the stencil. Tab prints in dots, whose tone runs out along the pull.
//! How a print looks is the book's (`ludwig_book::screen`).

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Bounds;
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Hatch};
use ludwig_book::paint::{self, Geom, Part, Rgba};
use ludwig_book::pen::{Colour, Pen};
use ludwig_book::screen::{self, Pulled};
use ludwig_ops::table::ludwig;
use ludwig_plane::snip::{self, Ring};
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, GUIDE, Outcome, Status, Tool, sliver};
use ludwig_sketchbook::{Point2, Vec2};

use crate::paper::{EMPTY, points, shape};
use crate::refs::{Ref, TOL};

pub(crate) const COMMAND: Command = Command::new(
    "Ink pulled through a stencil: a flat or dotted tone in an outline.",
    Entry::tool(
        &ludwig::SCREEN_PRINT,
        tool,
        Call::new(call, r##"{"refs":[[0,0],[1200,0],[1200,800]],"tone":[[0,0],[1200,800]],"colour":"#2f62ab"}"##),
    )
    .controls(&[Control::Colour, Control::Opacity])
    .makes(layer::Kind::Hatch),
    &[
        fields::REFS,
        fields::AT,
        (
            "tone",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Prints in dots, from full at the first point to hardly any at the second. Left out, the ink is even."}"##,
        ),
        fields::COLOUR,
    ],
);

/// How far the squeegee goes, screen px, before it is a pull and no tap; and how far apart a drawn line's points are.
const PULL_PX: f64 = 12.0;
const APART_PX: f64 = 2.0;
/// How much longer than straight a pull may go on its way to a shape, and at how many places of a quick one it is asked.
const STRAIGHT: f64 = 1.06;
const LOOKS: u32 = 48;

fn print(rings: Vec<Ring>, tone: Option<[Point2; 2]>, cx: &Cx) -> Hatch {
    screen::print(rings, Pulled { tone }, cx.fine())
}

fn made(hatch: Hatch, pen: Pen, cx: &mut Cx) -> Vec<Edit> {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    vec![Edit::Add { sheet: cx.sheet.clone(), id, pen, layer: cx.layer.clone(), body: Body::Hatch(hatch) }]
}

fn around(rings: &[Ring]) -> Option<Bounds> {
    Bounds::of(rings.iter().flatten().map(|(p, _)| *p))
}

/// From the top of a stencil to its foot, as a tone runs when nobody pulled.
fn down(rings: &[Ring]) -> Option<[Point2; 2]> {
    let b = around(rings)?;
    Some([Point2::new(b.min.x, b.max.y), b.min])
}

/// `{"refs": [ref, …]}` round the stencil, or `{"at": ref}` in a closed shape; `"tone": [ref, ref]` prints in dots from full
/// to faint, `"colour"` is the ink.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let read = |e: ludwig_book::json::Error| e.to_string();
    let colour: Option<Colour> = fields.opt("colour").map_err(read)?;
    let (line, _) = points(&fields, cx)?;
    let rings = match (line, fields.opt::<Ref>("at").map_err(read)?) {
        (Some(line), None) => vec![snip::outline(&line).ok_or(EMPTY)?.into_iter().map(|p| (p, false)).collect()],
        (None, Some(at)) => {
            let at = crate::call::curves(cx).resolve(&at, TOL).ok_or("reference at does not resolve")?;
            shape(cx, at, false).ok_or("no closed shape lies round that point")?
        }
        _ => return Err("give the stencil as refs, or at: a point in a closed shape".into()),
    };
    let tone = match fields.opt::<Vec<Ref>>("tone").map_err(read)?.as_deref() {
        None => None,
        Some([from, to]) => {
            let curves = crate::call::curves(cx);
            let at = |r| curves.resolve(r, TOL).ok_or("tone does not resolve on the sheet's curves");
            Some([at(from)?, at(to)?])
        }
        Some(_) => return Err("a tone runs from one point to another: give two".into()),
    };
    let pen = Pen { colour: colour.or(cx.style.pen.colour), ..cx.style.pen };
    let hatch = print(rings, tone, cx);
    Ok(made(hatch, pen, cx))
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Press::default())
}

#[derive(Default)]
struct Press {
    dots: bool,
    /// The stencil under the squeegee, and where it was set down.
    stencil: Option<(Vec<Ring>, Point2)>,
    /// A stencil being drawn on bare paper.
    line: Vec<Point2>,
    at: Point2,
}

impl Press {
    /// A line that has gone straight so far is a pull, not a stencil being drawn: a shape it comes to under `to` is the
    /// stencil, and the ink begins there.
    fn meet(&mut self, to: Point2, cx: &mut Cx) {
        let Some(&from) = self.line.first() else { return };
        let gone: f64 = self.line.windows(2).map(|w| w[0].distance(w[1])).sum();
        if self.stencil.is_some() || gone > STRAIGHT * from.distance(self.at) {
            return;
        }
        if let Some(rings) = shape(cx, to, false) {
            self.stencil = Some((rings, to));
            self.line.clear();
        }
    }

    /// The tone of a pull from where it began to the pointer.
    fn tone(&self, from: Point2) -> Option<[Point2; 2]> {
        self.dots.then_some([from, self.at])
    }

    /// The screen in its frame over the stencil, the squeegee as far as it was pulled and the ink it has laid.
    fn draft(&self, cx: &Cx) -> Outcome {
        let px = cx.units_per_px;
        let mut parts = Vec::new();
        if self.line.len() > 1 {
            let segs = self.line.windows(2).map(|w| [w[0], w[1]]).collect();
            parts.push(Part { geom: Geom::Lines { segs, width: 1.5 * px }, colour: GUIDE });
        }
        if let Some((rings, from)) = &self.stencil
            && let Some(b) = around(rings)
        {
            let way = self.at - *from;
            let pulled = way.length() >= PULL_PX * px;
            let along = if pulled { way * (1.0 / way.length()) } else { Vec2::new(0.0, -1.0) };
            if pulled {
                let film = paint::hatch(&print(rings.clone(), self.tone(*from), cx), cx.style.pen, &|p| p, 1.0);
                parts.push(Part { geom: Geom::Clip(behind(&b, self.at, along)), colour: GUIDE });
                parts.extend(film);
                parts.push(Part { geom: Geom::Clip(Vec::new()), colour: GUIDE });
            }
            parts.extend(frame(&b, px));
            parts.extend(squeegee(&b, self.at, along, px, paint::colour(cx.style.pen)));
        }
        Outcome::draft(Draft { parts, ..Draft::default() })
    }

    fn keep(&self, rings: Vec<Ring>, tone: Option<[Point2; 2]>, cx: &mut Cx) -> Outcome {
        let hatch = print(rings, tone, cx);
        Outcome::commit(made(hatch, cx.style.pen, cx))
    }
}

/// All that lies behind the squeegee, back to the stencil's edge: that is printed too.
fn behind(b: &Bounds, at: Point2, along: Vec2) -> Vec<Point2> {
    let far = 2.0 * (b.max - b.min).length();
    let (side, back) = (along.perp() * far, at - along * far);
    vec![back - side, back + side, at + side, at - side]
}

/// The wooden frame that holds the screen, and a few threads of it.
fn frame(b: &Bounds, px: f64) -> Vec<Part> {
    let ring = |by: f64| {
        let (lo, hi) = (b.min - Vec2::new(by, by) * px, b.max + Vec2::new(by, by) * px);
        vec![lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)]
    };
    let (lo, hi) = (b.min - Vec2::new(14.0, 14.0) * px, b.max + Vec2::new(14.0, 14.0) * px);
    let mut threads = Vec::new();
    for i in 1..24 {
        let t = f64::from(i) / 24.0;
        let (x, y) = (lo.x + (hi.x - lo.x) * t, lo.y + (hi.y - lo.y) * t);
        threads.push([Point2::new(x, lo.y), Point2::new(x, hi.y)]);
        threads.push([Point2::new(lo.x, y), Point2::new(hi.x, y)]);
    }
    vec![
        Part { geom: Geom::Lines { segs: threads, width: 0.6 * px }, colour: Rgba(0x7d85_9040) },
        Part { geom: Geom::Rings(vec![ring(24.0), ring(14.0)]), colour: Rgba(0xc79f_6ae6) },
        Part { geom: Geom::Rings(vec![ring(24.8), ring(24.0), ring(14.0), ring(13.2)]), colour: Rgba(0x6b4a_24ff) },
    ]
}

/// The squeegee across the pull: a wooden grip, its rubber, and the bead of ink it pushes on.
fn squeegee(b: &Bounds, at: Point2, along: Vec2, px: f64, ink: Rgba) -> Vec<Part> {
    let side = along.perp();
    let size = b.max - b.min;
    // As wide as the stencil is across the pull, its middle on the stencil's own.
    let half = (size.x * side.x.abs() + size.y * side.y.abs()) / 2.0 + 5.0 * px;
    let mid = at + side * (b.min.midpoint(b.max) - at).dot(side);
    let to = |u: f64, v: f64| mid + side * u + along * (v * px);
    let bar = |lo: f64, hi: f64, by: f64| {
        let w = half + by * px;
        Geom::Rings(vec![vec![to(-w, lo), to(w, lo), to(w, hi), to(-w, hi)]])
    };
    vec![
        Part { geom: Geom::Lines { segs: vec![[to(-half, 2.0), to(half, 2.0)]], width: 6.0 * px }, colour: ink },
        Part { geom: bar(-4.0, 0.0, 0.0), colour: Rgba(0x3b3d_42ff) },
        Part { geom: bar(-17.0, -4.0, 3.0), colour: Rgba(0xd9b0_78ff) },
        Part { geom: bar(-12.5, -11.5, 3.0), colour: Rgba(0x6b4a_2470) },
    ]
}

impl Tool for Press {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.at = p.at;
                self.stencil = shape(cx, p.at, false).map(|rings| (rings, p.at));
                self.line = if self.stencil.is_none() { vec![p.at] } else { Vec::new() };
                self.draft(cx)
            }
            Event::Move { p } => {
                self.at = p.at;
                if self.line.last().is_some_and(|q| q.distance(p.at) >= APART_PX * cx.units_per_px) {
                    self.line.push(p.at);
                }
                self.meet(p.at, cx);
                self.draft(cx)
            }
            Event::End { p, tap } => {
                self.at = p.at;
                // A quick pull may have gone over the shape between two of its points.
                if let Some(&from) = self.line.first().filter(|_| tap.is_none()) {
                    for i in 1..=LOOKS {
                        self.meet(from.lerp(p.at, f64::from(i) / f64::from(LOOKS)), cx);
                    }
                }
                let (stencil, mut line) = (self.stencil.take(), std::mem::take(&mut self.line));
                if let Some((rings, from)) = stencil {
                    let pulled = tap.is_none() && from.distance(p.at) >= PULL_PX * cx.units_per_px;
                    let tone = if pulled { self.tone(from) } else { down(&rings).filter(|_| self.dots) };
                    return self.keep(rings, tone, cx);
                }
                line.push(p.at);
                match snip::outline(&line).filter(|out| tap.is_none() && !sliver(out, cx.units_per_px)) {
                    Some(out) => {
                        let rings = vec![out.into_iter().map(|p| (p, false)).collect()];
                        let tone = down(&rings).filter(|_| self.dots);
                        self.keep(rings, tone, cx)
                    }
                    None => Outcome {
                        draft: Some(Draft::default()),
                        ..Outcome::refusal("pull across a closed shape, or draw round one")
                    },
                }
            }
            Event::Hover { p } => {
                self.at = p.at;
                self.stencil = shape(cx, p.at, false).map(|rings| (rings, p.at));
                let shown = self.draft(cx);
                self.stencil = None;
                shown
            }
            Event::Cancel => self.abort(),
            Event::Settled { .. } => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle {
            return Outcome::default();
        }
        self.dots = !self.dots;
        self.draft(cx)
    }

    fn abort(&mut self) -> Outcome {
        self.line.clear();
        self.stencil = None;
        Outcome::clear()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = "Pull the squeegee across a closed shape, or draw round one · Tab for dots";
        Talk::new(wants).is(&["tone"], "In dots", self.dots)
    }

    fn latching(&self) -> bool {
        false
    }

    /// A ruler on the desk holds the squeegee straight, and the hand that draws a stencil.
    fn guided(&self) -> bool {
        true
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.dots), 2]), ..Status::default() }
    }
}
