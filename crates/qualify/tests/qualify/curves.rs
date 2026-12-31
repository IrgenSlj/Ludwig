//! A curve between 2D and 3D is written in one way (G7, V155): `math` says how a loop goes on, `plane` checks a curve and
//! answers for it, and the kernel's seam says what an edge of a solid follows. Another type about a centre is another arc to
//! translate, with maths of its own to follow.

use super::facts::texts;
use std::collections::BTreeSet;

/// The types about a centre, each with what it is for. The kernel's own, behind the seam, are not asked.
const KNOWN: [(&str, &str); 17] = [
    ("book/pipe.rs Leg", "a turn round an axis in space as it is said: worked out as a `Run`"),
    ("book/stroke.rs Guide", "no curve: which instrument a line was drawn along"),
    ("book/view.rs Home", "no curve: where a view stands"),
    ("book/view.rs Viewport", "no curve: where a view stands"),
    ("geometry/kernel.rs CurveKind", "what an edge of a solid follows, in space"),
    ("math/area.rs Span", "how a loop goes on from a corner"),
    ("math/curve.rs Circle2", "a whole circle, unchecked: what crossings are worked out on"),
    ("math/curve.rs Run", "how a way in space goes on: the one word for it from the book to the kernel"),
    ("math/free.rs Way", "what a free curve follows"),
    ("math/oval.rs Oval", "a whole ellipse in the plane"),
    ("math/oval.rs OvalArc", "a piece of an ellipse in space"),
    ("plane/curve.rs Arc", "a checked arc: the one that is cut, met and measured"),
    ("plane/curve.rs Circle", "a checked circle"),
    ("plane/edge.rs Carrier", "the whole line or circle an edge moves along"),
    ("plane/offset.rs Way", "an offset as it grows, before its pieces are checked"),
    ("plane/path.rs Span", "a loop's way with the end it comes to: what a path is made and saved from"),
    ("plane/spiral.rs Spiral", "no curve that is kept: what is asked for, drawn as arcs of `Span`"),
];

/// The names of the types in a file that hold a centre.
fn about_a_centre(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut open: Option<(&str, &str)> = None;
    for line in text.lines() {
        let word = line.trim_start().trim_start_matches("pub(crate) ").trim_start_matches("pub ");
        let named = word.strip_prefix("struct ").or_else(|| word.strip_prefix("enum "));
        if let Some(name) = named.filter(|_| line.ends_with('{')) {
            let end = name.find(|c: char| !c.is_alphanumeric()).unwrap_or(name.len());
            open = Some((&name[..end], &line[..line.len() - line.trim_start().len()]));
        } else if let Some((name, indent)) = open {
            if line.strip_prefix(indent) == Some("}") {
                open = None;
            } else if !word.starts_with("//") && (line.contains("center: ") || line.contains("centre: ")) {
                found.push(name);
                open = None;
            }
        }
    }
    found
}

#[test]
fn an_arc_is_written_in_one_way_from_2d_to_3d() {
    let two = "pub enum Bow {\n    Line,\n    Arc { center: Point2 },\n}\nstruct Plain {\n    /// Its center: none.\n    at: f64,\n}\n";
    assert_eq!(about_a_centre(two), ["Bow"]);
    let mut found = BTreeSet::new();
    for krate in ["book", "drafting", "engine", "geometry", "math", "plane"] {
        for (file, text) in texts(krate) {
            found.extend(about_a_centre(&text).into_iter().map(|name| format!("{krate}/{file} {name}")));
        }
    }
    assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), KNOWN.map(|(name, _)| name));
}
