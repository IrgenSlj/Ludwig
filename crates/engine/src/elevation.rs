//! The lines of an elevation (K4): the parts where they stand, seen from a plane, each line with the names of the faces it
//! lies between. They are made again only when a solid, where it stands or the plane has changed.

use ludwig_book::frame::Frame;
use ludwig_book::model::{PartId, PlaceId, SheetId};
use ludwig_book::section::Line;
use ludwig_book::veil::Laid;
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{LaidLine, SeenLine};
use ludwig_geometry::placement::Placement;
use ludwig_math::area::Span as Course;
use ludwig_math::effort::Effort;
use ludwig_math::free::Way;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Span};

use ludwig_book::Point2;

use crate::region::Refusal;
use crate::runs::runs;
use crate::solids::{Drawn, Face, Out, Solids};

impl Solids {
    pub(crate) fn elevation(
        &mut self,
        sheet: &SheetId,
        frame: &Frame,
        out: &Out,
        effort: &mut Effort,
    ) -> Option<Result<Vec<Line>, Refusal>> {
        let mut from = (*frame, self.standing());
        for (part, _, places) in &mut from.1 {
            places.iter_mut().for_each(|s| s.hidden |= out.has(part, s.id));
        }
        if let Some(was) = self.elevations.get(sheet)
            && was.from == from
        {
            return Some(was.lines.clone());
        }
        let seen = view(frame).and_then(|view| self.seen(&from.1, &view, effort)).transpose()?;
        let lines = seen.and_then(|seen| {
            let lines = seen.iter().map(|(of, place, l)| self.line(&from.1[*of].0, *place, l));
            Ok(runs(lines.collect::<Result<_, _>>()?))
        });
        self.looks += 1;
        self.elevations.insert(sheet.clone(), Drawn { from, look: self.looks, lines: lines.clone() });
        Some(lines)
    }

    /// What of each line lies behind the solids in its view, as that view was last made.
    pub(crate) fn behind(&mut self, lines: &[(SheetId, Laid)]) -> Vec<Vec<[f64; 2]>> {
        let of = |lines: &[(SheetId, Laid)]| {
            let none = || vec![Vec::new(); lines.len()];
            let Some(Drawn { from: (frame, standing), lines: Ok(_), .. }) = self.elevations.get(&lines[0].0) else {
                return none();
            };
            let (Ok(view), Some(eye), standing) = (view(frame), frame.high(), standing.clone()) else {
                return none();
            };
            let spans: Vec<Vec<LaidLine>> = lines.iter().map(|(_, laid)| spans(laid, eye)).collect();
            let mut away = self.covered(&standing, &view, &spans.concat()).into_iter();
            spans.iter().map(|line| whole(away.by_ref().take(line.len()))).collect()
        };
        lines.chunk_by(|a, b| a.0 == b.0).flat_map(of).collect()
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

/// The spans of a line as the kernel takes them, `eye` being how high the plane of the view lies.
fn spans(laid: &Laid, eye: f64) -> Vec<LaidLine> {
    let mut at = laid.path.start();
    let depth = laid.high.map(|high| high - eye);
    let span = |span: Span| {
        let ends = [at, span.to()];
        at = span.to();
        let course = match span {
            Span::Line { .. } => Course::Line,
            Span::Arc { center, ccw, .. } => Course::Arc { center, ccw },
            Span::Free { way, .. } => Course::Free { way },
        };
        LaidLine { ends, course, depth }
    };
    laid.path.spans().map(span).collect()
}

/// What is told of the spans of a line, one after the other, told of the whole: 2.5 is halfway along the third.
fn whole(spans: impl Iterator<Item = Vec<[f64; 2]>>) -> Vec<[f64; 2]> {
    let mut all: Vec<[f64; 2]> = Vec::new();
    for (i, away) in spans.enumerate() {
        for [from, to] in away.into_iter().map(|s| s.map(|t| t + i as f64)) {
            match all.last_mut() {
                Some(last) if last[1] == from => last[1] = to,
                _ => all.push([from, to]),
            }
        }
    }
    all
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
