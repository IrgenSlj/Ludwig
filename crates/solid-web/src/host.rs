//! What the exports do: one book's solids and the views of them that share the window, with the answers in the forms a page reads. Facts go
//! out as JSON, and what a graphics buffer takes as bytes.

use ludwig_book::eye::Stand;
use ludwig_book::json::{self, Out, ToJson};
use ludwig_book::model::{Book, Definition, PartId, PlaceId, With};
use ludwig_engine::beside::{Beside, Standing};
use ludwig_engine::exchange::Exchange;
use ludwig_engine::solids::{Face, Placed, Solids};
use ludwig_engine::view::{From, View};
use ludwig_kernel::SolidKernel;

pub struct Host {
    solids: Solids,
    /// What each live part is called and made with, by the solids' order first and the ones seen only in others after them.
    names: Vec<(PartId, Definition)>,
    /// The kept views: what each is called and where it stands.
    eyes: Vec<(String, Stand)>,
    /// The parts built anew that no report has told of yet: a cut follows the book too.
    anew: Vec<PartId>,
    /// The last question [`Host::cut`] was asked, and its answer.
    cut: (Vec<u8>, String),
    /// A view for each 3D part of the window, by the number the page gives it, and the one that is moved and read now.
    views: Vec<View>,
    at: usize,
}

impl Default for Host {
    fn default() -> Self {
        let solids = Solids::new(Box::new(SolidKernel::default()));
        Self {
            solids,
            names: Vec::new(),
            eyes: Vec::new(),
            anew: Vec::new(),
            cut: Default::default(),
            views: vec![View::new(1.0, 1.0)],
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
    Fit,
    /// To a place, all of the solids in sight.
    Stand(From),
    /// To the kept view at a place in the report's list.
    Kept(usize),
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
            _ => return None,
        })
    }
}

/// More than a window and the set-up it goes back to can show.
const MOST_VIEWS: usize = 16;

impl Host {
    /// Moves, reads and picks in view `i` from now on; a number that was not used yet is a new view. The solids are the same
    /// ones in each.
    pub fn look(&mut self, i: usize) {
        self.at = i.min(MOST_VIEWS - 1);
        if self.views.len() <= self.at {
            self.views.resize(self.at + 1, View::new(1.0, 1.0));
        }
    }

    fn view(&self) -> &View {
        &self.views[self.at]
    }

    /// Follows the book in `text` (`Book::of_parts` is enough of it): the parts as JSON, which were built anew, and the names of the kept views. A
    /// book that does not read leaves the solids as they were.
    pub fn follow(&mut self, text: &[u8]) -> Result<String, String> {
        self.read(text)?;
        let anew = std::mem::take(&mut self.anew);
        Ok(json::to_string(&Report { host: self, anew }))
    }

    /// The sections of the book in `text`, cut, as JSON (`ludwig_book::section::Cut`). The same book again gives the same
    /// answer at once.
    pub fn cut(&mut self, text: &[u8]) -> Result<&str, String> {
        if self.cut.0 != text {
            let book = self.read(text)?;
            self.cut = (text.to_vec(), json::to_string(&self.solids.cuts(&book)));
        }
        Ok(&self.cut.1)
    }

    /// The solids of the book in `text` as a STEP file made at `when`, as JSON: the file's `text`, and why each part `left` out is.
    pub fn step(&mut self, when: &str, text: &[u8]) -> Result<String, String> {
        let book = self.read(text)?;
        let made = self.solids.step(&book, when).map_err(|why| why.detail)?;
        Ok(json::to_string(&File(made)))
    }

    fn read(&mut self, text: &[u8]) -> Result<Book, String> {
        let text = std::str::from_utf8(text).map_err(|_| "the book is not UTF-8 text".to_owned())?;
        let book = Book::from_json(text).map_err(|e| e.to_string())?;
        for part in self.solids.follow(&book) {
            if !self.anew.contains(&part) {
                self.anew.push(part);
            }
        }
        let named = |id: &PartId| book.part(id).map(|p| (p.id(), p.def.clone()));
        let seen = |id: &PartId| self.solids.part(id).is_some();
        let hidden = book.parts.iter().filter(|p| !p.meta.deleted && !seen(&p.id()));
        let hidden: Vec<PartId> = hidden.map(|p| p.id()).collect();
        self.names = self.solids.parts().iter().map(|(id, _)| id).chain(&hidden).filter_map(named).collect();
        self.eyes = book.live_eyes().map(|e| (e.def.name.clone(), e.def.stand)).collect();
        Ok(book)
    }

    fn called<'a>(&'a self, id: &'a PartId) -> &'a str {
        self.names.iter().find(|(part, _)| part == id).map_or(&id.0, |(_, def)| &def.name)
    }

    /// Where the view stands now, as JSON (`ludwig_book::eye::Stand`), for the book to keep.
    pub fn stand(&self) -> String {
        json::to_string(&self.view().kept())
    }

    /// The mesh of the part at `i`, little endian: how many corners, triangle indices and line ends it has, each a
    /// `u32`; the corners, each a place and a normal in `f32`; the indices, `u32`; the edges' line ends, `f32`.
    pub fn mesh(&self, i: usize) -> Vec<u8> {
        let Some((_, Ok(Placed { shape, .. }))) = self.solids.parts().get(i) else { return Vec::new() };
        let mesh = &shape.mesh;
        // Where the halves of a round side join nothing is to be seen.
        let shown = |e: &usize| mesh.edge_faces.get(*e).is_none_or(|[a, b]| !shape.one_curve(*a as usize, *b as usize));
        let edges = (0..mesh.edges.len()).filter(shown).map(|e| &mesh.edges[e]);
        let lines: Vec<[f32; 3]> = edges.flat_map(|e| e.windows(2).flatten().copied()).collect();
        let counts = [mesh.positions.len(), mesh.triangles.len() * 3, lines.len()].map(|n| n as u32);
        let corners = mesh.positions.iter().zip(&mesh.normals).flat_map(|(p, n)| p.iter().chain(n));
        let whole = counts.iter().map(|n| n.to_le_bytes());
        let floats = corners.map(|x| x.to_le_bytes());
        let indices = mesh.triangles.iter().flatten().map(|i| i.to_le_bytes());
        whole.chain(floats).chain(indices).chain(lines.iter().flatten().map(|x| x.to_le_bytes())).flatten().collect()
    }

    pub fn turn(&mut self, by: Move) {
        let (view, parts) = (&mut self.views[self.at], self.solids.parts());
        match by {
            Move::Orbit { dx, dy } => view.orbit(dx, dy),
            Move::Pan { dx, dy } => view.pan(dx, dy),
            Move::Zoom { x, y, by } => view.zoom([x, y], by),
            Move::Resize { width, height } => view.resize(width, height),
            Move::Fit => view.fit(parts),
            Move::Stand(at) => view.stand(at, parts),
            Move::Kept(i) => {
                if let Some((_, stand)) = self.eyes.get(i) {
                    view.look_from(stand);
                }
            }
        }
    }

    /// What to paint each place of each part with, in order, little endian: the 16 numbers to clip space by columns,
    /// then the way to the eye, then the 16 numbers to the ground under it, `f32`. After them all the origin's mark, four
    /// line ends of three numbers, and 1 where the shade on the ground is seen, else 0.
    pub fn looks(&self) -> Vec<u8> {
        let looks = self.view().looks(self.solids.parts());
        let numbers = looks.iter().flatten().flat_map(|look| look.clip.iter().chain(&look.eye).chain(&look.foot));
        let cross = self.view().cross(self.solids.parts());
        let above = f32::from(u8::from(self.view().from_above()));
        numbers.chain(cross.iter().flatten()).chain([&above]).flat_map(|x| x.to_le_bytes()).collect()
    }

    /// The face under a point of the screen, as JSON; empty when there is none.
    pub fn pick(&self, x: f64, y: f64) -> String {
        let parts = self.solids.parts();
        let Some(pick) = self.view().pick(parts, [x, y]) else { return String::new() };
        let at = parts.iter().position(|(id, _)| *id == pick.part).expect("the pick is one of the parts");
        let shape = parts[at].1.as_ref().map(|placed| &placed.shape).expect("a picked part has a solid");
        let (mesh, faces) = (&shape.mesh, &shape.faces[pick.face]);
        // A round side is lit whole: its parts follow one another.
        let (mut first, mut last) = (pick.face, pick.face);
        while first > 0 && shape.one_curve(first - 1, pick.face) {
            first -= 1;
        }
        while shape.one_curve(last + 1, pick.face) {
            last += 1;
        }
        let start = |face: usize| mesh.face_starts.get(face).map_or(mesh.triangles.len(), |t| *t as usize) * 3;
        let (from, to) = (start(first), start(last + 1));
        json::to_string(&Picked { host: self, part: &pick.part, place: pick.place, from, to, faces })
    }

    /// What the part at `i` stands beside at one of its places, as a JSON list; empty when it has no solid.
    pub fn beside(&mut self, i: usize, place: PlaceId) -> String {
        let part = self.solids.parts().get(i).map(|(id, _)| id.clone());
        let found = part.and_then(|part| self.solids.beside(&part, place).ok()).unwrap_or_default();
        let rows: Vec<Near> = found.iter().map(|b| Near(self, b)).collect();
        json::to_string(&rows)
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

struct Report<'a> {
    host: &'a Host,
    anew: Vec<PartId>,
}

impl ToJson for Report<'_> {
    fn write(&self, out: &mut Out) {
        let rows = self.host.solids.parts().iter().zip(&self.host.names);
        let rows = rows.map(|((id, made), (_, def))| {
            let (anew, method) = (self.anew.contains(id), self.host.solids.method());
            Row { host: self.host, id: id.0.clone(), def, anew, method, made }
        });
        let rows: Vec<Row> = rows.collect();
        let eyes: Vec<&String> = self.host.eyes.iter().map(|(name, _)| name).collect();
        out.obj().field("parts", &rows).field("views", &eyes);
    }
}

/// One part for the page: its measures and how they were made, apart from whether the solid passed its checks.
struct Row<'a> {
    host: &'a Host,
    id: String,
    def: &'a Definition,
    anew: bool,
    method: &'static str,
    made: &'a Result<Placed, ludwig_engine::Refusal>,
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
        o.field("id", &self.id).field("name", &self.def.name).field("anew", &self.anew);
        let about = &self.def.about;
        o.field_if(about.role.is_some(), "role", &about.role).field_if(
            !about.props.0.is_empty(),
            "props",
            &about.props,
        );
        let with: Vec<Other> = self.def.with.iter().map(|w| Other(self.host, w)).collect();
        o.field_if(!with.is_empty(), "with", &with);
        match self.made {
            Ok(Placed { shape, places }) => {
                let m = &shape.measures;
                let size: [f64; 3] = std::array::from_fn(|k| m.max[k] - m.min[k]);
                o.field("places", &places.iter().map(|(id, _)| *id).collect::<Vec<_>>())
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

struct Picked<'a> {
    host: &'a Host,
    part: &'a PartId,
    place: PlaceId,
    /// The face's triangles, from one index of the mesh to before another, to paint it picked.
    from: usize,
    to: usize,
    /// One name is the face's own; none or several mean it has none.
    faces: &'a [Face],
}

impl ToJson for Picked<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("part", &self.part.0).field("name", &self.host.called(self.part)).field("place", &self.place);
        o.field("from", &self.from).field("to", &self.to);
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
            Some(Face::Start) => o.field("face", &"start"),
            Some(Face::End) => o.field("face", &"end"),
            Some(Face::Side(key)) => o.field("face", &"side").field("item", &key.item.0).field("span", &key.span),
            Some(Face::Inner(_)) => o.field("face", &"inside"),
            Some(Face::Rim(..)) => o.field("face", &"rim"),
            _ => o.field("names", &self.faces.len()),
        };
    }
}
