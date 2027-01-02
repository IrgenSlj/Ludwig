//! What the exports do: one book's solids and the views of them that share the window, with the answers in the forms a page reads. Facts go
//! out as JSON, and what a graphics buffer takes as bytes.

use std::collections::{HashMap, HashSet};

use ludwig_book::about::Said;
use ludwig_book::dress::{self, Dress, Tone};
use ludwig_book::eye::Stand;
use ludwig_book::facts::Fact;
use ludwig_book::frame::Frame;
use ludwig_book::hit::Window;
use ludwig_book::json::{self, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Book, End, How, Part, PartId, PlaceId, Sheet, SheetId, With};
use ludwig_book::pen::Colour;
use ludwig_book::section::{self, Asked, Shows, Side};
use ludwig_book::shine::Shine;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_engine::Refusal;
use ludwig_engine::beside::{Beside, Standing};
use ludwig_engine::exchange::Exchange;
use ludwig_engine::sight::{Catch, Caught};
use ludwig_engine::solids::{Face, Placed, Solids};
use ludwig_engine::trip::Trip;
use ludwig_engine::view::{ABOVE, Corners, From, Pick, View, corners, spot, stands};
use ludwig_engine::walk::Way;
use ludwig_kernel::SolidKernel;

use crate::camera::{Camera, Told, left};

struct FaceGuide {
    frame: Frame,
    guide: Vec<[Point2; 2]>,
}

impl ToJson for FaceGuide {
    fn write(&self, out: &mut Out) {
        out.obj().field("frame", &self.frame).field("guide", &self.guide);
    }
}

pub struct Host {
    pub(crate) solids: Solids,
    /// The parts built anew that no report has told of yet: a cut follows the book too.
    anew: HashSet<PartId>,
    /// The book as it was last read, and what [`Host::cut`] has answered of it: its views, and the last question beside them.
    text: Vec<u8>,
    cuts: Option<String>,
    told: Option<(Vec<u8>, String)>,
    /// How often it read another book than it had: one that a program only tries counts too.
    reads: u32,
    /// The corners of what was named last, for [`Move::Near`] and [`Move::About`].
    named: Vec<Corners>,
    /// The book whose solids are made a few at a time, before it is read ([`Host::begin`]).
    pub(crate) coming: Option<Book>,
    /// The least of the book that was followed last.
    pub(crate) book: Book,
    /// Indices in that book, including tools consumed by a cut. Never used for iteration.
    pub(crate) positions: HashMap<PartId, usize>,
    /// A view for each 3D part of the window, by the number the page gives it, and the one that is moved and read now.
    views: Vec<Sight>,
    at: usize,
}

/// The solids in order, or why a part has none.
type Parts = [(PartId, Result<Placed, Refusal>)];

/// A view and what the solids are dressed in there.
struct Sight {
    view: View,
    /// How it stood before, the last at the end.
    before: Vec<Stand>,
    /// Where it set out from, and the way it is on.
    left: Option<Stand>,
    trip: Option<Trip>,
    /// The section whose plane cuts it open.
    section: Option<SheetId>,
    /// The boxes of the lines it paints beside the solids ([`Host::lines`]).
    lines: Vec<Corners>,
    dress: Dress,
    /// The layers it leaves out, and while there are some the solids as it shows them; else they are as the book has them.
    without: Vec<LayerId>,
    shown: Option<Box<Parts>>,
    /// The colours of elements, and what each place of each part is painted with: found once for a book and a dress.
    key: Vec<(Said, Colour)>,
    tones: Vec<Vec<Tone>>,
}

impl Sight {
    fn new() -> Self {
        Self {
            view: View::new(1.0, 1.0),
            before: Vec::new(),
            left: None,
            trip: None,
            section: None,
            lines: Vec::new(),
            dress: Dress::default(),
            without: Vec::new(),
            shown: None,
            key: Vec::new(),
            tones: Vec::new(),
        }
    }

    /// Is cut by its section as that stands in the book now; one that is gone cuts nothing.
    fn open(&mut self, book: &Book) {
        let plane = self.section.as_ref().and_then(|id| plane(book, id));
        self.view.cut(plane);
    }

    fn paint(&mut self, book: &Book, solids: &Solids, positions: &HashMap<PartId, usize>) {
        self.key = self.dress.key(book);
        let leaves = !self.without.is_empty();
        self.shown = leaves.then(|| left(book, solids, |id| &book.parts[positions[id]], &self.without).into());
        let of = |(id, made): &(PartId, Result<Placed, _>)| {
            let Ok(made) = made else { return Vec::new() };
            let part = &book.parts[positions[id]];
            // Follow produced the placements in this very book's order, including hidden ones.
            self.dress.tones_with(book, part, &self.key, |i, place| {
                let stood = &made.places[i];
                debug_assert_eq!(place.id, stood.id);
                (stood.hidden, stood.faded)
            })
        };
        self.tones = self.shown.as_deref().unwrap_or(solids.parts()).iter().map(of).collect();
    }
}

/// A drawing of the book that an engine fills.
fn view<'a>(book: &'a Book, id: &SheetId) -> Option<(&'a Sheet, &'a Frame, Shows)> {
    section::views(book).find(|(sheet, ..)| sheet.head.meta.id == id.0)
}

/// Its plane.
fn plane<'a>(book: &'a Book, id: &SheetId) -> Option<&'a Frame> {
    view(book, id).map(|(_, frame, _)| frame)
}

impl Default for Host {
    fn default() -> Self {
        let solids = Solids::new(Box::new(SolidKernel::default()));
        Self {
            solids,
            anew: HashSet::new(),
            text: Vec::new(),
            cuts: None,
            told: None,
            reads: 0,
            named: Vec::new(),
            coming: None,
            book: Book::new(""),
            positions: HashMap::new(),
            views: vec![Sight::new()],
            at: 0,
        }
    }
}

/// How the pointer or the page moves the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Orbit {
        dx: f64,
        dy: f64,
    },
    Pan {
        dx: f64,
        dy: f64,
    },
    Zoom {
        x: f64,
        y: f64,
        by: f64,
    },
    Resize {
        width: f64,
        height: f64,
    },
    /// All in sight that the view shows, the lines too.
    Fit,
    /// To a place, the same in sight.
    Stand(From),
    /// To the kept view at a place in the report's list.
    Kept(usize),
    /// By degrees, as typed: the model to the right, the eye up.
    Turn {
        right: f64,
        up: f64,
    },
    /// Keeps how the view stands, for the next.
    Keep,
    /// Back to how it stood when it was last kept.
    Back,
    /// It sets out from how it stands: the move that comes next says where to, and [`Move::Along`] how much of the way it went.
    /// That move is made from the end of the way it is `still` on.
    Leave {
        still: bool,
    },
    /// It sets out round the solids, or round one of them by its place in the report's list, so many degrees.
    Round {
        part: Option<usize>,
        right: f64,
    },
    /// So much of the way it is on, from 0 to 1, starting and ending softly or `even`.
    Along {
        gone: f64,
        even: bool,
    },
    /// What was named ([`Host::name`]), in the middle.
    Near,
    /// It sets out round what was named, so many degrees.
    About {
        right: f64,
    },
    /// It sets out on the walk at a place in the report's list of kept views.
    Walk(usize),
}

impl Move {
    /// By the number the page sends (`apps/pad/solid.js`, `MOVE`).
    pub fn of(kind: u32, a: f64, b: f64, c: f64) -> Option<Self> {
        // A place in a list, as the page counts it.
        let nth = |n: f64| (n >= 0.0 && n.fract() == 0.0).then_some(n as usize);
        Some(match kind {
            0 => Move::Orbit { dx: a, dy: b },
            1 => Move::Pan { dx: a, dy: b },
            2 => Move::Zoom { x: a, y: b, by: c },
            3 => Move::Resize { width: a, height: b },
            4 => Move::Fit,
            5 => Move::Stand(*From::ALL.get(nth(a)?)?),
            6 => Move::Kept(nth(a)?),
            7 => Move::Turn { right: a, up: b },
            9 => Move::Keep,
            10 => Move::Back,
            11 => Move::Leave { still: a != 0.0 },
            12 => Move::Round { part: nth(a), right: b },
            13 => Move::Along { gone: a, even: b != 0.0 },
            14 => Move::Near,
            15 => Move::About { right: a },
            16 => Move::Walk(nth(a)?),
            _ => return None,
        })
    }
}

/// What a program names in the model.
pub enum Named {
    /// Solids: one by its id, else all of the name, else all on the layer of the name.
    Solids(String),
    /// All that lies between its lowest corner and its highest.
    Box([[f64; 3]; 2]),
    /// What is picked: solids at one of their places or at all of them, and the straight pieces of lines.
    Picked { solids: Vec<(PartId, Option<u32>)>, lines: Vec<[[f64; 3]; 2]> },
}

/// A name, `[x, y, z, x, y, z]`, or `{"solids": [{"part", "place"}], "lines": [[[x, y, z], [x, y, z]]]}`.
impl FromJson for Named {
    fn read(v: &Value) -> Result<Self, json::Error> {
        if let Value::Str(name) = v {
            return Ok(Self::Solids(name.clone()));
        }
        if let Value::Obj(_) = v {
            let f = Fields::of(v)?;
            let solids = f.req::<Vec<Value>>("solids")?;
            let one = |v: &Value| Fields::of(v).and_then(|f| Ok((PartId(f.req("part")?), f.opt("place")?)));
            return Ok(Self::Picked {
                solids: solids.iter().map(one).collect::<Result<_, _>>()?,
                lines: f.req("lines")?,
            });
        }
        let [a, b, c, d, e, f] = <[f64; 6]>::read(v)?;
        Ok(Self::Box([[a, b, c], [d, e, f]]))
    }
}

/// Where a sheet over the model is looked from, and how many of its units half the height of the view is.
pub struct Framed {
    frame: Frame,
    half: f64,
}

/// Where a window over the model is looked through from.
pub enum Through {
    /// Where a sketch was laid.
    Sketch(Framed),
    /// Straight at a drawing that an engine fills, with the point `middle` of it in the midst and `half` of its mm from there up.
    Drawing { sheet: SheetId, middle: Vec2, half: f64 },
}

impl FromJson for Through {
    fn read(v: &Value) -> Result<Self, json::Error> {
        let f = Fields::of(v)?;
        Ok(match f.opt::<String>("sheet")? {
            Some(sheet) => Self::Drawing { sheet: SheetId(sheet), middle: f.req("middle")?, half: f.req("half")? },
            None => Self::Sketch(Framed::read(v)?),
        })
    }
}

impl ToJson for Framed {
    fn write(&self, out: &mut Out) {
        out.obj().field("frame", &self.frame).field("half", &self.half);
    }
}

impl FromJson for Framed {
    fn read(v: &Value) -> Result<Self, json::Error> {
        let f = Fields::of(v)?;
        Ok(Self { frame: f.req("frame")?, half: f.req("half")? })
    }
}

/// More than a window and the set-up it goes back to can show.
const MOST_VIEWS: usize = 16;

impl Host {
    /// Moves, reads and picks in view `i` from now on; a number that was not used yet is a new view. The solids are the same
    /// ones in each.
    pub fn look(&mut self, i: usize) {
        self.at = i.min(MOST_VIEWS - 1);
        while self.views.len() <= self.at {
            let mut sight = Sight::new();
            sight.paint(&self.book, &self.solids, &self.positions);
            self.views.push(sight);
        }
    }

    fn view(&self) -> &View {
        &self.views[self.at].view
    }

    /// The solids as this view shows them.
    fn shown(&self) -> &Parts {
        self.views[self.at].shown.as_deref().unwrap_or(self.solids.parts())
    }

    /// Has this view look through another camera, or without one leaves it; the one it has as JSON ([`Told`]).
    pub fn camera(&mut self, camera: Option<Camera>) -> Result<String, String> {
        let sight = &mut self.views[self.at];
        if let Some(camera) = camera {
            camera.set(&mut sight.view)?;
            if camera.without != sight.without {
                sight.without = camera.without;
                sight.paint(&self.book, &self.solids, &self.positions);
            }
        }
        let has = Camera::of(&sight.view, &sight.without);
        let on = |l: &LayerId| {
            let stands =
                |p: &Part| p.def.places.iter().any(|at| p.on_layer(&self.book, at).is_some_and(|on| on.id() == *l));
            self.solids.parts().iter().any(|(id, _)| stands(&self.book.parts[self.positions[id]]))
        };
        let layers = self.book.live_layers().filter(|l| !l.def.hidden).map(|l| l.id()).filter(on).collect();
        Ok(json::to_string(&Told(has, layers)))
    }

    /// Dresses the solids in this view from now on, or without one leaves them. What they wear as JSON, `{"dress", "key"}`: the
    /// key has the colours of elements, each `{"name", "colour"}`, for the person to read.
    pub fn dress(&mut self, dress: Option<Dress>) -> String {
        let sight = &mut self.views[self.at];
        if let Some(dress) = dress {
            sight.view.bare(dress.bare());
            sight.dress = dress;
            sight.paint(&self.book, &self.solids, &self.positions);
        }
        json::to_string(&Worn(&self.book, sight))
    }

    /// Follows the book in `text` (`Book::of_parts` is enough of it): the parts as JSON, which were built anew, and the names of the kept views. A
    /// book that does not read leaves the solids as they were.
    pub fn follow(&mut self, text: &[u8]) -> Result<String, String> {
        self.read(text)?;
        let anew = std::mem::take(&mut self.anew);
        Ok(json::to_string(&Report { host: self, anew }))
    }

    /// The sections of the book in `text`, cut, and its parts that have no solid, as JSON (`ludwig_book::section::Built`). The same book again gives the same
    /// answer at once.
    pub fn cut(&mut self, text: &[u8]) -> Result<&str, String> {
        // A book is one line; what else is asked follows.
        let Some(at) = text.iter().position(|b| *b == b'\n') else {
            self.read(text)?;
            return Ok(self.cuts.get_or_insert_with(|| json::to_string(&self.solids.built(&self.book, None))));
        };
        let (book, lines) = (&text[..at], &text[at + 1..]);
        self.read(book)?;
        let told = match self.told.take() {
            Some(told) if told.0 == lines => told,
            _ => {
                let asked = std::str::from_utf8(lines).map_err(|e| e.to_string())?;
                let asked = Asked::of_lines(asked).map_err(|e| e.to_string())?;
                let built = self.solids.built(&self.book, Some(&asked));
                // The same question goes on with a view that took more work than it might.
                let whole = asked.views.iter().flatten().all(|id| built.cuts.iter().any(|cut| cut.sheet == *id));
                (if whole { lines.to_vec() } else { Vec::new() }, json::to_string(&built))
            }
        };
        Ok(&self.told.insert(told).1)
    }

    /// The solids of the book in `text` as a STEP file made at `when`, as JSON: the file's `text`, and why each part `left` out is.
    pub fn step(&mut self, when: &str, text: &[u8]) -> Result<String, String> {
        self.read(text)?;
        let made = self.solids.step(&self.book, when).map_err(|why| why.detail)?;
        Ok(json::to_string(&File(made)))
    }

    /// A number that is another once it has read another book, by whichever way.
    pub fn reads(&self) -> u32 {
        self.reads
    }

    fn read(&mut self, text: &[u8]) -> Result<(), String> {
        if self.text == text {
            return Ok(());
        }
        let read = text;
        let text = std::str::from_utf8(text).map_err(|_| "the book is not UTF-8 text".to_owned())?;
        let book = Book::without_views(text).map_err(|e| e.to_string())?;
        self.anew.extend(self.solids.follow(&book));
        self.positions = book.parts.iter().enumerate().map(|(i, p)| (p.id(), i)).collect();
        for sight in &mut self.views {
            sight.paint(&book, &self.solids, &self.positions);
            sight.open(&book);
        }
        self.book = book;
        (self.text, self.cuts, self.told) = (read.to_vec(), None, None);
        self.reads = self.reads.wrapping_add(1);
        Ok(())
    }

    pub(crate) fn part(&self, id: &PartId) -> Option<&Part> {
        self.book.parts.get(*self.positions.get(id)?)
    }

    pub(crate) fn called<'a>(&'a self, id: &'a PartId) -> &'a str {
        self.part(id).map_or(&id.0, |part| &part.def.name)
    }

    /// Where the view stands now, as JSON (`ludwig_book::eye::Stand`), for the book to keep.
    pub fn stand(&self) -> String {
        json::to_string(&self.view().kept())
    }

    /// Where the view looks from now, as JSON for a sheet to lie over it: `{"frame", "half"}` ([`View::frame`]).
    pub fn frame(&self) -> String {
        let (frame, half) = self.view().frame();
        json::to_string(&Framed { frame, half })
    }

    /// Looks from where such a sheet does, or straight at a drawing of the solids, cut by its plane as that is; whether it can.
    pub fn through(&mut self, by: Through) -> bool {
        let (frame, half, section) = match by {
            Through::Sketch(Framed { frame, half }) => (frame, half, None),
            Through::Drawing { sheet, middle, half } => {
                let Some((on, &Frame::Plane { origin, u, v }, _)) = view(&self.book, &sheet) else { return false };
                // Top lies on the ground and looks from over all there is.
                let cut = on.head.stands != Some(Side::Top);
                (Frame::Plane { origin: origin + u * middle.x + v * middle.y, u, v }, half, cut.then_some(sheet))
            }
        };
        let sight = &mut self.views[self.at];
        sight.section = section;
        sight.open(&self.book);
        sight.view.look_through(&frame, half, sight.shown.as_deref().unwrap_or(self.solids.parts()))
    }

    /// Has the plane of the section `id` cut this view open until it looks from another place; with `before` it looks straight at that
    /// plane then. Whether there is such a section.
    pub fn section(&mut self, id: &str, before: bool) -> bool {
        let id = SheetId(id.into());
        let sight = &mut self.views[self.at];
        let Some(frame) = plane(&self.book, &id) else { return false };
        if before {
            sight.view.stand_before(frame, sight.shown.as_deref().unwrap_or(self.solids.parts()));
        }
        sight.section = Some(id);
        sight.open(&self.book);
        true
    }

    /// The mesh of the part at `i`, little endian: how many corners, triangle indices and line ends it has, each a
    /// `u32`; the corners, each a place and a normal in `f32`; the indices, `u32`; the edges' line ends, `f32`.
    pub fn mesh(&self, i: usize) -> Vec<u8> {
        let Some((_, Ok(Placed { shape, .. }))) = self.solids.parts().get(i) else { return Vec::new() };
        let mesh = &shape.mesh;
        let edges = (0..mesh.edges.len()).filter(|e| shape.seen(*e)).map(|e| &mesh.edges[e]);
        let lines: Vec<[f32; 3]> = edges.flat_map(|e| e.windows(2).flatten().copied()).collect();
        let counts = [mesh.positions.len(), mesh.triangles.len() * 3, lines.len()].map(|n| n as u32);
        let mut out = Vec::with_capacity(12 + 24 * mesh.positions.len() + 12 * (mesh.triangles.len() + lines.len()));
        out.extend(counts.iter().flat_map(|n| n.to_le_bytes()));
        // Three numbers at a time: a chain over the single bytes took half a second for a house.
        for (place, normal) in mesh.positions.iter().zip(&mesh.normals) {
            out.extend_from_slice(place.map(f32::to_le_bytes).as_flattened());
            out.extend_from_slice(normal.map(f32::to_le_bytes).as_flattened());
        }
        mesh.triangles.iter().for_each(|t| out.extend_from_slice(t.map(u32::to_le_bytes).as_flattened()));
        lines.iter().for_each(|p| out.extend_from_slice(p.map(f32::to_le_bytes).as_flattened()));
        out
    }

    pub fn turn(&mut self, by: Move) {
        let sight = &mut self.views[self.at];
        // A place to look from shows all that the book does.
        if matches!(by, Move::Stand(_)) && !sight.without.is_empty() {
            sight.without.clear();
            sight.paint(&self.book, &self.solids, &self.positions);
        }
        // Nor is it cut any more.
        if matches!(by, Move::Stand(_) | Move::Kept(_)) {
            sight.section = None;
            sight.open(&self.book);
        }
        let Sight { view, before, left, trip, shown, lines, .. } = sight;
        let parts = shown.as_deref().unwrap_or(self.solids.parts());
        match by {
            Move::Orbit { dx, dy } => view.orbit(dx, dy, parts),
            Move::Turn { right, up } => view.turned(right, up, parts),
            Move::Pan { dx, dy } => view.pan(dx, dy),
            Move::Zoom { x, y, by } => view.zoom([x, y], by),
            Move::Resize { width, height } => view.resize(width, height),
            Move::Fit => view.fit_with(parts, lines),
            Move::Stand(at) => {
                view.stand(at, parts);
                view.fit_with(parts, lines);
            }
            Move::Keep => {
                let now = view.kept();
                if before.last() != Some(&now) {
                    before.push(now);
                }
                // So many are kept.
                before.drain(..before.len().saturating_sub(30));
            }
            Move::Back => {
                if let Some(was) = before.pop() {
                    view.look_from(&was);
                }
            }
            Move::Leave { still } => {
                *left = Some(view.kept());
                if let Some(trip) = trip.take().filter(|_| still) {
                    trip.at(view, 1.0, false);
                }
            }
            Move::Round { part, right } => {
                let all = part.and_then(|i| parts.get(i..=i)).unwrap_or(parts);
                *trip = view.round(all, right);
            }
            Move::Along { gone, even } => {
                if let Some(from) = left.take() {
                    *trip = Some(Trip::To { from, to: view.kept() });
                }
                if let Some(trip) = trip {
                    trip.at(view, gone, even);
                }
            }
            Move::Near => view.come_near(&self.named),
            Move::About { right } => *trip = view.about(&self.named, right),
            Move::Walk(i) => {
                let way = self.book.live_eyes().nth(i).and_then(|eye| Way::of(&self.book, &eye.def));
                *trip = way.map(Trip::Walk);
            }
            Move::Kept(i) => {
                let kept = self.book.live_eyes().nth(i).map(|eye| eye.def.clone());
                if let Some(eye) = kept {
                    view.look_from(&eye.stand);
                    // One that goes along stands where it begins.
                    if let Some(way) = Way::of(&self.book, &eye) {
                        Trip::Walk(way).at(view, 0.0, false);
                    }
                    sight.without = eye.without;
                    self.dress(Some(eye.dress));
                }
            }
        }
    }

    /// The lines that this view paints beside the solids, which the session has: the box of each thing, its least corner and its greatest, six
    /// `f32`. A move that shows everything shows them too.
    pub fn lines(&mut self, boxes: &[u8]) {
        let (boxes, _) = boxes.as_chunks::<4>();
        let numbers: Vec<f64> = boxes.iter().map(|b| f32::from_le_bytes(*b).into()).collect();
        let (boxes, _) = numbers.as_chunks::<6>();
        let of = |[a, b, c, d, e, f]: &[f64; 6]| corners([[*a, *b, *c], [*d, *e, *f]]);
        self.views[self.at].lines = boxes.iter().map(of).collect();
    }

    /// Names what [`Move::Near`] and [`Move::About`] mean: how many solids in sight it is, each place counted. With 0 they move nothing.
    pub fn name(&mut self, to: &Named) -> usize {
        let (book, mut all) = (&self.book, Vec::new());
        for (id, made) in self.shown() {
            let (Some(part), Ok(made)) = (self.part(id), made) else { continue };
            all.extend(made.seen().map(|s| (part, s.id, stands(made, s))));
        }
        let those = |is: &dyn Fn(&Part, PlaceId) -> bool| -> Vec<Corners> {
            all.iter().filter(|(part, at, _)| is(part, *at)).map(|(.., c)| *c).collect()
        };
        self.named = match to {
            Named::Box(ends) => vec![corners(*ends)],
            Named::Picked { solids, lines } => {
                let is = |part: &Part, at: PlaceId| {
                    solids.iter().any(|(id, place)| id.0 == part.meta.id && place.is_none_or(|place| place == at.0))
                };
                those(&is).into_iter().chain(lines.iter().map(|ends| corners(*ends))).collect()
            }
            Named::Solids(name) => {
                let layer = book.layer_named(name, None).map(|l| l.id());
                let on = |part: &Part, at: PlaceId| {
                    let on = part.def.places.find(at).and_then(|at| part.on_layer(book, at));
                    on.is_some_and(|l| Some(l.id()) == layer)
                };
                let mut found = those(&|part, _| part.meta.id == *name);
                if found.is_empty() {
                    found = those(&|part, _| part.def.name == *name);
                }
                if found.is_empty() {
                    found = those(&on);
                }
                found
            }
        };
        self.named.len()
    }

    /// What to paint each place of each part with, in order, little endian: the 16 numbers to clip space by columns,
    /// then the way to the eye, then the 16 numbers to the ground under it, then its tone: red, green, blue and how much there
    /// is of it, less than none where a hidden layer hides it, and 1 where it hides the edges behind it, else 0, then its gloss, 1 for a metal, and two that say nothing; all `f32`. After them all the
    /// 16 numbers from the model to clip space, those from there to the light's ([`View::falls`]), or to straight above where there is none, 1 where
    /// soft light comes from above, else 0, how wide an outline is, 1 where a section cuts the view open, else 0, how far aside a shade
    /// falls for each mm of height, 1 where there is a light, else 0, how wide and high the picture in the middle is in px, how wide the edges are and
    /// how strong those behind a face, and 1 where the shade on the ground is seen, else 0.
    pub fn looks(&self) -> Vec<u8> {
        let Sight { view, dress, .. } = &self.views[self.at];
        self.painted(view, &dress.shines())
    }

    /// The same for the solids of this view on the ground from straight above ([`View::over`]), without a light: what their shade from
    /// the sky is made with. Nothing where none stands above the ground.
    pub fn over(&self) -> Vec<u8> {
        View::over(self.shown()).map_or_else(Vec::new, |view| self.painted(&view, &Shine::default()))
    }

    /// The same for all of them, whatever the ground, then for each of so many spots of the sky the way there, three numbers, and the 16 from the model to
    /// what is seen from it ([`View::skies`]): what the shade is made with that they give each other while the picture moves.
    pub fn skies(&self, many: u32) -> Vec<u8> {
        let mut all = self.painted(&View::whole(self.shown()), &Shine::default());
        for (way, seen) in View::skies(self.shown(), many) {
            all.extend(way.to_array().iter().map(|n| *n as f32).chain(seen).flat_map(f32::to_le_bytes));
        }
        all
    }

    fn painted(&self, view: &View, shine: &Shine) -> Vec<u8> {
        let Sight { dress, tones, .. } = &self.views[self.at];
        let light = view.light(shine);
        let looks = view.looks_in(self.shown(), light);
        let (all, drawn) = (looks.iter().flatten().zip(tones.iter().flatten()), dress.drawn());
        let one = |yes: bool| f32::from(u8::from(yes));
        let mut numbers: Vec<f32> = Vec::with_capacity(all.size_hint().0 * 44 + 43);
        for (look, tone) in all {
            numbers.extend(look.clip.iter().chain(&look.eye).chain(&look.foot));
            let part = |shift: u32| (tone.colour.0 >> shift & 0xff) as f32 / 255.0;
            numbers.extend([
                part(16),
                part(8),
                part(0),
                tone.cover,
                one(tone.hides),
                tone.gloss,
                one(tone.metal),
                0.0,
                0.0,
            ]);
        }
        numbers.extend(view.model(self.shown()));
        numbers.extend(view.falls(self.shown(), light.unwrap_or(ABOVE)));
        numbers.extend([one(drawn.shade && light.is_none()), drawn.outline]);
        numbers.push(one(view.is_open()));
        numbers.extend(view.aside(light).map(|n| n as f32));
        numbers.push(one(light.is_some()));
        numbers.extend(view.picture().map(|px| px as f32));
        let ground = light.map_or(view.from_above(), |light| view.throws(light));
        numbers.extend([drawn.line, drawn.behind, one(drawn.shade && ground)]);
        numbers.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// For the shade that the solids give each other from the sky: for each of these spots of `of` the way there ([`spot`]), three numbers, then the 16
    /// from the view's clip space to what is seen from it ([`View::falls_each`]); all `f32`.
    pub fn sky(&self, spots: impl Iterator<Item = u32>, of: u32) -> Vec<u8> {
        let ways: Vec<_> = spots.map(|k| spot(k, of)).collect();
        let falls = self.view().falls_each(self.shown(), ways.iter().copied());
        let each =
            ways.iter().zip(falls).flat_map(|(way, falls)| way.to_array().map(|n| n as f32).into_iter().chain(falls));
        each.flat_map(f32::to_le_bytes).collect()
    }

    /// The ways to all `of` spots of the sky ([`spot`]), three `f32` each, for what needs no more of them.
    pub fn ways(of: u32) -> Vec<u8> {
        (0..of).flat_map(|k| spot(k, of).to_array()).flat_map(|n| (n as f32).to_le_bytes()).collect()
    }

    /// The tool takes exact references. Only picking and the faint outline use the display mesh.
    pub fn reference(&mut self, x: f64, y: f64, px: f64, kind: u32) -> String {
        if kind == 3 {
            return "null".into();
        }
        if kind == 2 {
            return match self.view().straight_edge(self.shown(), [x, y], px) {
                Some(ends) => json::to_string(&ends),
                None => json::to_string("Pick a straight edge"),
            };
        }
        match self.face_plane(x, y, kind == 4) {
            Ok(face) if kind == 4 => json::to_string(&face),
            Ok(face) => json::to_string(&face.frame),
            Err(why) => json::to_string(&why),
        }
    }

    fn face_plane(&mut self, x: f64, y: f64, guide: bool) -> Result<FaceGuide, String> {
        let pick = self.view().pick(self.shown(), [x, y]).ok_or("Pick a flat face")?;
        let at = self.solids.part(&pick.part).and_then(|p| p.as_ref().ok()).ok_or("Pick a solid")?;
        let Some([name]) = pick.face.and_then(|face| at.shape.faces.get(face)).map(Vec::as_slice) else {
            return Err("The face has no unique name".into());
        };
        let plane = self.solids.face_plane(&pick.part, pick.place, &name.clone()).map_err(|why| why.detail)?;
        let frame = Frame::upright(plane);
        let mut face = FaceGuide { frame, guide: Vec::new() };
        if guide {
            let at = self.solids.part(&pick.part).and_then(|p| p.as_ref().ok()).ok_or("Pick a solid")?;
            let stand = at.at(pick.place).ok_or("Pick a place")?;
            let project = |p: [f32; 3]| {
                let w = stand.transform_point(p.map(f64::from).into());
                frame.from_world(Point3::new(w.x, w.y, w.z)).expect("a plane")
            };
            let mesh = &at.shape.mesh;
            for (edge, sides) in mesh.edges.iter().zip(&mesh.edge_faces) {
                if sides.iter().any(|side| pick.face == Some(*side as usize)) {
                    face.guide.extend(edge.windows(2).map(|p| [project(p[0]), project(p[1])]));
                }
            }
        }
        Ok(face)
    }

    /// The solid that a click at a point of the screen takes, as JSON, and those behind it that the next clicks take ([`View::under`]), or
    /// where its face hides them, Tab alone ([`View::all_under`]); empty when there is none.
    pub fn pick(&self, x: f64, y: f64, px: f64) -> String {
        let hides = !self.views[self.at].dress.bare();
        let (view, parts) = (self.view(), self.shown());
        let under = if hides { view.all_under(parts, [x, y]) } else { view.under(parts, [x, y], px) };
        let Some((pick, behind)) = under.split_first() else { return String::new() };
        let made = self.solids.part(&pick.part).and_then(|made| made.as_ref().ok());
        let faces = pick.face.zip(made).map_or(&[][..], |(face, placed)| &placed.shape.faces[face]);
        json::to_string(&Picked { host: self, pick, faces, behind, hides })
    }

    /// The solids that a window from the first of these corners to the second takes, as a JSON list ([`View::within`]).
    pub fn within(&self, from: [f64; 2], to: [f64; 2]) -> String {
        let [from, to] = [from, to].map(|[x, y]| Point2::new(x, y));
        let found = self.view().within(self.shown(), &Window { from, to });
        json::to_string(&found.iter().map(|(part, place)| Stands { part, place: *place }).collect::<Vec<_>>())
    }

    /// What a command in hand is told of a point of the screen, as JSON: the line of sight there, and the place on a solid no more
    /// than `px` from it.
    pub fn sight(&self, x: f64, y: f64, px: f64) -> String {
        self.sight_but(x, y, px, 0)
    }

    /// The same without the kinds of places left `out` ([`View::caught_but`]).
    pub fn sight_but(&self, x: f64, y: f64, px: f64, out: u32) -> String {
        let caught = self.view().caught_but(self.shown(), [x, y], px, out);
        json::to_string(&Aimed { sight: self.view().sight([x, y]), caught })
    }

    /// The corners of the part at `i` at one of its places, as a JSON list; empty when it has no solid.
    pub fn corners(&self, i: usize, place: PlaceId) -> String {
        let made = self.solids.parts().get(i).and_then(|(_, made)| made.as_ref().ok());
        json::to_string(&made.map(|placed| ludwig_engine::sight::corners(placed, place)).unwrap_or_default())
    }

    /// What the part at `i` stands beside at one of its places, as a JSON list; empty when it has no solid.
    pub fn beside(&mut self, i: usize, place: PlaceId) -> String {
        let part = self.solids.parts().get(i).map(|(id, _)| id.clone());
        let found = part.and_then(|part| self.solids.beside(&part, place).ok()).unwrap_or_default();
        let rows: Vec<Near> = found.iter().map(|b| Near(self, b)).collect();
        json::to_string(&rows)
    }
}

struct Stands<'a> {
    part: &'a PartId,
    place: PlaceId,
}

impl ToJson for Stands<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("place", &self.place.0);
    }
}

struct File(Exchange);

impl ToJson for File {
    fn write(&self, out: &mut Out) {
        out.obj().field("text", &self.0.text).field("left", &self.0.left_out);
    }
}

struct Near<'a>(&'a Host, &'a Beside);

impl ToJson for Near<'_> {
    fn write(&self, out: &mut Out) {
        let Near(host, beside) = self;
        let mut o = out.obj();
        o.field("part", &beside.part.0).field("name", &host.called(&beside.part)).field("place", &beside.place);
        match &beside.how {
            Standing::Apart { distance, .. } => o.field("apart", distance),
            Standing::Touching { .. } => o.field("apart", &0.0),
            Standing::Clashing { volume_mm3 } => o.field("clash", volume_mm3),
            Standing::Unjudged(why) => o.field("unjudged", why),
        };
    }
}

/// What the solids wear in a view.
struct Worn<'a>(&'a Book, &'a Sight);

impl ToJson for Worn<'_> {
    fn write(&self, out: &mut Out) {
        struct One<'a>(&'a Book, &'a Dress, &'a (Said, Colour));
        impl ToJson for One<'_> {
            fn write(&self, out: &mut Out) {
                let One(book, dress, (said, colour)) = self;
                out.obj().field("name", &dress.by.read(book, said)).field("colour", colour);
            }
        }
        let Worn(book, Sight { dress, key, .. }) = self;
        let key: Vec<One> = key.iter().map(|one| One(book, dress, one)).collect();
        out.obj().field("dress", dress).field("key", &key);
    }
}

struct Report<'a> {
    host: &'a Host,
    anew: HashSet<PartId>,
}

impl ToJson for Report<'_> {
    fn write(&self, out: &mut Out) {
        let rows = self.host.solids.parts().iter().filter_map(|(id, made)| {
            let part = self.host.part(id)?;
            let (anew, method) = (self.anew.contains(id), self.host.solids.method());
            Some(Row { host: self.host, id: id.0.clone(), part, anew, method, made })
        });
        let rows: Vec<Row> = rows.collect();
        let eyes: Vec<&String> = self.host.book.live_eyes().map(|eye| &eye.def.name).collect();
        struct Label(String, String);
        impl ToJson for Label {
            fn write(&self, out: &mut Out) {
                out.obj().field("id", &self.0).field("name", &self.1);
            }
        }
        let labels: Vec<Label> = dress::labels(&self.host.book).into_iter().map(|(id, name)| Label(id, name)).collect();
        out.obj().field("parts", &rows).field("views", &eyes).field("labels", &labels);
    }
}

/// One part for the page: its measures and how they were made, apart from whether the solid passed its checks.
struct Row<'a> {
    host: &'a Host,
    id: String,
    part: &'a Part,
    anew: bool,
    method: &'static str,
    made: &'a Result<Placed, Refusal>,
}

/// Another part it is made with, as the page shows it.
struct Other<'a>(&'a Host, &'a With);

impl ToJson for Other<'_> {
    fn write(&self, out: &mut Out) {
        let Other(host, with) = self;
        out.obj().field("by", &with.by).field("part", &with.part.0).field("name", &host.called(&with.part));
    }
}

impl ToJson for Row<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("id", &self.id).field("name", &self.part.def.name).field("anew", &self.anew);
        let role = Fact::Role.of(&self.host.book, self.part, None);
        o.field_if(role.is_some(), "role", &role);
        let with: Vec<Other> = self.part.def.with.iter().map(|w| Other(self.host, w)).collect();
        o.field_if(!with.is_empty(), "with", &with);
        match self.made {
            Ok(Placed { shape, places }) => {
                let m = &shape.measures;
                let size: [f64; 3] = std::array::from_fn(|k| m.max[k] - m.min[k]);
                o.field("places", &places.iter().map(|s| s.id).collect::<Vec<_>>())
                    .field("size", &size)
                    .field("volume", &m.volume_mm3)
                    .field("area", &m.area_mm2)
                    .field("measured", &self.method)
                    .field("checked", &m.verified)
                    .field_if(!shape.apart.is_empty(), "apart", &shape.apart);
            }
            Err(why) => {
                o.field("refused", &why.code).field("why", &why.detail);
            }
        }
    }
}

struct Aimed {
    sight: ludwig_engine::view::Sight,
    caught: Option<(Caught, Vec<[f64; 3]>)>,
}

impl ToJson for Aimed {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("through", &self.sight.through.to_array()).field("eye", &self.sight.eye.to_array());
        o.field("away", &self.sight.away).field("mm_per_px", &self.sight.mm_per_px);
        if let Some((Caught { what, at }, edge)) = &self.caught {
            let what = match what {
                Catch::Corner => "corner",
                Catch::Middle => "middle",
                Catch::Centre => "centre",
                Catch::Edge => "edge",
            };
            o.field("caught", &what).field("at", &at.to_array());
            o.field_if(!edge.is_empty(), "edge", edge);
        }
    }
}

struct Picked<'a> {
    host: &'a Host,
    /// Where the line of sight meets it, and the way out of the solid there.
    pick: &'a Pick,
    /// One name is the face's own; none or several mean it has none.
    faces: &'a [Face],
    behind: &'a [Pick],
    /// Whether the face that is met hides what lies behind it.
    hides: bool,
}

impl Picked<'_> {
    /// An end of a part's own as it is seen where it stands. The ends of a turn, and those another part left, lie any way.
    fn end(&self, end: End) -> &'static str {
        let own = matches!(self.faces, [face] if !matches!(face, Face::Of(..)));
        let part = self.host.part(&self.pick.part).filter(|p| own && matches!(p.def.how, How::Depth(_)));
        match part.and_then(|p| p.def.places.find(self.pick.place)) {
            Some(place) => end.seen(&place.pose.frame),
            None if end == End::Back => "start",
            None => "end",
        }
    }
}

impl ToJson for Picked<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        let Pick { part, place, at, out, .. } = self.pick;
        o.field("part", &part.0).field("name", &self.host.called(part)).field("place", place);
        o.field_if(self.hides, "at", &at.to_array()).field_if(self.hides, "out", &out.to_array());
        let behind: Vec<_> = self.behind.iter().map(|p| Stands { part: &p.part, place: p.place }).collect();
        o.field_if(!behind.is_empty(), if self.hides { "hidden" } else { "behind" }, &behind);
        // A face that another part left is that part's.
        let face = match self.faces {
            [Face::Of(part, face)] => {
                o.field("of", &self.host.called(part));
                Some(&**face)
            }
            [face] => Some(face),
            _ => None,
        };
        match face {
            Some(Face::Start) => o.field("face", &self.end(End::Back)),
            Some(Face::End) => o.field("face", &self.end(End::Front)),
            Some(Face::Side(key)) => o.field("face", &"side").field("item", &key.item.0).field("span", &key.span),
            Some(Face::Inner(_)) => o.field("face", &"inside"),
            Some(Face::Rim(..)) => o.field("face", &"rim"),
            _ => o.field("names", &self.faces.len()),
        };
    }
}
