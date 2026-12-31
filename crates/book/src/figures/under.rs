//! Which of the lines that 3D shows lie under a point of the screen, or in a window drawn over it (2.22): the same pieces that are
//! painted ([`super::pieces`], [`super::loose`]), so that what is seen can be picked, and nothing else.

use super::{each, on};
use crate::frame::Frame;
use crate::hit::Take;
use crate::json::{Error, Fields, FromJson, Value};
use crate::model::{Book, Item, ItemId, Sheet, SheetId};
use crate::{Point2, Point3, Vec3};

/// What is nearer the eye than this share of the way to the middle of the view is not seen.
const NEAR: f64 = 1e-3;

/// The points of the model under one point of the screen: from `through` towards the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub through: Point3,
    /// The way to the eye, one long.
    pub way: Vec3,
    /// How far from `through` the eye stands; in a parallel view it is nowhere.
    pub away: Option<f64>,
    /// How much of the model a px shows at `through`.
    pub mm_per_px: f64,
}

/// A thing drawn on a view of the building that 3D shows, as straight pieces in the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub sheet: SheetId,
    pub item: ItemId,
    pub edges: Vec<[Point3; 2]>,
}

/// One of them under a point of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Met {
    pub sheet: SheetId,
    pub item: ItemId,
    /// Its nearest place, in the model and on its sheet.
    pub at: Point3,
    pub on: Point2,
    /// How far from the point of the screen that shows, px.
    pub px: f64,
    /// How far towards the eye it lies.
    pub over: f64,
}

/// What 3D shows of what is drawn: `all` of it, or only what makes no solid. What cannot be picked on a drawing is left out.
pub fn drawn(book: &Book, all: bool) -> Vec<Drawn> {
    let mut out = Vec::new();
    each(book, all, &mut |sheet: &Sheet, frame, item| {
        if !book.passes(item) {
            let edges = in_model(book, frame, item);
            out.push(Drawn { sheet: sheet.id(), item: ItemId(item.meta.id.clone()), edges });
        }
    });
    out
}

/// The pieces of one item of a sheet in the model; none where the sheet stands on no plane of it.
pub fn edges(book: &Book, sheet: &Sheet, item: &Item) -> Vec<[Point3; 2]> {
    match &sheet.head.anchor {
        crate::model::Anchor::View { frame: frame @ Frame::Plane { .. }, .. } => in_model(book, frame, item),
        _ => Vec::new(),
    }
}

fn in_model(book: &Book, frame: &Frame, item: &Item) -> Vec<[Point3; 2]> {
    let mut pieces = Vec::new();
    on(book, frame, std::iter::once(item), &mut pieces);
    pieces.into_iter().map(|p| p.ends).collect()
}

impl FromJson for Eye {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let way: Point3 = f.req("eye")?;
        Ok(Self { through: f.req("through")?, way: way.to_vec(), away: f.opt("away")?, mm_per_px: f.req("mm_per_px")? })
    }
}

impl Eye {
    /// How far a place lies towards the eye.
    pub fn over(&self, at: Point3) -> f64 {
        (at - self.through).dot(self.way)
    }

    /// How large a px is at a place that lies so far over, against one at `through`; below [`NEAR`] it is behind the eye.
    pub fn nearer(&self, over: f64) -> f64 {
        self.away.map_or(1.0, |away| (away - over) / away)
    }

    /// The place of a straight piece that shows nearest to the point of the screen, and how far from it, px.
    fn nearest(&self, [a, b]: [Point3; 2]) -> Option<(Point3, f64)> {
        let (mut a, mut b) = (a, b);
        let (mut wa, mut wb) = (self.nearer(self.over(a)), self.nearer(self.over(b)));
        if wa.max(wb) < NEAR {
            return None;
        }
        // What runs past the eye is seen up to there.
        if wa < NEAR {
            (a, wa) = (b + (a - b) * ((wb - NEAR) / (wb - wa)), NEAR);
        } else if wb < NEAR {
            (b, wb) = (a + (b - a) * ((wa - NEAR) / (wa - wb)), NEAR);
        }
        let seen = |p: Point3, w: f64| {
            let off = p - self.through;
            (off - self.way * off.dot(self.way)) * (1.0 / (w * self.mm_per_px))
        };
        let (from, to) = (seen(a, wa), seen(b, wb));
        let run = to - from;
        let long = run.dot(run);
        let t = if long > 0.0 { (-from.dot(run) / long).clamp(0.0, 1.0) } else { 0.0 };
        // Half of the way on the screen is not half of it in the model.
        let k = t * wa / ((1.0 - t) * wb + t * wa);
        Some((a + (b - a) * k, (from + run * t).length()))
    }
}

/// Those that show no more than `reach` px from the point of the screen: right under it first, then the nearest; of those as near,
/// the one nearer the eye.
pub fn under(book: &Book, lines: &[Drawn], eye: &Eye, reach: f64) -> Vec<Met> {
    let met = |line: &Drawn| {
        let best = line.edges.iter().filter_map(|e| eye.nearest(*e)).min_by(|a, b| a.1.total_cmp(&b.1))?;
        let (at, px) = best;
        let crate::model::Anchor::View { frame, .. } = &book.sheet(&line.sheet)?.head.anchor else { return None };
        let on = frame.from_world(at)?;
        let (sheet, item) = (line.sheet.clone(), line.item.clone());
        (px <= reach).then(|| Met { sheet, item, at, on, px, over: eye.over(at) })
    };
    let mut out: Vec<Met> = lines.iter().filter_map(met).collect();
    // Half a px says nothing of which is meant.
    let near = |m: &Met| (m.px * 2.0).round();
    ludwig_math::sorted::sort_by(&mut out, |a, b| near(a).total_cmp(&near(b)).then(b.over.total_cmp(&a.over)));
    out
}

/// What a window over the screen sees: between four planes, each by a point of it and the way inside.
#[derive(Clone, Debug, PartialEq)]
pub struct Pyramid {
    sides: Vec<(Point3, Vec3)>,
    take: Take,
}

impl Pyramid {
    /// By the lines of sight at its corners, in the order one meets them going round. A window that has no width takes nothing.
    pub fn new(corners: &[Eye; 4], take: Take) -> Option<Self> {
        let middle = corners.iter().fold(Vec3::ZERO, |sum, c| sum + c.through.to_vec()) * 0.25;
        let sides = (0..4).map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let out = (b.through - a.through).cross(a.way);
            let inside = if (middle - a.through.to_vec()).dot(out) < 0.0 { out * -1.0 } else { out };
            (inside.length() > 1e-9).then_some((a.through, inside))
        });
        Some(Self { sides: sides.collect::<Option<Vec<_>>>()?, take })
    }

    /// The part of a straight piece between the planes, from and to as shares of it.
    fn part(&self, [a, b]: [Point3; 2]) -> Option<(f64, f64)> {
        let (mut from, mut to) = (0.0_f64, 1.0_f64);
        for (at, inside) in &self.sides {
            let (da, db) = ((a - *at).dot(*inside), (b - *at).dot(*inside));
            match (da >= 0.0, db >= 0.0) {
                (true, true) => {}
                (false, false) => return None,
                (true, false) => to = to.min(da / (da - db)),
                (false, true) => from = from.max(da / (da - db)),
            }
        }
        (from <= to).then_some((from, to))
    }

    fn takes(&self, line: &Drawn) -> bool {
        match self.take {
            Take::Inside => !line.edges.is_empty() && line.edges.iter().all(|e| self.part(*e) == Some((0.0, 1.0))),
            Take::Touch => line.edges.iter().any(|e| self.part(*e).is_some()),
        }
    }
}

/// Those that a window takes: what lies wholly inside, or what it touches.
pub fn within<'a>(lines: &'a [Drawn], window: &Pyramid) -> Vec<&'a Drawn> {
    lines.iter().filter(|line| window.takes(line)).collect()
}
