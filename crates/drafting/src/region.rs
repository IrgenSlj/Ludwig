//! Regions of the sheet's exact curves: the face under a point, cut from the arrangement of
//! every path on the sheet (`ludwig_plane::region`), and its loops as closed paths.
//!
//! Boundary keeps one closed path per loop of the face, its outline counter-clockwise first and then each hole
//! clockwise, every span as the arrangement cut it. A pick and a call find the face from the point alone, so the
//! hand and the call make the same paths to the bit. A point in no face is refused with the open ends nearest it,
//! where the region leaks.
//!
//! Area reads the same face and keeps nothing: by call its exact area net of its holes, the length of all its loops
//! and the centre of its area, in sheet units; by hand a hover shows its loops and, where the sheet is to scale,
//! its area at that scale.
//!
//! A native build finds the face itself. The page's drafting module is built without the feature `analysis`, so it
//! does not link the arrangement: it asks its host, whose analysis module answers in exact bytes (11.4a), and says
//! so until that module has loaded.

use crate::CONTROLS;
use crate::Command;
use crate::extrude::{NONE_CLOSED, closed, holes, outlines};
use crate::fields;
use crate::refs::{Curves, Ref, TOL};
use crate::section::net;
use crate::steps::{Found, Steps, Takes, drawn, hand, shown, unused};
use crate::tool::add;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::ItemId;
use ludwig_book::paint;
use ludwig_book::scale;
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::{Curve, Refusal as CurveRefusal};
use ludwig_plane::graph::Refusal;
use ludwig_plane::path::Path;
use ludwig_plane::region::{self, Miss, Region};
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::catalogue::{Measure, Quantity};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, Outcome, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const BOUNDARY_COMMAND: Command = Command::new(
    "Keeps the outline of the area round a point.",
    Entry::tool(&ludwig::BOUNDARY, boundary_tool, Call::new(boundary_call, r#"{"at":[50,50]}"#)).controls(CONTROLS),
    &[fields::AT, fields::GAP],
);

pub(crate) const AREA_COMMAND: Command = Command::new(
    "Reads the exact area, perimeter and middle round a point.",
    Entry::tool(&ludwig::AREA, area_tool, Call::read(area_read, r#"{"at":[50,50]}"#)).controls(CONTROLS),
    &[fields::AT, fields::GAP],
);

/// A host's answer to a region or offset question, all in exact bytes (`ludwig_plane::region` and `offset`), or `None`
/// while it cannot answer.
pub type Analysis = fn(&[u8]) -> Option<Vec<u8>>;

#[cfg(not(feature = "analysis"))]
thread_local! {
    static ANALYSIS: std::cell::Cell<Option<Analysis>> = const { std::cell::Cell::new(None) };
}

/// Sends region and offset questions to `ask` in a build without the feature `analysis`, as the page's drafting module. A
/// native build answers them itself and never asks.
pub fn analysis(ask: Analysis) {
    #[cfg(not(feature = "analysis"))]
    ANALYSIS.set(Some(ask));
    #[cfg(feature = "analysis")]
    let _ = ask;
}

/// Why a point gives no region.
#[cfg_attr(feature = "analysis", allow(dead_code))]
pub(crate) enum Lack {
    Miss(Miss),
    /// The host's analysis module has not loaded.
    Absent,
    /// The host's answer is from another build.
    Foreign,
}

impl Lack {
    /// The hand's short refusal.
    pub(crate) fn hand(&self) -> &'static str {
        match self {
            Lack::Miss(Miss::Arrange(_)) => "the sheet's curves meet too closely to find a region",
            Lack::Miss(Miss::InvalidLoop { why, .. }) => match why {
                CurveRefusal::OutOfSpace => "a curve goes outside model space",
                CurveRefusal::Degenerate => "a curve is too short",
                CurveRefusal::OffCircle => "an arc end is off its circle",
            },
            Lack::Miss(Miss::Open(_)) => "pick inside a closed region",
            Lack::Absent => "the analysis tools have not loaded yet",
            Lack::Foreign => "the analysis tools are from another version: reload the page",
        }
    }

    /// The call's refusal, naming where it fails. Numbers go through the book's writer, not core's float printer.
    fn call(&self) -> String {
        let at = |p: &Point2| format!("({}, {})", json::to_string(&p.x), json::to_string(&p.y));
        match self {
            Lack::Miss(Miss::Arrange(Refusal::Crowded { at: p, .. })) => {
                format!("two points crowd {} within resolution", at(p))
            }
            Lack::Miss(Miss::Arrange(Refusal::MissedTouch { at: p } | Refusal::SameCarrier { at: p })) => {
                format!("curves leave {} on one tangent", at(p))
            }
            Lack::Miss(Miss::Arrange(Refusal::Faces { at: p })) => format!("the faces do not close at {}", at(p)),
            Lack::Miss(Miss::InvalidLoop { at: p, .. }) => {
                format!("the region loop fails at {} because {}", at(p), self.hand())
            }
            Lack::Miss(Miss::Open(ends)) => {
                let mut text = String::from("the point is in no closed region");
                for (i, p) in ends.iter().take(2).enumerate() {
                    text += if i == 0 { "; it is open at " } else { " and " };
                    text += &at(p);
                }
                text
            }
            lack => lack.hand().into(),
        }
    }
}

/// The host's answer to a question in exact bytes.
#[cfg(not(feature = "analysis"))]
pub(crate) fn asked(question: &[u8]) -> Result<Vec<u8>, Lack> {
    ANALYSIS.get().and_then(|ask| ask(question)).ok_or(Lack::Absent)
}

/// The face under `p`: its loops and measures. A construction line bounds none.
pub(crate) fn region(cx: &Cx, p: Point2) -> Result<Region, Lack> {
    over(cx, p, 0.0).map(|(r, _)| r)
}

/// The same where a gap in its edge, no wider than `gap`, is closed by a straight piece; and whether one was. Of a place in 3D only the
/// lines bound it that lie as high.
pub(crate) fn over(cx: &Cx, p: Point2, gap: f64) -> Result<(Region, bool), Lack> {
    let curves = cx.active().map(|s| Curves::drawn(cx.book, s, cx.high, TOL)).unwrap_or_default();
    let mut all: Vec<Curve> = curves.iter().map(|(_, c)| *c).collect();
    let open = match around(&all, p) {
        Err(Lack::Miss(Miss::Open(ends))) if gap > 0.0 => ends,
        found => return found.map(|r| (r, false)),
    };
    let more = region::bridges(&all, &open, gap, TOL);
    if more.is_empty() {
        return Err(Lack::Miss(Miss::Open(open)));
    }
    all.extend(more.into_iter().map(Curve::from));
    around(&all, p).map(|r| (r, true))
}

fn around(all: &[Curve], p: Point2) -> Result<Region, Lack> {
    #[cfg(feature = "analysis")]
    let found = region::find(all, p, TOL);
    #[cfg(not(feature = "analysis"))]
    let found = region::answer(&asked(&region::ask(all, p, TOL))?, TOL).ok_or(Lack::Foreign)?;
    found.map_err(Lack::Miss)
}

/// The closed shapes among these, each with the closed shapes in it as its holes: faces that need no point.
pub(crate) fn faces(cx: &Cx, items: &[ItemId]) -> Vec<Vec<Path>> {
    let Some(sheet) = cx.active() else { return Vec::new() };
    let loops = |id: ItemId| {
        let around = closed(sheet.item(&id)?)?;
        let holes: Vec<Path> = holes(sheet, &id.0, &around).iter().filter_map(|id| closed(sheet.item(id)?)).collect();
        Some(std::iter::once(around).chain(holes).collect())
    };
    outlines(cx, items).into_iter().filter_map(loops).collect()
}

/// The face under a call's point, `{"at": ref}`, over gaps as wide as its `gap`.
pub(crate) fn region_at(args: &Value, cx: &mut Cx) -> Result<Region, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let at: Ref = fields.req("at").map_err(|e| e.to_string())?;
    let curves = crate::refs::curves(cx);
    let p = curves.resolve(&at, TOL).ok_or("reference at does not resolve on the sheet's curves")?;
    let gap = fields.opt::<f64>("gap").map_err(|e| e.to_string())?.unwrap_or(0.0);
    if !gap.is_finite() || gap < 0.0 {
        return Err("gap is a width, zero or more".into());
    }
    over(cx, p, gap).map(|(r, _)| r).map_err(|m| m.call())
}

/// Keep the loops of the face under a point: `{"at": ref}`.
pub(crate) fn boundary_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let paths = region_at(args, cx)?.loops;
    let (pen, scale) = (cx.style.pen, cx.nib());
    Ok(paths.into_iter().map(|path| add(cx, pen, scale, path)).collect())
}

/// Read the face under a point, `{"at": ref}`: its area, perimeter and centroid.
pub(crate) fn area_read(args: &Value, cx: &mut Cx) -> Result<Vec<Measure>, String> {
    let m = region_at(args, cx)?.moments;
    let mut out = vec![
        Measure { name: "area", value: Quantity::Area(m.area) },
        Measure { name: "perimeter", value: Quantity::Length(m.length) },
    ];
    out.extend(m.centroid().map(|c| Measure { name: "centroid", value: Quantity::Point(c) }));
    Ok(out)
}

pub(crate) fn boundary_tool() -> Box<dyn Tool> {
    hand(Boundary)
}

/// A pick inside a region keeps its loops; the hover shows them.
struct Boundary;

impl Steps for Boundary {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Area
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let (pen, scale) = (cx.style.pen, cx.nib());
        match over(cx, at, cx.aperture()) {
            Ok((r, closed)) if take => {
                let gap = if closed { ", and a small gap closed" } else { "" };
                let words = match r.loops.len() {
                    1 => format!("Its edge is drawn over the lines, as one shape{gap}"),
                    n => format!("Its edges are drawn over the lines, as {n} shapes{gap}"),
                };
                Outcome::commit(r.loops.into_iter().map(|path| add(cx, pen, scale, path)).collect()).saying(words)
            }
            Ok((r, _)) => shown(None, r.loops.into_iter().map(|path| drawn(cx, path))),
            Err(miss) if take => Outcome::refusal(miss.hand()),
            Err(_) => Outcome::clear(),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        unused(&items, "pick inside the shape: its edge is found round that point")
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Pick inside a closed shape to draw its edge")
    }
}

pub(crate) fn area_tool() -> Box<dyn Tool> {
    hand(Area::default())
}

/// A hover over a region shows its loops and, where the sheet is to scale, its area beside the pointer; a pick keeps
/// nothing, and one in no region is refused. Of closed shapes selected before, the hint says the area together.
#[derive(Default)]
struct Area {
    sum: Option<String>,
}

impl Steps for Area {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Area
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let r = match over(cx, at, cx.aperture()) {
            Ok((r, _)) => r,
            Err(miss) if take => return Outcome::refusal(miss.hand()),
            Err(_) => return Outcome::clear(),
        };
        let real = cx.active().and_then(|s| s.head.anchor.world_per_unit());
        let area = real.map(|k| scale::area(r.moments.area * k * k));
        let text = area.clone().map(|area| {
            let em = 16.0 * cx.units_per_px;
            paint::label(area, at + Vec2::new(em, 2.0 * em), cx.style.pen, cx.units_per_px)
        });
        let out = shown(None, r.loops.into_iter().map(|path| drawn(cx, path)).chain(text.into_iter().flatten()));
        // A place that is typed, or picked by a finger, is pointed at by nothing afterwards.
        Outcome { said: area.filter(|_| take), read: true, ..out }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let faces = faces(cx, &items);
        if faces.is_empty() {
            return unused(&items, NONE_CLOSED);
        }
        let Some(k) = cx.active().and_then(|s| s.head.anchor.world_per_unit()) else {
            return Outcome::refusal("this sheet has no scale to read an area at");
        };
        let sum = scale::area(faces.iter().map(|loops| net(loops)).sum::<f64>() * k * k);
        self.sum = Some(match faces.len() {
            1 => format!("What was selected: {sum}"),
            n => format!("The {n} shapes selected: {sum} together"),
        });
        shown(None, faces.into_iter().flatten().map(|path| drawn(cx, path)))
    }

    fn forget(&mut self) {
        self.sum = None;
    }

    fn talk(&self, _at: &Where) -> Talk {
        const POINT: &str = "Point inside a closed shape to read its area";
        match &self.sum {
            Some(sum) => Talk::new(format!("{sum} · {POINT}")),
            None => Talk::new(POINT),
        }
    }
}
