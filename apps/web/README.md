# Browser editor

`index.html` is the Preview 0 client: a hand-written WebGL2 viewport and edit panel. It has no build step and no dependencies. `crates/preview` embeds it and serves it with `ludwig serve`; see DEVELOPMENT.md.

The client owns the camera, section plane and display options. Every edit is a typed command with its
base revision. Mesh buffers are fetched by part and geometry generation. The measurement panel reports
the kernel's method and solid validation separately. The public test site runs its Wasm engine in a
dedicated worker.

The OCCT host supplies section loops and dimensions through `GET /api/section`. The client shows the
overlay when its revision, axis and offset match the view. The display mesh is clipped by the current plane.
