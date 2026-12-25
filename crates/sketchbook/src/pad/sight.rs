//! A place taken in a 3D view (PLAN OC18b). The 3D module knows the solids and the view, and sends the line of sight under the
//! pointer with the corner or edge near it; here it meets the figure in hand and goes to the tool as a place of the drawing, with
//! how high over the figure it is. So a tool has one way to take a place, wherever it is pointed at.

use super::Pad;
use crate::taps::Pointer;
use crate::tool::{Aim, Event, GUIDE, Piece3};
use crate::{Point2, Vec3};
use ludwig_book::Point3;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::Anchor;
use ludwig_book::paint::SELECT;
use ludwig_math::tol::in_plane;
use ludwig_ops::REST;

const EDGE_ON: &str = "The figure is seen from its edge here: look from higher up, or pick a corner of a solid.";
const AT_YOU: &str = "The line it is held to points at you here: turn the view, or type how far.";
const NO_FIGURE: &str = "Open a figure of the building first: what is picked in 3D lies on it.";

/// Below this the figure is seen too much from its edge for a place on it to be meant: the sine of three degrees.
const FLAT: f64 = 0.05;

/// What lies under the pointer in a 3D view, as `solid_sight` of the 3D module writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sighted {
    /// A point of the line of sight, and the way from there to the eye, one long.
    through: Point3,
    eye: Vec3,
    /// How far from `through` the eye stands; in a parallel view it is nowhere.
    away: Option<f64>,
    /// How much of the model a px shows at `through`.
    mm_per_px: f64,
    /// The corner or edge of a solid near it.
    at: Option<Point3>,
    /// A tap, and not the pointer alone.
    take: bool,
    touch: bool,
}

impl FromJson for Sighted {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let eye: Point3 = f.req("eye")?;
        Ok(Self {
            through: f.req("through")?,
            eye: eye.to_vec(),
            away: f.opt("away")?,
            mm_per_px: f.req("mm_per_px")?,
            at: f.opt("at")?,
            take: f.or("take", false)?,
            touch: f.or("touch", false)?,
        })
    }
}

/// A place of the drawing as it is seen in 3D.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Deep {
    pub(super) at: Point2,
    /// How high over the figure.
    pub(super) high: f64,
    /// Sheet units to a px there.
    pub(super) scale: f64,
}

/// What a place is asked for with.
struct Asked<'a> {
    frame: &'a Frame,
    /// How high over the figure a place in the free lies.
    high: f64,
    /// The place before it, in the figure.
    before: Option<Point2>,
    /// The line it is held to ([`Pad::held_line`]).
    held: Option<(Point2, [f64; 3])>,
    /// Whether the tool takes places that are not in the figure.
    rises: bool,
}

impl Sighted {
    /// The place of the line through `from` along `way`, one long, that is beside the corner it is near, or nearest to the line of
    /// sight; none where the eye looks along it.
    fn along(&self, from: Point3, way: Vec3) -> Option<Point3> {
        if let Some(at) = self.at {
            return Some(from + way * (at - from).dot(way));
        }
        let (off, slant) = (from - self.through, way.dot(self.eye));
        let square = 1.0 - slant * slant;
        (square >= FLAT * FLAT).then(|| from + way * ((slant * off.dot(self.eye) - off.dot(way)) / square))
    }

    /// Where it is on the figure in this plane: the corner it is near, or where the line of sight comes through the plane `high`
    /// over the figure's own. From the front or the side, where that plane is a line, it is as deep as the place before.
    fn on(&self, &Asked { frame, high, before, held, rises }: &Asked) -> Option<Deep> {
        let Frame::Plane { origin, u, v } = *frame else { return None };
        let up = u.cross(v);
        let level = rises && self.away.is_none() && self.eye.dot(up).abs() < FLAT;
        let place = if let Some((base, way)) = held {
            self.along(origin + u * base.x + v * base.y + up * high, u * way[0] + v * way[1] + up * way[2])
        } else if level && (before.is_some() || self.at.is_none()) {
            let from = before.map_or(origin, |b| origin + u * b.x + v * b.y);
            let seen = self.at.unwrap_or(self.through);
            Some(seen + self.eye * (from - seen).dot(self.eye))
        } else {
            self.at
        }
        .or_else(|| {
            if held.is_some() {
                return None;
            }
            let slant = self.eye.dot(up);
            let along = (origin + up * high - self.through).dot(up) / slant;
            // What is behind the eye is not seen.
            (slant.abs() >= FLAT && self.away.is_none_or(|away| along < away)).then(|| self.through + self.eye * along)
        })?;
        let (at, over) = (place - origin, (place - self.through).dot(self.eye));
        let nearer = self.away.map_or(1.0, |away| (away - over) / away);
        let deep = Deep { at: Point2::new(at.dot(u), at.dot(v)), high: at.dot(up), scale: self.mm_per_px * nearer };
        // The sum of three ways may miss the place before by a rounding.
        let deep = held.filter(|(_, way)| way[2] == 1.0).map_or(deep, |(base, _)| Deep { at: base, ..deep });
        (in_plane(deep.at) && deep.high.is_finite() && deep.scale.is_finite() && deep.scale > 0.0).then_some(deep)
    }
}

/// The px of each arm of the mark at the place under the pointer.
const ARM: f64 = 7.0;

/// The place under the pointer, for the eye: three short lines through it, in the colour of what is picked where it is a corner
/// or an edge.
fn mark(frame: &Frame, deep: &Deep, caught: bool) -> Vec<Piece3> {
    let Frame::Plane { origin, u, v } = *frame else { return Vec::new() };
    let up = u.cross(v);
    let c = origin + u * deep.at.x + v * deep.at.y + up * deep.high;
    let (arm, colour) = (ARM * deep.scale, if caught { SELECT } else { GUIDE });
    [u, v, up].map(|way| Piece3 { ends: [c - way * arm, c + way * arm], colour }).into()
}

/// The line that the place is held to, as far as a view shows of it.
fn rail(frame: &Frame, deep: &Deep, [x, y, z]: [f64; 3]) -> Option<Piece3> {
    let Frame::Plane { origin, u, v } = *frame else { return None };
    let up = u.cross(v);
    let c = origin + u * deep.at.x + v * deep.at.y + up * deep.high;
    let far = (u * x + v * y + up * z) * (RAIL * deep.scale);
    Some(Piece3 { ends: [c - far, c + far], colour: GUIDE })
}

/// How far it goes each way, px.
const RAIL: f64 = 2000.0;

impl Pad {
    /// Whether a click in a 3D view is a place for the command in hand; else it picks a solid.
    pub(super) fn aims(&self) -> bool {
        !self.gathering && self.life.current() != REST && self.works() && self.tool.aims()
    }

    /// The pointer is over a 3D view, or taps there: the tool in hand sees it as a place of the figure.
    pub(super) fn sighted(&mut self, by: &Sighted) {
        if !self.aims() {
            return;
        }
        let frame = match self.book.sheet(&self.sheet).map(|s| &s.head.anchor) {
            Some(Anchor::View { frame, .. }) => *frame,
            _ if by.take => return self.refuse(NO_FIGURE.into()),
            _ => return,
        };
        // What is dragged or drawn on goes on at the height of the place before.
        let high = if self.tool.busy() { self.places.level() } else { 0.0 };
        let before = self.base().filter(|_| self.tool.busy());
        let held = self.held_line();
        let Some(deep) = by.on(&Asked { frame: &frame, high, before, held, rises: self.tool.locks() }) else {
            if by.take {
                self.refuse(if held.is_some() { AT_YOU } else { EDGE_ON }.into());
            }
            return;
        };
        self.release();
        self.places.see(deep, if by.touch { Pointer::Touch } else { Pointer::Mouse });
        // The figure's own lines draw a place aside only where it lies among them.
        let near = by.at.is_none() && held.is_none() && deep.high == 0.0;
        let aim = || if near { Aim::default() } else { Aim::exact() };
        let p = self.typed_point(deep.at);
        if !by.take {
            let out = self.run(Some(&Event::Hover { p }), aim());
            self.apply(out);
            if let Some((_, way)) = held {
                self.space.extend(rail(&frame, &deep, way));
            }
            return self.space.extend(mark(&frame, &deep, by.at.is_some()));
        }
        if let Some(why) = self.barred_at(deep.at) {
            return self.refuse(why);
        }
        let begin = Event::Begin { p, count: 1, latched: false };
        for ev in [begin, Event::End { p, tap: Some(1) }, Event::Settled { count: 1, at: deep.at }] {
            let out = self.run(Some(&ev), aim());
            self.apply(out);
        }
    }

    /// What the tool in hand shows in the model.
    pub fn space(&self) -> &[Piece3] {
        &self.space
    }
}
