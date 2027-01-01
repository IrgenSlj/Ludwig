//! The faces where a section cuts the solids, in the model (V400), for 3D to lay on a view that the same plane cuts open: the lines and
//! hatches of the section's own drawing, and the ground they lie on in triangles.

use super::Painted;
use super::fill::filled;
use crate::Point2;
use crate::frame::Frame;
use crate::model::{Anchor, Body, Book, SheetId};
use crate::outline;
use crate::section;

/// What the section shows of its cut, little endian: how many corners its triangles have, a `u32`, x, y, z of each in `f32`, then its lines
/// and hatches as [`Painted::bytes`] has them. `None` where that sheet cuts nothing.
pub fn section(book: &Book, id: &SheetId) -> Option<Vec<u8>> {
    let sheet = book.sheet(id).filter(|s| !s.head.meta.deleted && section::cuts(&s.head).is_some())?;
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return None };
    // One loop in another of the same solid is a hole in it.
    let mut solids: Vec<(&str, Vec<Vec<Point2>>)> = Vec::new();
    for item in sheet.live() {
        let (Some(solid), Body::Path(line)) = (section::cut_solid(item), &item.body) else { continue };
        let ring = outline::points(&line.path);
        match solids.iter_mut().find(|(of, _)| *of == solid) {
            Some((_, rings)) => rings.push(ring),
            None => solids.push((solid, vec![ring])),
        }
    }
    let triangles: Vec<_> = solids.iter().flat_map(|(_, rings)| filled(rings)).collect();
    let corners = corners(frame, &triangles);
    let mut drawn = Painted::default();
    drawn.add(book, frame, sheet.live().filter(|i| section::lies_on_cut(i)));
    let mut out = ((corners.len() / 3) as u32).to_le_bytes().to_vec();
    out.extend(corners.into_iter().flat_map(f32::to_le_bytes));
    out.extend(drawn.bytes());
    Some(out)
}

fn corners(frame: &Frame, triangles: &[[Point2; 3]]) -> Vec<f32> {
    let mut out = Vec::with_capacity(triangles.len() * 9);
    for corners in triangles {
        if let [Some(a), Some(b), Some(c)] = corners.map(|p| frame.to_world(p)) {
            out.extend([a, b, c].iter().flat_map(|p| [p.x as f32, p.y as f32, p.z as f32]));
        }
    }
    out
}
