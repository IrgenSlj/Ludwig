# 08 — Preview viewport and GPU

The preview viewport is interactive and rasterised; it is not the final
offline renderer. It must hold a 16.7 ms frame budget on the reference laptop
while orbiting, picking and snapping, on native and web targets. This document
defines the GPU abstraction, draw manager, preview shading modes, uploads,
picking, snapping overlays, gizmos, camera and performance.

## Precision contract for 2D and 3D

The document owns lengths in model millimetres and positions in local `f64` frames. A view carries a source
revision, an explicit model-to-view transform and a local render origin. Sheet views add a separate view-to-paper
transform in paper millimetres and their declared scale. Pixel aperture, model tolerance and print scale are
independent quantities. A pick converts its screen aperture into view units and returns a model-space point with
its analytic reference. Round only the displayed value.

Ludwig 2D preserves line and circular-arc primitives through the scene boundary. Use the same geometry for
snaps, point selection, and eraser sweeps. Where a renderer needs tessellation, qualify it to a screen-space
deviation budget at the current zoom, using a local origin before narrowing coordinates for upload. The
first viewport acceptance case targets at most 0.5 CSS px of deviation from the analytic centreline, including
snapped preview and committed drawing. Measure the sparse and dense snap cases separately and time the full
pointer-to-paint path on a reference machine. The Pad can share this curve representation and the relevant
selection and navigation commands alongside the ink paths it already uses.

The first 2D to 3D handoff supplies oriented, validated planar loops, source curve IDs, an explicit plane frame
and model millimetres. Reject open, self-intersecting or tolerance-ambiguous boundaries before extrusion. A
section projects back into the same planar representation with its source revision, plane, occurrence and
curve provenance. Start with one part and one hole. Verify width, depth, arc radius and placement after
extrusion, section, save/reopen and STEP import. Use that projection for vector sheets and their measurements.

In 3D, meshes and pick buffers carry a geometry generation per part. Instances carry their own transform and
identity. A section result is bound to the document revision and exact plane inputs. Display only results that
match the active view. Report measurement provenance and topology verification independently, with mesh-based
measurements labelled as estimates. The OCCT comparison host and the browser test host keep their current
renderers while these contracts are qualified. The GPU design below is a later implementation option.

## 1. Target and constraints

- Two clients share one rendering core: a native build (desktop) and a browser
  build (WebGPU). Both speak the same shader language and the same draw model.
- Inputs are evaluated `AttrMesh` buffers plus a scene of instances/transforms.
- Never block the UI thread on geometry evaluation; stream evaluated buffers and
  upload incrementally (doc 06 tags → doc 08 uploads).
- The viewport owns camera, selection state, construction plane and transient
  drag previews; it submits unit-bearing commands on commit (doc 07).

## 2. GPU abstraction

Wrap the platform graphics API in a thin `gpu` module. Do not build a heavy
engine abstraction; expose the small set of resources the renderer needs, with
RAII and explicit lifetimes.

```rust
pub struct Gpu { device: Device, queue: Queue }
pub struct Buffer { /* handle + size + usage */ }
pub struct Texture { /* handle + format + size + layers */ }
pub struct Sampler { /* ... */ }
pub struct ShaderModule { /* compiled WGSL */ }
pub struct RenderPipeline { /* vertex/index layout, targets, depth/stencil */ }
pub struct BindGroup { /* uniform/texture bindings */ }

impl Gpu {
    pub fn create_buffer(&self, size: u64, usage: BufferUsage) -> Buffer;
    pub fn write_buffer(&self, b: &Buffer, offset: u64, data: &[u8]);
    pub fn create_render_pipeline(&self, desc: &PipelineDesc) -> RenderPipeline;
    pub fn submit(&self, encoder: &CommandEncoder);
}
```

Rules:

- Use the platform API directly (`wgpu` on native and web) behind these types;
  avoid leaking API-specific types above the module.
- Handle device loss: catch, recreate resources from evaluated data, restore the
  view; never lose document state.
- Async pipeline compilation; cache pipelines by state key.
- Resource registry with explicit destroy; no unbounded growth across edits.

## 3. Shader system

- One shader source language, compiled to all targets. Use a compositional
  builder with named stages and `#include`-style modules, then specialise per
  preview mode via pipeline constants or defines.
- Variants: solid, shaded, material, wireframe, picking-id, outline, overlay.
- Keep a small uniform layout shared across modes (camera, transform, light,
  material params) so batching is predictable.

```rust
pub struct ShaderKey { pub mode: ShadeMode, pub flags: ShaderFlags }
pub struct ShaderCache { /* key -> ShaderModule + pipeline variants */ }
```

Rules:

- Deterministic compilation and cache keys; the same key reuses the pipeline.
- Shader errors are surfaced with the failing stage and line; never silently
  fall back to a wrong image.

## 4. Draw manager

Collects drawables for each viewport and batches them.

```rust
pub struct DrawManager { batches: Vec<Batch>, overlays: Vec<Overlay>, passes: Vec<Pass> }
pub struct Batch {
    pub pipeline: PipelineKey,
    pub vertex: Buffer, pub index: Buffer,
    pub instances: Buffer,           // per-instance transforms
    pub ranges: Vec<DrawRange>,      // sub-ranges by material/primitive
}
```

Procedure per frame:

1. Collect visible instances (frustum culling).
2. Group by pipeline/material; build or reuse batches.
3. Upload only changed buffers (section 5).
4. Encode passes: opaque depth, transparent (sorted), picking-id, overlay.
5. Present.

Rules:

- Draw-call count should be independent of repeated instances (instancing).
- Sort transparent objects back-to-front.
- Depth prepass optional for opaque; keep it simple and measure.
- Never rebuild a whole batch when one instance moved.

## 5. Attribute-to-GPU upload

Map `AttrMesh` changes to minimal buffer updates using the same tags as doc 02.

| Tag / change | Upload |
|---|---|
| positions only | position buffer range |
| normals only | normal buffer range |
| UV/colour only | attribute buffer range |
| topology/face_offsets/corner arrays | rebuild index + all attributes |
| transform only | instance buffer |
| material only | material uniform range |

```rust
pub struct GpuMesh { pub pos: Buffer, pub nrm: Buffer, pub uv: Buffer,
                     pub col: Buffer, pub idx: Buffer, pub topology_version: u64 }
```

Rules:

- Keep a `topology_version` and per-attribute versions; upload the diff.
- Interleave optional; separate buffers simplify partial updates. Choose one and
  measure on reference hardware.
- Index type `u32` on the GPU; positions/normals `f32×3`; uv `f32×2`; colour
  `u8×4` normalized or `f32×4`.
- Reuse buffer allocations across edits with a free list to avoid churn.

## 6. Preview shading modes

All modes are rasterised approximations; none is a physically-based offline
renderer.

| Mode | Content |
|---|---|
| Solid | Flat/studio shading by surface normal; optional matcap-like look; quick silhouette readability. |
| Shaded | PBR-lite: diffuse + specular (GGX approx), simple ambient/sky or IBL, optional screen-space AO. |
| Material | Approximate BSDF using base colour, metallic, roughness, normal; simple IBL; no caustics/GI. |
| Wireframe | Edge overlay from topology/edge segments. |
| Overlay | Selection, grid, axes, dimensions, snap markers, gizmos. |

Rules:

- Linear workflow: work in linear colour, output sRGB with a basic tone map.
- One directional light plus ambient/sky by default; IBL cubemap optional.
- Shadows optional and cheap (single map) or omitted in the first phase; record
  the choice.
- Keep shaders within the web target's limits (texture units, features).

## 7. Picking and selection

Two-stage picking:

1. **Fast hover**: render an id-buffer pass encoding object/face/edge/vertex
   identifiers to an offscreen target; read back the pixel under the cursor.
2. **Exact confirmation**: raycast against exact geometry (BVH over evaluated
   triangles; exact B-rep for precise edges/faces) to confirm and refine.

```rust
pub struct PickId { pub kind: PickKind, pub object: u32, pub element: u32 }
pub fn pick_id_pass(scene: &Scene, view: &Camera, cursor: Vec2) -> Option<PickId>;
pub fn pick_exact(scene: &Scene, ray: &Ray, mode: PickMode, tol: f64) -> Option<PickResult>;
```

Rules:

- Encode ids without collisions under the id-buffer bit budget; document the
  limit and fall back to exact raycast when exceeded.
- Selection modes: vertex, edge, face; convert/grow/shrink (doc 05).
- Respect occlusion (depth) and visibility flags.
- Deterministic tie-breaking (nearest, then lowest stable id).

## 8. Snapping overlays

Snapping resolves analytically (doc 03 §8); the viewport only displays markers
and routes the resolved point into the tool.

```rust
pub struct SnapVisual { pub kind: SnapKind, pub world: Vec3, pub screen: PVec2, pub label: Option<String> }
```

Rules:

- Enumerate exact candidates, choose by priority then distance, then project for
  the marker.
- Marker must sit on the exact snapped point, not a rounded pixel.
- Snap kinds on/off are tool state, not document state.
- Grid and axes come from the construction plane (doc 03 §1).

## 9. Gizmos

Translate/rotate/scale handles with hit-testing and drag.

```rust
pub enum GizmoMode { Translate, Rotate, Scale }
pub struct Gizmo { pub mode: GizmoMode, pub origin: Vec3, pub orientation: Mat3 }
```

Rules:

- Hit-test handles in screen space with a pixel tolerance; resolve to an axis,
  plane or uniform handle.
- Drag produces a transform applied to the selection; numeric input overrides
  the mouse.
- Show live preview (transient), commit on release as a command (doc 07).
- Orientation: global, local, plane, or element normal.

## 10. Camera, construction plane and sections

- Orbit/pan/zoom; orthographic and perspective; framing selected or all.
- Near/far derived from scene bounds; depth precision tuned per view.
- Construction plane rendered as a grid with axes; dragging on it produces plane
  coordinates.
- Section/clipping: a plane clip in the fragment shader; optional section caps
  from exact section wires (doc 04 §6) for a filled preview.

```rust
pub struct Camera { pub projection: Projection, pub view: Mat4, /* ... */ }
pub enum Projection { Perspective { fov: f32, near: f32, far: f32 }, Orthographic { scale: f32 } }
```

## 11. Performance and budgets

- Target 16.7 ms/frame for interactive orbit on the reference laptop; measure
  p95 frame time.
- Instruments: GPU timing queries, CPU encode time, upload bytes/frame, draw
  calls, triangle count.
- Techniques: frustum culling, instancing, incremental uploads, LOD from
  evaluated preview, async pipeline creation, buffer reuse.
- Web target: watch wasm memory, feature limits, and shader complexity.
- Budgets are set from reproducible measurements (doc 09), not guesses.

## 12. Headless preview and tests

- Support offscreen rendering for golden-image and pick tests without a window.
- Same code path as interactive rendering; only the surface differs.
- Golden tests: render fixed scenes at fixed camera/resolution; compare within a
  declared pixel tolerance.
- Pick tests: synthetic scenes with known ids; assert the exact pick.

## 13. Acceptance for this document

- [ ] Same scene renders correctly on native and web targets.
- [ ] One shader source compiles to all preview modes.
- [ ] Draw-call count is independent of repeated instances.
- [ ] Golden-image tests pass per mode within pixel tolerance.
- [ ] Colours round-trip through the linear/sRGB pipeline within tolerance.
- [ ] Moving one vertex uploads only the affected range.
- [ ] Hover picks match exact raycast on edge cases.
- [ ] Vertex/edge/face selection renders and converts correctly.
- [ ] Snap markers land on exact snapped points.
- [ ] Gizmo drag produces the expected transform; numeric input overrides.
- [ ] Section clip matches the exact section plane.
- [ ] Device loss recovers without losing document state.
- [ ] 16.7 ms p95 frame budget met on the reference laptop.
