//! Enforces the dependency directions in docs/ARCHITECTURE.md.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Each workspace crate and the workspace crates it may depend on.
const ALLOWED: &[(&str, &[&str])] = &[
    ("math", &[]),
    // The command table both programs host; it names no workspace crate.
    ("ops", &[]),
    // The document: it knows no command, session or tool, so an engine can read it without the pad.
    ("book", &["ludwig-material", "ludwig-math", "ludwig-paint", "ludwig-plane"]),
    ("sketchbook", &["ludwig-book", "ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-paint", "ludwig-plane"]),
    // The page's module: export attributes over the sketchbook with the drafting tools.
    ("sketchbook-web", &["ludwig-drafting", "ludwig-sketchbook"]),
    // The page's analysis module: region work for the drafting module, export attributes only.
    ("analysis-web", &["ludwig-plane"]),
    // The page's paint module: what sticks leave, export attributes only.
    ("paint-web", &["ludwig-paint"]),
    // The page's files module: a sheet as SVG, PDF or DXF from the book's text, and a DXF file read.
    ("files-web", &["ludwig-book"]),
    // The page's 3D module: the book's parts as solids on Ludwig's own kernel, loaded when 3D is first opened.
    ("solid-web", &["ludwig-book", "ludwig-engine", "ludwig-kernel"]),
    // Pigment on the paper's tooth: numbers alone, so any host may use it.
    ("paint", &[]),
    ("material", &["ludwig-math"]),
    // The 2D kernel: curves, hits, snaps and constructions on K0 alone.
    ("plane", &["ludwig-math"]),
    ("kernel", &["ludwig-geometry", "ludwig-math"]),
    // Ludwig's 2D drafting in the sketchbook's session: references, the batch, the plugged tools.
    ("drafting", &["ludwig-book", "ludwig-material", "ludwig-math", "ludwig-ops", "ludwig-plane", "ludwig-sketchbook"]),
    // The 3D contract measures boundaries with the shared integrals.
    ("geometry", &["ludwig-math", "ludwig-plane"]),
    ("geometry-occt", &["ludwig-geometry"]),
    // It reads the book's parts and the paths they name; it never writes a book.
    ("engine", &["ludwig-book", "ludwig-geometry", "ludwig-math", "ludwig-plane"]),
    ("qualify", &["ludwig-geometry"]),
    // The local server and the file lock: no document of its own.
    ("local", &[]),
    (
        "cli",
        &[
            "ludwig-agent",
            "ludwig-book",
            "ludwig-drafting",
            "ludwig-engine",
            "ludwig-mcp",
            "ludwig-sketchbook",
            "ludwig-geometry",
            "ludwig-geometry-occt",
            "ludwig-kernel",
            "ludwig-llm",
            "ludwig-local",
            "ludwig-qualify",
        ],
    ),
    // The agent's tool table over the Model Context Protocol; the 2D session in its transcript tests.
    ("mcp", &["ludwig-agent"]),
    // The model stream: no workspace crate.
    ("llm", &[]),
    // The agent loop over a drawing: the stream, and the 2D session it drives through the drafting rows.
    ("agent", &["ludwig-book", "ludwig-llm", "ludwig-ops", "ludwig-sketchbook"]),
];

// An adapter or session used by a fixture must not become a runtime import.
const TEST_ONLY: &[(&str, &str)] = &[
    ("analysis-web", "ludwig-math"),
    ("engine", "ludwig-kernel"),
    ("cli", "ludwig-math"),
    ("cli", "ludwig-plane"),
    ("solid-web", "ludwig-math"),
    ("solid-web", "ludwig-plane"),
    ("qualify", "ludwig-kernel"),
    ("agent", "ludwig-drafting"),
    ("mcp", "ludwig-drafting"),
    ("mcp", "ludwig-sketchbook"),
];

/// The folder of crates, and what Cargo says of each.
fn metadata() -> (PathBuf, serde_json::Value) {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let output = Command::new(env!("CARGO"))
        .current_dir(&crates)
        .args(["metadata", "--no-deps", "--format-version", "1", "--locked", "--offline"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    (crates, serde_json::from_slice(&output.stdout).unwrap())
}

/// A library without unit tests builds no test program (`test = false`), which saves a start after each edit. A unit
/// test written there later would never run, so this says so.
#[test]
fn a_library_that_skips_its_unit_tests_has_none() {
    let (_, metadata) = metadata();
    let mut skipped = 0;
    let targets = metadata["packages"].as_array().unwrap().iter().flat_map(|p| p["targets"].as_array().unwrap());
    for target in targets.filter(|t| t["test"] == false && t["src_path"].as_str().unwrap().ends_with("src/lib.rs")) {
        skipped += 1;
        let mut folders = vec![Path::new(target["src_path"].as_str().unwrap()).parent().unwrap().to_owned()];
        while let Some(folder) = folders.pop() {
            for path in std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()) {
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let holds = text.contains("#[test]") || text.contains("cfg(test)");
                    assert!(
                        !holds,
                        "{path:?} has a unit test that never runs: take `test = false` out of its Cargo.toml"
                    );
                }
            }
        }
    }
    assert!(skipped > 0, "no library skips its unit tests: this test can go");
}

/// Outside tests an `unwrap()` is refused, since it says nothing of why it holds, and a function over 100 lines stands only
/// with its reason beside it (V403). Tests may do both, so the line is each crate's own and not the workspace's.
#[test]
fn every_crate_has_the_two_lints_for_its_own_code() {
    let (crates, _) = metadata();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let source = entry.unwrap().path().join("src");
        for root in ["lib.rs", "main.rs"].map(|f| source.join(f)).iter().filter(|f| f.is_file()) {
            let text = std::fs::read_to_string(root).unwrap();
            let line = "#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]";
            assert!(text.contains(line), "{root:?} begins without {line}");
        }
    }
}

#[test]
fn workspace_crates_depend_only_downward() {
    // Cargo reports original package names even for renamed, optional and target-specific dependencies.
    let (crates, metadata) = metadata();
    let packages = metadata["packages"].as_array().unwrap();
    let layers: BTreeMap<_, _> = packages
        .iter()
        .map(|p| (p["name"].as_str().unwrap(), p["metadata"]["agora"]["layer"].as_u64().unwrap()))
        .collect();
    assert_eq!(layers.len(), ALLOWED.len(), "update the layering table and docs/ARCHITECTURE.md");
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
            .unwrap_or_else(|| panic!("add {name} to the layering table and docs/ARCHITECTURE.md"));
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
