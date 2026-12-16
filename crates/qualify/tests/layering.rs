//! Enforces the dependency directions in docs/WORKSPACE.md.

use std::path::Path;

/// Each workspace crate and the workspace crates it may depend on.
const ALLOWED: &[(&str, &[&str])] = &[
    ("math", &[]),
    // The command table both programs host; it names no workspace crate.
    ("ops", &[]),
    ("sketchbook", &["ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-plane"]),
    // Export attributes only; every rule stays in the sketchbook.
    // The pad's export attributes; the drafting tools only in the second module's build (feature `drafting`).
    ("sketchbook-web", &["ludwig-drafting", "ludwig-sketchbook"]),
    // The page's analysis module: region work for the drafting module, export attributes only.
    ("analysis-web", &["ludwig-math", "ludwig-plane"]),
    ("material", &["ludwig-math"]),
    // The 2D kernel: curves, hits, snaps and constructions on K0 alone.
    ("plane", &["ludwig-math"]),
    // Ludwig's 2D drafting in the sketchbook's session: references, the batch, the plugged tools.
    ("drafting", &["ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-plane", "ludwig-sketchbook"]),
    ("geometry", &[]),
    ("geometry-occt", &["ludwig-geometry"]),
    ("geometry-truck", &["ludwig-geometry"]),
    ("engine", &["ludwig-geometry"]),
    // The Truck adapter is a dev-dependency for the Truck fixture test.
    ("qualify", &["ludwig-geometry", "ludwig-geometry-truck"]),
    ("preview", &["ludwig-engine", "ludwig-geometry", "ludwig-geometry-truck"]),
    // Export attributes over the preview's routes, on the test kernel, for the test site only.
    ("preview-web", &["ludwig-engine", "ludwig-geometry-truck", "ludwig-preview"]),
    (
        "cli",
        &[
            "ludwig-agent",
            "ludwig-drafting",
            "ludwig-mcp",
            "ludwig-sketchbook",
            "ludwig-engine",
            "ludwig-geometry",
            "ludwig-geometry-occt",
            "ludwig-geometry-truck",
            "ludwig-preview",
            "ludwig-qualify",
        ],
    ),
    // The agent's tool table over the Model Context Protocol; the 2D session in its transcript tests.
    ("mcp", &["ludwig-agent", "ludwig-drafting", "ludwig-sketchbook"]),
    // The model stream: no workspace crate.
    ("llm", &[]),
    // The agent loop over a drawing: the stream, and the 2D session it drives through the drafting rows.
    ("agent", &["ludwig-drafting", "ludwig-llm", "ludwig-sketchbook"]),
];

#[test]
fn workspace_crates_depend_only_downward() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let dir = entry.unwrap().path();
        let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else { continue };
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        let allowed = ALLOWED
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| {
                panic!("crates/{name} is not in the layering table; add it here and to docs/WORKSPACE.md")
            })
            .1;
        for line in manifest.lines() {
            let dep = line.split(['=', ' ']).next().unwrap_or("");
            if dep.starts_with("ludwig-") {
                assert!(allowed.contains(&dep), "crates/{name} may not depend on {dep}");
            }
        }
        seen.push(name);
    }
    assert_eq!(seen.len(), ALLOWED.len(), "a crate in the table is missing: {seen:?}");
}
