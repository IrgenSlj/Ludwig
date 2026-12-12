//! Instruments a tool or the pad holds for one stroke and then puts down: the compass and the quick rule. Both
//! are drawn in glass mm like the rule, from where their points are on the sheet.
//!
//! The compass is a bow compass while its legs reach (75 mm each, opened to 140 mm), then a beam compass with
//! trammels. Its hinge stands to the screen's upper side of the line between its points, so it never hides the arc
//! below it. A degree ring at the needle shades the sweep, and a reading gives the radius and the angle.

use super::form::{BRASS, Label, STEEL, Scale, ring};
use super::look::{self, ACRYLIC, Coat, Look, Shown};
use super::ticks;
use super::{Place, Scope};
use crate::V2;
use crate::angle;
use crate::paint::{Geom, Part, Rgba, SELECT};
use crate::scale;

/// Glass mm: a leg's length, the widest a bow compass opens, the degree ring's radius.
const LEG: f64 = 75.0;
const BOW: f64 = 140.0;
const RING: f64 = 18.0;
const LEAD: Rgba = Rgba(0x3a3f_45ff);
const SWEPT: Rgba = Rgba(0x3266_c42e);

/// The part of a turn the compass has swept: from direction `start` through `turn` radians (counter-clockwise
/// positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub start: V2,
    pub turn: f64,
}

fn rings(rs: Vec<Vec<V2>>, colour: Rgba) -> Part {
    Part { geom: Geom::Rings(rs), colour }
}

/// A tapered bar from `a` (width `wa`) to `b` (width `wb`), all in sheet units.
fn taper(a: V2, b: V2, wa: f64, wb: f64) -> Vec<V2> {
    let Some(u) = angle::unit(b.minus(a)) else { return Vec::new() };
    let n = u.perp();
    vec![a.plus(n.scale(wa / 2.0)), b.plus(n.scale(wb / 2.0)), b.minus(n.scale(wb / 2.0)), a.minus(n.scale(wa / 2.0))]
}

/// The compass with its needle at `needle` and its lead at `lead`, and the sweep so far.
pub fn compass(needle: V2, lead: V2, sweep: Option<Sweep>, scope: &Scope) -> Shown {
    let k = scope.glass();
    let d = lead.minus(needle);
    let r = d.len();
    let u = angle::unit(d).unwrap_or(V2::new(1.0, 0.0));
    let up = if u.perp().y >= 0.0 { u.perp() } else { u.perp().scale(-1.0) };
    let mut coats = Vec::new();

    // The degree ring at the needle, under everything, with the sweep shaded.
    let place = Place { at: needle, dir: V2::new(1.0, 0.0), k };
    let mut marks: Vec<[V2; 2]> = Vec::new();
    let ring_pts = ring(V2::default(), RING);
    marks.extend(ring_pts.iter().zip(ring_pts.iter().cycle().skip(1)).map(|(a, b)| [*a, *b]));
    for deg in (0..360).step_by(15) {
        let v = angle::degree(deg);
        let long = if deg % 90 == 0 { 4.0 } else { 2.2 };
        marks.push([v.scale(RING), v.scale(RING - long)]);
    }
    let mut under = vec![Part { geom: Geom::Ink(ring(needle, RING * k)), colour: ACRYLIC }];
    if let Some(s) = sweep.filter(|s| s.turn != 0.0) {
        under.push(Part { geom: Geom::Ink(sector(needle, s, (RING - 0.6) * k)), colour: SWEPT });
    }
    coats.push(Coat { look: Look::Acrylic, parts: under });
    let ink = look::ink(scope);
    let segs = marks.iter().map(|[a, b]| [place.sheet(*a), place.sheet(*b)]).collect();
    coats.push(Coat {
        look: Look::Engrave,
        parts: vec![Part { geom: Geom::Lines { segs, width: 0.2 * k }, colour: ink }],
    });

    let mut metal = Vec::new();
    let r_mm = r / k;
    if r_mm <= BOW {
        let rise = (LEG * LEG - (r_mm / 2.0) * (r_mm / 2.0)).max(0.0).sqrt() * k;
        let hinge = needle.lerp(lead, 0.5).plus(up.scale(rise));
        // The needle leg ends in a fine steel point; the lead leg in a graphite lead.
        let toward = |from: V2, to: V2, mm: f64| to.plus(angle::unit(from.minus(to)).unwrap_or(up).scale(mm * k));
        let needle_end = toward(hinge, needle, 7.0);
        let lead_end = toward(hinge, lead, 9.0);
        metal.push(rings(vec![taper(hinge, needle_end, 5.2 * k, 2.2 * k)], STEEL));
        metal.push(rings(vec![taper(needle_end, needle, 0.9 * k, 0.15 * k)], STEEL));
        metal.push(rings(vec![taper(hinge, lead_end, 5.2 * k, 2.6 * k)], STEEL));
        metal.push(rings(vec![taper(lead_end, lead, 1.6 * k, 0.4 * k)], LEAD));
        let top = hinge.plus(up.scale(15.0 * k));
        metal.push(rings(vec![taper(hinge, top, 2.6 * k, 2.6 * k)], STEEL));
        metal.push(rings(vec![ring(top.plus(up.scale(3.0 * k)), 4.2 * k)], BRASS));
        metal.push(rings(vec![ring(hinge, 5.0 * k), ring(hinge, 1.6 * k)], STEEL));
    } else {
        // A beam over the line between the points, a trammel on each.
        let beam = taper(needle.minus(u.scale(16.0 * k)), lead.plus(u.scale(16.0 * k)), 6.0 * k, 6.0 * k);
        metal.push(rings(vec![beam], STEEL));
        for (at, colour) in [(needle, BRASS), (lead, BRASS)] {
            metal.push(rings(
                vec![taper(at.minus(u.scale(7.0 * k)), at.plus(u.scale(7.0 * k)), 15.0 * k, 15.0 * k)],
                colour,
            ));
            metal.push(rings(vec![ring(at, 2.4 * k)], STEEL));
        }
        metal.push(rings(vec![ring(lead, 1.1 * k)], LEAD));
    }
    coats.push(Coat { look: Look::Metal, parts: metal });

    let mut text = format!("R {}", scale::length(r * scope.read_per_unit()));
    if let Some(s) = sweep {
        let deg = (s.turn.abs() * (180.0 / std::f64::consts::PI)).round() as i64;
        text = format!("{text} · {deg}°");
    }
    coats.push(Coat { look: Look::Mark, parts: look::chip(lead, &text, scope.units_per_px) });
    Shown { code: 7, at: needle, coats }
}

/// The swept sector about `c` of radius `r`: the centre, then the arc in steps of under 3°.
fn sector(c: V2, s: Sweep, r: f64) -> Vec<V2> {
    let turns = s.turn.abs() / (2.0 * std::f64::consts::PI);
    if turns >= 1.0 - 1e-9 {
        return ring(c, r);
    }
    let steps = (s.turn.abs() / (2.0 * std::f64::consts::PI) * 128.0).ceil().max(1.0) as usize;
    // One step's turn, built from the step's cosine without trigonometry: bisect a quarter turn down.
    let mut out = vec![c];
    let mut dir = s.start;
    let step = step_turn(s.turn / steps as f64);
    for _ in 0..=steps {
        out.push(c.plus(dir.scale(r)));
        dir = angle::rotate(dir, step);
    }
    out
}

/// The turn through `a` radians (|a| under 3°) from the series of cos and sin; exact enough for shading.
fn step_turn(a: f64) -> V2 {
    let a2 = a * a;
    V2::new(1.0 - a2 / 2.0 + a2 * a2 / 24.0, a * (1.0 - a2 / 6.0 + a2 * a2 / 120.0))
}

/// The quick rule: a clear strip along the ray from `from` in direction `dir` to `to`, its edge on the ray,
/// graduated, with the length and angle read at the pen.
pub fn straight(from: V2, dir: V2, to: V2, scope: &Scope) -> Shown {
    let k = scope.glass();
    let len = to.minus(from).dot(dir).max(0.0);
    let side = if dir.perp().y >= 0.0 { 1.0 } else { -1.0 };
    let place = Place { at: from, dir, k };
    let reach = (len / k + 30.0).max(120.0);
    let body = [V2::new(-10.0, 0.0), V2::new(reach, 0.0), V2::new(reach, 18.0 * side), V2::new(-10.0, 18.0 * side)];
    let body = body.iter().map(|p| place.sheet(*p)).collect();
    let mut coats = vec![Coat { look: Look::Acrylic, parts: vec![rings(vec![body], ACRYLIC)] }];
    let (mut marks, mut labels): (Vec<[V2; 2]>, Vec<Label>) = (Vec::new(), Vec::new());
    let s =
        Scale { a: V2::default(), b: V2::new(reach - 6.0, 0.0), inward: V2::new(0.0, side), up: V2::new(0.0, side) };
    let per_mm = k * scope.read_per_unit();
    if let Some(g) = ticks::graduation(scope.px_per_mm / per_mm) {
        ticks::scale(&s, per_mm, &g, &mut marks, &mut labels);
    }
    let ink = look::ink(scope);
    let mut parts = vec![Part {
        geom: Geom::Lines {
            segs: marks.iter().map(|[a, b]| [place.sheet(*a), place.sheet(*b)]).collect(),
            width: 0.2 * k,
        },
        colour: ink,
    }];
    parts.extend(labels.iter().map(|l| look::label(l, &place, ink)));
    coats.push(Coat { look: Look::Engrave, parts });
    let end = from.plus(dir.scale(len));
    let text = format!("{} · {}", scale::length(len * scope.read_per_unit()), look::degrees(dir));
    let mut mark =
        vec![Part { geom: Geom::Lines { segs: vec![[from, end]], width: 1.5 * scope.units_per_px }, colour: SELECT }];
    mark.extend(look::chip(end, &text, scope.units_per_px));
    coats.push(Coat { look: Look::Mark, parts: mark });
    Shown { code: 8, at: from, coats }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope { units_per_px: 0.25, px_per_mm: 4.0, real_per_unit: None, paper_per_unit: 1.0, dark: false }
    }

    #[test]
    fn the_bow_opens_to_its_reach_then_becomes_a_beam() {
        let s = scope();
        let near = compass(V2::default(), V2::new(100.0, 0.0), None, &s); // 100 glass mm
        let far = compass(V2::default(), V2::new(160.0, 0.0), None, &s);
        let metal = |sh: &Shown| sh.coats.iter().find(|c| c.look == Look::Metal).unwrap().parts.len();
        assert_eq!(metal(&near), 7, "two legs, point, lead, stem, knob, hinge");
        assert_eq!(metal(&far), 6, "beam, two trammels and their pins, lead");
        // The hinge stands above the line, on the screen's upper side, LEG from each point.
        let Geom::Rings(r) = &near.coats.iter().find(|c| c.look == Look::Metal).unwrap().parts[6].geom else {
            panic!()
        };
        let hinge = r[0].iter().fold(V2::default(), |a, p| a.plus(*p)).scale(1.0 / r[0].len() as f64);
        assert!(hinge.y > 0.0);
        assert!((hinge.len() - LEG).abs() < 1e-6, "{}", hinge.len());
    }

    #[test]
    fn the_reading_gives_radius_and_sweep() {
        let s = scope();
        let sh = compass(
            V2::default(),
            V2::new(25.0, 0.0),
            Some(Sweep { start: V2::new(1.0, 0.0), turn: -std::f64::consts::FRAC_PI_2 }),
            &s,
        );
        let mark = sh.coats.last().unwrap();
        let Geom::Text { text, .. } = &mark.parts[1].geom else { panic!() };
        assert_eq!(text, "R 25.0 mm · 90°");
        let sector = sector(V2::default(), Sweep { start: V2::new(1.0, 0.0), turn: -std::f64::consts::FRAC_PI_2 }, 1.0);
        assert!(sector.last().unwrap().dist(V2::new(0.0, -1.0)) < 1e-9);
    }
}
