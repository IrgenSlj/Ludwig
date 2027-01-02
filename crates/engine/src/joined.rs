//! Parts made with other parts: joined with them, cut by them, or left with what both have; then split by the lines of
//! their figure. The book names the others and the lines, and this makes the solid, in the part's own coordinates, after
//! each of the others is made.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ludwig_book::model::{By, Definition, ItemId, Part, PartId};
use ludwig_book::refs::CurveRef;
use ludwig_geometry::kernel::{
    Bounds, Combine, Combined, FaceInfo, FaceSource, KernelAdapter, KernelError, KernelErrorCode, Operand, ShapeKey,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DMat3, DVec2, DVec3};

use crate::build;
use crate::region::Refusal;
use crate::solids::{Face, Made, Shape};

/// One of the parts another is made with, as it was when that was made: the same again gives the same solid.
#[derive(Clone, PartialEq)]
pub(crate) struct With {
    pub by: By,
    pub part: PartId,
    pub name: String,
    /// Its solid's number; none when the part is gone.
    pub serial: Option<u64>,
    /// Each of its places, as seen from the part made with it.
    pub at: Vec<Result<Placement, Refusal>>,
}

/// The half of it that is kept: on which side of which line, and where that lies; `None` when it is no straight line now.
#[derive(Clone, PartialEq)]
pub(crate) struct Half {
    pub line: ItemId,
    pub left: bool,
    pub at: Option<([DVec2; 2], CurveRef)>,
}

/// The number of the part's own solid, what it is made with, the halves kept, and whether it is made with itself.
pub(crate) type From = (u64, Vec<With>, Vec<Half>, bool);

pub(crate) struct Joined {
    pub from: From,
    pub made: Made,
    pub serial: u64,
}

/// An index for both ordering joins and placing the parts they use. The book still gives the traversal order.
pub(crate) type Parts<'a> = HashMap<&'a str, &'a Part>;

pub(crate) fn index<'a>(live: &[&'a Part]) -> Parts<'a> {
    if live.iter().all(|p| p.def.with.is_empty()) {
        return Parts::new();
    }
    live.iter().map(|&p| (p.meta.id.as_str(), p)).collect()
}

/// Visit a part's tools before the part, in the order they are applied. A link back into the current
/// path marks the part using it, as can happen when two edits meet. A completed tool may be used again.
pub(crate) fn order<'a>(live: &[&'a Part], index: &Parts<'a>) -> Vec<(&'a Part, bool)> {
    let mut path = HashSet::new();
    let mut done = HashSet::new();
    let mut order = Vec::new();
    let mut stack = Vec::new();
    let needs_work = |p: &Part| !p.def.with.is_empty() || !p.def.halves.is_empty();
    for &part in live {
        if !needs_work(part) || done.contains(part.meta.id.as_str()) {
            continue;
        }
        path.insert(part.meta.id.as_str());
        stack.push((part, part.def.with.iter(), false));
        while let Some((part, tools, round)) = stack.last_mut() {
            if let Some(tool) = tools.next() {
                let id = tool.part.0.as_str();
                if path.contains(id) {
                    *round = true;
                } else if !done.contains(id)
                    && let Some(&next) = index.get(id)
                    && needs_work(next)
                {
                    path.insert(id);
                    stack.push((next, next.def.with.iter(), false));
                }
            } else {
                let id = part.meta.id.as_str();
                path.remove(id);
                done.insert(id);
                order.push((*part, *round));
                stack.pop();
            }
        }
    }
    order
}

/// The parts seen only in another one that is made with them. One made with itself is seen, to say so.
pub(crate) fn used_up<'a>(live: &[&'a Part], order: &[(&Part, bool)]) -> HashSet<&'a str> {
    let mut used: HashSet<&str> = live.iter().flat_map(|p| p.def.used()).map(|id| id.0.as_str()).collect();
    for (part, _) in order.iter().filter(|(_, round)| *round) {
        used.remove(part.meta.id.as_str());
    }
    used
}

/// Where `other` stands, seen from `from`. On the same plane it stands just where it is drawn.
pub(crate) fn seen_from(from: &Placement, other: &Placement) -> Placement {
    let back: DMat3 = from.basis().transpose();
    let basis = if from.basis() == other.basis() { DMat3::IDENTITY } else { back * other.basis() };
    let origin = back * (other.origin() - from.origin());
    Placement::from_axes(basis.x_axis, basis.y_axis, basis.z_axis, origin)
        .expect("two rigid placements give a rigid one")
}

/// How many steps it takes to make a part with its others, each of them one: no part has none.
pub(crate) fn steps(of: &Definition) -> usize {
    (of.with.len() + of.halves.len()).max(1)
}

/// A part's own solid on its way to be made with each of the others, whose solids are `tools`, and split.
pub(crate) struct Joining {
    pub from: From,
    tools: Vec<Option<Made>>,
    at: Step,
    next: usize,
}

impl Joining {
    pub fn new((shape, first): (ShapeKey, Arc<Shape>), from: From, tools: Vec<Option<Made>>) -> Self {
        let at = Step { shape, own: false, faces: first.faces.clone(), apart: Vec::new() };
        Self { from, tools, at, next: 0 }
    }

    /// Goes on by so many of its [`steps`]; what has become of it once they are over.
    pub fn go_on(&mut self, kernel: &mut dyn KernelAdapter, many: usize) -> Option<Made> {
        let (with, halves) = (&self.from.1, &self.from.2);
        let all = with.len() + halves.len();
        let mut made = Ok(());
        for n in (self.next..all).take(many) {
            made = match with.get(n) {
                Some(with) => self.at.take(kernel, with, self.tools[n].as_ref()),
                None => self.at.halve(kernel, &halves[n - with.len()]),
            };
            if made.is_err() {
                break;
            }
            self.next += 1;
        }
        if made.is_ok() && self.next < all {
            return None;
        }
        let solid = made.and_then(|()| build::measure(kernel, self.at.shape, &"of the book", true));
        Some(match solid {
            Ok(mut solid) => {
                solid.diagnostics.extend(build::nameless(&self.at.faces));
                let (faces, apart) = (std::mem::take(&mut self.at.faces), std::mem::take(&mut self.at.apart));
                Ok((self.at.shape, Arc::new(Shape::new(solid, faces, apart))))
            }
            Err(why) => {
                self.leave(kernel);
                Err(why)
            }
        })
    }

    /// It is not gone on with.
    pub fn leave(&self, kernel: &mut dyn KernelAdapter) {
        self.at.leave(kernel);
    }
}

/// A block on one side of a line, its first side along it, that holds all of `bounds` there: its outline, foot and depth.
/// Both sides of one line get the same two points on it, so their halves meet without a gap.
fn block([from, to]: [DVec2; 2], left: bool, bounds: &Bounds) -> Option<(Profile, f64, PositiveDepthMm)> {
    let (min, max) = (DVec3::from_array(bounds.min), DVec3::from_array(bounds.max));
    let along = (to - from).try_normalize()?;
    let (middle, reach) = ((min + max).truncate() / 2.0, (max - min).length() + 1.0);
    let foot = from + along * (middle - from).dot(along);
    let wide = reach + foot.distance(middle);
    let (a, b) = (foot - along * reach, foot + along * reach);
    let out = along.perp() * wide;
    let corners = if left { [a, b, b + out, a + out] } else { [b, a, a - out, b - out] };
    let side = |i: usize| Segment::line(i.to_string(), corners[i], corners[(i + 1) % 4], 1e-3).ok();
    let outline = Profile::new((0..4).map(side).collect::<Option<_>>()?, 1e-3).ok()?;
    Some((outline, min.z - reach, PositiveDepthMm::from_mm(max.z - min.z + 2.0 * reach).ok()?))
}

/// The solid so far.
struct Step {
    shape: ShapeKey,
    /// Made here, so also released here.
    own: bool,
    faces: Vec<Vec<Face>>,
    apart: Vec<(PartId, String)>,
}

impl Step {
    fn leave(&self, kernel: &mut dyn KernelAdapter) {
        if self.own {
            kernel.release(self.shape);
        }
    }

    fn take(&mut self, kernel: &mut dyn KernelAdapter, with: &With, tool: Option<&Made>) -> Result<(), Refusal> {
        let (how, said) = match with.by {
            By::Join => (Combine::Join, "joined with"),
            By::Cut => (Combine::Cut, "cut by"),
            By::Common => (Combine::Common, "what it has in common with"),
        };
        let refused = |code, why: &str| Refusal::new(code, format!("{said} {}: {why}", with.name));
        let (tool, shape) = match tool {
            None => return Err(refused("part_gone", "that part is gone")),
            Some(Err(why)) => return Err(refused(why.code, &why.detail)),
            Some(Ok(made)) => made,
        };
        if with.at.is_empty() {
            return Err(refused("no_place", "that part stands nowhere"));
        }
        if with.by == By::Common && with.at.len() > 1 {
            return Err(refused("many_places", "that part stands in several places"));
        }
        let named = |f: &Face| match f {
            Face::Of(..) => f.clone(),
            own => Face::Of(with.part.clone(), Box::new(own.clone())),
        };
        let names: Vec<Vec<Face>> = shape.faces.iter().map(|f| f.iter().map(named).collect()).collect();
        let mut touched = false;
        for at in &with.at {
            let failed = |e: KernelError| refused(e.code.as_str(), &e.detail);
            let placed = kernel.place(*tool, at.as_ref().map_err(Refusal::clone)?).map_err(failed)?;
            let made = self.combine(kernel, placed, how);
            kernel.release(placed);
            let (made, met) = made.map_err(failed)?;
            touched |= met;
            self.go_on(kernel, made, &names);
        }
        if !touched {
            self.apart.push((with.part.clone(), with.name.clone()));
        }
        Ok(())
    }

    /// Goes on as `made`, whose other faces come from a tool with these names.
    fn go_on(&mut self, kernel: &mut dyn KernelAdapter, made: Combined, tool: &[Vec<Face>]) {
        self.leave(kernel);
        (self.shape, self.own) = (made.shape, true);
        let name = |(of, face): &(Operand, usize)| match of {
            Operand::First => self.faces.get(*face).cloned().unwrap_or_default(),
            Operand::Second => tool.get(*face).cloned().unwrap_or_default(),
        };
        self.faces = made.from.iter().map(name).collect();
    }

    /// Leaves what is on one side of a line of the figure, by a block on that side that reaches past the solid.
    fn halve(&mut self, kernel: &mut dyn KernelAdapter, half: &Half) -> Result<(), Refusal> {
        let refused = |code, why: &str| Refusal::new(code, format!("split by the line {}: {why}", half.line.0));
        let failed = |e: KernelError| refused(e.code.as_str(), &e.detail);
        let (line, key) =
            half.at.as_ref().ok_or_else(|| refused("line_gone", "it is no straight line of the figure"))?;
        let bounds = kernel.bounds(self.shape).map_err(failed)?;
        let block = block(*line, half.left, &bounds).ok_or_else(|| refused("line_unusable", "it is too short"))?;
        let (outer, base, depth) = block;
        let tool = kernel.extrude(&outer, &[], base, depth).map_err(failed)?;
        let made = kernel.faces(tool).and_then(|faces| {
            let split = Some(FaceSource::Side { profile: 0, segment: 0 });
            let name = |f: &FaceInfo| if f.source == split { vec![Face::Side(key.clone())] } else { Vec::new() };
            let made = kernel.combine(self.shape, tool, Combine::Common)?;
            Ok((made, faces.iter().map(name).collect::<Vec<_>>()))
        });
        kernel.release(tool);
        let (made, names) = made.map_err(|e| match e.code {
            KernelErrorCode::InvalidInput => refused("half_empty", "nothing of the part is on that side"),
            _ => failed(e),
        })?;
        self.go_on(kernel, made, &names);
        Ok(())
    }

    /// The solid with a placed one, and whether they touch.
    fn combine(
        &self,
        kernel: &mut dyn KernelAdapter,
        placed: ShapeKey,
        how: Combine,
    ) -> Result<(Combined, bool), KernelError> {
        let before = kernel.validate(self.shape)?.solids + kernel.validate(placed)?.solids;
        let made = kernel.combine(self.shape, placed, how)?;
        let met = match how {
            Combine::Join => kernel.validate(made.shape).map(|v| v.solids < before),
            // A cut leaves a face of what cuts it, wherever it takes something out.
            Combine::Cut => Ok(made.from.is_empty() || made.from.iter().any(|(of, _)| *of == Operand::Second)),
            Combine::Common => Ok(true),
        };
        met.inspect_err(|_| kernel.release(made.shape)).map(|met| (made, met))
    }
}
