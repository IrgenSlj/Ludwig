# Sketchbook architecture

The sketchbook is one module: light, fast, and usable outside Ludwig. Every
rule that must behave the same on every device lives once, in Rust, under
test. The browser forwards input and paints. Prototype 4 kept tap timing,
tools, undo and geometry in one script. That is why its double tap behaved
differently from the tested recognizer. Prototype 5 is a rewrite on this
plan, not an extension of P4. P4 stays in the lab as reference only.

## Layers

Each layer uses only the layers above it in this table.

| Layer | Modules | Owns | Shape |
|---|---|---|---|
| Values | `v2`, `frame`, `view` | Points, sheet frames, viewport and home | Value types, pure functions |
| Model | `model`, `order`, `format` | Book, sheets, items, merge stamps, `ludwig.sketch/1` | Plain data, the only thing stored |
| Derive | `outline`, `fill`, `hit` | Outlines, hatch marks, hit and lasso tests | Pure functions of model data, cached by item id and version |
| Change | `edit` | Commit, undo and redo as new edits, merge | Command: every change is an `Edit` |
| Recognize | `taps`, `gesture` | Multi-tap, pen latch, press vs drag, pinch | State machines over timed events; no clock, no I/O |
| Aids | `aid` | Ruler, set squares, T-square, compass, angle snap | Each aid is a `Constraint`; aids chain between input and tool |
| Tools | `tool`, `tool/*` | One state machine per tool; the catalogue of tools and groups | Each implements `Tool`; returns a draft and edits, never mutates |
| Session | `pad` | The single writer: book, history, viewports, recognizers, latch, active tool, last used per group, settings | Facade; `handle(input)` and `command(cmd)` return what changed |
| Scene | `scene` | What painters need: per-item outlines in sheet units, the draft, chrome state | Read model, updated from edits; never stored |

Outside the crate:

- `crates/sketchbook-web` exports one `Pad` to wasm. It holds the export
  attributes only. Commands and chrome state cross as JSON. Scene changes
  cross as little-endian records: each item carries an `f64` origin and its
  points as `f32` offsets from it, so far-from-zero frames keep sub-mm
  detail.
- `apps/sketchpad/` is the browser client: ES modules, no build step, no
  third-party code.
  - `wasm.js` loads the module and wraps the exports.
  - `scene.js` decodes the scene records; it touches no DOM, so Node tests
    use it too.
  - `input.js` turns pointer events, coalesced samples and pressure into
    inputs.
  - `paint.js` draws the scene to a canvas: one `Path2D` per item version and
    one transform per frame.
  - `chrome.js` builds group buttons, flyouts and the context bar from the
    catalogue.
  - `icons.js` holds the drawn instruments and command glyphs.
  - `app.js` wires them together and keeps the book in browser storage.
- `tools/sketchpad.sh` builds the module; `node tools/sketchpad-check.mjs`
  runs it headless against the budgets below.

## Flow

```
pointer event ─ input.js ─▶ Pad::handle(Input)
                              │ screen px → sheet units (viewport, once)
                              ▼
                       recognizers (taps, latch, gesture)
                              ▼
                       aids (constraints, in order)
                              ▼
                       active tool ─▶ Outcome { draft, edits }
                              ▼
                       edit::commit ─▶ scene update ─▶ Effects
                                                         ▼
                              paint.js on the next animation frame
```

## Rules

- **Only the pad commits.** Tools and aids read the book and return edits.
  Nothing else changes it.
- **Time arrives with each input,** in milliseconds. The crate has no clock,
  so a session replays exactly from its input log. Tests record traces and
  check the book and the scene they produce.
- **Coordinates convert once,** in the pad, from screen px to sheet units.
  Tools, aids and the scene work in sheet units only. The scene holds
  geometry in sheet units, and the painter applies the view transform, so
  panning and zooming never rebuild geometry.
- **Derived geometry is cached by item id and version** and never stored.
- **Adding a tool:** one file under `tool/`, one catalogue entry, its tests.
  No code outside the catalogue switches on tool ids.
- **No rule in the client.** No tap timers, geometry, undo or tool state in
  JavaScript. The client may keep paint caches and DOM state only.
- **Budgets:** input to ink within one frame; 60 fps while panning a
  10 000-stroke book; input p99 under 1 ms; wasm at most 512 KB raw and
  160 KB gzip.
- Source files stay under ~600 lines. The crate depends on no workspace crate
  and uses no platform trig, so results match on wasm.

## Extension

Sketch packs are data: media, papers, templates, stamps and hatches, loaded
into the catalogues (`ludwig.sketch-pack/1`). A pack cannot add code.
Loadable code tools are deferred until there is a sandbox story.
