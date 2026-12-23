//! Leaders (F4): a line from an arrow to some words. The older kind is a line alone, its words an entity of their own; the
//! newer one holds several lines and its words, in groups told apart only by the brackets round them.

use super::hatches::drawable;
use super::{DAMAGED, Entity, Record, Why, count, number, placed_at, polyline, sound};
use crate::hatch::Pattern;
use crate::keyed::Keyed;
use crate::model::{Body, Fill, Hatch, Path, Place};
use crate::{Point2, Vec2, placed, scale};
use ludwig_math::tol::Tol;
use ludwig_plane::smooth::smooth;

const LOOSE: &str = " as its lines, which no longer follow what it points at";

/// How long the arrows of the older kind are, in the file's units: by its dimension style, in lower case, or the file's own.
pub(super) struct Heads {
    styles: Keyed<String, f64>,
    usual: f64,
}

impl Heads {
    pub fn of(tables: &[Record], [size, scale]: [Option<&str>; 2]) -> Self {
        let real = |text: Option<&str>| text.and_then(number);
        let usual = long(real(size), real(scale));
        let mut styles = Keyed::new();
        let rows = tables.iter().filter(|r| r.kind() == "DIMSTYLE");
        styles
            .extend(rows.filter_map(|r| Some((r.text(2)?.trim().to_ascii_lowercase(), long(r.real(41), r.real(40))))));
        Heads { styles, usual }
    }

    /// Its own size where it states one, after the word DSTYLE: a number for what is meant, then its value.
    fn size(&self, r: &Record) -> f64 {
        let from = r.0.iter().position(|g| *g == (1000, "DSTYLE")).unwrap_or(r.0.len());
        let own = |of: &str| {
            let pair = r.0[from..].windows(2).find(|w| w[0].0 == 1070 && w[0].1 == of && w[1].0 == 1040)?;
            number(pair[1].1)
        };
        let style = r.text(3).and_then(|name| self.styles.get(&name.trim().to_ascii_lowercase()));
        match own("41") {
            Some(size) => long(Some(size), own("40")),
            None => style.copied().unwrap_or(self.usual),
        }
    }
}

/// An arrow's size times the scale of all sizes, which is 0 where each page sets its own.
fn long(size: Option<f64>, scale: Option<f64>) -> f64 {
    size.unwrap_or(2.5) * scale.filter(|k| *k > 0.0).unwrap_or(1.0)
}

/// The lines of the newer kind that end in one place, in the file's units.
#[derive(Default)]
struct Bunch {
    /// Where they meet, and the short piece after it.
    landing: [Option<f64>; 2],
    along: [f64; 2],
    length: f64,
    lines: Vec<Vec<Point2>>,
}

/// A point more, or the y of the last one.
fn add(line: &mut Vec<Point2>, code: i32, value: f64) {
    match (code, line.last_mut()) {
        (10, _) => line.push(Point2::new(value, 0.0)),
        (_, Some(p)) => p.y = value,
        _ => {}
    }
}

impl Entity<'_> {
    /// A line through `points` of the model from its arrow on, `long` in the file's units, and the arrow.
    fn pointing(&self, points: &[Point2], bent: bool, long: f64) -> Result<Vec<(Body, Place)>, Why> {
        let points: Vec<Point2> = points.iter().map(|p| placed_at(*p, &self.map)).collect::<Result<_, _>>()?;
        if points.len() < 2 {
            return Err(DAMAGED);
        }
        let path = if bent && points.len() > 2 {
            smooth(&points, false, Tol::RESOLUTION)
        } else {
            polyline(&points.iter().map(|p| (*p, 0.0)).collect::<Vec<_>>(), false)
        };
        let width = placed::PAPER * scale::USUAL;
        let mut out = vec![(Body::Path(Path::new(sound(path)?, width)), Place::IDENTITY)];
        let (first, long) = (points[1] - points[0], long * self.map.height());
        // An arrow that would fill half of its first piece is not drawn.
        if long > 0.0 && first.length() >= 2.0 * long {
            let back = first * (long / first.length());
            let side = Vec2::new(-back.y, back.x) * (1.0 / 6.0);
            let base = points[0] + back;
            let fill = Fill::Pattern(Pattern::Solid);
            let boundary = vec![points[0], base + side, base - side];
            // One too small to draw is left out, as the line says it all.
            out.extend(drawable(Hatch { fill, boundary, holes: vec![], spans: vec![], scale: width }).ok());
        }
        Ok(out)
    }

    pub(super) fn leader(&self, heads: &Heads, changed: &mut Keyed<String, usize>) -> Result<Vec<(Body, Place)>, Why> {
        self.r.mirrored()?;
        let mut line = Vec::new();
        for &(code, value) in self.r.0.iter().filter(|g| matches!(g.0, 10 | 20)) {
            add(&mut line, code, number(value).ok_or(DAMAGED)?);
        }
        let long = if self.r.text(71).is_some() && self.r.int(71) == 0 { 0.0 } else { heads.size(self.r) };
        let out = self.pointing(&line, self.r.int(72) == 1, long)?;
        count(changed, self.r, LOOSE);
        Ok(out)
    }

    /// The newer kind: its words, then its lines.
    pub(super) fn leaders(&self, changed: &mut Keyed<String, usize>) -> Result<Vec<(Body, Place)>, Why> {
        let all = self.r.0;
        let from = all.iter().position(|g| g.0 == 300).ok_or(DAMAGED)? + 1;
        let to = from + all[from..].iter().position(|g| g.0 == 301).ok_or(DAMAGED)?;
        let common = Record(&all[to..]);
        // What a group means depends on the brackets it is in: the words' own, a bunch's, one line's.
        let mut words = vec![all[0]];
        let (mut bunches, mut long, mut deep): (Vec<Bunch>, f64, u8) = (Vec::new(), 0.0, 0);
        let [mut worded, mut block] = [false; 2];
        for &(code, value) in &all[from..to] {
            let real = || number(value).ok_or(DAMAGED);
            match (deep, code, bunches.last_mut()) {
                (0, 302, _) => {
                    bunches.push(Bunch::default());
                    deep = 1;
                }
                (1, 303, _) => deep = 0,
                (1, 304, Some(b)) => {
                    b.lines.push(Vec::new());
                    deep = 2;
                }
                (2, 305, _) => deep = 1,
                (2, 10 | 20, Some(b)) => add(b.lines.last_mut().ok_or(DAMAGED)?, code, real()?),
                (1, 10, Some(b)) => b.landing[0] = Some(real()?),
                (1, 20, Some(b)) => b.landing[1] = Some(real()?),
                (1, 11, Some(b)) => b.along[0] = real()?,
                (1, 21, Some(b)) => b.along[1] = real()?,
                (1, 40, Some(b)) => b.length = real()?,
                (0, 140, _) => long = real()?,
                (0, 290, _) => worded = value == "1",
                (0, 296, _) => block = value == "1",
                // As a paragraph has them: the words, their height, corner, direction, column and pitch.
                (0, 304, _) => words.push((1, value)),
                (0, 41, _) => words.push((40, value)),
                (0, 12, _) => words.push((10, value)),
                (0, 22, _) => words.push((20, value)),
                (0, 13, _) => words.push((11, value)),
                (0, 23, _) => words.push((21, value)),
                (0, 171, _) => words.push((71, value)),
                (0, 43, _) => words.push((41, value)),
                (0, 45, _) => words.push((44, value)),
                _ => {}
            }
        }

        let mut out = Vec::new();
        if worded {
            out = Entity { r: &Record(&words), parts: vec![], map: self.map }.paragraph(changed)?;
        }
        let (kind, stepped) = (common.int(170), common.int(291) != 0);
        for bunch in bunches.iter().filter(|_| kind != 0) {
            let Bunch { landing: [Some(x), Some(y)], along, length, lines } = bunch else { return Err(DAMAGED) };
            let landing = Point2::new(*x, *y);
            let end = landing + Vec2::new(along[0], along[1]) * *length;
            for line in lines {
                let mut line = line.clone();
                if stepped && kind == 1 {
                    line.push(landing);
                }
                line.push(end);
                out.extend(self.pointing(&line, kind == 2, long)?);
            }
        }
        if out.is_empty() {
            return Err(super::words::EMPTY);
        }
        count(changed, self.r, LOOSE);
        if block {
            count(changed, self.r, " without the block at its end");
        }
        Ok(out)
    }
}
