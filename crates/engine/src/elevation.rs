//! The lines of an elevation (K4): the parts where they stand, seen from a plane, each line with the names of the faces it
//! lies between. They are made again only when a solid, where it stands or the plane has changed.

use ludwig_book::frame::Frame;
use ludwig_book::model::{PartId, PlaceId, SheetId};
use ludwig_book::section::Line;
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::SeenLine;
use ludwig_geometry::placement::Placement;
use ludwig_math::area::Span as Course;
use ludwig_math::free::Way;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Span};

use ludwig_book::Point2;

use crate::region::Refusal;
use crate::runs::runs;
use crate::solids::{Face, Solids};

impl Solids {
    pub(crate) fn elevation(&mut self, sheet: &SheetId, frame: &Frame) -> Result<Vec<Line>, Refusal> {
        let from = (*frame, self.standing());
        if let Some((was, lines)) = self.elevations.get(sheet)
            && *was == from
        {
            return lines.clone();
        }
        let lines = view(frame).and_then(|view| {
            let seen = self.seen(&from.1, &view)?;
            let lines = seen.iter().map(|(of, place, l)| self.line(&from.1[*of].0, *place, l));
            Ok(runs(lines.collect::<Result<_, _>>()?))
        });
        self.elevations.insert(sheet.clone(), (from, lines.clone()));
        lines
    }

    /// The line, and whether it lies on a side that is made in more pieces than the halves of a round one.
    fn line(&self, part: &PartId, place: PlaceId, l: &SeenLine) -> Result<(Line, bool), Refusal> {
        let shape = self.part(part).and_then(|p| p.as_ref().ok()).map(|p| &p.shape);
        let called = |f: usize| shape.and_then(|s| s.faces.get(f)?.first()).map_or_else(|| "?".into(), called);
        let mut faces = l.faces.map(called).to_vec();
        ludwig_math::sorted::sort_by(&mut faces, Ord::cmp);
        faces.dedup();
        let path = path(l).ok_or_else(|| Refusal::new("no_path", "a line of the view is too short to draw"))?;
        let in_pieces = shape.is_some_and(|s| l.faces.iter().any(|f| s.pieces_of(*f) > 2));
        Ok((Line { part: part.clone(), place, faces, hidden: l.hidden, depth: l.depth, path }, in_pieces))
    }
}

/// The plane as the kernel takes it, its z to the eye.
fn view(frame: &Frame) -> Result<Placement, Refusal> {
    let Frame::Plane { origin, u, v } = *frame else {
        return Err(Refusal::new("not_a_plane", "an elevation is seen on a plane"));
    };
    let [o, x, y] = [[origin.x, origin.y, origin.z], [u.x, u.y, u.z], [v.x, v.y, v.z]].map(DVec3::from_array);
    Placement::from_axes(x, y, x.cross(y), o).map_err(|e| Refusal::new(e.code(), e.to_string()))
}

/// What a face is called in a line's id: `start`, `end`, the curve that swept it as `item.span`, `in/` and a face it runs along
/// inside, or an end and a face with the rim between them, after the part it came
/// from and a colon when that is another.
fn called(face: &Face) -> String {
    match face {
        Face::Start => "start".into(),
        Face::End => "end".into(),
        Face::Side(curve) => format!("{}.{}", curve.item.0, curve.span),
        Face::Inner(face) => format!("in/{}", called(face)),
        Face::Rim(end, side) => format!("{}/{}", called(end), called(side)),
        Face::Of(part, face) => format!("{}:{}", part.0, called(face)),
    }
}

/// The line from its left end, or its lower one, however the kernel runs it, so that what is measured on it stays.
fn path(l: &SeenLine) -> Option<Path> {
    let on = |p: Point2| Point2::new(p.x + 0.0, p.y + 0.0); // no zero below zero
    let [a, b] = l.ends.map(on);
    let turned = b.x.total_cmp(&a.x).then(b.y.total_cmp(&a.y)).is_lt();
    let (from, to) = if turned { (b, a) } else { (a, b) };
    let span = match if turned { l.course.reversed() } else { l.course } {
        Course::Line => Span::Line { to },
        Course::Arc { center, ccw } => Span::Arc { center: on(center), to, ccw },
        Course::Free { way: Way::Ellipse { center, long, ratio, ccw } } => {
            Span::Free { way: Way::Ellipse { center: on(center), long, ratio, ccw }, to }
        }
        Course::Free { way } => Span::Free { way, to },
    };
    Path::new(from, &[span], Tol::RESOLUTION).ok()
}
