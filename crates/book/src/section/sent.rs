//! What an engine says of the views it was asked for, as it goes from its module to the session's: JSON, but for the lines of the cuts. A view has
//! thousands of them, and numbers as they lie in memory are read in a tenth of the time of text. Nothing is rounded either way.

use super::{Built, Cut, Line, Loop, Told, body};
use crate::Point2;
use crate::json::{self, Error};
use crate::model::{Body, PartId, PlaceId};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Span};

/// How it begins; text alone begins with a brace.
const PACKED: u8 = 1;
/// The flags of a line.
const HIDDEN: u8 = 1;
const DEEP: u8 = 2;
/// The spans of a path: straight, or an arc either way round.
const STRAIGHT: u8 = 0;
const LEFT: u8 = 1;
const RIGHT: u8 = 2;

impl Built {
    /// For [`Built::of_bytes`].
    pub fn to_bytes(&self) -> Vec<u8> {
        let bare = |cut: &Cut| Cut {
            sheet: cut.sheet.clone(),
            frame: cut.frame,
            loops: Vec::new(),
            lines: Vec::new(),
            why: cut.why.clone(),
        };
        let text = json::to_string(&Told(self, &self.cuts.iter().map(bare).collect::<Vec<_>>()));
        let mut out = Writer(vec![PACKED]);
        out.text(&text);
        for cut in &self.cuts {
            out.count(cut.loops.len());
            for Loop { part, place, path } in &cut.loops {
                out.solid(part, *place);
                out.path(path);
            }
            out.count(cut.lines.len());
            for Line { part, place, faces, hidden, depth, path } in &cut.lines {
                out.solid(part, *place);
                out.count(faces.len());
                faces.iter().for_each(|face| out.text(face));
                out.0.push(if *hidden { HIDDEN } else { 0 } | if depth.is_some() { DEEP } else { 0 });
                depth.iter().for_each(|depth| out.number(*depth));
                out.path(path);
            }
        }
        out.0
    }

    /// Reads that, or the whole as JSON.
    pub fn of_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let short = || Error::new("the answer of the engine is cut short");
        let Some(packed) = bytes.strip_prefix(&[PACKED]) else {
            return json::from_str(
                std::str::from_utf8(bytes).map_err(|_| Error::new("the answer of the engine is no text"))?,
            );
        };
        let mut from = Reader(packed);
        let mut built: Built = json::from_str(from.text().ok_or_else(short)?)?;
        for cut in &mut built.cuts {
            (cut.loops, cut.lines) = from.lines().ok_or_else(short)?;
        }
        Ok(built)
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn count(&mut self, n: usize) {
        self.0.extend_from_slice(&(n as u32).to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.0.extend_from_slice(text.as_bytes());
    }

    fn number(&mut self, n: f64) {
        self.0.extend_from_slice(&n.to_le_bytes());
    }

    fn point(&mut self, at: Point2) {
        self.number(at.x);
        self.number(at.y);
    }

    fn solid(&mut self, part: &PartId, place: PlaceId) {
        self.text(&part.0);
        self.0.extend_from_slice(&place.0.to_le_bytes());
    }

    /// How many spans and then those, or 0 and the JSON of one that has others than lines and arcs, or is a circle.
    fn path(&mut self, path: &Path) {
        if path.circle().is_some() || path.spans().any(|span| matches!(span, Span::Free { .. })) {
            self.count(0);
            return self.text(&json::to_string(&body(path)));
        }
        self.count(path.curves().len());
        self.point(path.start());
        for span in path.spans() {
            if let Span::Arc { center, ccw, .. } = span {
                self.0.push(if ccw { LEFT } else { RIGHT });
                self.point(center);
            } else {
                self.0.push(STRAIGHT);
            }
            self.point(span.to());
        }
    }
}

/// Each is `None` where the bytes end before, or are none of this.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn some(&mut self, n: usize) -> Option<&'a [u8]> {
        let (some, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(some)
    }

    fn byte(&mut self) -> Option<u8> {
        self.some(1)?.first().copied()
    }

    fn whole(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(*self.some(4)?.first_chunk()?))
    }

    fn text(&mut self) -> Option<&'a str> {
        let n = self.whole()? as usize;
        std::str::from_utf8(self.some(n)?).ok()
    }

    fn number(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(*self.some(8)?.first_chunk()?))
    }

    fn point(&mut self) -> Option<Point2> {
        Some(Point2::new(self.number()?, self.number()?))
    }

    fn solid(&mut self) -> Option<(PartId, PlaceId)> {
        Some((PartId(self.text()?.to_owned()), PlaceId(self.whole()?)))
    }

    fn path(&mut self) -> Option<Path> {
        let n = self.whole()?;
        if n == 0 {
            let Ok(Body::Path(line)) = json::from_str(self.text()?) else { return None };
            return Some(line.path);
        }
        let start = self.point()?;
        let span = |_| {
            Some(match self.byte()? {
                STRAIGHT => Span::Line { to: self.point()? },
                way @ (LEFT | RIGHT) => Span::Arc { center: self.point()?, to: self.point()?, ccw: way == LEFT },
                _ => return None,
            })
        };
        let spans = (0..n).map(span).collect::<Option<Vec<_>>>()?;
        Path::new(start, &spans, Tol::RESOLUTION).ok()
    }

    fn lines(&mut self) -> Option<(Vec<Loop>, Vec<Line>)> {
        let n = self.whole()?;
        let mut of_loop = || {
            let (part, place) = self.solid()?;
            Some(Loop { part, place, path: self.path()? })
        };
        let loops = (0..n).map(|_| of_loop()).collect::<Option<_>>()?;
        let n = self.whole()?;
        let mut of_line = || {
            let (part, place) = self.solid()?;
            let n = self.whole()?;
            let faces = (0..n).map(|_| self.text().map(str::to_owned)).collect::<Option<_>>()?;
            let flags = self.byte()?;
            let depth = if flags & DEEP == 0 { None } else { Some(self.number()?) };
            Some(Line { part, place, faces, hidden: flags & HIDDEN != 0, depth, path: self.path()? })
        };
        Some((loops, (0..n).map(|_| of_line()).collect::<Option<_>>()?))
    }
}
