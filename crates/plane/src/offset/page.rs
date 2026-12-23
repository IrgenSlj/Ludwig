//! The offset as a question to the page's analysis module, which alone links the arrangement (`docs/PLANE.md` 11.4a),
//! and its answer: the native offset to the bit.

use super::{Fault, Join, path};
use crate::bytes::{self, Reader};
use crate::path::Path;
use ludwig_math::tol::Tol;

/// The bytes' version, and the mark of an offset question.
const VERSION: u8 = 3;

/// The question for [`serve`]: [`path`] with these arguments.
pub fn ask(source: &Path, d: f64, join: Join, tol: Tol) -> Vec<u8> {
    let mut w = vec![VERSION];
    bytes::num(&mut w, tol.mm());
    bytes::num(&mut w, d);
    join_to(&mut w, join);
    bytes::path(&mut w, source);
    w
}

/// The bytes of a join.
pub(crate) fn join_to(w: &mut Vec<u8>, join: Join) {
    match join {
        Join::Round => w.push(0),
        Join::Miter { limit } => {
            w.push(1);
            bytes::num(w, limit);
        }
        Join::Bevel => w.push(2),
    }
}

pub(crate) fn join_of(r: &mut Reader) -> Option<Join> {
    Some(match r.byte()? {
        0 => Join::Round,
        1 => Join::Miter { limit: r.num()? },
        2 => Join::Bevel,
        _ => return None,
    })
}

/// Answers a question from [`ask`]. `None` for a question that is not about an offset; one it cannot read gets no
/// bytes.
pub fn serve(question: &[u8]) -> Option<Vec<u8>> {
    (question.first() == Some(&VERSION)).then(|| read(&question[1..]).map_or_else(Vec::new, reply))
}

fn read(question: &[u8]) -> Option<Result<Vec<Path>, Fault>> {
    let mut r = Reader::new(question);
    let tol = Tol::new(r.num()?)?;
    let d = r.num()?;
    let join = join_of(&mut r)?;
    let source = r.path(tol)?;
    r.done(())?;
    Some(path(&source, d, join, tol))
}

pub(crate) fn reply(made: Result<Vec<Path>, Fault>) -> Vec<u8> {
    let mut w = vec![VERSION];
    match made {
        Ok(parts) => {
            w.push(0);
            bytes::count(&mut w, parts.len());
            parts.iter().for_each(|part| bytes::path(&mut w, part));
        }
        Err(Fault::Collapsed) => w.push(1),
        Err(Fault::Refused(why)) => {
            w.push(2);
            bytes::refusal(&mut w, why);
        }
        Err(Fault::MeetsItself { at }) => {
            w.push(3);
            bytes::point(&mut w, at);
        }
        Err(Fault::Arranged(why)) => {
            w.push(4);
            bytes::arrangement(&mut w, why);
        }
    }
    w
}

/// Reads [`serve`]'s answer to a question asked with `tol`; `None` when the bytes are not from this build.
pub fn answer(bytes: &[u8], tol: Tol) -> Option<Result<Vec<Path>, Fault>> {
    let mut r = Reader::new(bytes);
    (r.byte()? == VERSION).then_some(())?;
    let out = match r.byte()? {
        0 => Ok(r.list(|r| r.path(tol))?),
        1 => Err(Fault::Collapsed),
        2 => Err(Fault::Refused(r.refusal()?)),
        3 => Err(Fault::MeetsItself { at: r.point()? }),
        4 => Err(Fault::Arranged(r.arrangement()?)),
        _ => return None,
    };
    r.done(out)
}
