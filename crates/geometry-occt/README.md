# ludwig-geometry-occt

OCCT implementation of `ludwig_geometry::kernel::KernelAdapter`. The only
crate with C++ and `unsafe` (confined to the `cxx` bridge in `src/native.rs`).

- `native` feature off (default): `open()` returns `BackendUnavailable`; no
  native package needed.
- `native` on: `build.rs` compiles `cpp/bridge.cpp` and links OCCT from
  `OCCT_PREFIX` or `/opt/homebrew/opt/opencascade`.

Boundary: shapes live in the C++ `Session`; Rust gets `u32` keys wrapped in
`ShapeKey`, valid only for that session and never persisted. C++ failures throw
`"<code>: <detail>"`; OCCT `Standard_Failure` is caught by the `trycatch`
hook in `cpp/bridge.h`; both become typed `KernelError`s. STEP translation
holds a process-wide mutex because OCCT configures it through static
parameters. OCCT's stdout message printer is removed so the caller owns stdout.

## License obligations

OCCT 7.9 is LGPL-2.1 with the Open CASCADE LGPL exception
(`LICENSE_LGPL_21.txt`, `OCCT_LGPL_EXCEPTION.txt` in the OCCT package). We link
the OCCT libraries dynamically and do not modify them. A distributed Ludwig
binary must ship those license texts, state that it uses OCCT, and let users
replace the OCCT libraries with their own build (dynamic linking with an
rpath satisfies this). Static linking or modified OCCT sources would change
these obligations: decide them in `docs/DECISIONS.md` before distributing.
