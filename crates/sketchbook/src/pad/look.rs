//! The look a program gives a row's new marks in the call itself: a pen, a width, a dash, a colour and an opacity of their own,
//! whatever their layer's, so that no second step has to dress them. In a sketch, which has no layers, a program chooses its
//! pens in no other way.

use super::Tint;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::layer;
use ludwig_book::pen::{Dash, Medium, Opacity, Pen};

/// What is left out stays the layer's, or the tool's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub pen: Option<Medium>,
    /// How wide a line is on paper, in hundredths of a mm.
    pub weight: Option<u32>,
    pub dash: Option<Dash>,
    pub colour: Option<Tint>,
    pub opacity: Option<Opacity>,
}

/// `{"pen": "marker", "weight": 300, "dash": "dashed", "colour": "#a9cbe8", "opacity": 0.5}`.
impl FromJson for Look {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            pen: f.opt("pen")?,
            weight: f.opt("weight")?,
            dash: f.opt("dash")?,
            colour: f.opt("colour")?,
            opacity: f.opt("opacity")?,
        })
    }
}

impl Look {
    /// Gives it to each mark that the row `id` makes with these edits.
    pub(super) fn dress(&self, edits: &mut [Edit], id: &str) -> Result<(), String> {
        let (mut marks, mut lines) = (0, 0);
        for edit in edits {
            let Edit::Add { pen, body, .. } = edit else { continue };
            let line = layer::ruled(body);
            *pen = body.keeps(self.onto(*pen, line)?);
            marks += 1;
            lines += usize::from(line);
        }
        if marks == 0 {
            return Err(format!("{id} makes no new mark for a `look`; a solid looks as its layer does"));
        }
        if lines == 0 && (self.pen.is_some() || self.weight.is_some() || self.dash.is_some()) {
            return Err(format!("{id} makes no line: of a `look` its marks take the `colour` and the `opacity`"));
        }
        Ok(())
    }

    /// `pen` with this look. A pen, a width and a dash are a line's alone.
    fn onto(&self, mut pen: Pen, line: bool) -> Result<Pen, String> {
        if line {
            pen.medium = self.pen.unwrap_or(pen.medium);
            pen.dash = self.dash.unwrap_or(pen.dash);
            if let Some(weight) = self.weight {
                pen.size = layer::size(weight, pen.medium).ok_or_else(|| {
                    let [from, to] = layer::reach(pen.medium).map(layer::mm);
                    format!("a line of this pen is from {from} to {to} wide, not {}", layer::mm(weight))
                })?;
            }
        }
        if let Some(tint) = self.colour {
            if line && tint == Tint::None {
                return Err("only a hatch can be without a colour".into());
            }
            pen = tint.change().apply(pen);
        }
        pen.opacity = self.opacity.unwrap_or(pen.opacity);
        Ok(pen)
    }
}
