//! The book's solids as one STEP file, for any other program that works with solids. A part keeps its name and its places,
//! and each face is called by what made it, as the 3D view says it.

use ludwig_book::model::{Book, Definition, PartId};
use ludwig_geometry::placement::Placement;

use crate::region::Refusal;
use crate::solids::{Face, Solids};

/// A file, and why each part that is not in it was left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Exchange {
    pub text: String,
    pub left_out: Vec<String>,
}

/// What a face is called in the file: `start`, `end`, `edge 3`, `hole 2, edge 1`, and after another part's name what that part
/// left. The numbers are the drawing's own, so a face keeps its name while its curve does.
fn called(book: &Book, def: Option<&Definition>, face: &Face) -> String {
    match face {
        Face::Start => "start".into(),
        Face::End => "end".into(),
        Face::Side(key) => {
            let edge = format!("edge {}", key.span + 1);
            match def.and_then(|d| d.holes.iter().position(|hole| *hole == key.item)) {
                Some(hole) => format!("hole {}, {edge}", hole + 1),
                None => edge,
            }
        }
        Face::Inner(face) => format!("inside of {}", called(book, def, face)),
        Face::Rim(end, side) => format!("rim of {}, {}", called(book, def, end), called(book, def, side)),
        Face::Of(part, face) => {
            let def = book.part(part).map(|p| &p.def);
            format!("{}: {}", def.map_or(&part.0, |d| &d.name), called(book, def, face))
        }
    }
}

/// A part, what it and each of its faces are called, and where it stands.
pub(crate) type Row = (PartId, String, Vec<String>, Vec<Placement>);

impl Solids {
    /// Every part that has a solid, everywhere it stands, as one file. `book` is the one last followed, and `when` the time as
    /// `2026-12-23T12:00:00`, or nothing.
    pub fn step(&mut self, book: &Book, when: &str) -> Result<Exchange, Refusal> {
        let (mut rows, mut left_out) = (vec![], vec![]);
        for (id, made) in self.parts() {
            let def = book.part(id).map(|p| &p.def);
            let name = def.map_or(&id.0, |d| &d.name);
            match made {
                Err(why) => left_out.push(why.detail.clone()),
                Ok(placed) if placed.places.is_empty() => left_out.push(format!("{name}: it stands nowhere")),
                Ok(placed) => {
                    let only = |f: &Vec<Face>| match &f[..] {
                        [face] => called(book, def, face),
                        _ => String::new(),
                    };
                    let faces: Vec<String> = placed.shape.faces.iter().map(only).collect();
                    let places = placed.places.iter().map(|(_, at)| *at).collect();
                    rows.push((id.clone(), name.clone(), faces, places));
                }
            }
        }
        if rows.is_empty() {
            return Err(Refusal::new("no_solid", "there is no solid to write"));
        }
        let text = self.written(&book.project, when, &rows)?;
        Ok(Exchange { text, left_out })
    }
}
