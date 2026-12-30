//! A view as a camera, as the page asks for it and sets it (4.3): its lens, whether upright lines stay upright, the format of its
//! picture, and the layers it leaves out. Where it stands is moved apart from this.

use std::sync::Arc;

use ludwig_book::eye::Stand;
use ludwig_book::json::{self, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Book, Part, PartId};
use ludwig_engine::Refusal;
use ludwig_engine::solids::{Placed, Solids, Stood};
use ludwig_engine::view::View;

/// `{"lens", "upright", "format", "without"}`: without a lens it is a parallel view, and without a format its picture fills the
/// window.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub lens: Option<f64>,
    pub upright: bool,
    pub format: Option<[f64; 2]>,
    pub without: Vec<LayerId>,
}

impl FromJson for Camera {
    fn read(v: &Value) -> Result<Self, json::Error> {
        let f = Fields::of(v)?;
        let without = f.or("without", Vec::new())?.into_iter().map(LayerId).collect();
        Ok(Self { lens: f.opt("lens")?, upright: f.or("upright", false)?, format: f.opt("format")?, without })
    }
}

impl Camera {
    pub fn of(view: &View, without: &[LayerId]) -> Self {
        let Stand { lens, upright, format, perspective, .. } = view.kept();
        Self { lens: perspective.then_some(lens), upright, format, without: without.to_vec() }
    }

    /// Has the view look through it, or says why it can't. The eye stays where it stands.
    pub fn set(&self, view: &mut View) -> Result<(), &'static str> {
        let now = view.kept();
        let lens = self.lens.unwrap_or(now.lens);
        // However steep it looks, it comes down for upright lines.
        let to = Stand { lens, upright: self.upright, format: self.format, tilt: 0.0, ..now };
        to.fault().map_or(Ok(()), Err)?;
        if self.lens.is_some_and(|lens| !now.perspective || lens != now.lens) {
            view.look_with(lens);
        }
        if self.upright != now.upright {
            view.stand_up(self.upright);
        }
        if self.format != now.format {
            view.crop(self.format);
        }
        Ok(())
    }
}

/// The camera a view has, and `"layers"`: those that solids stand on and that are not hidden, for the person to leave out.
pub struct Told(pub Camera, pub Vec<LayerId>);

impl ToJson for Told {
    fn write(&self, out: &mut Out) {
        let Self(Camera { lens, upright, format, without }, layers) = self;
        let ids = |of: &[LayerId]| of.iter().map(|l| l.0.clone()).collect::<Vec<_>>();
        let mut o = out.obj();
        o.field_if(lens.is_some(), "lens", lens).field("upright", upright);
        o.field_if(format.is_some(), "format", format);
        o.field("without", &ids(without)).field("layers", &ids(layers));
    }
}

/// The solids as a view shows them that leaves these layers out: what stands on one is hidden there.
pub fn left<'a>(
    book: &Book,
    solids: &Solids,
    part: impl Fn(&PartId) -> &'a Part,
    without: &[LayerId],
) -> Vec<(PartId, Result<Placed, Refusal>)> {
    let of = |(id, made): &(PartId, Result<Placed, Refusal>)| {
        let made = made.as_ref().map_err(Clone::clone).map(|made| {
            let out = |s: &Stood| {
                let place = part(id).def.places.find(s.id);
                place.and_then(|at| part(id).on_layer(book, at)).is_some_and(|l| without.contains(&l.id()))
            };
            let places = made.places.iter().map(|s| Stood { hidden: s.hidden || out(s), ..*s }).collect();
            Placed { shape: Arc::clone(&made.shape), places }
        });
        (id.clone(), made)
    };
    solids.parts().iter().map(of).collect()
}
