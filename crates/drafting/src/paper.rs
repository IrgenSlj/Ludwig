//! Collage, by hand and by call (A2). Cut paper takes a sheet from the drawer to a closed line, drawn or there already;
//! Scissors part the paper that lies uppermost under a line, or cut a window where the line comes round. Tab tears instead.
//! What is cut is an exact outline (`ludwig_plane::snip`); how it looks is the book's (`ludwig_book::collage`).

use crate::Command;
use crate::fields;
use ludwig_book::collage::{self, Craft};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer;
use ludwig_book::made;
use ludwig_book::model::{Body, Fill, Hatch, Item, ItemId};
use ludwig_book::paint::{self, Geom, Part, Rgba};
use ludwig_math::num::{cos, sin};
use ludwig_ops::table::ludwig;
use ludwig_plane::snip::{self, Ring};
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry, Field};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, GUIDE, Outcome, Region, Status, Tool, sliver};
use ludwig_sketchbook::{Point2, Vec2};

use crate::refs::{Ref, TOL};

const TORN: Field = ("torn", r#"{"type":"boolean","description":"Torn by hand along that line, not cut."}"#);

pub(crate) const CUT_PAPER_COMMAND: Command = Command::new(
    "A piece of coloured paper, cut or torn to an outline.",
    Entry::tool(
        &ludwig::CUT_PAPER,
        cut_tool,
        Call::new(cut_call, r#"{"refs":[[0,0],[4000,0],[4000,3000]],"paper":"kraft"}"#),
    )
    .controls(&[Control::Craft])
    .makes(layer::Kind::Hatch),
    &[
        fields::REFS,
        fields::AT,
        (
            "paper",
            r#"{"enum":["white","black","red","orange","yellow","green","blue","pink","kraft","newsprint","rose_tissue","sky_tissue"],"description":"From the drawer; tissue is seen through."}"#,
        ),
        TORN,
    ],
);

pub(crate) const SCISSORS_COMMAND: Command = Command::new(
    "Cuts paper along a line, or a window out of it.",
    Entry::tool(&ludwig::SCISSORS, scissors_tool, Call::new(scissors_call, r#"{"refs":[[2000,-100],[2000,3100]]}"#))
        .makes(layer::Kind::Hatch),
    &[fields::REFS, fields::CLOSED, TORN, fields::ITEM],
);

pub(crate) const EMPTY: &str = "there is nothing inside that line: bring it round";
const WHOLE: &str = "the paper stays in one piece: cut right across it";

/// How near a line's ends are for it to be closed, and its points apart, in screen px.
const CLOSE_PX: f64 = 14.0;
const APART_PX: f64 = 2.0;

/// A piece of the drawer's paper with these rings.
fn made(rings: Vec<Ring>, craft: Craft, cx: &mut Cx) -> Edit {
    let body = Body::Hatch(collage::piece(rings, craft.look().1, cx.fine()));
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Edit::Add { sheet: cx.sheet.clone(), id, pen: craft.pen(), layer: cx.layer.clone(), body }
}

fn ring(points: Vec<Point2>, torn: bool) -> Ring {
    points.into_iter().map(|p| (p, torn)).collect()
}

/// The rings of the closed shape round a point.
pub(crate) fn shape(cx: &mut Cx, at: Point2, torn: bool) -> Option<Vec<Ring>> {
    let Region { boundary, holes } = Region::at(cx, at)?;
    Some([boundary].into_iter().chain(holes).map(|r| ring(r, torn)).collect())
}

/// The item's pieces along a line of the sheet: the largest stays it, the others lie right above it.
fn parted(item: &Item, line: &[Point2], closed: bool, torn: bool, cx: &mut Cx) -> Option<Vec<Edit>> {
    let Body::Hatch(Hatch { fill: Fill::Paper(cut), scale, .. }) = &item.body else { return None };
    let Body::Hatch(was) = &item.body else { return None };
    let line: Vec<Point2> = line.iter().map(|&p| item.place.unapply(p)).collect::<Option<_>>()?;
    let mut pieces = snip::snip(&collage::rings(was, cut), &line, closed, torn).into_iter();
    let piece = |rings| collage::piece(rings, cut.texture, *scale);
    let (sheet, of) = (cx.sheet.clone(), ItemId(item.meta.id.clone()));
    let mut edits = vec![Edit::Recut { sheet: sheet.clone(), id: of.clone(), hatch: piece(pieces.next()?) }];
    let (ink, on) = (cx.book.ink(item), cx.book.sheet(cx.sheet)?);
    for rings in pieces {
        let id = cx.ids.item(Some(on));
        let (pen, layer, body) = (ink.pen, ink.layer.clone(), Body::Hatch(piece(rings)));
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer, body });
        edits.push(Edit::Place { sheet: sheet.clone(), id: id.clone(), place: item.place });
        edits.push(Edit::Above { sheet: sheet.clone(), id: id.clone(), of: of.clone() });
        edits.extend(made::piece(on, item, &id));
    }
    Some(edits)
}

/// The edits that part the uppermost paper the line goes right across, or the one named.
fn part(cx: &mut Cx, line: &[Point2], closed: bool, torn: bool, only: Option<&str>) -> Result<Vec<Edit>, &'static str> {
    let book = cx.book;
    let paper = |i: &&Item| matches!(&i.body, Body::Hatch(h) if matches!(h.fill, Fill::Paper(_)));
    let without = book.drawn_on(cx.sheet).without;
    let live = book.sheet(cx.sheet).into_iter().flat_map(|s| s.live().rev()).filter(paper);
    let mut under = live.filter(|i| only.is_none_or(|id| i.meta.id == id) && !book.passes(without, i)).peekable();
    if under.peek().is_none() {
        return Err("no paper lies there: Cut paper lays one");
    }
    under.find_map(|item| parted(item, line, closed, torn, cx)).ok_or(WHOLE)
}

/// The points a call names, and whether they are torn.
pub(crate) fn points(fields: &Fields, cx: &Cx) -> Result<(Option<Vec<Point2>>, bool), String> {
    let refs = fields.opt::<Vec<Ref>>("refs").map_err(|e| e.to_string())?;
    let torn = fields.or("torn", false).map_err(|e| e.to_string())?;
    let curves = crate::refs::curves(cx);
    let at = |(i, r): (usize, &Ref)| {
        curves.resolve(r, TOL).ok_or_else(|| format!("reference {i} does not resolve on the sheet's curves"))
    };
    Ok((refs.map(|refs| refs.iter().enumerate().map(at).collect()).transpose()?, torn))
}

/// `{"refs": [ref, …]}` round the piece, or `{"at": ref}` in a closed shape; `"paper"` from the drawer, `"torn"` or cut.
pub(crate) fn cut_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let craft = fields.or("paper", cx.style.craft).map_err(|e| e.to_string())?;
    let (line, torn) = points(&fields, cx)?;
    let rings = match (line, fields.opt::<Ref>("at").map_err(|e| e.to_string())?) {
        (Some(line), None) => vec![ring(snip::outline(&line).ok_or(EMPTY)?, torn)],
        (None, Some(at)) => {
            let at = crate::refs::curves(cx).resolve(&at, TOL).ok_or("reference at does not resolve")?;
            shape(cx, at, torn).ok_or("no closed shape lies round that point")?
        }
        _ => return Err("give the outline as refs, or at: a point in a closed shape".into()),
    };
    Ok(vec![made(rings, craft, cx)])
}

/// `{"refs": [ref, …]}` along the cut, `"closed"` for a window, `"torn"`; `"item"` where it is not the uppermost paper.
pub(crate) fn scissors_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let (line, torn) = points(&fields, cx)?;
    let mut line = line.ok_or("give the line of the cut as refs")?;
    let closed = fields.or("closed", false).map_err(|e| e.to_string())?;
    if closed {
        line = snip::outline(&line).ok_or(EMPTY)?;
    }
    let only = fields.opt::<String>("item").map_err(|e| e.to_string())?;
    let (line, round) = if closed { (line, true) } else { snip::line(&line, 0.0) };
    Ok(part(cx, &line, round, torn, only.as_deref())?)
}

pub(crate) fn cut_tool() -> Box<dyn Tool> {
    Box::new(Cutter { scissors: false, ..Cutter::default() })
}

pub(crate) fn scissors_tool() -> Box<dyn Tool> {
    Box::new(Cutter { scissors: true, ..Cutter::default() })
}

/// Both tools follow a line; what is done with it differs.
#[derive(Default)]
struct Cutter {
    /// Through paper that lies there, not out of the drawer.
    scissors: bool,
    torn: bool,
    line: Vec<Point2>,
    /// The way the blades point, and how far they have gone, in screen px.
    heading: Vec2,
    gone: f64,
    at: Option<Point2>,
}

impl Cutter {
    fn go(&mut self, p: Point2, cx: &Cx) {
        if let Some(last) = self.at {
            let way = (p - last) * (1.0 / cx.units_per_px);
            self.gone += way.length();
            // Steadied over some 20 px, as a hand does not turn at once.
            let turned = self.heading * 20.0 + way;
            if way.length() > 0.0 && turned.length() > 0.0 {
                self.heading = turned * (1.0 / turned.length());
            }
        }
        self.at = Some(p);
        if self.line.last().is_some_and(|q| q.distance(p) >= APART_PX * cx.units_per_px) {
            self.line.push(p);
        }
    }

    fn keep(&self, line: &[Point2], cx: &mut Cx) -> Result<Vec<Edit>, &'static str> {
        let near = CLOSE_PX * cx.units_per_px;
        if self.scissors {
            let (line, closed) = snip::line(line, near);
            return part(cx, &line, closed, self.torn, None);
        }
        let out = snip::outline(line).filter(|out| !sliver(out, cx.units_per_px)).ok_or(EMPTY)?;
        Ok(vec![made(vec![ring(out, self.torn)], cx.style.craft, cx)])
    }

    /// The paper as it would be cut to the shape round the pointer.
    fn offer(&self, p: Point2, cx: &mut Cx) -> Vec<Part> {
        let Some(rings) = shape(cx, p, self.torn) else { return Vec::new() };
        let edit = made(rings, cx.style.craft, cx);
        let Edit::Add { pen, body: Body::Hatch(h), .. } = edit else { return Vec::new() };
        paint::hatch(&h, pen, &|p| p, 1.0)
    }

    fn draft(&self, cx: &Cx) -> Outcome {
        let mut parts = Vec::new();
        let px = cx.units_per_px;
        if self.line.len() > 1 {
            let segs = self.line.windows(2).map(|w| [w[0], w[1]]).collect();
            parts.push(Part { geom: Geom::Lines { segs, width: 1.5 * px }, colour: GUIDE });
        }
        if let Some(at) = self.at.filter(|_| self.scissors && !self.torn) {
            parts.extend(blades(at, self.heading, self.gone, px));
        }
        Outcome::draft(Draft { parts, ..Draft::default() })
    }
}

/// The scissors at the pointer: they open and close as they go, and the paper parts where the blades meet.
fn blades(at: Point2, heading: Vec2, gone: f64, px: f64) -> Vec<Part> {
    let way = if heading.length() > 0.0 { heading } else { Vec2::new(1.0, 0.0) };
    let beat = (gone / 28.0) % 2.0;
    let open = 0.1 + 0.34 * if beat > 1.0 { 2.0 - beat } else { beat };
    let pivot = at - way * (13.0 * px);
    let mut parts = Vec::new();
    for side in [1.0, -1.0] {
        let (c, s) = (cos(side * open), sin(side * open));
        let along = Vec2::new(way.x * c - way.y * s, way.x * s + way.y * c);
        let to = |u: f64, v: f64| pivot + along * (u * px) + along.perp() * (side * v * px);
        let blade = vec![to(26.0, 0.0), to(4.0, 4.0), to(-9.0, 1.6), to(-9.0, -1.6), to(0.0, -1.6)];
        parts.push(Part { geom: Geom::Rings(vec![blade]), colour: Rgba(0x7d85_90ff) });
        let bow: Vec<Point2> = (0..16)
            .map(|i| f64::from(i) * std::f64::consts::TAU / 16.0)
            .map(|a| to(-15.5 + 7.0 * cos(a), -1.5 + 4.8 * sin(a)))
            .collect();
        let segs = (0..16).map(|i| [bow[i], bow[(i + 1) % 16]]).collect();
        parts.push(Part { geom: Geom::Lines { segs, width: 2.6 * px }, colour: Rgba(0xc943_2fff) });
    }
    parts
}

impl Tool for Cutter {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.at = Some(p.at);
                self.line = vec![p.at];
                self.draft(cx)
            }
            Event::Move { p } => {
                self.go(p.at, cx);
                self.draft(cx)
            }
            Event::End { p, tap } => {
                let mut line = std::mem::take(&mut self.line);
                if tap.is_some() {
                    let rings = if self.scissors { None } else { shape(cx, p.at, self.torn) };
                    return match rings {
                        Some(rings) => Outcome::commit(vec![made(rings, cx.style.craft, cx)]),
                        None if self.scissors => Outcome::refusal("drag right across the paper, or round for a window"),
                        None => Outcome::refusal("draw round the piece, or tap in a closed shape"),
                    };
                }
                line.push(p.at);
                match self.keep(&line, cx) {
                    Ok(edits) => Outcome::commit(edits),
                    Err(why) => Outcome { draft: Some(Draft::default()), ..Outcome::refusal(why) },
                }
            }
            Event::Hover { p } => {
                self.line.clear();
                self.go(p.at, cx);
                if self.scissors {
                    return self.draft(cx);
                }
                let parts = self.offer(p.at, cx);
                Outcome::draft(Draft { parts, ..Draft::default() })
            }
            Event::Cancel => self.abort(),
            Event::Settled { .. } => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if *act != Act::Cycle {
            return Outcome::default();
        }
        self.torn = !self.torn;
        self.draft(cx)
    }

    fn abort(&mut self) -> Outcome {
        self.line.clear();
        self.at = None;
        Outcome::clear()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.scissors {
            true => "Cut right across the paper, or round for a window · Tab tears",
            false => "Draw round a piece, or click in a closed shape · Tab tears",
        };
        Talk::new(wants).is(&["torn"], "Torn by hand", self.torn)
    }

    fn latching(&self) -> bool {
        false
    }

    /// A ruler on the desk holds the blades.
    fn guided(&self) -> bool {
        true
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.torn), 2]), ..Status::default() }
    }
}
