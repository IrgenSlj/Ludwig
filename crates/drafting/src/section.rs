//! Ludwig's section hatch (docs/PLANE.md 11.4): a material's drafting pattern laid in the face under a point, the
//! face's arcs kept (D8). Decision: "A section hatch is a hatch with a section fill and arc edges".
//!
//! A call names the material by its catalogue name, `{"at": ref, "material": "LW-CONCRETE"}`; a pick lays the
//! style's material, the hatch key's value (concrete until one is chosen). The pattern is spaced on the paper the sheet is: a page's millimetres, or on a
//! sheet that is not paper the screen at the zoom it is laid, as the light hatch is; its density follows the face's
//! area on that paper (`Density`). A pick and a call find the face from the point alone, so they lay the same hatch
//! to the bit.

use crate::Command;
use crate::HATCH_CONTROLS;
use crate::extrude::NONE_CLOSED;
use crate::fields;
use crate::region::{faces, over, region_at};
use crate::steps::{Found, Steps, Takes, hand, shown, unused};
use crate::there;
use ludwig_book::edit::Edit;
use ludwig_book::hatch::{self, PX_PER_MM};
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Hatch, ItemId, Pen};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_material::catalogue::Material;
use ludwig_ops::table::shared;
use ludwig_plane::path::Path;
use ludwig_plane::region::Region;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Fills a closed area with the drawing of a material, as cut.",
    Entry::tool(&shared::HATCH, hatch_tool, Call::new(hatch_call, r#"{"at":[50,50],"material":"LW-CONCRETE"}"#))
        .controls(HATCH_CONTROLS)
        .makes(layer::Kind::Hatch),
    &[fields::AT, fields::GAP, fields::MATERIAL, fields::ITEM],
);

/// The material a call names, or why it names none.
fn material(name: &str) -> Result<Material, String> {
    Material::ALL.into_iter().find(|m| m.name() == name).ok_or_else(|| {
        let names: Vec<&str> = Material::ALL.iter().map(|m| m.name()).collect();
        format!("unknown material {name}; one of {}", names.join(", "))
    })
}

/// The face hatched in `m` on the active sheet, its loops as rings with their spans beside them.
fn lay(r: &Region, m: Material, cx: &Cx) -> Hatch {
    laid(&r.loops, r.moments.area, m, cx)
}

/// The area a closed path bounds, less those of its holes, which come after it.
pub(crate) fn net(loops: &[Path]) -> f64 {
    hatch::area(&hatch::section(Material::ALL[0], loops, 1.0, 1.0, 1.0))
}

fn laid(loops: &[Path], area: f64, m: Material, cx: &Cx) -> Hatch {
    let paper = cx.active().and_then(|s| s.head.anchor.paper_per_unit());
    let paper = paper.unwrap_or(1.0 / (PX_PER_MM * cx.nib()));
    hatch::section(m, loops, area, cx.nib(), paper)
}

/// The edit that keeps a hatch in the style's pen, or why it cannot be kept.
fn keep(f: Hatch, cx: &mut Cx) -> Result<Edit, &'static str> {
    if let Some(why) = hatch::fault(&f, cx.style.pen.size) {
        return Err(why);
    }
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body: Body::Hatch(f) })
}

/// Hatch the face under a point in a material: `{"at": ref, "material": name}`; with `"item": id` for the place, that hatch
/// takes another, as if it were laid in that now.
pub(crate) fn hatch_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let name: String = fields.req("material").map_err(|e| e.to_string())?;
    let m = material(&name)?;
    if let Some(item) = there::item(&fields, &["at", "gap"], cx)? {
        let (Body::Hatch(h), id) = (&item.body, ItemId(item.meta.id.clone())) else {
            return Err(format!("`{}` is no hatch", item.meta.id));
        };
        let fill = laid(&[], hatch::area(h) * item.place.scale().powi(2), m, cx).fill;
        return Ok(vec![Edit::Refill { sheet: cx.sheet.clone(), id, fill }]);
    }
    let r = region_at(args, cx)?;
    let f = lay(&r, m, cx);
    Ok(vec![keep(f, cx)?])
}

pub(crate) fn hatch_tool() -> Box<dyn Tool> {
    hand(SectionHatch::default())
}

/// A pick inside a region hatches it, and Enter each closed shape that was selected; the hover shows the hatch it would lay.
#[derive(Default)]
struct SectionHatch {
    /// The hatch the hover showed last, its pen and its marks: a hover that stays in one face paints them once.
    shown: Option<(Hatch, Pen, Vec<Part>)>,
    /// The closed shapes selected before, with their holes.
    of: Vec<Vec<Path>>,
}

impl SectionHatch {
    fn all(&self, cx: &Cx) -> Vec<Hatch> {
        self.of.iter().map(|loops| laid(loops, net(loops), cx.style.material, cx)).collect()
    }

    fn show(&self, cx: &Cx) -> Outcome {
        shown(None, self.all(cx).iter().flat_map(|f| paint::hatch(f, cx.style.pen, &|p| p, 1.0)))
    }
}

impl Steps for SectionHatch {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let (f, closed) = match over(cx, at, cx.aperture()) {
            Ok((r, closed)) => (lay(&r, cx.style.material, cx), closed),
            Err(miss) if take => return Outcome::refusal(miss.hand()),
            Err(_) => return self.show(cx),
        };
        if take {
            self.of.clear();
            let laid = keep(f, cx).map_or_else(Outcome::refusal, |edit| Outcome::commit(vec![edit]));
            return if closed && !laid.edits.is_empty() {
                laid.saying("A small gap in its edge was closed")
            } else {
                laid
            };
        }
        let pen = cx.style.pen;
        if let Some((_, _, parts)) = self.shown.as_ref().filter(|(g, p, _)| *g == f && *p == pen) {
            return shown(None, parts.clone());
        }
        let mut parts = paint::hatch(&f, pen, &|p| p, 1.0);
        let colour = paint::colour(pen);
        parts.extend(hatch::drawn(&f, f.scale).into_iter().map(|r| Part { geom: Geom::Frame(r), colour }));
        self.shown = Some((f, pen, parts.clone()));
        shown(None, parts)
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = faces(cx, &items);
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(cx) }
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        if self.of.is_empty() {
            return None;
        }
        let edits: Result<Vec<_>, _> = self.all(cx).into_iter().map(|f| keep(f, cx)).collect();
        Some(edits.map_or_else(Outcome::refusal, Outcome::commit))
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new(if self.of.is_empty() {
            "Pick inside a closed shape to hatch it"
        } else {
            "Enter hatches what was selected · or pick inside a closed shape"
        })
    }
}
