//! OCCT adapter for [`KernelAdapter`]. The only crate with C++ and `unsafe`.
//!
//! Without the `native` feature [`open`] returns a typed
//! [`KernelErrorCode::BackendUnavailable`], so the Rust-only workspace builds
//! with no native package. With it, the `cxx` bridge in `src/native.rs` and
//! `cpp/` links OCCT located by `build.rs`.

#![deny(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

use ludwig_geometry::kernel::{KernelAdapter, KernelError};

#[cfg(feature = "native")]
mod native;

/// Opens an OCCT session.
pub fn open() -> Result<Box<dyn KernelAdapter>, KernelError> {
    #[cfg(feature = "native")]
    {
        Ok(Box::new(native::OcctKernel::new()?))
    }
    #[cfg(not(feature = "native"))]
    {
        Err(KernelError::new(
            ludwig_geometry::kernel::KernelErrorCode::BackendUnavailable,
            "open",
            "OCCT backend not built into this binary; rebuild with `--features occt` (ludwig-qualify) or `native` (this crate)",
        ))
    }
}

#[cfg(all(test, not(feature = "native")))]
mod tests {
    #[test]
    fn unavailable_without_native() {
        let e = super::open().err().expect("no backend without native");
        assert_eq!(e.code, ludwig_geometry::kernel::KernelErrorCode::BackendUnavailable);
    }
}
