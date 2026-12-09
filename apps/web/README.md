# Browser editor

`index.html` is the Preview 0 client: a hand-written WebGL2 viewport and edit panel. It has no build step and no dependencies. `crates/preview` embeds it and serves it with `ludwig serve`; see DEVELOPMENT.md.

It holds only view state: the camera, the section plane and display options. Every edit is a typed command sent to the engine with the revision it was based on. Meshes are display copies fetched again for the parts the engine rebuilt. Measurements come from the kernel.
Section loops and their dimensions come from `GET /api/section`, which the engine answers with the kernel's exact cut. The clipped mesh only shows where the plane is.
