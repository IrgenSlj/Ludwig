//! What is exact is sized in one place (G3): `Cx::nib` says how wide a pen is on the paper. A tool that kept the screen's zoom
//! in what it draws would make a line whose width hangs on where the hand stood.

use std::path::Path;

/// The ways the zoom was kept in an item.
const KEPT: [&str; 6] = [
    "scale: cx.units_per_px",
    "scale = cx.units_per_px",
    "(cx.style.pen, cx.units_per_px)",
    "add(cx, pen, cx.units_per_px",
    "path, cx.units_per_px)",
    "add(cx, cx.style.pen, cx.units_per_px",
];

/// Freehand marks are as wide as they looked under the hand.
const FREEHAND: &str = "freehand.rs";

fn kept(text: &str) -> Vec<&str> {
    text.lines().filter(|line| KEPT.iter().any(|way| line.contains(way))).collect()
}

#[test]
fn no_exact_tool_keeps_the_zoom() {
    assert_eq!(kept("let r = PX * cx.units_per_px;\nmodel::Path::new(path, cx.units_per_px)").len(), 1);
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut free = 0;
    for folder in ["drafting/src", "sketchbook/src/tool"] {
        for entry in std::fs::read_dir(crates.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let found = kept(&text);
            if path.ends_with(FREEHAND) {
                free += found.len();
            } else {
                assert!(found.is_empty(), "{path:?} keeps the zoom in what it draws; ask `Cx::nib`: {found:?}");
            }
        }
    }
    assert!(free > 0, "the freehand tool has moved: {FREEHAND}");
}
