//! The parts of a drawing book as solids. The book is the one document and its session the one writer; this only
//! follows it: [`Solids::follow`] takes the book as it now is, builds the parts whose paths, depth or turn changed, and
//! keeps the rest. So an edit, its undo, a merge and a reopened file need nothing of their own here.
//!
//! Each part stands alone: one that cannot be built says why, and the others keep their shapes. A face is named by
//! the curve of the figure that swept it, the name a dimension or a pick uses, so a face and a line of the drawing
//! are one thing to point at.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ludwig_book::Point2;
use ludwig_book::facts::FigureItems as Items;
use ludwig_book::frame::Frame;
use ludwig_book::loft::{self, Loft};
use ludwig_book::model::{
    Along, Body, Book, Definition, Finish, How, Item, ItemId, Part, PartId, PartPlace, Path, Place, PlaceId, SheetId,
    WHOLE_TURN,
};
use ludwig_book::off::LeftOut;
use ludwig_book::pipe::Pipe;
use ludwig_book::refs::CurveRef;
use ludwig_book::roof::{NoRoof, Roof};
use ludwig_book::section::Apart;
use ludwig_book::section::{Held, Line};
use ludwig_book::spans::SpanNames;
use ludwig_book::terrain::{NoGround, Terrain};
use ludwig_geometry::kernel::{
    Cover, DisplayMesh, EdgeInfo, FaceSource, KernelAdapter, LaidLine, RoofFace, SectionPlane, SeenLine, ShapeKey,
    Shown, Standing, StepPart, Top,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use ludwig_math::effort::Effort;
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_plane::biarc::smooth;
use ludwig_plane::place::Motion;

use crate::build::{self, Solid};
use crate::courses::{courses, sides};
use crate::exchange::Row;
use crate::finish;
use crate::joined::{self, Half, Joined, Joining, With};
use crate::region::{self, PartGeometry, Policy, Refusal, check_region};
use crate::section::{self, Section};

/// How far a part reaches past a plane that goes through it, mm.
const THROUGH_MM: f64 = 10.0 * RESOLUTION;

/// What a face of a part is: the figure's region at either end, or the side one of its curves swept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    /// On the figure's plane.
    Start,
    /// At the full depth, or at the end of its turn.
    End,
    Side(CurveRef),
    /// Inside a part that is hollowed out, along that face.
    Inner(Box<Face>),
    /// Where the edge was between an end and another face.
    Rim(Box<Face>, Box<Face>),
    /// That face of the part that left it: one that this part is joined with or cut by.
    Of(PartId, Box<Face>),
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
    /// More than one where it was cut apart.
    pub pieces: u32,
    pub mesh: Arc<DisplayMesh>,
    /// The edges one sees, to the last digit: a click takes a place on them, and the mesh is rounded for the screen.
    pub edges: Vec<EdgeInfo>,
    /// For each of them the curve that it is a piece of, as [`courses`] has it.
    pub(crate) courses: Vec<Option<usize>>,
    /// For each face, the first and the number of those that are parts of one with it.
    sides: Vec<(usize, usize)>,
    /// What each face may be, in the mesh's order. One is its name; none or several mean it has no single name.
    pub faces: Vec<Vec<Face>>,
    pub diagnostics: Vec<String>,
    /// The parts it is made with that do not touch it, by name.
    pub apart: Vec<String>,
    apart_ids: Vec<PartId>,
}

impl Shape {
    pub(crate) fn new(solid: Solid, faces: Vec<Vec<Face>>, apart: Vec<(PartId, String)>) -> Self {
        let (apart_ids, apart) = apart.into_iter().unzip();
        let measures = Measures {
            volume_mm3: solid.mass.volume_mm3,
            area_mm2: solid.mass.surface_area_mm2,
            min: solid.bounds.min,
            max: solid.bounds.max,
            verified: solid.validity.valid,
        };
        let mut shape = Self {
            measures,
            pieces: solid.validity.solids,
            mesh: solid.mesh,
            edges: Vec::new(),
            courses: Vec::new(),
            sides: sides(&faces),
            faces,
            diagnostics: solid.diagnostics,
            apart,
            apart_ids,
        };
        let edges = solid.edges.into_iter().enumerate();
        let nowhere = [u32::MAX; 2];
        let between = |i: usize| shape.mesh.edge_faces.get(i).copied().unwrap_or(nowhere);
        let seen = edges.filter(|(i, _)| shape.seen(*i)).map(|(i, e)| (e, between(i)));
        let (edges, between): (Vec<_>, Vec<_>) = seen.unzip();
        shape.courses = courses(&edges, &between, &shape.sides);
        shape.edges = edges;
        shape
    }

    /// Whether the mesh's edge at `i` is one to see: where the halves of a round side join there is nothing.
    pub fn seen(&self, i: usize) -> bool {
        self.mesh.edge_faces.get(i).is_none_or(|[a, b]| !self.one_curve(*a as usize, *b as usize))
    }

    /// Whether two faces are parts of one: a circle is one curve of the figure and its side is made in halves.
    pub fn one_curve(&self, a: usize, b: usize) -> bool {
        let of = |f: usize| self.faces.get(f).filter(|names| names.len() == 1);
        of(a).is_some() && of(a) == of(b)
    }

    /// How many faces are parts of one with this.
    pub(crate) fn pieces_of(&self, face: usize) -> usize {
        self.sides.get(face).map_or(0, |side| side.1)
    }

    /// Resolve a reference on this revision only. A name must identify a single face in both
    /// directions. A face with several possible sources also counts against uniqueness.
    /// Keep the name across revisions, never the position in this shape.
    fn face_for_write(&self, face: &Face) -> Result<usize, Refusal> {
        let mut found = self.faces.iter().enumerate().filter(|(_, names)| names.contains(face));
        let (index, names) = found.next().ok_or_else(|| Refusal::new("missing_face", "the named face is missing"))?;
        if found.next().is_some() {
            return Err(Refusal::new("ambiguous_face", "the name refers to more than one face"));
        }
        if names.len() != 1 {
            return Err(Refusal::new("ambiguous_face", "the face has more than one possible source"));
        }
        Ok(index)
    }

    /// The faces carrying this name alone. For edits use [`Solids::face_plane`].
    pub fn named<'a>(&'a self, face: &'a Face) -> impl Iterator<Item = usize> + 'a {
        self.faces.iter().enumerate().filter(move |(_, f)| f.as_slice() == std::slice::from_ref(face)).map(|(i, _)| i)
    }
}

/// A place of a part by the number it keeps, and how the solid lies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub id: PlaceId,
    pub at: Placement,
    /// It is of what one sees through, as glass is.
    pub clear: bool,
    /// Its layer is hidden: it is there, and no view shows it.
    pub hidden: bool,
    /// Its layer is faded: it is seen thin, and a hand goes past it.
    pub faded: bool,
}

/// The places of solids that one drawing hides for itself.
#[derive(Default)]
pub(crate) struct Out<'a> {
    places: HashSet<(&'a str, PlaceId)>,
    /// What is hidden in the model shows in it.
    apart: bool,
}

impl<'a> Out<'a> {
    pub(crate) fn of(book: &'a Book, left: LeftOut<'a>) -> Self {
        let mut out = Self { apart: left.apart, ..Self::default() };
        if !left.layers.is_empty() {
            let on = |part: &'a Part| {
                let on = |s: &&PartPlace| part.on_layer(book, s).is_some_and(|l| l.is_in(left.layers));
                part.def.places.iter().filter(on).map(|s| (part.meta.id.as_str(), s.id))
            };
            out.places.extend(book.parts.iter().flat_map(on));
        }
        out.places.extend(left.solids.iter().filter(|m| m.mark.off.hidden).map(|m| (m.part.0.as_str(), m.place)));
        out
    }

    /// Whether the drawing shows nothing of the part where it stands so.
    pub(crate) fn hides(&self, part: &PartId, at: &Stood) -> bool {
        at.hidden && !self.apart || !self.places.is_empty() && self.places.contains(&(part.0.as_str(), at.id))
    }
}

/// A part's solid and where it stands.
pub struct Placed {
    pub shape: Arc<Shape>,
    pub places: Vec<Stood>,
}

impl Placed {
    pub fn at(&self, place: PlaceId) -> Option<&Placement> {
        self.places.iter().find(|s| s.id == place).map(|s| &s.at)
    }

    /// The places a view shows.
    pub fn seen(&self) -> impl Iterator<Item = &Stood> {
        self.places.iter().filter(|s| !s.hidden)
    }

    /// The places a hand can take: those on a faded layer are only seen.
    pub fn taken(&self) -> impl Iterator<Item = &Stood> {
        self.seen().filter(|s| !s.faded)
    }
}

/// All that a part's shape is made from, as the book has it: the same again gives the same shape or refusal.
#[derive(Clone, PartialEq)]
struct Inputs {
    how: How,
    finish: Finish,
    /// The line it is turned about, where that lies now.
    axis: Option<[Point2; 2]>,
    /// The path it is carried along, or goes up to.
    way: Option<Input>,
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

/// A solid and what it is known by to the kernel, or why there is none.
pub(crate) type Made = Result<(ShapeKey, Arc<Shape>), Refusal>;

struct Built {
    from: Inputs,
    made: Made,
    /// Another number each time it is made.
    serial: u64,
}

/// The solids of one book, kept up with it.
pub struct Solids {
    kernel: Box<dyn KernelAdapter>,
    policy: Policy,
    /// What each live part's own drawing gives.
    built: HashMap<PartId, Built>,
    /// What the parts are that are made with others.
    joined: HashMap<PartId, Joined>,
    /// The one of them that is half made ([`Solids::grow`]).
    joining: Option<(PartId, Joining)>,
    /// The last number given to a solid, and the one each part had that was shown.
    serial: u64,
    shown: HashMap<PartId, u64>,
    names: HashMap<PartId, String>,
    /// Every live part that no other is made with, in the book's order.
    parts: Vec<(PartId, Result<Placed, Refusal>)>,
    /// The lines of each elevation, and what they were made from.
    pub(crate) elevations: HashMap<SheetId, Drawn>,
    /// The last number given to one of them.
    pub(crate) looks: u32,
}

/// What an elevation is made from: its plane, and each part with the number of its solid and its places.
pub(crate) type From = (Frame, Vec<(PartId, u64, Vec<Stood>)>);
/// A line that is seen, of the solid at this index at this place.
pub(crate) type Whose = (usize, PlaceId, SeenLine);

/// An elevation as it was last made, with another number each time.
pub(crate) struct Drawn {
    pub from: From,
    pub look: u32,
    pub lines: Result<Vec<Line>, Refusal>,
}

impl Solids {
    pub fn new(kernel: Box<dyn KernelAdapter>) -> Self {
        Self {
            kernel,
            policy: Policy::default(),
            built: HashMap::new(),
            joined: HashMap::new(),
            joining: None,
            serial: 0,
            shown: HashMap::new(),
            names: HashMap::new(),
            parts: Vec::new(),
            elevations: HashMap::new(),
            looks: 0,
        }
    }

    /// Every live part as of the last [`Solids::follow`], in the book's order: its solid, or why it has none. A part that
    /// another is made with is seen in that one alone.
    pub fn parts(&self) -> &[(PartId, Result<Placed, Refusal>)] {
        &self.parts
    }

    /// Keep the order of the book, even for a tool which is itself made with other parts.
    pub(crate) fn apart(&self, book: &Book) -> Vec<Apart> {
        let mut missing = Vec::new();
        for part in book.parts.iter().filter(|p| !p.meta.deleted && !p.def.with.is_empty()) {
            let id = part.id();
            if let Some(Ok((_, shape))) = self.joined.get(&id).map(|join| &join.made) {
                for tool in &shape.apart_ids {
                    missing.push(Apart { part: id.clone(), tool: tool.clone() });
                }
            }
        }
        missing
    }

    /// How the kernel reads a solid's measures: from its exact boundary, or from triangles.
    pub fn method(&self) -> &'static str {
        self.kernel.measurement_method().as_str()
    }

    pub fn part(&self, id: &PartId) -> Option<&Result<Placed, Refusal>> {
        self.parts.iter().find(|(p, _)| p == id).map(|(_, r)| r)
    }

    /// Makes the solids of `book` ahead of [`Solids::follow`], which then has them at hand, `many` steps from the one numbered `from` on: first every
    /// part's own, each a step, then those made with others, a step for each of these. Whether there are more. So a host makes them a few at a time, and
    /// the hand may come between.
    pub fn grow(&mut self, book: &Book, from: usize, many: usize) -> bool {
        let live = live(book);
        let mut figures = HashMap::new();
        for part in live.iter().skip(from).take(many) {
            let figure = figures.entry(part.def.of.0.as_str()).or_insert_with(|| book.figure_items(&part.def.of));
            let built = self.build(part, figure.as_ref());
            self.built.insert(part.id(), built);
        }
        let (mut at, to) = (live.len(), from + many);
        if to < at {
            return true;
        }
        let index = joined::index(&live);
        for (part, round) in joined::order(&live, &index) {
            let begins = at;
            at += joined::steps(&part.def);
            if from < at && begins < to {
                let (was, figure) = (self.joined.remove(&part.id()), book.figure_items(&part.def.of));
                let joined = self.join_one((part, round), was, (&index, figure.as_ref()), to - from.max(begins));
                self.joined.extend(joined.map(|joined| (part.id(), joined)));
            }
        }
        to < at
    }

    /// A part's own solid, as it was where it is still made from the same.
    fn build(&mut self, part: &Part, figure: Option<&Items>) -> Built {
        let from = inputs(figure, &part.def);
        match self.built.remove(&part.id()) {
            Some(built) if built.from == from => built,
            old => {
                self.release(old.map(|b| b.made));
                self.serial += 1;
                Built { made: make(self.kernel.as_mut(), &from, self.policy), from, serial: self.serial }
            }
        }
    }

    /// Brings the solids up to the book. Gives the parts whose shape it made anew or found it can no longer make, in
    /// the book's order, and those seen again; a part that was only renamed or stood elsewhere is not among them.
    pub fn follow(&mut self, book: &Book) -> Vec<PartId> {
        let live = live(book);
        let (mut kept, mut figures) = (HashMap::new(), HashMap::new());
        for part in &live {
            let of = &part.def.of;
            let figure = figures.entry(of.0.as_str()).or_insert_with(|| book.figure_items(of));
            kept.insert(part.id(), self.build(part, figure.as_ref()));
        }
        let gone = std::mem::replace(&mut self.built, kept);
        for old in gone.into_values() {
            self.release(Some(old.made));
        }
        let index = joined::index(&live);
        let order = joined::order(&live, &index);
        self.join(&index, &order, &figures);
        let used = joined::used_up(&live, &order);
        let (mut parts, mut shown, mut anew) = (Vec::new(), HashMap::new(), Vec::new());
        for part in live.iter().filter(|p| !used.contains(p.meta.id.as_str())) {
            let (id, def) = (part.id(), &part.def);
            let (made, serial) = self.made(&id).expect("every live part is made or refused");
            let placed = made.as_ref().map_err(Refusal::clone).and_then(|(_, shape)| {
                let figure = figures[def.of.0.as_str()].as_ref().expect("a built part has a figure");
                let place = |s: &PartPlace| {
                    let layer = figure.layer_of(part, s);
                    let faded = layer.is_some_and(|l| l.def.faded);
                    let (at, hidden) = (stand(s)?, s.mark.off.hidden || layer.is_some_and(|l| l.def.hidden));
                    Ok(Stood { id: s.id, at, clear: part.clear(book, s), hidden, faded })
                };
                let places = def.places.iter().map(place).collect::<Result<_, _>>()?;
                Ok(Placed { shape: Arc::clone(shape), places })
            });
            let named = |e: Refusal| Refusal::new(e.code, format!("{}: {}", def.name, e.detail));
            if self.shown.get(&id) != Some(&serial) {
                anew.push(id.clone());
            }
            parts.push((id.clone(), placed.map_err(named)));
            shown.insert(id, serial);
        }
        self.names = live.iter().map(|p| (p.id(), p.def.name.clone())).collect();
        (self.shown, self.parts) = (shown, parts);
        anew
    }

    /// Makes the parts that are made with others, each after those.
    fn join(&mut self, index: &joined::Parts, order: &[(&Part, bool)], figures: &HashMap<&str, Option<Items>>) {
        let mut old = std::mem::take(&mut self.joined);
        for &(part, round) in order {
            let (id, figure) = (part.id(), figures.get(part.def.of.0.as_str()).and_then(Option::as_ref));
            let joined = self.join_one((part, round), old.remove(&id), (index, figure), usize::MAX);
            self.joined.insert(id, joined.expect("all of its steps"));
        }
        for gone in old.into_values() {
            self.release(Some(gone.made));
        }
        if let Some((_, half)) = self.joining.take() {
            half.leave(self.kernel.as_mut());
        }
    }

    /// A part with those it is made with, as it `was` where it is still made from the same; `None` where that takes more than `many` steps, and the next
    /// call goes on.
    fn join_one(
        &mut self,
        (part, round): (&Part, bool),
        was: Option<Joined>,
        (index, figure): (&joined::Parts, Option<&Items>),
        many: usize,
    ) -> Option<Joined> {
        let id = part.id();
        let first = self.built[&id].serial;
        let with: Vec<With> = part.def.with.iter().map(|w| self.with(index, &part.def, w)).collect();
        let halves: Vec<Half> = part.def.halves.iter().map(|h| half(figure, h)).collect();
        let from = (first, with, halves, round);
        let was = match was {
            Some(joined) if joined.from == from => return Some(joined),
            was => was,
        };
        self.release(was.map(|j| j.made));
        let half = self.joining.take().filter(|(of, half)| {
            let same = *of == id && half.from == from;
            if !same {
                half.leave(self.kernel.as_mut());
            }
            same
        });
        let made = if round {
            Err(Refusal::new("made_with_itself", "it is made with itself, by way of other parts"))
        } else if let Err(why) = &self.built[&id].made {
            Err(why.clone())
        } else {
            let (_, mut joining) = half.unwrap_or_else(|| {
                let of = |id: &PartId| self.made(id).map(|(made, _)| made.clone());
                let tools = from.1.iter().map(|w| of(&w.part)).collect();
                let first = self.built[&id].made.clone().expect("looked at just now");
                (id.clone(), Joining::new(first, from.clone(), tools))
            });
            let Some(made) = joining.go_on(self.kernel.as_mut(), many) else {
                self.joining = Some((id, joining));
                return None;
            };
            made
        };
        self.serial += 1;
        Some(Joined { from, made, serial: self.serial })
    }

    /// One part another is made with, as it is now, and where it stands as seen from that one's first place.
    fn with(&self, index: &joined::Parts, of: &Definition, with: &ludwig_book::model::With) -> With {
        let part = index.get(with.part.0.as_str()).copied();
        let places = part.map_or(&[][..], |p| &p.def.places).iter();
        let from = of.places.first();
        With {
            by: with.by,
            part: with.part.clone(),
            name: part.map_or_else(|| with.part.0.clone(), |p| p.def.name.clone()),
            serial: self.made(&with.part).map(|(_, serial)| serial),
            at: places.map(|place| Ok(joined::seen_from(&stand(from.unwrap_or(place))?, &stand(place)?))).collect(),
        }
    }

    /// A part's solid with all it is made with, and its number.
    fn made(&self, id: &PartId) -> Option<(&Made, u64)> {
        let joined = self.joined.get(id).map(|j| (&j.made, j.serial));
        joined.or_else(|| self.built.get(id).map(|b| (&b.made, b.serial)))
    }

    /// The parts that have a solid, each with its places and the number of what it is now.
    pub(crate) fn standing(&self) -> Vec<(PartId, u64, Vec<Stood>)> {
        let of = |(id, placed): &(PartId, Result<Placed, Refusal>)| {
            Some((id.clone(), *self.shown.get(id)?, placed.as_ref().ok()?.places.clone()))
        };
        self.parts.iter().filter_map(of).collect()
    }

    /// The shapes of the parts where they stand and are not hidden, each with which of `parts` and which of its places it is.
    fn shown(&self, parts: &[(PartId, u64, Vec<Stood>)]) -> Vec<(Shown, (usize, PlaceId))> {
        let mut all = Vec::new();
        for (i, (id, _, places)) in parts.iter().enumerate() {
            let Some((Ok((shape, _)), _)) = self.made(id) else { continue };
            let seen = places.iter().filter(|s| !s.hidden);
            all.extend(seen.map(|s| (Shown { shape: *shape, at: s.at, clear: s.clear }, (i, s.id))));
        }
        all
    }

    /// What of each of these lines lies behind the parts where they stand, as `view` shows them (`KernelAdapter::behind`); nothing
    /// where the kernel cannot say.
    pub(crate) fn covered(
        &mut self,
        parts: &[(PartId, u64, Vec<Stood>)],
        view: &Placement,
        lines: &[LaidLine],
    ) -> Vec<Vec<[f64; 2]>> {
        let all: Vec<Shown> = self.shown(parts).into_iter().map(|(shown, _)| shown).collect();
        self.kernel.behind(&all, view, lines).unwrap_or_else(|_| vec![Vec::new(); lines.len()])
    }

    /// The lines of the parts where they stand, as `view` shows them (`KernelAdapter::seen`); each says which of `parts` and
    /// which of its places it is of.
    pub(crate) fn seen(
        &mut self,
        parts: &[(PartId, u64, Vec<Stood>)],
        view: &Placement,
        effort: &mut Effort,
    ) -> Result<Option<Vec<Whose>>, Refusal> {
        let (all, whose): (Vec<Shown>, Vec<(usize, PlaceId)>) = self.shown(parts).into_iter().unzip();
        let lines = self.kernel.seen_on(&all, view, effort).map_err(|e| (e.of.map(|of| whose[of].0), e.why));
        match lines {
            Ok(None) => Ok(None),
            Ok(Some(lines)) => Ok(Some(lines.into_iter().map(|l| (whose[l.of].0, whose[l.of].1, l)).collect())),
            Err((of, why)) => Err((of.map(|i| parts[i].0.clone()), why)),
        }
        .map_err(|(of, why)| Refusal::new(why.code.as_str(), [self.called(of), why.detail].concat()))
    }

    /// The outward plane of a named face in world coordinates, read from the checked solid.
    /// The name and the place must still resolve on this revision.
    pub fn face_plane(
        &mut self,
        id: &PartId,
        place: PlaceId,
        face: &Face,
    ) -> Result<ludwig_math::curve::Plane, Refusal> {
        use ludwig_geometry::kernel::Surface;
        use ludwig_math::vec::{Dir3, Point3, Vec3};

        let missing = || Refusal::new("no_part", "there is no such solid");
        let placed = self.part(id).ok_or_else(missing)?.as_ref().map_err(Clone::clone)?;
        let at = *placed.at(place).ok_or_else(|| Refusal::new("no_place", "the part no longer stands there"))?;
        if !placed.shape.measures.verified {
            return Err(Refusal::new("unverified", "the solid geometry is unverified"));
        }
        let index = placed.shape.face_for_write(face)?;
        let key = self.made(id).ok_or_else(missing)?.0.as_ref().map_err(Clone::clone)?.0;
        let faces = self.kernel.faces(key).map_err(build::kernel_error)?;
        let info = faces.get(index).ok_or_else(|| Refusal::new("missing_face", "the solid has no such face"))?;
        let Surface::Plane { origin, normal } = info.surface else {
            return Err(Refusal::new("not_plane", "the named face is not flat"));
        };
        let p = at.transform_point(DVec3::from_array(origin));
        let n = at.basis() * DVec3::from_array(normal);
        let invalid = || Refusal::new("invalid_plane", "the face has no usable plane");
        let normal = Dir3::new(Vec3::new(n.x, n.y, n.z)).ok_or_else(invalid)?;
        if !p.is_finite() {
            return Err(invalid());
        }
        Ok(ludwig_math::curve::Plane::new(Point3::new(p.x, p.y, p.z), normal))
    }

    /// How two parts stand to each other, each at one place.
    pub(crate) fn stand(&mut self, two: [(&PartId, &Placement); 2]) -> Result<Standing, Refusal> {
        let shape = |id: &PartId| self.made(id).and_then(|(made, _)| made.as_ref().ok()).map(|(shape, _)| *shape);
        let [Some(first), Some(second)] = two.map(|(id, _)| shape(id)) else {
            return Err(Refusal::new("no_part", "there is no such solid"));
        };
        let found = self.kernel.stand([(first, *two[0].1), (second, *two[1].1)]);
        found.map_err(|why| Refusal::new(why.code.as_str(), why.detail))
    }

    /// The parts as one STEP file (`KernelAdapter::step`).
    pub(crate) fn written(&mut self, title: &str, when: &str, rows: &[Row]) -> Result<String, Refusal> {
        let mut parts = Vec::new();
        for (id, name, faces, places) in rows {
            let Some((Ok((shape, _)), _)) = self.made(id) else { continue };
            parts.push(StepPart { name, shape: *shape, faces, places });
        }
        self.kernel.step(title, when, &parts).map_err(|why| Refusal::new(why.code.as_str(), why.detail))
    }

    /// A part's name before what is said of it.
    fn called(&self, id: Option<PartId>) -> String {
        id.and_then(|id| self.names.get(&id)).map_or_else(String::new, |name| format!("{name}: "))
    }

    /// The exact cut of every part that has a solid, where it stands, by a plane of the world. `through` leaves out what the
    /// plane only touches.
    pub fn section(&mut self, plane: &SectionPlane) -> Result<Section, Refusal> {
        self.section_of(plane, false, &Out::default())
    }

    pub(crate) fn section_of(&mut self, plane: &SectionPlane, through: bool, out: &Out) -> Result<Section, Refusal> {
        let (built, joined) = (&self.built, &self.joined);
        let made = |id| joined.get(id).map(|j| &j.made).or_else(|| built.get(id).map(|b| &b.made));
        let shape = |id| made(id).and_then(|m| m.as_ref().ok()).map(|(shape, _)| *shape);
        let parts = self.parts.iter().filter_map(|(id, placed)| Some((id, shape(id)?, placed.as_ref().ok()?)));
        // What reaches through the plane does so by more than the kernel holds for one point.
        let reach = if through { -THROUGH_MM } else { self.policy.coincidence_tol_mm };
        section::cut(self.kernel.as_mut(), parts, out, plane, reach)
            .map_err(|(of, why)| Refusal::new(why.code, [self.called(of), why.detail].concat()))
    }

    /// What lies at a point of the project: the parts whose solid holds it, and those that have it on a face.
    pub(crate) fn held(&mut self, point: [f64; 3]) -> Held {
        let (built, joined) = (&self.built, &self.joined);
        let made = |id| joined.get(id).map(|j| &j.made).or_else(|| built.get(id).map(|b| &b.made));
        let mut all = Held::default();
        for (id, placed) in &self.parts {
            let (Ok(placed), Some(Ok((shape, _)))) = (placed, made(id)) else { continue };
            let own = &placed.shape.measures;
            for stood in &placed.places {
                let p = stood.at.own_point(point.into()).to_array();
                if (0..3).any(|i| p[i] < own.min[i] - 1.0 || p[i] > own.max[i] + 1.0) {
                    continue;
                }
                match self.kernel.holds(*shape, p) {
                    Ok(Some(true)) => all.within.push(id.clone()),
                    Ok(Some(false)) => {}
                    Ok(None) | Err(_) => all.on.push(id.clone()),
                }
            }
        }
        all.within.dedup();
        all.on.dedup();
        all
    }

    fn release(&mut self, old: Option<Made>) {
        if let Some(Ok((shape, _))) = old {
            self.kernel.release(shape);
        }
    }
}

/// The parts that are not gone, in the book's order.
fn live(book: &Book) -> Vec<&Part> {
    book.parts.iter().filter(|p| !p.meta.deleted).collect()
}

fn inputs(figure: Option<&Items>, def: &Definition) -> Inputs {
    let read = |id: &ItemId| match figure.and_then(|items| items.get(id)) {
        None => Input::Gone,
        Some(Item { body: Body::Path(path), place, .. }) => Input::Path(path.clone(), *place),
        Some(_) => Input::NotAPath,
    };
    let axis = if let How::Turn(turn) = &def.how { side(figure, &turn.about) } else { None };
    let way = match &def.how {
        How::Along(along) => Some(read(&along.path)),
        How::Loft(loft) => loft.path().map(read),
        How::Depth(_) | How::Turn(_) | How::Pipe(_) | How::Roof(_) | How::Ground(_) => None,
    };
    let paths = def.paths().map(|id| (id.clone(), read(id))).collect();
    Inputs { how: def.how.clone(), finish: def.finish.clone(), axis, way, figure: figure.is_some(), paths }
}

fn make(kernel: &mut dyn KernelAdapter, from: &Inputs, policy: Policy) -> Made {
    let refused = |code, detail: String| Refusal::new(code, detail);
    if !from.figure {
        return Err(refused("figure_gone", "its figure is gone".into()));
    }
    // The curve of the figure behind each segment of the outline, then of each hole.
    let (mut profiles, mut curves) = (Vec::new(), Vec::new());
    let onto = match (&from.how, from.paths.first()) {
        (how @ (How::Along(_) | How::Pipe(_)), Some((id, input))) => {
            let outline = path(id, input)?;
            let laid = if let How::Along(along) = how { along.laid(&outline) } else { Pipe::laid(&outline) };
            let flat = || refused("path_unusable", format!("path {} has no height or no width", id.0));
            Some(laid.ok_or_else(flat)?)
        }
        _ => None,
    };
    for (id, input) in &from.paths {
        let (profile, keys) = read(id, input, onto.as_ref(), policy)?;
        profiles.push(profile);
        curves.push(keys);
    }
    let openings = profiles.split_off(1);
    let outer = profiles.remove(0);
    let how = match &from.how {
        How::Depth(depth) => {
            region::How::Depth(PositiveDepthMm::from_mm(*depth).map_err(|e| refused(e.code(), e.to_string()))?)
        }
        How::Turn(turn) => {
            let gone = || refused("axis_gone", "the line it is turned about is no straight line of the figure".into());
            let [a, b] = from.axis.ok_or_else(gone)?.map(|p| DVec2::new(p.x, p.y));
            // The other way about the line is the same way about it from its other end.
            let (axis, rise) = if turn.degrees < 0.0 { ([b, a], -turn.rise) } else { ([a, b], turn.rise) };
            let part = turn.degrees.abs();
            if rise == 0.0 {
                region::How::Turn { axis, angle: (part < WHOLE_TURN).then(|| part.to_radians()) }
            } else {
                region::How::Wind { axis, angle: part.to_radians(), rise }
            }
        }
        How::Along(along) => way(along, from.way.as_ref().unwrap_or(&Input::Gone))?,
        How::Loft(up) => {
            let height = PositiveDepthMm::from_mm(up.height).map_err(|e| refused(e.code(), e.to_string()))?;
            let over = from.way.as_ref().unwrap_or(&Input::Gone);
            let top = top(up, &from.paths[0], over)?;
            if let (Top::Corners(all), Some(to), []) = (&top, up.path(), &openings[..])
                && all.len() != outer.segments().len()
            {
                curves.push(read(to, over, None, policy)?.1);
            }
            region::How::Loft { height, top }
        }
        How::Roof(up) => roof(up, &from.paths)?,
        How::Ground(ground) => grounded(ground, &from.paths[0])?,
        How::Pipe(pipe) => region::How::Pipe(pipe.way().map_err(|why| refused("way_unusable", why))?),
    };
    check_region(&outer, &openings, |i| format!("hole {}", from.paths[i + 1].0.0), policy)?;
    let geometry = PartGeometry { outer, how, openings };
    let solid = build::solid(kernel, &geometry, &"of the book", policy.coincidence_tol_mm)?;
    let face = |s: &FaceSource| match *s {
        FaceSource::Start => Some(Face::Start),
        FaceSource::End => Some(Face::End),
        FaceSource::Side { profile, segment }
        | FaceSource::Back { profile, segment }
        | FaceSource::Along { profile, segment, .. } => curves.get(profile)?.get(segment).cloned().map(Face::Side),
    };
    let faces = solid.faces.iter().map(|f| f.iter().filter_map(face).collect()).collect();
    let (key, shape) = (solid.shape, Shape::new(solid, faces, Vec::new()));
    finish::make(kernel, (key, Arc::new(shape)), &from.finish)
}

fn bad(id: &ItemId, code: &'static str, why: &str) -> Refusal {
    Refusal::new(code, format!("path {} {why}", id.0))
}

/// A path of the figure where it lies.
fn path(id: &ItemId, input: &Input) -> Result<ludwig_plane::path::Path, Refusal> {
    match input {
        Input::Gone => Err(bad(id, "path_gone", "is gone")),
        Input::NotAPath => Err(bad(id, "not_a_path", "is not a drafted path")),
        Input::Path(path, place) => {
            laid(path, place).ok_or_else(|| bad(id, "path_unusable", "cannot be laid where it is placed"))
        }
    }
}

/// Its curves as segments, each with its place in the path. A part of an ellipse or a smooth curve is as many arcs as lie along it.
fn segments(id: &ItemId, path: &ludwig_plane::path::Path) -> Result<Vec<(usize, Segment)>, Refusal> {
    let mut all = Vec::new();
    for (i, curve) in path.curves().iter().enumerate() {
        let arcs = match curve {
            Curve::Free(free) => smooth(free, Tol::RESOLUTION)
                .map_err(|_| bad(id, "curve_unusable", "has a curve that bends too sharply for a solid"))?,
            curve => vec![*curve],
        };
        for curve in arcs {
            all.push((i, Segment { id: SegmentId::new(all.len().to_string()), curve }));
        }
    }
    Ok(all)
}

/// What a region is carried along: a mirrored one from the path's end back to its start.
fn way(along: &Along, input: &Input) -> Result<region::How, Refusal> {
    let id = &along.path;
    let path = path(id, input)?;
    let mut way: Vec<Segment> = segments(id, &path)?.into_iter().map(|(_, segment)| segment).collect();
    let mut heights = [0.0, along.climb];
    if along.mirrored {
        way.reverse();
        way.iter_mut().for_each(|s| s.curve = s.curve.reversed());
        heights.reverse();
    }
    match along.climb {
        0.0 => Ok(region::How::Along { way, closed: path.closed() }),
        _ if path.closed() => {
            Err(bad(id, "path_closed", "is closed, so it ends as high as it starts: it cannot climb"))
        }
        _ => Ok(region::How::Climb { way, heights }),
    }
}

/// The faces of a roof over these paths where they lie.
fn roof(up: &Roof, paths: &[(ItemId, Input)]) -> Result<region::How, Refusal> {
    let lie = |(id, input): &(ItemId, Input)| {
        let names = if let Input::Path(drafted, _) = input { drafted.names.clone() } else { SpanNames::default() };
        Ok((id.clone(), names, path(id, input)?))
    };
    let all = paths.iter().map(lie).collect::<Result<Vec<_>, Refusal>>()?;
    let rings: Vec<_> = all.iter().map(|(id, names, path)| (id, names, path)).collect();
    let up = up.over(&rings).map_err(|e| {
        let code = if e == NoRoof::Round { "curve_unsupported" } else { "no_roof" };
        Refusal::new(code, e.to_string())
    })?;
    let face = |f: &ludwig_plane::roof::Face| RoofFace {
        side: [f.side.0, f.side.1],
        run: up.runs[f.side.0][f.side.1],
        loops: f.loops.clone(),
    };
    Ok(region::How::Roof {
        corners: up.roof.corners.iter().map(|(p, high)| [p.x, p.y, *high]).collect(),
        faces: up.roof.faces.iter().map(face).collect(),
    })
}

/// The ground over this outline where it lies.
fn grounded(ground: &Terrain, (id, input): &(ItemId, Input)) -> Result<region::How, Refusal> {
    let laid = ground.over(&path(id, input)?).map_err(|e| {
        let code = if e == NoGround::Round { "curve_unsupported" } else { "no_ground" };
        Refusal::new(code, e.to_string())
    })?;
    let corners = laid.top.corners.iter().map(|(p, high)| [p.x, p.y, *high]).collect();
    let cover = Cover { corners, faces: laid.top.faces, sides: laid.top.sides };
    Ok(region::How::Ground { cover, bottom: laid.bottom })
}

/// Where a loft from this outline goes.
fn top(up: &Loft, (id, outline): &(ItemId, Input), input: &Input) -> Result<Top, Refusal> {
    let place = |p: Point2| DVec2::new(p.x, p.y);
    Ok(match &up.top {
        loft::Top::Point(p) => Top::Point(place(*p)),
        loft::Top::Lean(by) => Top::Lean(sin(by.to_radians()) / cos(by.to_radians())),
        loft::Top::Path { path: to, shift } => {
            let round = |id: &ItemId| {
                bad(id, "curve_unsupported", "has an arc or a curve, and a loft goes along straight lines alone yet")
            };
            let ends = |id: &ItemId, input| loft::corners(&path(id, input)?).ok_or_else(|| round(id));
            let (foot, over) = (ends(id, outline)?, ends(to, input)?);
            let like = foot.len() == over.len();
            let over = if like { loft::matched(&foot, &over, *shift) } else { over };
            Top::Corners(over.into_iter().map(place).collect())
        }
    })
}

/// A path of the figure where it lies, or where `onto` lays it from there, as a checked outline, with the name of the curve
/// behind each segment.
fn read(
    id: &ItemId,
    input: &Input,
    onto: Option<&Motion>,
    policy: Policy,
) -> Result<(Profile, Vec<CurveRef>), Refusal> {
    let mut path = path(id, input)?;
    let Input::Path(drafted, _) = input else { return Err(bad(id, "path_gone", "is gone")) };
    if !path.closed() {
        return Err(bad(id, "path_open", "is open"));
    }
    if let Some(onto) = onto {
        path =
            onto.path(&path, Tol::RESOLUTION).map_err(|_| bad(id, "path_unusable", "cannot be stood on the path"))?;
    }
    // A full circle is drawn as arcs and is one span.
    let round = path.circle().is_some();
    let span = |i| CurveRef { item: id.clone(), span: drafted.names.name(if round { 0 } else { i }) };
    let (keys, segments) = segments(id, &path)?.into_iter().map(|(i, segment)| (span(i), segment)).unzip();
    let profile = Profile::new(segments, policy.coincidence_tol_mm)
        .map_err(|e| Refusal::new(e.code(), format!("path {}: {e}", id.0)))?;
    Ok((profile, keys))
}

/// A drafted path where its item is placed.
fn laid(drafted: &Path, place: &Place) -> Option<ludwig_plane::path::Path> {
    if place.is_identity() {
        return Some(drafted.path.clone());
    }
    Motion::similar(place.a, place.b, place.t).ok()?.path(&drafted.path, Tol::RESOLUTION).ok()
}

/// A straight span of the figure where it is drawn now.
fn side(figure: Option<&Items>, key: &CurveRef) -> Option<[Point2; 2]> {
    ludwig_book::part::axis(figure?.get(&key.item)?, key.span)
}

/// The line a part is split by, as it is drawn now.
fn half(figure: Option<&Items>, half: &ludwig_book::model::Half) -> Half {
    let item = figure.and_then(|items| items.get(&half.line));
    let line = item.and_then(|item| {
        let Body::Path(path) = &item.body else { return None };
        path.straight()?;
        let key = CurveRef { item: half.line.clone(), span: path.names.name(0) };
        Some((side(figure, &key)?.map(|p| DVec2::new(p.x, p.y)), key))
    });
    Half { line: half.line.clone(), left: half.left, at: line }
}

/// Where an occurrence stands: the figure's x, y and the way it is seen from, on the plane of the world it lies on.
fn stand(place: &PartPlace) -> Result<Placement, Refusal> {
    let Some((origin, u, v, z)) = place.pose.axes() else {
        return Err(Refusal::new("not_a_plane", "it stands on a view that is not a plane"));
    };
    let [origin, x, y] = [[origin.x, origin.y, origin.z], [u.x, u.y, u.z], [v.x, v.y, v.z]].map(DVec3::from_array);
    Placement::from_axes(x, y, DVec3::new(z.x, z.y, z.z), origin).map_err(|e| Refusal::new(e.code(), e.to_string()))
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
        let (profile, keys) = read(&id, &Input::Path(path, Place::IDENTITY), None, Policy::default()).unwrap();
        assert!(profile.segments().len() > 1 && profile.segments().len() == keys.len());
        assert!(keys.iter().all(|k| *k == CurveRef { item: id.clone(), span: 0 }));
        assert!((profile.area() - 9.0 * std::f64::consts::PI).abs() < 1e-12);
    }
}
