//! Ludwig's section hatch (docs/PLANE.md 11.4): a material's drafting pattern laid in the face under a point, the
//! face's arcs kept (D8). Decision: "A section hatch is a hatch with a section fill and arc edges".
//!
//! A call names the material by its catalogue name, `{"at": ref, "material": "LW-CONCRETE"}`; a pick lays the
//! style's material, the hatch key's value (concrete until one is chosen). The pattern is spaced on the paper the sheet is: a page's millimetres, or on a
//! sheet that is not paper the screen at the zoom it is laid, as the light hatch is; its density follows the face's
//! area on that paper (`Density`). A pick and a call find the face from the point alone, so they lay the same hatch
//! to the bit.

use crate::HATCH_CONTROLS;
use crate::fields;
use crate::region::{region, region_at};
use ludwig_book::edit::Edit;
use ludwig_book::hatch::{self, PX_PER_MM};
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Hatch, Pen};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_material::catalogue::Material;
use ludwig_ops::table::shared;
use ludwig_plane::region::Region;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, Draft, Event, Outcome, Tool};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&shared::HATCH, hatch_tool, Call::new(hatch_call, r#"{"at":[50,50],"material":"LW-CONCRETE"}"#))
        .controls(HATCH_CONTROLS)
        .makes(layer::Kind::Hatch);

/// What a program writes to call `hatch`.
pub(crate) const TAKES: Takes = Takes { id: "hatch", fields: &[fields::AT, fields::MATERIAL] };

/// The material a call names, or why it names none.
fn material(name: &str) -> Result<Material, String> {
    Material::ALL.into_iter().find(|m| m.name() == name).ok_or_else(|| {
        let names: Vec<&str> = Material::ALL.iter().map(|m| m.name()).collect();
        format!("unknown material {name}; one of {}", names.join(", "))
    })
}

/// The face hatched in `m` on the active sheet, its loops as rings with their spans beside them.
fn lay(r: &Region, m: Material, cx: &Cx) -> Hatch {
    let paper = cx.active().and_then(|s| s.head.anchor.paper_per_unit());
    let paper = paper.unwrap_or(1.0 / (PX_PER_MM * cx.nib()));
    hatch::section(m, &r.loops, r.moments.area, cx.nib(), paper)
}

/// The edit that keeps a hatch in the style's pen, or why it cannot be kept.
fn keep(f: Hatch, cx: &mut Cx) -> Result<Edit, &'static str> {
    if let Some(why) = hatch::fault(&f, cx.style.pen.size) {
        return Err(why);
    }
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body: Body::Hatch(f) })
}

/// Hatch the face under a point in a material: `{"at": ref, "material": name}`.
pub(crate) fn hatch_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let name: String = fields.req("material").map_err(|e| e.to_string())?;
    let m = material(&name)?;
    let r = region_at(args, cx)?;
    let f = lay(&r, m, cx);
    Ok(vec![keep(f, cx)?])
}

pub(crate) fn hatch_tool() -> Box<dyn Tool> {
    Box::new(SectionHatch::default())
}

/// A pick inside a region hatches it; the hover shows the hatch it would lay.
#[derive(Default)]
struct SectionHatch {
    /// The hatch the hover showed last, its pen and its marks: a hover that stays in one face paints them once.
    shown: Option<(Hatch, Pen, Vec<Part>)>,
}

impl Tool for SectionHatch {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return Outcome::clear(),
            _ => return Outcome::default(),
        };
        let f = match region(cx, p) {
            Ok(r) => lay(&r, cx.style.material, cx),
            Err(miss) if pick => return Outcome::refusal(miss.hand()),
            Err(_) => return Outcome::clear(),
        };
        if pick {
            return match keep(f, cx) {
                Ok(edit) => Outcome::commit(vec![edit]),
                Err(why) => Outcome::refusal(why),
            };
        }
        let pen = cx.style.pen;
        if let Some((_, _, parts)) = self.shown.as_ref().filter(|(g, p, _)| *g == f && *p == pen) {
            return Outcome::draft(Draft { parts: parts.clone(), ..Draft::default() });
        }
        let mut parts = paint::hatch(&f, pen, &|p| p, 1.0);
        let colour = paint::colour(pen);
        parts.extend(hatch::drawn(&f, f.scale).into_iter().map(|r| Part { geom: Geom::Frame(r), colour }));
        self.shown = Some((f, pen, parts.clone()));
        Outcome::draft(Draft { parts, ..Draft::default() })
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Pick inside a closed shape to hatch it")
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
