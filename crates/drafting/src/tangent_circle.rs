//! Pick a fixed-radius circle on the finite edges named by the two witnesses.

use crate::refs::{CurveRef, Curves, TOL};
use crate::tool::{APERTURE_PX, add};
use ludwig_math::curve::Line2;
use ludwig_math::tol::EXTENT;
use ludwig_plane::curve::{Circle, Curve};
use ludwig_plane::path::Path;
use ludwig_plane::tangent::{Support, TangentCircle, TangentError, tangent_radius};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::json::{self, Error, Fields, FromJson, Value};
use ludwig_sketchbook::model;
use ludwig_sketchbook::outline::path_nodes;
use ludwig_sketchbook::paint::{self, Geom, Part};
use ludwig_sketchbook::tool::{Cx, Draft, GUIDE, Outcome};

struct Pick {
    curve: CurveRef,
    near: Point2,
}

impl FromJson for Pick {
    fn read(value: &Value) -> Result<Self, Error> {
        let fields = Fields::of(value)?;
        Ok(Self { curve: fields.req("curve")?, near: fields.req("near")? })
    }
}

pub(crate) fn read(fields: Fields, curves: &Curves) -> Result<Path, Error> {
    let picks: Vec<Pick> = fields.req("tangent")?;
    let [a, b]: [Pick; 2] = picks.try_into().map_err(|_| Error::new("expected two edge picks").in_field("tangent"))?;
    let edge = |pick: &Pick, i| {
        curves
            .curve(&pick.curve)
            .ok_or_else(|| Error::new("edge does not resolve").in_field("curve").in_element(i).in_field("tangent"))
    };
    let edges = [edge(&a, 0)?, edge(&b, 1)?];
    let near = [a.near, b.near];
    if let Some(i) = near.iter().position(|p| !(p.x.abs() <= EXTENT && p.y.abs() <= EXTENT)) {
        return Err(Error::new("pick leaves model space").in_field("near").in_element(i).in_field("tangent"));
    }
    let found = choose(edges, near, fields.req("radius")?).map_err(Error::new)?;
    Path::from_circle(found.circle, TOL).map_err(|_| Error::new("the circle does not resolve as a path"))
}

fn support(edge: Curve) -> Support {
    match edge {
        Curve::Seg(s) => Support::Line(Line2 { origin: s.a(), dir: s.tangent(0.0) }),
        Curve::Circle(c) => Support::Circle(c),
        Curve::Arc(a) => Support::Arc(a),
    }
}

/// Signed distance to the carrier, positive outside a circle or on the line's left.
fn signed_distance(support: Support, p: Point2) -> f64 {
    match support {
        Support::Line(l) => l.signed_distance(p),
        Support::Circle(c) => p.distance(c.center()) - c.radius(),
        Support::Arc(a) => p.distance(a.center()) - a.radius(),
    }
}

fn on_side(edge: Support, side: f64, contact: Point2, circle: Circle) -> bool {
    if side.abs() <= TOL.mm() {
        return true;
    }
    // Test the local normal at the contact even when the new circle encloses the carrier.
    let toward_center = circle.center() - contact;
    let dot = match edge {
        Support::Line(l) => l.dir.vec().cross(toward_center),
        Support::Circle(c) => (contact - c.center()).dot(toward_center),
        Support::Arc(a) => (contact - a.center()).dot(toward_center),
    };
    side.is_sign_positive() == dot.is_sign_positive()
}

fn choose(edges: [Curve; 2], near: [Point2; 2], radius: f64) -> Result<TangentCircle, &'static str> {
    let supports = edges.map(support);
    let sides = [signed_distance(supports[0], near[0]), signed_distance(supports[1], near[1])];
    let candidates = tangent_radius(supports[0], supports[1], radius, TOL).map_err(|e| match e {
        TangentError::Radius => "tangent circle needs a positive radius above model resolution",
        TangentError::Family => "tangent circle has a family of solutions",
        TangentError::Support | TangentError::Unresolved => "tangent circle does not resolve",
    })?;
    let mut best = None;
    let mut distance = f64::INFINITY;
    let mut next = f64::INFINITY;
    for candidate in candidates {
        if (0..2).any(|i| {
            let contact = candidate.contacts[i];
            edges[i].point_on(contact, TOL).is_none() || !on_side(supports[i], sides[i], contact, candidate.circle)
        }) {
            continue;
        }
        let score = near[0].distance(candidate.contacts[0]) + near[1].distance(candidate.contacts[1]);
        if score < distance {
            next = distance;
            distance = score;
            best = Some(candidate);
        } else {
            next = next.min(score);
        }
    }
    let best = best.ok_or("no tangent circle on the picked edges and sides")?;
    if next - distance <= TOL.mm() {
        return Err("tangent circle is ambiguous; pick nearer the intended contacts");
    }
    Ok(best)
}

#[derive(Default)]
enum Radius {
    #[default]
    Cursor,
    Fixed(f64),
    Invalid,
}

#[derive(Default)]
pub(crate) struct Pointer {
    picks: Vec<Pick>,
    radius: Radius,
    cursor: Option<Point2>,
}

impl Pointer {
    pub(crate) fn busy(&self) -> bool {
        !self.picks.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.picks.clear();
        self.cursor = None;
    }

    pub(crate) fn radius(&mut self, text: &str, cx: &mut Cx) -> Outcome {
        let text = text.trim();
        self.radius = if text.is_empty() {
            Radius::Cursor
        } else {
            match json::from_str::<f64>(text) {
                Ok(r) if r > TOL.mm() && r <= EXTENT => Radius::Fixed(r),
                _ => Radius::Invalid,
            }
        };
        self.cursor.map_or_else(Outcome::clear, |at| self.point(at, false, cx))
    }

    pub(crate) fn point(&mut self, at: Point2, pick: bool, cx: &mut Cx) -> Outcome {
        self.cursor = Some(at);
        let curves = crate::call::curves(cx);
        let mut draft = Draft::default();
        let place = pick && self.picks.len() == 2;
        if self.picks.len() < 2 {
            for p in &self.picks {
                if let Some((_, q)) = curves.curve(&p.curve).and_then(|c| c.nearest(p.near)) {
                    draft.parts.push(mark(q, cx.units_per_px));
                }
            }
            if let Some((curve, q)) = self.nearest(&curves, at, APERTURE_PX * cx.units_per_px) {
                draft.parts.push(mark(q, cx.units_per_px));
                if pick {
                    self.picks.push(Pick { curve, near: at });
                }
            }
            if self.picks.len() < 2 {
                return Outcome::draft(draft);
            }
            draft.parts.clear();
        }
        let [a, b] = self.picks.as_slice() else { return Outcome::clear() };
        let (Some(a_edge), Some(b_edge)) = (curves.curve(&a.curve), curves.curve(&b.curve)) else {
            self.clear();
            return Outcome::clear();
        };
        let radius = match self.radius {
            Radius::Cursor => signed_distance(support(a_edge), at).abs(),
            Radius::Fixed(r) => r,
            Radius::Invalid => 0.0,
        };
        let pen = cx.style.pen;
        if let Ok(found) = choose([a_edge, b_edge], [a.near, b.near], radius)
            && let Ok(path) = Path::from_circle(found.circle, TOL)
        {
            if place {
                self.clear();
                return Outcome::commit(vec![add(cx, pen, cx.units_per_px, path)]);
            }
            let body = model::Path { path, scale: cx.units_per_px };
            draft.parts.extend(paint::line(&path_nodes(pen.medium, pen.size, &body), pen));
            for contact in found.contacts {
                draft.parts.push(mark(contact, cx.units_per_px));
            }
        } else {
            for (p, edge) in [(a, a_edge), (b, b_edge)] {
                if let Some((_, q)) = edge.nearest(p.near) {
                    draft.parts.push(mark(q, cx.units_per_px));
                }
            }
        }
        Outcome::draft(draft)
    }

    fn nearest(&self, curves: &Curves, at: Point2, aperture: f64) -> Option<(CurveRef, Point2)> {
        let mut best = None;
        let mut distance = aperture;
        for (i, curve) in curves.iter() {
            let key = curves.key(i).expect("a sheet curve has a key");
            if self.picks.iter().any(|p| &p.curve == key) {
                continue;
            }
            if let Some((_, q)) = curve.nearest(at) {
                let d = q.distance(at);
                if d < distance {
                    best = Some((key, q));
                    distance = d;
                }
            }
        }
        best.map(|(key, q)| (key.clone(), q))
    }
}

fn mark(at: Point2, scale: f64) -> Part {
    let r = 4.0 * scale;
    let segs = vec![
        [Point2::new(at.x - r, at.y), Point2::new(at.x + r, at.y)],
        [Point2::new(at.x, at.y - r), Point2::new(at.x, at.y + r)],
    ];
    Part { geom: Geom::Lines { segs, width: scale }, colour: GUIDE }
}
