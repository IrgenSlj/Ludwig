//! Builds the C++ bridge only with the `native` feature.
//!
//! OCCT is located from `OCCT_PREFIX`, else the first of the known package
//! prefixes that holds `include/opencascade/Standard_Version.hxx`.

fn main() {
    println!("cargo:rerun-if-env-changed=OCCT_PREFIX");
    #[cfg(feature = "native")]
    native::build();
}

#[cfg(feature = "native")]
mod native {
    use std::path::{Path, PathBuf};

    /// OCCT toolkits the bridge calls into, in link order.
    const LIBS: &[&str] = &[
        "TKDESTEP",
        "TKXSBase",
        "TKDE",
        "TKOffset",
        "TKBool",
        "TKBO",
        "TKShHealing",
        "TKMesh",
        "TKPrim",
        "TKTopAlgo",
        "TKGeomAlgo",
        "TKBRep",
        "TKGeomBase",
        "TKG3d",
        "TKG2d",
        "TKMath",
        "TKernel",
    ];

    const CANDIDATES: &[&str] = &["/opt/homebrew/opt/opencascade", "/usr/local/opt/opencascade", "/usr/local", "/usr"];

    fn has_headers(prefix: &Path) -> bool {
        prefix.join("include/opencascade/Standard_Version.hxx").is_file()
    }

    fn find_prefix() -> PathBuf {
        if let Ok(p) = std::env::var("OCCT_PREFIX") {
            let p = PathBuf::from(p);
            if has_headers(&p) {
                return p;
            }
            panic!(
                "OCCT_PREFIX={} has no include/opencascade/Standard_Version.hxx. \
                 Install OCCT (macOS: `brew install opencascade`) or point OCCT_PREFIX at it.",
                p.display()
            );
        }
        CANDIDATES.iter().map(PathBuf::from).find(|p| has_headers(p)).unwrap_or_else(|| {
            panic!(
                "OCCT headers not found in OCCT_PREFIX or {CANDIDATES:?}. \
                 Install OCCT (macOS: `brew install opencascade`) or set OCCT_PREFIX. \
                 Build without the `native` feature for the Rust-only workspace."
            )
        })
    }

    pub fn build() {
        let prefix = find_prefix();
        let resolved = std::fs::canonicalize(&prefix).unwrap_or_else(|_| prefix.clone());
        let include = prefix.join("include/opencascade");
        let lib = prefix.join("lib");

        cxx_build::bridge("src/native.rs")
            .file("cpp/bridge.cpp")
            .include(&include)
            .include("cpp")
            .std("c++17")
            .flag_if_supported("-Wno-deprecated-declarations")
            .flag_if_supported("-Wno-unused-parameter")
            .compile("ludwig_occt_bridge");

        println!("cargo:rustc-link-search=native={}", lib.display());
        for l in LIBS {
            println!("cargo:rustc-link-lib=dylib={l}");
        }
        // Libraries without an absolute install name still resolve at run time.
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
        println!("cargo:rustc-env=LUDWIG_OCCT_PREFIX={}", resolved.display());
        println!("cargo:rerun-if-changed=cpp/bridge.cpp");
        println!("cargo:rerun-if-changed=cpp/bridge.h");
        println!("cargo:rerun-if-changed=src/native.rs");
    }
}
