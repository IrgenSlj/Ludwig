//! Enforces the dependency directions in docs/WORKSPACE.md.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Each workspace crate and the workspace crates it may depend on.
const ALLOWED: &[(&str, &[&str])] = &[
    ("math", &[]),
    // The command table both programs host; it names no workspace crate.
    ("ops", &[]),
    // The document: it knows no command, session or tool, so an engine can read it without the pad.
    ("book", &["ludwig-material", "ludwig-math", "ludwig-plane"]),
    ("sketchbook", &["ludwig-book", "ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-plane"]),
    // The pad's export attributes; the drafting tools only in the second module's build (feature `drafting`).
    ("sketchbook-web", &["ludwig-drafting", "ludwig-sketchbook"]),
    // The page's analysis module: region work for the drafting module, export attributes only.
    ("analysis-web", &["ludwig-plane"]),
    ("material", &["ludwig-math"]),
    // The 2D kernel: curves, hits, snaps and constructions on K0 alone.
    ("plane", &["ludwig-math"]),
    ("kernel", &["ludwig-geometry", "ludwig-math"]),
    // Ludwig's 2D drafting in the sketchbook's session: references, the batch, the plugged tools.
    ("drafting", &["ludwig-book", "ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-plane", "ludwig-sketchbook"]),
    // The 3D contract measures boundaries with the shared integrals.
    ("geometry", &["ludwig-math"]),
    ("geometry-occt", &["ludwig-geometry"]),
    ("geometry-truck", &["ludwig-geometry"]),
    ("engine", &["ludwig-geometry"]),
    ("qualify", &["ludwig-geometry"]),
    ("preview", &["ludwig-engine", "ludwig-geometry"]),
    // Export attributes over the preview's routes, on the test kernel, for the test site only.
    ("preview-web", &["ludwig-engine", "ludwig-geometry-truck", "ludwig-preview"]),
    (
        "cli",
        &[
            "ludwig-agent",
            "ludwig-book",
            "ludwig-drafting",
            "ludwig-mcp",
            "ludwig-sketchbook",
            "ludwig-engine",
            "ludwig-geometry",
            "ludwig-geometry-occt",
            "ludwig-geometry-truck",
            "ludwig-kernel",
            "ludwig-llm",
            "ludwig-preview",
            "ludwig-qualify",
        ],
    ),
    // The agent's tool table over the Model Context Protocol; the 2D session in its transcript tests.
    ("mcp", &["ludwig-agent"]),
    // The model stream: no workspace crate.
    ("llm", &[]),
    // The agent loop over a drawing: the stream, and the 2D session it drives through the drafting rows.
    ("agent", &["ludwig-book", "ludwig-llm", "ludwig-sketchbook"]),
];

// An adapter or session used by a fixture must not become a runtime import.
const TEST_ONLY: &[(&str, &str)] = &[
    ("analysis-web", "ludwig-math"),
    ("engine", "ludwig-kernel"),
    ("qualify", "ludwig-geometry-truck"),
    ("preview", "ludwig-geometry-truck"),
    ("agent", "ludwig-drafting"),
    ("mcp", "ludwig-drafting"),
    ("mcp", "ludwig-sketchbook"),
];

#[test]
fn workspace_crates_depend_only_downward() {
    // Cargo reports original package names even for renamed, optional and target-specific dependencies.
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let output = Command::new(env!("CARGO"))
        .current_dir(&crates)
        .args(["metadata", "--no-deps", "--format-version", "1", "--locked", "--offline"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let packages = metadata["packages"].as_array().unwrap();
    let layers: BTreeMap<_, _> = packages
        .iter()
        .map(|p| (p["name"].as_str().unwrap(), p["metadata"]["agora"]["layer"].as_u64().unwrap()))
        .collect();
    assert_eq!(layers.len(), ALLOWED.len(), "update the layering table and docs/WORKSPACE.md");
    for entry in std::fs::read_dir(&crates).unwrap() {
        let path = entry.unwrap().path();
        if path.join("Cargo.toml").is_file() {
            let dir = path.file_name().unwrap().to_str().unwrap();
            assert!(layers.contains_key(format!("ludwig-{dir}").as_str()), "unregistered crate {dir}");
        }
    }
    for package in packages {
        let name = package["name"].as_str().unwrap();
        let short = name.strip_prefix("ludwig-").unwrap();
        let (_, allowed) = ALLOWED
            .iter()
            .find(|(n, _)| *n == short)
            .unwrap_or_else(|| panic!("add {name} to the layering table and docs/WORKSPACE.md"));
        for dependency in package["dependencies"].as_array().unwrap() {
            let dep = dependency["name"].as_str().unwrap();
            if !dep.starts_with("ludwig-") {
                continue;
            }
            let fixture = dependency["kind"] == "dev" && TEST_ONLY.contains(&(short, dep));
            assert!(allowed.contains(&dep) || fixture, "{name} may not depend on {dep} ({})", dependency["kind"]);
            assert!(layers[dep] <= layers[name], "{name} reaches a higher layer through {dep}");
        }
    }
}
