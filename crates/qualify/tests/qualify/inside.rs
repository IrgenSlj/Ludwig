//! What lies inside an outline has one answer (G6, V155): `plane/src/nest.rs`, for every exact shape. Whether one point lies
//! in a fill or under the pointer is another question, asked in the files below.

use super::facts::texts;

/// The files that wind round a point themselves, each with what it asks. A new one that asks how outlines lie to each
/// other belongs in `nest.rs`.
const POINTS: [(&str, &str, &str); 8] = [
    ("book", "dimension.rs", "whether a dimension's words lie on its circle"),
    (
        "book",
        "dxf/read/hatches.rs",
        "most corners of an outline: other programs' outlines overshoot each other a little",
    ),
    ("book", "hatch.rs", "whether a point is in a fill"),
    ("book", "hit.rs", "what is under the pointer or in a window"),
    ("book", "placed.rs", "whether a view's window shows a point"),
    ("material", "hatch.rs", "whether a point is in a fill"),
    ("sketchbook", "instrument/desk.rs", "whether the pen is on an instrument"),
    ("sketchbook", "tool/region.rs", "whether a sweep has reached a region"),
];

#[test]
fn how_outlines_lie_to_each_other_is_asked_once() {
    let mut found = Vec::new();
    for krate in ["book", "drafting", "engine", "material", "sketchbook"] {
        for (file, text) in texts(krate) {
            if ["loop_winding(", "even_odd(", " winding(", "(winding("].iter().any(|sign| text.contains(sign)) {
                found.push(format!("{krate}/{file}"));
            }
        }
    }
    assert_eq!(found, POINTS.map(|(krate, file, _)| format!("{krate}/{file}")));
}
