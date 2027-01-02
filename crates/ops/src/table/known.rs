//! The names that hands bring along from other programs for drawing and for modelling (V560). Typed whole, each starts one command of
//! ours, in the way it is known for: two names, one piece of code. A name that means something else here stands in [`APART`].

use super::{ludwig as l, shared as s};
use crate::spec::CommandSpec;

/// Names for one way of a command.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub names: &'static str,
    pub row: &'static CommandSpec,
    /// The way of the command that the name is known for, as it is typed after it; empty for the command as it stands.
    pub then: &'static str,
}

const fn to(row: &'static CommandSpec, names: &'static str) -> Known {
    Known { names, row, then: "" }
}

const fn so(row: &'static CommandSpec, then: &'static str, names: &'static str) -> Known {
    Known { names, row, then }
}

pub const KNOWN: &[Known] = &[
    // Drawing.
    to(&l::POLYLINE, "pline pl 3dpoly lines"),
    to(&l::CONSTRUCTION_LINE, "xline ray infiniteline"),
    to(&l::RECTANGLE, "rectang"),
    to(&l::SMOOTH_CURVE, "spline curve interpcrv"),
    to(&s::HATCH, "bhatch gradient"),
    to(&s::TEXT, "mtext dtext textobject mt dt"),
    to(&s::DIMENSION, "dimradius dimdiameter dimarc qdim dra ddi"),
    so(&s::DIMENSION, "level or upright", "dimlinear dli"),
    so(&s::DIMENSION, "along the points", "dimaligned dal"),
    so(&s::DIMENSION, "angle", "dimangular dimangle dan"),
    to(&l::LEADER, "qleader mleader"),
    to(&l::BOUNDARY, "region curveboolean"),
    // Changing.
    to(&s::DELETE, "erase"),
    to(&s::MATCH, "matchprop painter"),
    to(&l::COPY, "co cp"),
    to(&l::MOVE, "3dmove"),
    to(&l::ROTATE, "rotate3d 3drotate"),
    to(&l::MIRROR, "mirror3d 3dmirror"),
    to(&l::ALIGN, "3dalign orient orient3pt"),
    so(&l::ARRAY, "grid", "arrayrect arraylinear 3darray"),
    so(&l::ARRAY, "ring", "arraypolar"),
    to(&l::EXTEND, "lengthen"),
    to(&l::EQUAL_PARTS, "divide"),
    to(&l::TAKE_APART, "explode"),
    to(&l::RIM, "filletedge chamferedge"),
    // Blocks and groups.
    to(&l::MAKE_BLOCK, "block bmake"),
    to(&l::PLACE_BLOCK, "insert ddinsert"),
    to(&s::GROUP, "classicgroup"),
    // Solids.
    to(&l::EXTRUDE, "extrudecrv extrudesrf presspull"),
    to(&l::SWEEP, "sweep1"),
    to(&l::RING, "torus"),
    to(&l::UNION, "booleanunion"),
    to(&l::SUBTRACT, "booleandifference"),
    to(&l::INTERSECT, "booleanintersection interfere"),
    to(&l::SPLIT, "slice booleansplit"),
    to(&l::SECTION, "sectionplane clippingplane"),
    to(&l::ORBIT, "3dorbit rotateview 3do"),
    to(&l::WORK_PLANE, "ucs cplane"),
    // Hidden and locked, things and layers.
    to(&l::HIDE, "hideobjects"),
    to(&l::SHOW_ALL, "unisolateobjects unhide"),
    to(&l::HIDE_OTHERS, "isolateobjects isolate"),
    to(&l::SHOW_SOME, "showselected"),
    to(&l::UNLOCK_SOME, "unlockselected"),
    to(&l::SWAP_HIDDEN, "hideswap"),
    to(&l::SWAP_LOCKED, "lockswap"),
    to(&l::LOCK_OTHERS, "isolatelock"),
    to(&l::LAYER_ALONE, "layiso layuniso layvpi"),
    to(&l::HIDE_LAYER, "layoff layfrz"),
    to(&l::SHOW_LAYERS, "layon laythw"),
    to(&l::LOCK_LAYER, "laylck layulk"),
    to(&l::PUT_ON_LAYER, "laycur laymch changelayer"),
    to(&l::WORK_ON_LAYER, "laymcur"),
    // Choosing and asking.
    to(&l::CHOOSE, "qselect selcolor sellayer"),
    to(&l::SELECT_ALL, "selall"),
    so(&l::MEASURE, "length", "dist distance di"),
    to(&l::MEASURE, "measuregeom"),
    to(&l::DESCRIBE, "list what"),
    to(&l::LINE_WEIGHTS, "lweight lineweight lwdisplay"),
    to(&l::MATERIAL, "matbrowseropen"),
    to(&l::PLACE_VIEW, "mview vports detail"),
    // The file and the window.
    to(&s::SAVE, "qsave"),
    to(&l::IMPORT_DXF, "insertdxf"),
    to(&s::ZOOM_EXTENTS, "zea"),
    to(&s::ZOOM_SELECTION, "zoomselected"),
    to(&s::ZOOM_PREVIOUS, "undoview"),
    to(&s::ZOOM_NEXT, "redoview"),
    to(&l::VIEW, "namedview"),
];

/// Names that hands know and that mean another thing here, with the reason.
pub const APART: &[(&str, &str)] = &[
    ("measure", "there it sets points along a line, here it says how long things are"),
    ("p", "there Pan, here Polyline (owner, 2026-12-25)"),
    ("c", "there Circle, here Copy (owner, 2026-12-25)"),
];

/// What the word, typed whole in any case, is known for.
pub fn known(word: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.names.split(' ').any(|n| n.eq_ignore_ascii_case(word)))
}
