//! The parts of a drawing book as solids. The book is the one document and its session the one writer; this only
//! follows it: [`Solids::follow`] takes the book as it now is, builds the parts whose paths or depth changed, and
//! keeps the rest. So an edit, its undo, a merge and a reopened file need nothing of their own here.
//!
//! Each part stands alone: one that cannot be built says why, and the others keep their shapes. A face is named by
//! the curve of the figure that swept it, the name a dimension or a pick uses, so a face and a line of the drawing
//! are one thing to point at.

use std::collections::HashMap;
use std::sync::Arc;

use ludwig_book::Point2;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, Book, Definition, Item, ItemId, PartId, Path, Place};
use ludwig_book::refs::CurveRef;
use ludwig_geometry::kernel::{DisplayMesh, FaceSource, KernelAdapter, SectionPlane, ShapeKey};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve2, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use ludwig_math::tol::Tol;
use ludwig_plane::path::Span;
use ludwig_plane::place::Motion;

use crate::build;
use crate::region::{PartGeometry, Policy, Refusal, check_region};
use crate::section::{self, Section};

/// What a face of a part is: the figure's region at either end, or the side one of its curves swept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    /// On the figure's plane.
    Start,
    /// At the full depth.
    End,
    Side(CurveRef),
}

/// Exact measures of a part, in model mm, before it is placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measures {
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// The kernel confirmed the solid's geometry, not only its topology.
    pub verified: bool,
}

/// A part's solid, in the figure's own coordinates.
pub struct Shape {
    pub measures: Measures,
    pub mesh: Arc<DisplayMesh>,
    /// What each face may be, in the mesh's order. One is its name; none or several mean it has no single name.
    pub faces: Vec<Vec<Face>>,
    pub diagnostics: Vec<String>,
}

impl Shape {
    /// Whether two faces are parts of one: a circle is one curve of the figure and its side is made in halves.
    pub fn one_curve(&self, a: usize, b: usize) -> bool {
        let of = |f: usize| self.faces.get(f).filter(|names| names.len() == 1);
        of(a).is_some() && of(a) == of(b)
    }

    /// The faces that carry this name alone. A name is good for a write when there is exactly one.
    pub fn named<'a>(&'a self, face: &'a Face) -> impl Iterator<Item = usize> + 'a {
        self.faces.iter().enumerate().filter(move |(_, f)| f.as_slice() == std::slice::from_ref(face)).map(|(i, _)| i)
    }
}

/// A part's solid and where it stands.
pub struct Placed {
    pub shape: Arc<Shape>,
    pub places: Vec<Placement>,
}

/// All that a part's shape is made from, as the book has it: the same again gives the same shape or refusal.
#[derive(Clone, PartialEq)]
struct Inputs {
    depth: f64,
    /// Whether the figure is there.
    figure: bool,
    /// The outline, then the holes.
    paths: Vec<(ItemId, Input)>,
}

#[derive(Clone, PartialEq)]
enum Input {
    Gone,
    NotAPath,
    Path(Path, Place),
}

struct Built {
    from: Inputs,
    made: Result<(ShapeKey, Arc<Shape>), Refusal>,
}

/// The solids of one book, kept up with it.
pub struct Solids {
    kernel: Box<dyn KernelAdapter>,
    policy: Policy,
    built: HashMap<PartId, Built>,
    /// Every live part, in the book's order.
    parts: Vec<(PartId, Result<Placed, Refusal>)>,
}

impl Solids {
    pub fn new(kernel: Box<dyn KernelAdapter>) -> Self {
        Self { kernel, policy: Policy::default(), built: HashMap::new(), parts: Vec::new() }
    }

    /// Every live part as of the last [`Solids::follow`], in the book's order: its solid, or why it has none.
    pub fn parts(&self) -> &[(PartId, Result<Placed, Refusal>)] {
        &self.parts
    }

    /// How the kernel reads a solid's measures: from its exact boundary, or from triangles.
    pub fn method(&self) -> &'static str {
        self.kernel.measurement_method().as_str()
    }

    pub fn part(&self, id: &PartId) -> Option<&Result<Placed, Refusal>> {
        self.parts.iter().find(|(p, _)| p == id).map(|(_, r)| r)
    }

    /// Brings the solids up to the book. Gives the parts whose shape it made anew or found it can no longer make, in
    /// the book's order; a part that was only renamed or stood elsewhere is not among them.
    pub fn follow(&mut self, book: &Book) -> Vec<PartId> {
        let (mut parts, mut kept, mut anew) = (Vec::new(), HashMap::new(), Vec::new());
        let mut figures = HashMap::new();
        for part in book.parts.iter().filter(|p| !p.meta.deleted) {
            let (id, def) = (part.id(), &part.def);
            let figure = figures.entry(&def.of.0).or_insert_with(|| live_items(book, def));
            let from = inputs(figure.as_ref(), def);
            let built = match self.built.remove(&id) {
                Some(built) if built.from == from => built,
                old => {
                    self.release(old);
                    anew.push(id.clone());
                    Built { made: make(self.kernel.as_mut(), &from, self.policy), from }
                }
            };
            let placed = built.made.as_ref().map_err(Refusal::clone).and_then(|(_, shape)| {
                let places = def.places.iter().map(stand).collect::<Result<_, _>>()?;
                Ok(Placed { shape: Arc::clone(shape), places })
            });
            let named = |e: Refusal| Refusal::new(e.code, format!("{}: {}", def.name, e.detail));
            parts.push((id.clone(), placed.map_err(named)));
            kept.insert(id, built);
        }
        let gone: Vec<Built> = self.built.drain().map(|(_, b)| b).collect();
        for old in gone {
            self.release(Some(old));
        }
        (self.built, self.parts) = (kept, parts);
        anew
    }

    /// The exact cut of every part that has a solid, where it stands, by a plane of the world.
    pub fn section(&mut self, plane: &SectionPlane) -> Result<Section, Refusal> {
        let shape = |id| self.built.get(id).and_then(|b| b.made.as_ref().ok()).map(|(shape, _)| *shape);
        let parts = self.parts.iter().filter_map(|(id, placed)| Some((id, shape(id)?, placed.as_ref().ok()?)));
        section::cut(self.kernel.as_mut(), parts, plane, self.policy.coincidence_tol_mm)
    }

    fn release(&mut self, old: Option<Built>) {
        if let Some(Built { made: Ok((shape, _)), .. }) = old {
            self.kernel.release(shape);
        }
    }
}

type Items<'a> = HashMap<&'a str, &'a Item>;

/// The live items of a part's figure by id; `None` when it is gone.
fn live_items<'a>(book: &'a Book, def: &Definition) -> Option<Items<'a>> {
    let figure = book.sheet(&def.of).filter(|s| !s.head.meta.deleted)?;
    Some(figure.live().map(|i| (i.meta.id.as_str(), i)).collect())
}

fn inputs(figure: Option<&Items>, def: &Definition) -> Inputs {
    let read = |id: &ItemId| match figure.and_then(|items| items.get(id.0.as_str())) {
        None => Input::Gone,
        Some(Item { body: Body::Path(path), place, .. }) => Input::Path(path.clone(), *place),
        Some(_) => Input::NotAPath,
    };
    let paths = def.paths().map(|id| (id.clone(), read(id))).collect();
    Inputs { depth: def.depth, figure: figure.is_some(), paths }
}

fn make(kernel: &mut dyn KernelAdapter, from: &Inputs, policy: Policy) -> Result<(ShapeKey, Arc<Shape>), Refusal> {
    let refused = |code, detail: String| Refusal::new(code, detail);
    if !from.figure {
        return Err(refused("figure_gone", "its figure is gone".into()));
    }
    // The curve of the figure behind each segment of the outline, then of each hole.
    let (mut profiles, mut curves) = (Vec::new(), Vec::new());
    for (id, input) in &from.paths {
        let (profile, keys) = read(id, input, policy)?;
        profiles.push(profile);
        curves.push(keys);
    }
    let openings = profiles.split_off(1);
    let outer = profiles.remove(0);
    let depth = PositiveDepthMm::from_mm(from.depth).map_err(|e| refused(e.code(), e.to_string()))?;
    check_region(&outer, &openings, |i| format!("hole {}", from.paths[i + 1].0.0), policy)?;
    let geometry = PartGeometry { outer, depth, openings };
    let solid = build::solid(kernel, &geometry, &"of the book", policy.coincidence_tol_mm)?;
    let face = |s: &FaceSource| match *s {
        FaceSource::Start => Some(Face::Start),
        FaceSource::End => Some(Face::End),
        FaceSource::Side { profile, segment } => curves.get(profile)?.get(segment).cloned().map(Face::Side),
    };
    let shape = Shape {
        measures: Measures {
            volume_mm3: solid.mass.volume_mm3,
            area_mm2: solid.mass.surface_area_mm2,
            min: solid.bounds.min,
            max: solid.bounds.max,
            verified: solid.validity.valid,
        },
        mesh: solid.mesh,
        faces: solid.faces.iter().map(|f| f.iter().filter_map(face).collect()).collect(),
        diagnostics: solid.diagnostics,
    };
    Ok((solid.shape, Arc::new(shape)))
}

/// A path of the figure where it lies, as a checked outline, with the name of the curve behind each segment.
fn read(id: &ItemId, input: &Input, policy: Policy) -> Result<(Profile, Vec<CurveRef>), Refusal> {
    let bad = |code, why: &str| Refusal::new(code, format!("path {} {why}", id.0));
    let (drafted, place) = match input {
        Input::Gone => return Err(bad("path_gone", "is gone")),
        Input::NotAPath => return Err(bad("not_a_path", "is not a drafted path")),
        Input::Path(path, _) if !path.path.closed() => return Err(bad("path_open", "is open")),
        Input::Path(path, place) => (path, place),
    };
    let laid = Motion::similar(place.a, place.b, place.t).ok().and_then(|motion| match place.is_identity() {
        true => Some(drafted.path.clone()),
        false => motion.path(&drafted.path, Tol::RESOLUTION).ok(),
    });
    let path = laid.ok_or_else(|| bad("path_unusable", "cannot be laid where it is placed"))?;
    // A full circle is drawn as arcs and is one span.
    let round = path.circle().is_some();
    let v = |p: Point2| DVec2::new(p.x, p.y);
    let (mut from, mut segments, mut keys) = (path.start(), Vec::new(), Vec::new());
    for (i, span) in path.spans().enumerate() {
        let to = span.to();
        let curve = match span {
            Span::Line { .. } => Curve2::Line { from: v(from), to: v(to) },
            Span::Arc { center, ccw, .. } => {
                Curve2::Arc { from: v(from), to: v(to), center: v(center), radius: from.distance(center), ccw }
            }
        };
        segments.push(Segment { id: SegmentId::new(i.to_string()), curve });
        keys.push(CurveRef { item: id.clone(), span: drafted.names.name(if round { 0 } else { i }) });
        from = to;
    }
    let profile = Profile::new(segments, policy.coincidence_tol_mm)
        .map_err(|e| Refusal::new(e.code(), format!("path {}: {e}", id.0)))?;
    Ok((profile, keys))
}

/// Where an occurrence stands: the figure's x, y and the way it is seen from, on the plane of the world it lies on.
fn stand(frame: &Frame) -> Result<Placement, Refusal> {
    let Frame::Plane { origin, u, v } = *frame else {
        return Err(Refusal::new("not_a_plane", "it stands on a view that is not a plane"));
    };
    let [origin, x, y] = [[origin.x, origin.y, origin.z], [u.x, u.y, u.z], [v.x, v.y, v.z]].map(DVec3::from_array);
    Placement::from_axes(x, y, x.cross(y), origin).map_err(|e| Refusal::new(e.code(), e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_plane::curve::Circle;

    #[test]
    fn a_full_circle_is_one_curve_however_many_arcs_it_is_drawn_in() {
        let circle = Circle::new(Point2::new(5.0, 5.0), 3.0, Tol::RESOLUTION).unwrap();
        let path = Path::new(ludwig_plane::path::Path::from_circle(circle, Tol::RESOLUTION).unwrap(), 1.0);
        let id = ItemId("hole".into());
        let (profile, keys) = read(&id, &Input::Path(path, Place::IDENTITY), Policy::default()).unwrap();
        assert!(profile.segments().len() > 1 && profile.segments().len() == keys.len());
        assert!(keys.iter().all(|k| *k == CurveRef { item: id.clone(), span: 0 }));
        assert!((profile.area() - 9.0 * std::f64::consts::PI).abs() < 1e-12);
    }
}
