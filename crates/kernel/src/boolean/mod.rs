//! Two bodies made one: both together, one without the other, or what they share. Flat and round faces are cut in
//! straight lines and arcs; two that slant to each other, one of them round, are refused by name.
//!
//! What touches what is decided once, with tolerances ([`contact`]). The rest counts: edges and faces are split there
//! ([`split`]), each piece stays or goes by where it lies to the other body, and the pieces of a face are joined again. The
//! body's own checks judge the result, so a wrong decision ends in a refusal and not in a wrong solid.

mod contact;
mod meet;
mod split;

use crate::body::{Body, Course};
use crate::crossing::Crossing;
use crate::draft::{Cylinder, Draft, DraftArc, DraftFace, Rising, Step, Surface, Turned, Vertex};
use crate::fault::{Fault, Part};
use crate::near::point_segment;
use crate::oval::Turn;
use crate::parts::{On, Parts};
use crate::surface::{Chart, Flat, wide_open, widest};
use contact::{Node, contacts};
use ludwig_math::area::{Span, loop_crossings};
use ludwig_math::free::Way;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2};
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
    /// A round face and another that slant to each other meet in a curve wilder than an ellipse, or in too long a one.
    Slanting { parts: [(Operand, Part); 2] },
    /// This face rises as it turns, and nothing is joined to such a body yet.
    Rising { operand: Operand, face: usize },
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
            Refusal::Slanting { parts: [(a, p), (b, q)] } => {
                write!(
                    f,
                    "{p} of {} and {q} of {} slant: a flat face cuts a cylinder or a ball, and a cone, at any slant, but not almost along the axis, through a cone's tip or through the pole of a ball that is cut already; round ones cut each other so only as two balls, two cylinders, or a cylinder and a cone, and not where they touch",
                    name(a),
                    name(b)
                )
            }
            Refusal::Rising { operand, face } => {
                write!(f, "face {face} of {} rises as it turns, and cannot be joined or cut yet", name(operand))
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

/// How much farther apart two parts may be and still touch, mm, where the pieces between them are else too narrow for a body.
const HAIR: f64 = 10.0 * RESOLUTION;
/// Two curves that no closed form holds go on the same way where their ways differ by less than this, radians.
const SMOOTH: f64 = 1e-3;

/// Joins two bodies.
///
/// Parts farther apart than their tolerances do not touch. Where they are so by a hair, what lies between is too narrow to have
/// a side or to stand in a body: then they are looked at once more, and touch. The body made is as loose there as that hair.
/// Two flat faces that cross at a hair's angle have a strip where each lies within the other: there they count as one.
pub fn join(first: &Body, second: &Body, how: Join) -> Result<Joined, Refusal> {
    for (operand, body) in OPERANDS.into_iter().zip([first, second]) {
        if let Some(face) = body.rising() {
            return Err(Refusal::Rising { operand, face });
        }
    }
    // Two whole balls may pass through each other's poles: the second is held against the first as that lies then.
    let one = first.turned_clear(second);
    let first = one.as_ref().unwrap_or(first);
    let two = second.turned_clear(first);
    let sides = [Parts::new(first), Parts::new(two.as_ref().unwrap_or(second))];
    joined_at(&sides, how, 0.0, false).or_else(|refusal| match refusal {
        Refusal::Lost { .. } => joined_at(&sides, how, HAIR, false).or_else(|again| match again {
            Refusal::Lost { .. } => joined_at(&sides, how, 0.0, true).map_err(|_| again),
            _ => Err(again),
        }),
        Refusal::Open { .. } | Refusal::Unsound { fault: Fault::Meet { .. }, .. } => {
            joined_at(&sides, how, HAIR, false).map_err(|_| refusal)
        }
        _ => Err(refusal),
    })
}

/// `strips`: a piece too near a flat face to have a side lies in it.
fn joined_at(sides: &[Parts; 2], how: Join, hair: f64, strips: bool) -> Result<Joined, Refusal> {
    let contacts = contacts(sides, hair)?;
    let mut split = split(sides, &contacts)?;
    let mut kept = vec![];
    for s in 0..2 {
        for f in 0..sides[s].body.faces.len() {
            let mut stay = vec![];
            for piece in split.pieces(s, f)? {
                let lost = Refusal::Lost { operand: OPERANDS[s], face: f };
                if how.keeps(s, place(&split, s, f, &piece, strips).ok_or(lost)?) {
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
    straighten(&mut split, &mut kept);
    let draft = draft(&split, &kept);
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
        Surface::Turned(t) => Surface::Turned(Turned { meridian: t.meridian.back(), ..t }),
        Surface::Rising(r) => Surface::Rising(Rising { of: Turned { meridian: r.of.meridian.back(), ..r.of }, ..r }),
    }
}

fn reversed(l: &[Half]) -> Vec<Half> {
    l.iter().rev().map(|h| h.back()).collect()
}

/// Where a piece lies: in a face of the other body's, or by a point inside it. `None` when that cannot be told.
fn place(split: &Split, s: usize, f: usize, piece: &Loops, strips: bool) -> Option<Place> {
    let (own, other) = (&split.sides[s], &split.sides[1 - s]);
    let chart = own.chart(f);
    let flat: Vec<Flat> = piece.iter().map(|l| split.flat(&chart, l)).collect();
    let at = |share: f64| {
        let p = chart.solid(inner(&flat, share)?);
        if let Some((_, same)) = split.level[s][f].iter().find(|(g, _)| other.covers(*g, p)) {
            return Some(if *same { Place::Same } else { Place::Opposite });
        }
        match other.body.contains(p) {
            Some(inside) => Some(if inside { Place::Inside } else { Place::Outside }),
            None => beside(own, f, other, p).or_else(|| strips.then(|| strip(own, f, other, p)).flatten()),
        }
    };
    // A round face may touch this one at the very point asked for, so there are two more.
    [0.5, 0.37, 0.71].into_iter().find_map(at)
}

/// Where a point of a round face lies that is too near an equal one of the other body, beside a place where the two touch: the
/// planes they cross in tell it still.
fn beside(own: &Parts, f: usize, other: &Parts, p: Point3) -> Option<Place> {
    let one = &own.body.faces[f].surface;
    (0..other.body.faces.len()).find_map(|g| {
        let two = &other.body.faces[g].surface;
        let limit = own.tol(On::Face(f)) + other.tol(On::Face(g));
        let crossing = Crossing::of(one, two, limit)?;
        let Surface::Cylinder(d) = two else { return None };
        let near = two.off(p) <= limit && other.covers(g, p);
        near.then(|| if crossing.within(p) == d.hollow { Place::Outside } else { Place::Inside })
    })
}

/// Where a point of a flat face lies that is too near the other body to have a side: in the flat face there, when one covers it.
fn strip(own: &Parts, f: usize, other: &Parts, p: Point3) -> Option<Place> {
    let normal = own.body.faces[f].surface.plane()?.normal();
    (0..other.body.faces.len()).find_map(|g| {
        let surface = &other.body.faces[g].surface;
        let along = normal.dot(surface.plane()?.normal());
        let limit = own.tol(On::Face(f)) + other.tol(On::Face(g));
        let level = along.abs() > 1.0 - 1e-6 && surface.off(p) <= limit && other.covers(g, p);
        level.then_some(if along > 0.0 { Place::Same } else { Place::Opposite })
    })
}

/// A point well inside a flat region: on a line square to its longest edge, that share of the way along the widest stretch
/// inside. With a half, the line passes as far as it can from every corner and from where an arc turns back, so it touches no other edge.
fn inner(flat: &[Flat], share: f64) -> Option<Point2> {
    let outline = &flat[0];
    let middle = |[a, b]: [f64; 2]| a + share * (b - a);
    if flat.iter().any(|l| !l.waves.is_empty()) {
        return wide_open(flat, share);
    }
    let edge = |i: usize| (outline.points[i], outline.points[(i + 1) % outline.points.len()]);
    let long = |i: usize| edge(i).0.distance(edge(i).1);
    let (a, b) = edge((0..outline.points.len()).max_by(|i, j| long(*i).total_cmp(&long(*j)))?);
    let d = Dir2::new((b - a).perp())?;
    let across = d.perp().vec();
    let level = |p: Point2| p.to_vec().dot(across);
    let (low, high) = (level(a).min(level(b)), level(a).max(level(b)));
    let mut stops = vec![];
    for (p, span) in flat.iter().flat_map(|l| l.points.iter().zip(&l.spans)) {
        stops.push(level(*p));
        let (center, r) = match span {
            Span::Line | Span::Free { way: Way::Cubic { .. } } => continue,
            Span::Arc { center, .. } => (center, center.distance(*p)),
            Span::Free { way: Way::Ellipse { center, long, ratio, .. } } => {
                (center, Vec2::new(long.dot(across), long.perp().dot(across) * ratio).length())
            }
        };
        stops.extend([level(*center) - r, level(*center) + r]);
    }
    stops.retain(|s| (low..=high).contains(s));
    sort_by(&mut stops, f64::total_cmp);
    let at = middle(widest(stops.windows(2).map(|w| [w[0], w[1]]))?);
    let mut cross = vec![];
    for l in flat {
        loop_crossings(&l.points, &l.spans, d, at, &mut cross);
    }
    sort_by(&mut cross, f64::total_cmp);
    let along = middle(widest(cross.chunks_exact(2).map(|w| [w[0], w[1]]))?);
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

/// Drops the nodes that only divide an edge, in every face alike.
fn straighten(split: &mut Split, kept: &mut [Kept]) {
    let mut joins: Vec<Vec<Half>> = split.nodes.iter().map(|_| vec![]).collect();
    for h in kept.iter().flat_map(|k| k.loops.iter().flatten()) {
        for h in [*h, h.back()] {
            if !joins[h.from].contains(&h) {
                joins[h.from].push(h);
            }
        }
    }
    // Two meridians that meet in a tip are one circle, but edges of two sides. A ball's edge ends where its circle turns back.
    let mut tips = vec![false; joins.len()];
    for k in kept.iter() {
        let chart = Chart::new(&k.surface, &Flat::default());
        for h in k.loops.iter().flatten() {
            let node = &split.nodes[h.from];
            tips[h.from] |= chart.tip(node.at, node.tol) || turns_back(&k.surface, split.arc(*h), node);
        }
    }
    // What a strand has become a part of.
    let mut part: Vec<Option<usize>> = vec![];
    for n in (0..joins.len()).filter(|n| !tips[*n]) {
        let [a, b] = joins[n][..] else { continue };
        let Some(one) = joined(split, a, b) else { continue };
        part.resize(split.strands.len(), None);
        (part[a.strand], part[b.strand]) = (Some(one.strand), Some(one.strand));
        for (end, old, new) in [(a.to, a.back(), one), (b.to, b.back(), one.back())] {
            joins[end].iter_mut().filter(|h| **h == old).for_each(|h| *h = new);
        }
        joins[n].clear();
    }
    part.resize(split.strands.len(), None);
    for l in kept.iter_mut().flat_map(|k| &mut k.loops) {
        l.retain(|h| !joins[h.from].is_empty());
        let first = l.first().map(|h| h.from);
        for i in 0..l.len() {
            while let Some(more) = part[l[i].strand] {
                l[i].strand = more;
            }
            l[i].to = l.get(i + 1).map(|h| h.from).or(first).expect("a loop has a first use");
        }
    }
}

/// Whether an edge of a round face starts where its curve turns back round the face's axis: a ball's circles do, and the curves that no
/// closed form holds, which run along the axis there.
fn turns_back(surface: &Surface, arc: Option<(Course, bool)>, node: &Node) -> bool {
    match (surface, arc) {
        (Surface::Turned(t), Some((Course::Round(arc), _))) => {
            let all = t.turns(arc.circle.frame.origin, arc.circle.frame.z());
            all.is_some_and(|all| all.iter().any(|p| p.distance(node.at) <= 2.0 * node.tol + HAIR))
        }
        (
            Surface::Cylinder(Cylinder { axis, .. }) | Surface::Turned(Turned { axis, .. }),
            Some((Course::Fitted(f), on)),
        ) => {
            let [way, _] = f.bends(if on { 0.0 } else { f.whole() });
            let out = node.at - axis.origin;
            let round = axis.z().vec().cross(out);
            way.dot(round).abs() <= SMOOTH * round.length()
        }
        _ => false,
    }
}

/// The one edge that two from the same node make, when they go on in line or round one circle.
fn joined(split: &mut Split, a: Half, b: Half) -> Option<Half> {
    if a.to == b.to {
        return None;
    }
    let [p, q, r] = [a.to, a.from, b.to].map(|n| split.nodes[n]);
    let near = p.tol + q.tol + r.tol;
    let turn = match (split.arc(a), split.arc(b)) {
        (None, None) if point_segment(q.at, [p.at, r.at]) <= near => None,
        // Each holds its own part alone. They are one where they go on the same way, for both lie in the same two faces.
        (Some((Course::Fitted(c), onto)), Some((Course::Fitted(d), on))) => {
            let c = if onto { c.reversed() } else { c };
            let d = if on { d } else { d.reversed() };
            let [[from, _], [to, _]] = [c.bends(c.whole()), d.bends(0.0)];
            Some(Turn::fitted(((from - to).length() <= SMOOTH).then(|| c.then(&d))??))
        }
        (Some((c, _)), Some((d, forward))) => {
            let middle = c.middle();
            let d = Turn::of(&d, forward);
            // One centre is not enough: on a ball the equator and a meridian have the same.
            let passes = |x: &Course| x.distance(q.at) <= near && x.distance(middle) <= near;
            d.between(p.at, r.at).filter(passes)?;
            Some(d)
        }
        _ => return None,
    };
    Some(split.strand(a.to, b.to, turn))
}

/// The result as a draft: the nodes still in use, each as loose as its faces need.
fn draft(split: &Split, kept: &[Kept]) -> Draft {
    let mut loose: Vec<Option<f64>> = vec![None; split.nodes.len()];
    for k in kept {
        for h in k.loops.iter().flatten() {
            let node = &split.nodes[h.from];
            // A rounding more than the distance itself, which the check measures again.
            let off = k.surface.off(node.at) + 0.01 * RESOLUTION;
            loose[h.from] = Some(loose[h.from].unwrap_or(node.tol).max(off));
            // Two faces that slant to each other meet farther off than either lies.
            if let Some((arc @ (Course::Oval(_) | Course::Fitted(_)), _)) = split.arc(*h) {
                for n in [h.from, h.to] {
                    let node = &split.nodes[n];
                    let off = arc.distance(node.at) + 0.01 * RESOLUTION;
                    loose[n] = Some(loose[n].unwrap_or(node.tol).max(off));
                }
            }
        }
    }
    let mut out = Draft::default();
    let mut number = vec![0; split.nodes.len()];
    for (n, tol) in loose.iter().enumerate() {
        let Some(tol) = tol else { continue };
        number[n] = out.vertices.len();
        let tol = Tol::new(tol.clamp(RESOLUTION, MAX_TOL)).expect("within the limits");
        out.vertices.push(Vertex { at: split.nodes[n].at, tol });
    }
    let mut arcs = vec![None; split.strands.len()];
    for k in kept {
        let mut loops = vec![];
        for l in &k.loops {
            let mut steps = vec![];
            for h in l {
                let strand = &split.strands[h.strand];
                let arc = strand.arc.as_ref().map(|arc| {
                    *arcs[h.strand].get_or_insert_with(|| {
                        out.arcs.push(DraftArc::of(arc, strand.ends.map(|n| number[n])));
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
