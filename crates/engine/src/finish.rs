//! What is done to a part's own solid before it is made with others: hollowed out, then the rim of either end rounded or cut.

use std::sync::Arc;

use ludwig_book::model::{End, Finish, Rim};
use ludwig_geometry::kernel::{Ease, KernelAdapter, KernelError, Operand, ShapeKey};

use crate::build;
use crate::region::Refusal;
use crate::solids::{Face, Made, Shape};

/// The face at an end, by its place among all.
fn end(faces: &[Vec<Face>], end: End) -> Option<usize> {
    let name = if end == End::Front { Face::End } else { Face::Start };
    faces.iter().position(|f| *f == [name.clone()])
}

/// The solid with what is to be done to it. It is released when it is not the one that is given back.
pub(crate) fn make(kernel: &mut dyn KernelAdapter, first: (ShapeKey, Arc<Shape>), finish: &Finish) -> Made {
    if *finish == Finish::default() {
        return Ok(first);
    }
    let mut at = (first.0, first.1.faces.clone());
    let made = finished(kernel, &mut at, finish).and_then(|()| build::measure(kernel, at.0, &"of the book", true));
    let mut solid = made.inspect_err(|_| kernel.release(at.0))?;
    solid.diagnostics.extend(build::nameless(&at.1));
    Ok((at.0, Arc::new(Shape::new(solid, at.1, Vec::new()))))
}

fn finished(
    kernel: &mut dyn KernelAdapter,
    (shape, faces): &mut (ShapeKey, Vec<Vec<Face>>),
    finish: &Finish,
) -> Result<(), Refusal> {
    let missing = |what: &str, at: End| {
        Refusal::new("no_end", format!("{what}: a part turned all the way round has no {}", at.word()))
    };
    if let Some(shell) = &finish.shell {
        let open = shell.open.iter().map(|at| end(faces, *at).ok_or_else(|| missing("its shell", *at)));
        let open = open.collect::<Result<Vec<_>, _>>()?;
        let failed = |e: KernelError| Refusal::new(e.code.as_str(), format!("its shell: {}", e.detail));
        let made = kernel.shell(*shape, shell.thick, &open).map_err(failed)?;
        let name = |(of, face): &(Operand, usize)| {
            let own = faces.get(*face).cloned().unwrap_or_default();
            match of {
                Operand::First => own,
                Operand::Second => own.into_iter().map(|f| Face::Inner(Box::new(f))).collect(),
            }
        };
        let names = made.from.iter().map(name).collect();
        kernel.release(std::mem::replace(shape, made.shape));
        *faces = names;
    }
    for (at, rim) in finish.rims() {
        let face = end(faces, at).ok_or_else(|| missing("its rim", at))?;
        let ease = match rim {
            Rim::Round(size) => Ease::Round(size),
            Rim::Cut(size) => Ease::Cut(size),
        };
        let failed =
            |e: KernelError| Refusal::new(e.code.as_str(), format!("the rim of its {}: {}", at.word(), e.detail));
        let made = kernel.ease(*shape, face, ease).map_err(failed)?;
        let name = |from: &Vec<usize>| match from[..] {
            [one] => faces.get(one).cloned().unwrap_or_default(),
            // The end first, whichever way the edge ran.
            [a, b] => match (&faces[a][..], &faces[b][..]) {
                ([a], [b]) if *a == Face::Start || *a == Face::End => vec![rim_of(a, b)],
                ([a], [b]) => vec![rim_of(b, a)],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let names = made.from.iter().map(name).collect();
        kernel.release(std::mem::replace(shape, made.shape));
        *faces = names;
    }
    Ok(())
}

fn rim_of(end: &Face, side: &Face) -> Face {
    Face::Rim(Box::new(end.clone()), Box::new(side.clone()))
}
