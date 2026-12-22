//! Two bodies made one: both together, one without the other, or what they share. Flat faces may be cut; a round one is
//! kept or left whole, and a contact with it is refused by name.
//!
//! What touches what is decided once, with tolerances ([`contact`]). The rest counts: edges and faces are split there
//! ([`split`]), each piece stays or goes by where it lies to the other body, and the pieces of a face are joined again. The
//! body's own checks judge the result, so a wrong decision ends in a refusal and not in a wrong solid.

mod contact;
mod split;

use crate::body::Body;
use crate::check::inside;
use crate::draft::{Cylinder, Draft, DraftArc, DraftFace, Step, Surface, Vertex};
use crate::fault::{Fault, Part};
use crate::near::point_segment;
use crate::parts::Parts;
use crate::surface::{Flat, rolled};
use contact::{Contacts, contacts};
use ludwig_math::area::loop_crossings;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::{Dir2, Point2, Point3};
use split::{Half, Loops, Split, split};
use std::fmt;

/// One of the two bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operand {
    First,
    Second,
}

const OPERANDS: [Operand; 2] = [Operand::First, Operand::Second];

/// What to make of two bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// Everything in either.
    Union,
    /// The first without the second.
    Cut,
    /// What is in both.
    Common,
}

/// The body made, and the face each of its faces is a part of. One face may give several.
#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    pub body: Body,
    pub sources: Vec<(Operand, usize)>,
}

/// Why two bodies do not join. Parts are in each body's own numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Two parts are so near that whether they touch depends on where one looks: a corner by two parts that do not join.
    Unclear { parts: [(Operand, Part); 2] },
    /// The bodies meet in a curve, or on a round face.
    Round { parts: [(Operand, Part); 2] },
    /// The lines the other body cuts in this face do not close.
    Open { operand: Operand, face: usize },
    /// Whether this face is inside the other body is more than the check can tell.
    Lost { operand: Operand, face: usize },
    /// No solid is left.
    Nothing,
    /// What is left is no solid: it touches itself here, or has parts nearer than their tolerances.
    Unsound { fault: Fault, at: Point3 },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = |o: &Operand| if *o == Operand::First { "the first body" } else { "the second body" };
        match self {
            Refusal::Unclear { parts: [(a, p), (b, q)] } => {
                write!(f, "{p} of {} and {q} of {} are too near to tell whether they touch", name(a), name(b))
            }
            Refusal::Round { parts: [(a, p), (b, q)] } => {
                write!(f, "{p} of {} meets {q} of {}: round faces are not cut yet", name(a), name(b))
            }
            Refusal::Open { operand, face } => write!(f, "the cuts in face {face} of {} do not close", name(operand)),
            Refusal::Lost { operand, face } => {
                write!(f, "face {face} of {} is too near the other body to tell its side", name(operand))
            }
            Refusal::Nothing => write!(f, "nothing is left"),
            Refusal::Unsound { fault, at } => {
                write!(f, "what is left is no solid at ({:.3}, {:.3}, {:.3}) mm: {fault}", at.x, at.y, at.z)
            }
        }
    }
}

/// Where a piece of a face lies to the other body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Outside,
    Inside,
    /// In a face that looks the same way.
    Same,
    Opposite,
}

impl Join {
    fn keeps(self, s: usize, place: Place) -> bool {
        match (self, s) {
            (Join::Union, 0) => matches!(place, Place::Outside | Place::Same),
            (Join::Union, _) => place == Place::Outside,
            (Join::Cut, 0) => matches!(place, Place::Outside | Place::Opposite),
            (Join::Common, 0) => matches!(place, Place::Inside | Place::Same),
            (Join::Cut | Join::Common, _) => place == Place::Inside,
        }
    }
}

/// A face of the result: its surface, its loops, and what it is a part of.
struct Kept {
    surface: Surface,
    loops: Loops,
    source: (Operand, usize),
}

/// Joins two bodies.
pub fn join(first: &Body, second: &Body, how: Join) -> Result<Joined, Refusal> {
    let sides = [Parts::new(first), Parts::new(second)];
    let contacts = contacts(&sides)?;
    let split = split(&sides, &contacts);
    let mut kept = vec![];
    for s in 0..2 {
        for f in 0..sides[s].body.faces.len() {
            let mut stay = vec![];
            for piece in split.pieces(s, f)? {
                let lost = Refusal::Lost { operand: OPERANDS[s], face: f };
                if how.keeps(s, place(&split, s, f, &piece).ok_or(lost)?) {
                    stay.push(piece);
                }
            }
            let surface = sides[s].body.faces[f].surface;
            let turned = how == Join::Cut && s == 1;
            for loops in whole(&split, s, f, stay)? {
                let (surface, loops) = if turned {
                    (back(surface), loops.iter().map(|l| reversed(l)).collect())
                } else {
                    (surface, loops)
                };
                kept.push(Kept { surface, loops, source: (OPERANDS[s], f) });
            }
        }
    }
    if kept.is_empty() {
        return Err(Refusal::Nothing);
    }
    straighten(&split, &mut kept);
    let draft = draft(&split, &contacts, &kept);
    let at = draft.vertices.clone();
    let arcs: Vec<[usize; 2]> = draft.arcs.iter().map(|a| a.ends).collect();
    let firsts: Vec<usize> = draft.faces.iter().map(|f| f.loops[0][0].from).collect();
    let sources = kept.into_iter().map(|k| k.source).collect();
    match Body::new(draft) {
        Ok(body) => Ok(Joined { body, sources }),
        Err(faults) => {
            let fault = faults.into_iter().next().unwrap_or(Fault::Empty);
            let at = match fault.key().1 {
                Part::Vertex(v) => at[v].at,
                Part::Edge([v, w]) => at[v].at.lerp(at[w].at, 0.5),
                Part::Arc(a) => at[arcs[a][0]].at,
                Part::Face(f) => at[firsts[f]].at,
            };
            Err(Refusal::Unsound { fault, at })
        }
    }
}

fn back(surface: Surface) -> Surface {
    match surface {
        Surface::Plane(p) => Surface::Plane(p.reversed()),
        Surface::Cylinder(c) => Surface::Cylinder(Cylinder { hollow: !c.hollow, ..c }),
    }
}

fn reversed(l: &[Half]) -> Vec<Half> {
    l.iter().rev().map(|h| h.back()).collect()
}

/// Where a piece lies: in a face of the other body's, or by a point inside it. `None` when that cannot be told.
fn place(split: &Split, s: usize, f: usize, piece: &Loops) -> Option<Place> {
    let (own, other) = (&split.sides[s], &split.sides[1 - s]);
    let p = match own.body.faces[f].surface {
        Surface::Plane(plane) => {
            let flat: Vec<Flat> = piece.iter().map(|l| split.flat(&plane, l)).collect();
            plane.at_uv(inner(&flat)?)
        }
        // A round face is never cut.
        Surface::Cylinder(c) => rolled(&c, inner(&own.flat[f])?),
    };
    if let Some((_, same)) = split.level[s][f].iter().find(|(g, _)| other.covers(*g, p)) {
        return Some(if *same { Place::Same } else { Place::Opposite });
    }
    Some(if inside(other.body, p)? { Place::Inside } else { Place::Outside })
}

/// A point well inside a flat region: on a line square to its longest edge, half way along the widest stretch inside.
/// The line passes as far from every corner as it can, so it runs along no other edge.
fn inner(flat: &[Flat]) -> Option<Point2> {
    let outline = &flat[0];
    let edge = |i: usize| (outline.points[i], outline.points[(i + 1) % outline.points.len()]);
    let long = |i: usize| edge(i).0.distance(edge(i).1);
    let (a, b) = edge((0..outline.points.len()).max_by(|i, j| long(*i).total_cmp(&long(*j)))?);
    let d = Dir2::new((b - a).perp())?;
    let across = d.perp().vec();
    let level = |p: Point2| p.to_vec().dot(across);
    let (low, high) = (level(a).min(level(b)), level(a).max(level(b)));
    let mut stops: Vec<f64> = flat.iter().flat_map(|l| &l.points).map(|p| level(*p)).collect();
    stops.retain(|s| (low..=high).contains(s));
    sort_by(&mut stops, f64::total_cmp);
    let widest = |all: &mut dyn Iterator<Item = [f64; 2]>| all.max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
    let middle = |[a, b]: [f64; 2]| 0.5 * (a + b);
    let at = middle(widest(&mut stops.windows(2).map(|w| [w[0], w[1]]))?);
    let mut cross = vec![];
    for l in flat {
        loop_crossings(&l.points, &l.spans, d, at, &mut cross);
    }
    sort_by(&mut cross, f64::total_cmp);
    let along = middle(widest(&mut cross.chunks_exact(2).map(|w| [w[0], w[1]]))?);
    Some(Point2::ORIGIN + d.vec() * along + across * at)
}

/// The pieces of one face that stay, joined where a cut has one on both sides.
fn whole(split: &Split, s: usize, f: usize, stay: Vec<Loops>) -> Result<Vec<Loops>, Refusal> {
    let mut halves: Vec<Half> = stay.iter().flatten().flatten().copied().collect();
    sort_by(&mut halves, Half::cmp);
    let count = halves.len();
    let left: Vec<Half> = halves.iter().copied().filter(|h| halves.binary_search(&h.back()).is_err()).collect();
    if left.len() == count { Ok(stay) } else { split.regions(s, f, left) }
}

/// Drops the nodes that only divide a straight edge.
fn straighten(split: &Split, kept: &mut [Kept]) {
    let mut joins: Vec<Vec<Half>> = split.nodes.iter().map(|_| vec![]).collect();
    for h in kept.iter().flat_map(|k| k.loops.iter().flatten()) {
        for h in [*h, h.back()] {
            if !joins[h.from].contains(&h) {
                joins[h.from].push(h);
            }
        }
    }
    let straight = |h: &Half| split.strands[h.strand].arc.is_none();
    let single = |n: usize| matches!(joins[n][..], [a, b] if straight(&a) && straight(&b));
    for l in kept.iter_mut().flat_map(|k| &mut k.loops) {
        let mut i = 0;
        // A sliver may be straight all round; the checks refuse what is left of it.
        while i < l.len() && l.len() > 2 {
            let last = (i + l.len() - 1) % l.len();
            let (a, b) = (l[last], l[i]);
            let [p, q, r] = [a.from, b.from, b.to].map(|n| split.nodes[n]);
            if single(b.from) && point_segment(q.at, [p.at, r.at]) <= p.tol + q.tol + r.tol {
                l[last].to = b.to;
                l.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// The result as a draft: the nodes still in use, each as loose as its faces need.
fn draft(split: &Split, contacts: &Contacts, kept: &[Kept]) -> Draft {
    let mut loose: Vec<Option<f64>> = vec![None; split.nodes.len()];
    let mut arcs = split.sides.each_ref().map(|s| vec![None; s.body.arcs.len()]);
    let mut out = Draft::default();
    for k in kept {
        for h in k.loops.iter().flatten() {
            let node = &split.nodes[h.from];
            // A rounding more than the distance itself, which the check measures again.
            let off = k.surface.off(node.at) + 0.01 * RESOLUTION;
            loose[h.from] = Some(loose[h.from].unwrap_or(node.tol).max(off));
        }
    }
    let mut number = vec![0; split.nodes.len()];
    for (n, tol) in loose.iter().enumerate() {
        let Some(tol) = tol else { continue };
        number[n] = out.vertices.len();
        let tol = Tol::new(tol.clamp(RESOLUTION, MAX_TOL)).expect("within the limits");
        out.vertices.push(Vertex { at: split.nodes[n].at, tol });
    }
    for k in kept {
        let mut loops = vec![];
        for l in &k.loops {
            let mut steps = vec![];
            for h in l {
                let arc = split.strands[h.strand].arc.map(|(s, a)| {
                    *arcs[s][a].get_or_insert_with(|| {
                        let arc = &split.sides[s].body.arcs[a];
                        let frame = &arc.curve.circle.frame;
                        let ends = arc.ends.map(|v| number[contacts.of[s][v]]);
                        out.arcs.push(DraftArc { center: frame.origin, axis: frame.z(), ends });
                        out.arcs.len() - 1
                    })
                });
                steps.push(Step { from: number[h.from], arc });
            }
            loops.push(steps);
        }
        out.faces.push(DraftFace { surface: k.surface, loops });
    }
    out
}
