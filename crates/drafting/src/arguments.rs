//! How a program writes each row's arguments, as JSON Schema for an agent's tools: each command's own module says what it
//! takes (`TAKES`), and this lists them. Only native hosts name it.

use crate::fields;
use crate::*;
use ludwig_sketchbook::tool::catalogue::{Arguments, Takes};

/// The drafting rows' arguments (docs/AGENT-MODEL.md "Tools").
pub const ARGUMENTS: Arguments = Arguments { references: crate::call::REFERENCES, parts: PARTS, rows: ROWS };

// Rows of the session itself, which have no module here.
pub(crate) const EDIT_PAPER_TAKES: Takes = Takes {
    id: "edit_paper",
    fields: &[
        ("format", r#"{"type":"string","description":"An existing paper format by name, or endless."}"#),
        (
            "landscape",
            r#"{"type":"boolean","description":"Set landscape orientation. Omit to keep the current orientation."}"#,
        ),
        fields::SCALE,
    ],
};
pub(crate) const GROUP_TAKES: Takes = Takes { id: "group", fields: &[fields::ITEMS] };
pub(crate) const UNGROUP_TAKES: Takes = Takes { id: "ungroup", fields: &[fields::ITEMS] };

/// In the order of the catalogue.
const ROWS: &[Takes] = &[
    tool::LINE_TAKES,
    tool::POLYLINE_TAKES,
    construction_line::TAKES,
    circle::TAKES,
    arc::TAKES,
    ellipse::TAKES,
    tool::SMOOTH_CURVE_TAKES,
    straight_shapes::RECTANGLE_TAKES,
    straight_shapes::POLYGON_TAKES,
    cut::TRIM_TAKES,
    cut::EXTEND_TAKES,
    part::BREAK_TAKES,
    join::TAKES,
    part::EQUAL_PARTS_TAKES,
    shapes::TAKES,
    paper::CUT_PAPER_TAKES,
    paper::SCISSORS_TAKES,
    press::TAKES,
    laser::TAKES,
    lamp::NEON_TAKES,
    lamp::LEDS_TAKES,
    label::TYPEWRITER_TAKES,
    corner::FILLET_TAKES,
    corner::CHAMFER_TAKES,
    offset::TAKES,
    move_edge::TAKES,
    stretch::TAKES,
    region::BOUNDARY_TAKES,
    region::AREA_TAKES,
    operator::MOVE_TAKES,
    operator::COPY_TAKES,
    operator::ROTATE_TAKES,
    operator::MIRROR_TAKES,
    operator::SCALE_TAKES,
    operator::ALIGN_TAKES,
    array::TAKES,
    section::TAKES,
    dimension::TAKES,
    pointed::LEADER_TAKES,
    pointed::LEVEL_MARK_TAKES,
    label::TEXT_TAKES,
    figure::TAKES,
    import::TAKES,
    title_block::TAKES,
    print_look::TAKES,
    layers::TAKES,
    kept_view::TAKES,
    place_view::TAKES,
    lay_out::TAKES,
    part_list::TAKES,
    block::MAKE_BLOCK_TAKES,
    block::PLACE_BLOCK_TAKES,
    block::TAKE_APART_TAKES,
    family::NAMED_VALUE_TAKES,
    family::BLOCK_TYPE_TAKES,
    family::COPY_TYPE_TAKES,
    section_line::SECTION_TAKES,
    section_line::ELEVATION_TAKES,
    floor_plan::TAKES,
    extrude::TAKES,
    revolve::TAKES,
    combine::UNION_TAKES,
    combine::SUBTRACT_TAKES,
    combine::INTERSECT_TAKES,
    split::TAKES,
    finish::SHELL_TAKES,
    finish::RIM_TAKES,
    levels::TAKES,
    describe::TAKES,
    EDIT_PAPER_TAKES,
    GROUP_TAKES,
    UNGROUP_TAKES,
];

const PARTS: &str = r##"{
"point":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"[x, y] in the sheet's units."},
"curve":{"type":"object","properties":{"item":{"type":"string","minLength":1},"span":{"type":"integer","minimum":0,"description":"The span's name: its place in the path as first drawn, from 0. A cut keeps it."}},"required":["item"],"additionalProperties":false},
"guide":{"type":"object","properties":{"through":{"$ref":"#/$defs/point"},"deg":{"type":"number"}},"required":["through","deg"],"additionalProperties":false},
"curve_or_guide":{"anyOf":[{"$ref":"#/$defs/curve"},{"$ref":"#/$defs/guide"}]},
"construction":{"type":"object","properties":{"on":{"enum":["end","intersection","middle","centre","quadrant","perpendicular","tangent","nearest","guides","guide_curve","along"]},"curve":{"$ref":"#/$defs/curve"},"a":{"$ref":"#/$defs/curve_or_guide"},"b":{"$ref":"#/$defs/curve_or_guide"},"guide":{"$ref":"#/$defs/guide"},"t":{"type":"number"},"t1":{"type":"number"},"t2":{"type":"number"},"quarter":{"enum":[0,1,2,3]},"from":{"$ref":"#/$defs/point"},"d":{"type":"number"}},"required":["on"],"additionalProperties":false},
"ref":{"anyOf":[{"$ref":"#/$defs/point"},{"$ref":"#/$defs/construction"}]},
"pick":{"type":"object","properties":{"curve":{"$ref":"#/$defs/curve"},"near":{"$ref":"#/$defs/point"}},"required":["curve","near"],"additionalProperties":false}
}"##;
