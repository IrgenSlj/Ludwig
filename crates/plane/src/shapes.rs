//! Closed shapes taken together: what two or more cover, what one has beyond the others, what they share, and a region with
//! islands made wider or narrower (F2). All of it is one arrangement and a rule on how often each path runs round a face.
//!
//! The page asks these of its analysis module, which alone links the arrangement ([`ask`], [`serve`]); the answer is read by
//! [`crate::offset::answer`].

use crate::bytes::{self, Reader};
use crate::curve::{Circle, Curve};
use crate::edge::outside;
use crate::graph::arrange;
use crate::offset::{Fault, Join, inset, page, raw, resolved, whole, winds};
use crate::path::Path;
use ludwig_math::tol::Tol;
use std::ops::Range;

/// What is asked of closed paths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// What any of them covers.
    Union,
    /// What the first covers and no other does.
    Subtract,
    /// What all of them cover.
    Intersect,
    /// The region whose outline is the first and whose islands are the others, `out` wider on every side; narrower below 0.
    Offset { out: f64, join: Join },
}

/// The outlines of what is asked, counter-clockwise and with what they cover on their left, then its holes, clockwise; a
/// full circle always runs its one way. The paths are closed, and may run either way.
pub fn shape(paths: &[Path], how: How, tol: Tol) -> Result<Vec<Path>, Fault> {
    for path in paths {
        winds(path, tol)?;
    }
    match how {
        How::Offset { out, join } if out.abs() <= tol.mm() => made(paths, How::Offset { out: 0.0, join }, tol),
        How::Offset { out, join } => resolved(out, tol, |out| made(paths, How::Offset { out, join }, tol)),
        _ => made(paths, how, tol),
    }
}

fn made(paths: &[Path], how: How, tol: Tol) -> Result<Vec<Path>, Fault> {
    let mut curves: Vec<Curve> = Vec::new();
    let mut of: Vec<(Range<usize>, Option<Circle>)> = Vec::with_capacity(paths.len());
    for (i, path) in paths.iter().enumerate() {
        let from = curves.len();
        let made = if let How::Offset { out, join } = how {
            // The region lies on the left of its outline run counter-clockwise, and of its islands run clockwise.
            let left = if i == 0 { outside(path) } else { -outside(path) };
            let d = left * out;
            match inset(path, d, tol).unwrap_or_else(|| raw(path, d, join, tol)) {
                // An island the region has closed over bounds it no more.
                Err(Fault::Collapsed) if i > 0 => continue,
                made => (made?, left > 0.0),
            }
        } else {
            (path.clone(), false)
        };
        curves.extend_from_slice(made.0.curves());
        if made.1 {
            curves[from..].reverse();
            curves[from..].iter_mut().for_each(|c| *c = c.reversed());
        }
        of.push((from..curves.len(), made.0.circle()));
    }
    let g = arrange(&curves, tol)?;
    let kept: Vec<bool> = if let How::Offset { .. } = how {
        g.windings(&curves).into_iter().map(|w| w > 0).collect()
    } else {
        let covers = |(r, _): &(Range<usize>, _)| g.windings_of(&curves, |c| r.contains(&c));
        let each: Vec<Vec<i32>> = of.iter().map(covers).collect();
        let inside = |f: usize| {
            let on = |w: &Vec<i32>| w[f] != 0;
            match how {
                How::Union => each.iter().any(on),
                How::Subtract => on(&each[0]) && !each[1..].iter().any(on),
                _ => each.iter().all(on),
            }
        };
        (0..g.faces.len()).map(inside).collect()
    };
    let (mut outlines, mut holes) = (Vec::new(), Vec::new());
    for cycle in g.outline_of(|f| kept[f]) {
        let made = whole(&g, &cycle, true, tol)?;
        // Counter-clockwise it has what it bounds inside.
        let hole = outside(&made) > 0.0;
        let along = |r: &Range<usize>| cycle.iter().all(|h| g.edges[h / 2].sources.iter().any(|s| r.contains(s)));
        let circle = of.iter().find_map(|(r, circle)| circle.filter(|_| along(r)));
        let made = circle.map_or(Ok(made), |c| Path::from_circle(c, tol))?;
        if hole { holes.push(made) } else { outlines.push(made) }
    }
    if outlines.is_empty() {
        return Err(Fault::Collapsed);
    }
    outlines.append(&mut holes);
    Ok(outlines)
}

/// The bytes' version, and the mark of a question about shapes.
const VERSION: u8 = 4;

/// The question for [`serve`]: [`shape`] with these arguments.
pub fn ask(paths: &[Path], how: How, tol: Tol) -> Vec<u8> {
    let mut w = vec![VERSION];
    bytes::num(&mut w, tol.mm());
    match how {
        How::Union => w.push(0),
        How::Subtract => w.push(1),
        How::Intersect => w.push(2),
        How::Offset { out, join } => {
            w.push(3);
            bytes::num(&mut w, out);
            page::join_to(&mut w, join);
        }
    }
    bytes::count(&mut w, paths.len());
    paths.iter().for_each(|path| bytes::path(&mut w, path));
    w
}

/// Answers a question from [`ask`]. `None` for a question that is not about shapes; one it cannot read gets no bytes.
pub fn serve(question: &[u8]) -> Option<Vec<u8>> {
    (question.first() == Some(&VERSION)).then(|| read(&question[1..]).map_or_else(Vec::new, page::reply))
}

fn read(question: &[u8]) -> Option<Result<Vec<Path>, Fault>> {
    let mut r = Reader::new(question);
    let tol = Tol::new(r.num()?)?;
    let how = match r.byte()? {
        0 => How::Union,
        1 => How::Subtract,
        2 => How::Intersect,
        3 => How::Offset { out: r.num()?, join: page::join_of(&mut r)? },
        _ => return None,
    };
    let paths = r.list(|r| r.path(tol))?;
    r.done(())?;
    Some(shape(&paths, how, tol))
}
