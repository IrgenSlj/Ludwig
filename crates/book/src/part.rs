//! Parts: solids as the book keeps them. A part names a closed path of a figure as its outline, other paths of it as
//! holes, how deep it goes, what line it is turned about, what path it is carried along or what top it goes up to, where it stands, and the other parts it is joined with or cut by. It is plain input: the book stores
//! it, checks that it can be read and never works out its shape; an engine does, from the same paths the drawings show.

use crate::Point2;
use crate::about::About;
use crate::across;
use crate::along::Along;
use crate::finish::Finish;
use crate::frame::Frame;
pub use crate::ids::PartId;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::loft::{Loft, Top};
use crate::model::{Body, Book, Item, ItemId, Meta, Sheet, SheetId};
use crate::pipe::Pipe;
use crate::placed;
use crate::places::Places;
use crate::refs::CurveRef;
use crate::refused::EditError;
use crate::roof::Roof;
use crate::section;
use crate::terrain::Terrain;
use ludwig_math::tol::RESOLUTION;
use std::collections::{HashMap, HashSet};

/// What is made of a part and another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The other one is added to it.
    Join,
    /// The other one is taken out of it.
    Cut,
    /// What both have is left.
    Common,
}

names!(By { Join: "join", Cut: "cut", Common: "common" });

/// Another part a part is made with, in all the places that one stands. It is then used up: it has no solid of its own to
/// see, and its drawing still shapes this one.
#[derive(Clone, Debug, PartialEq)]
pub struct With {
    pub by: By,
    pub part: PartId,
    /// It is not used up: it stays a solid of its own, and goes its own ways, as a column does that a beam is cut to (3.21 c).
    pub kept: bool,
}

impl ToJson for With {
    fn write(&self, out: &mut Out) {
        out.obj().field("by", &self.by).field("part", &self.part.0).field_if(self.kept, "kept", &true);
    }
}

impl FromJson for With {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { by: f.req("by")?, part: PartId(f.req("part")?), kept: f.or("kept", false)? })
    }
}

/// The side of a straight line of the part's figure that is left of it, as the line runs. The line goes on without end, and
/// the part is cut upright through it.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    pub line: ItemId,
    pub left: bool,
}

impl ToJson for Half {
    fn write(&self, out: &mut Out) {
        out.obj().field("line", &self.line.0).field("left", &self.left);
    }
}

impl FromJson for Half {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { line: ItemId(f.req("line")?), left: f.req("left")? })
    }
}

/// How the region of a part becomes a solid.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// It goes this far from the figure's plane, on the side the figure is seen from, in model mm.
    Depth(f64),
    Turn(Turn),
    Along(Along),
    Loft(Loft),
    /// Along a way in space that no drawing shows, square to it.
    Pipe(Pipe),
    /// Every side leans in by its slope until they meet.
    Roof(Roof),
    /// Ground between heights, down to a level bottom.
    Ground(Terrain),
}

impl How {
    /// The line on whose plane a solid of this outline stands: the outline, or of a sweep its path.
    pub fn stands_on<'a>(&'a self, outline: &'a ItemId) -> &'a ItemId {
        if let Self::Along(along) = self { &along.path } else { outline }
    }
}

/// All the way round.
pub const WHOLE_TURN: f64 = 360.0;
/// How far the longest spring goes round.
pub const MOST_TURNED: f64 = 100.0 * WHOLE_TURN;

/// A region carried round a straight line of its figure: one drawn for it, or a side of a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub about: CurveRef,
    /// How far, right-handed about the line as it runs, and the other way below zero. More than once round only while it rises.
    pub degrees: f64,
    /// How far it goes along the line meanwhile, as that runs, in model mm.
    pub rise: f64,
}

impl Turn {
    /// Why nothing can be turned so.
    pub fn fault(&self) -> Option<&'static str> {
        let within = |most: f64| self.degrees != 0.0 && (-most..=most).contains(&self.degrees);
        if self.rise == 0.0 {
            (!within(WHOLE_TURN)).then_some("a part is turned by up to 360 degrees, either way")
        } else {
            let sound = within(MOST_TURNED) && self.rise.is_finite();
            (!sound).then_some("a part that rises as it turns goes round up to 100 times, either way")
        }
    }

    /// Whether it comes back to where it began.
    pub fn closes(&self) -> bool {
        self.rise == 0.0 && self.degrees.abs() >= WHOLE_TURN
    }
}

impl ToJson for Turn {
    fn write(&self, out: &mut Out) {
        out.obj().field("about", &self.about).field_if(self.degrees != WHOLE_TURN, "degrees", &self.degrees).field_if(
            self.rise != 0.0,
            "rise",
            &self.rise,
        );
    }
}

impl FromJson for Turn {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { about: f.req("about")?, degrees: f.or("degrees", WHOLE_TURN)?, rise: f.or("rise", 0.0)? })
    }
}

/// What a part is made of, and where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    /// The figure its paths lie on.
    pub of: SheetId,
    pub outline: ItemId,
    pub holes: Vec<ItemId>,
    pub how: How,
    /// What is done to its own solid before it is made with others.
    pub finish: Finish,
    pub places: Places,
    /// The parts it is made with, one after another, as it and they stand at its first place. Every place shows that solid.
    pub with: Vec<With>,
    /// The halves that are left of it, taken one after another when all else is made.
    pub halves: Vec<Half>,
    pub about: About,
}

/// A part, versioned as a sheet or an item is.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub meta: Meta,
    pub def: Definition,
    /// The lines of its figure that came with it, and go with it. The book notes them ([`crate::edit`]); no command sets them.
    pub own: Vec<ItemId>,
}

impl Part {
    pub fn id(&self) -> PartId {
        PartId(self.meta.id.clone())
    }
}

impl Definition {
    /// The parts that are used up in it.
    pub fn used(&self) -> impl Iterator<Item = &PartId> {
        self.with.iter().filter(|w| !w.kept).map(|w| &w.part)
    }

    /// Whether the part `id` is used up in it.
    pub fn uses(&self, id: &str) -> bool {
        self.used().any(|part| part.0 == id)
    }

    /// The outline, then the holes.
    pub fn paths(&self) -> impl Iterator<Item = &ItemId> {
        std::iter::once(&self.outline).chain(&self.holes)
    }

    /// All it takes from its figure: its paths, what it is turned about or carried along, then the lines it is split by.
    pub fn drawn(&self) -> impl Iterator<Item = &ItemId> {
        let by = match &self.how {
            How::Depth(_) | How::Pipe(_) | How::Roof(_) | How::Ground(_) => None,
            How::Turn(t) => Some(&t.about.item),
            How::Along(a) => Some(&a.path),
            How::Loft(l) => l.path(),
        };
        self.paths().chain(by).chain(self.halves.iter().map(|h| &h.line))
    }

    /// Whether the same solids stand in the same places, whatever they are called and known by.
    pub fn stands_as(&self, was: &Self) -> bool {
        let (name, about) = (self.name.clone(), self.about.clone());
        self.places.lie_as(&was.places) && *self == Self { name, about, places: self.places.clone(), ..was.clone() }
    }

    /// Whether it is made with the part `id`, by way of others too.
    fn needs(&self, book: &Book, id: &PartId) -> bool {
        let (mut seen, mut next) = (Vec::new(), self.with.iter().map(|w| &w.part).collect::<Vec<_>>());
        while let Some(part) = next.pop() {
            if part == id {
                return true;
            }
            if !seen.contains(&part) {
                seen.push(part);
                next.extend(book.part(part).iter().flat_map(|p| &p.def.with).map(|w| &w.part));
            }
        }
        false
    }

    /// Whether the book can take it as it is now, as the part `id`. Later edits may still open or delete a path it names:
    /// the part then stays as written, and the engine says why it has no shape.
    pub(crate) fn check(&self, id: &PartId, book: &Book) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if self.name.trim().is_empty() {
            return bad("a part needs a name");
        }
        self.about.check(book)?;
        if let Some(id) = &self.about.part_type
            && book.part_type(id).is_none_or(|t| t.meta.deleted)
        {
            return bad("The part type is missing");
        }
        for place in self.places.iter() {
            if place.about.part_type.is_some() {
                return bad("A part has one type for all its places");
            }
            place.about.check(book)?;
        }
        if let Some(why) = self.finish.fault() {
            return bad(why);
        }
        match &self.how {
            How::Depth(depth) if !(depth.is_finite() && *depth > 0.0) => return bad("a part's depth must be positive"),
            How::Turn(t) if t.fault().is_some() => return bad(t.fault().unwrap_or_default()),
            How::Along(a) if !a.sound() => return bad("a part goes along its path by finite numbers"),
            How::Loft(l) if l.fault().is_some() => return bad(l.fault().unwrap_or_default()),
            How::Pipe(p) if p.fault().is_some() => return bad(p.fault().unwrap_or_default()),
            How::Roof(r) if r.fault().is_some() => return bad(r.fault().unwrap_or_default()),
            How::Ground(g) if g.fault().is_some() => return bad(g.fault().unwrap_or_default()),
            How::Ground(_) if !self.holes.is_empty() => return bad("ground has no holes: subtract what stands in it"),
            How::Roof(r) if !r.sides.iter().all(|s| self.paths().any(|p| *p == s.of.item)) => {
                return bad("a slope is of a side of the roof's outline or of its holes");
            }
            How::Loft(l) if !self.holes.is_empty() && !matches!(l.top, Top::Lean(_)) => {
                return bad("a loft to an outline or a point has no holes: subtract another loft from it");
            }
            _ => {}
        }
        if !self.places.iter().all(|s| matches!(s.pose.frame, Frame::Plane { .. }) && s.pose.frame.check().is_ok()) {
            return bad("a part stands on planes with a finite origin and unit, square axes");
        }
        let figure = book.sheet(&self.of).filter(|s| !s.head.meta.deleted);
        let figure = figure.ok_or_else(|| EditError::NoSheet(self.of.clone()))?;
        if !placed::is_figure(figure) {
            return bad("a part is made from a sheet on a plane, drawn in model mm");
        }
        for (i, with) in self.with.iter().enumerate() {
            if book.part(&with.part).is_none_or(|p| p.meta.deleted) {
                return Err(EditError::NoPart(with.part.clone()));
            }
            if self.with[..i].iter().any(|w| w.part == with.part) {
                return bad("a part is made with another one once");
            }
        }
        if let How::Turn(t) = &self.how
            && axis(across::drawn(book, figure, &t.about.item)?, t.about.span).is_none()
        {
            return bad("a part is turned about a straight line of its figure");
        }
        if let How::Along(a) = &self.how
            && (!carries(across::drawn(book, figure, &a.path)?) || self.paths().any(|p| *p == a.path))
        {
            return bad("a part goes along another path of its figure");
        }
        if let How::Loft(l) = &self.how
            && let Some(top) = l.path()
        {
            closed(book, figure, top)?;
            if self.outline == *top {
                return bad("a loft goes from its outline to another path of its figure");
            }
        }
        for (i, half) in self.halves.iter().enumerate() {
            straight(book, figure, &half.line)?;
            if self.halves[..i].iter().any(|h| h.line == half.line) {
                return bad("a part is split by a line once");
            }
        }
        if self.needs(book, id) {
            return bad("a part cannot be made with itself");
        }
        for (i, id) in self.paths().enumerate() {
            closed(book, figure, id)?;
            if self.paths().take(i).any(|before| before == id) {
                return bad("a part's outline and holes are different paths");
            }
        }
        Ok(())
    }
}

/// Two points of the line that a turned part goes about, where it lies: a straight span of a path, or a construction line.
pub fn axis(item: &Item, span: usize) -> Option<[Point2; 2]> {
    let ends = match &item.body {
        Body::Path(path) => path.side(span)?.map(|p| item.place.apply(p)),
        Body::Construction(line) => {
            let line = line.placed(&item.place);
            [line.at, line.at + line.along * 1000.0]
        }
        _ => return None,
    };
    (ends[0].distance(ends[1]) > RESOLUTION).then_some(ends)
}

/// Whether an outline can be carried along this: a drafted path.
pub fn carries(item: &Item) -> bool {
    matches!(&item.body, Body::Path(_))
}

impl Book {
    /// The least of the book its parts are made from and cut by: the parts, of their figures only the paths they name, and
    /// the sections without their lines.
    /// The kept views go with them, to be looked from, and the layers and levels, which a part's colour may go by.
    /// Following it gives the same solids as following the whole book, however much ink that holds.
    pub fn of_parts(&self) -> Book {
        let parts: Vec<Part> = self.parts.iter().filter(|p| !p.meta.deleted).cloned().collect();
        // A path may be named by many parts. Look it up by figure, but keep the book's order on the wire.
        let mut paths: HashMap<&str, HashSet<&str>> = HashMap::new();
        for part in &parts {
            paths.entry(&part.def.of.0).or_default().extend(part.def.drawn().map(|id| id.0.as_str()));
        }
        for (on, line) in self.live_eyes().filter_map(|e| e.def.walk.as_ref()?.by.line()) {
            paths.entry(&on.0).or_default().insert(&line.0);
        }
        let least = |sheet: &Sheet| {
            let named = paths.get(sheet.head.meta.id.as_str());
            if sheet.head.meta.deleted || (named.is_none() && !section::follows(sheet)) {
                return None;
            }
            // A view needs its plane even when none of its lines are used.
            let items = named.map_or_else(Vec::new, |ids| {
                sheet.live().filter(|i| ids.contains(i.meta.id.as_str())).cloned().collect()
            });
            // Its other lines are left out, so whether it stays where it is, is said here; if it does, its own plane is its zero.
            let mut least = Sheet { head: sheet.head.clone(), items };
            if sheet.head.stands.is_some() && section::standing(self, sheet).is_none() {
                section::settle(&mut least);
            }
            Some(least)
        };
        let sheets = self.sheets.iter().filter_map(least).collect();
        Book {
            format: self.format.clone(),
            project: self.project.clone(),
            sheets,
            parts,
            part_types: self.part_types.clone(),
            materials: self.materials.clone(),
            layers: self.layers.clone(),
            prints: Vec::new(),
            eyes: self.live_eyes().cloned().collect(),
            levels: self.levels.clone(),
            line_types: Vec::new(),
            grids: self.grids.clone(),
            recipes: Vec::new(),
            uses: Vec::new(),
        }
    }
}

fn closed<'a>(book: &Book, figure: &'a Sheet, id: &ItemId) -> Result<&'a Item, EditError> {
    let item = across::drawn(book, figure, id)?;
    match &item.body {
        Body::Path(p) if p.path.closed() => Ok(item),
        _ => Err(EditError::Invalid("a part's outline and holes are closed drafted paths")),
    }
}

fn straight(book: &Book, figure: &Sheet, id: &ItemId) -> Result<(), EditError> {
    let item = across::drawn(book, figure, id)?;
    match &item.body {
        Body::Path(p) if p.straight().is_some() => Ok(()),
        _ => Err(EditError::Invalid("a part is split by one straight line of its figure")),
    }
}

impl ToJson for Part {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.def.fields(o.field("meta", &self.meta));
        o.field_if(!self.own.is_empty(), "own", &self.own.iter().map(|l| &l.0).collect::<Vec<_>>());
    }
}

/// How many places of a part are told one by one.
const NAMED_PLACES: usize = 8;

impl Definition {
    /// Writes its fields into a record that also says which part it is.
    pub fn fields(&self, o: &mut Obj) {
        self.written(o, true);
    }

    /// The same for who reads the project a page at a time: places too many to name are counted, as in a paved floor.
    pub fn told(&self, o: &mut Obj) {
        let n = self.places.len();
        self.written(o, n <= NAMED_PLACES);
        o.field_if(n > NAMED_PLACES, "place_count", &n);
    }

    fn written(&self, o: &mut Obj, places: bool) {
        let d = self;
        o.field("name", &d.name).field("of", &d.of.0).field("outline", &d.outline.0).field_if(
            !d.holes.is_empty(),
            "holes",
            &d.holes.iter().map(|h| &h.0).collect::<Vec<_>>(),
        );
        match &d.how {
            How::Depth(depth) => o.field("depth", depth),
            How::Turn(turn) => o.field("turn", turn),
            How::Along(along) => o.field("along", along),
            How::Loft(loft) => o.field("loft", loft),
            How::Pipe(pipe) => o.field("pipe", pipe),
            How::Roof(roof) => o.field("roof", roof),
            How::Ground(ground) => o.field("ground", ground),
        }
        .field_if(d.finish != Finish::default(), "finish", &d.finish)
        .field_if(places, "places", &d.places)
        .field_if(places && d.places.next().is_some(), "next_place", &d.places.next())
        .field_if(!d.with.is_empty(), "with", &d.with)
        .field_if(!d.halves.is_empty(), "halves", &d.halves);
        o.field_if(d.about.part_type.is_some(), "part_type", &d.about.part_type.as_ref().map(|id| &id.0));
        d.about.fields(o);
    }
}

impl FromJson for Part {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let def = Definition {
            name: f.req("name")?,
            of: SheetId(f.req("of")?),
            outline: ItemId(f.req("outline")?),
            holes: f.or("holes", Vec::new())?.into_iter().map(ItemId).collect(),
            how: {
                let turned = f.opt("turn")?.map(How::Turn).or(f.opt("along")?.map(How::Along));
                let lofted = turned.or(f.opt("loft")?.map(How::Loft)).or(f.opt("pipe")?.map(How::Pipe));
                let stood = lofted.or(f.opt("roof")?.map(How::Roof)).or(f.opt("ground")?.map(How::Ground));
                stood.map_or_else(|| f.req("depth").map(How::Depth), Ok)?
            },
            finish: f.or("finish", Finish::default())?,
            places: Places::read(f.need("places")?, f.opt("next_place")?).map_err(|e| e.in_field("places"))?,
            with: f.or("with", Vec::new())?,
            halves: f.or("halves", Vec::new())?,
            about: About { part_type: f.opt("part_type")?.map(crate::types::TypeId), ..About::read(&f)? },
        };
        let own = f.or("own", Vec::new())?.into_iter().map(ItemId).collect();
        Ok(Self { meta: f.req("meta")?, def, own })
    }
}
