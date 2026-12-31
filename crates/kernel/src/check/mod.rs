//! Is this draft a solid? In stages: a stage may rely on all that the earlier ones settled, so it runs only when they
//! found nothing, and one damage gives one reason. Why the stages together are enough: `docs/KERNEL.md` "K1".

mod apart;
mod joins;
mod shape;
mod shells;
mod through;

pub(crate) use shells::{goes_round, inside, shells};
pub(crate) use through::{Way, leaves, meets};

use crate::body::Body;
use crate::draft::Draft;
use crate::fault::Fault;
use ludwig_math::sorted::sort_by;

/// The faults of one stage in the order of the parts they name, each once; or go on.
fn settled(mut faults: Vec<Fault>) -> Result<(), Vec<Fault>> {
    sort_by(&mut faults, |a, b| a.key().cmp(&b.key()));
    faults.dedup();
    if faults.is_empty() { Ok(()) } else { Err(faults) }
}

pub(crate) fn run(draft: Draft) -> Result<Body, Vec<Fault>> {
    settled(joins::lists(&draft))?;
    let mut body = joins::link(draft)?;
    settled(joins::fans(&body))?;
    settled(shape::surfaces(&body))?;
    settled(apart::meetings(&body))?;
    settled(shape::loops(&body))?;
    settled(shells::sides(&mut body))?;
    Ok(body)
}
