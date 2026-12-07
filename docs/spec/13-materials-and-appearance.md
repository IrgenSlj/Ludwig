# 13 — Materials, shading and appearance

Appearance is needed for an intelligible preview and for interchange, not for
final photorealistic rendering. This document defines the material datablock, the
node/socket graph that describes surface appearance, texture inputs, UV mapping,
material slots, the preview shading model and how appearance maps across formats.
Preview rendering itself is specified in [08](08-preview-viewport-and-gpu.md).

## 1. Material datablock

```rust
pub struct Material {
    pub id: EntityId,
    pub name: String,
    pub graph: ShaderGraph,
    pub preview: PreviewSettings,      // default solid color, thumbnail key
    pub blend: BlendMode,              // Opaque | AlphaClip | AlphaBlend
    pub double_sided: bool,
}
```

Rules:

- A material is an entity referenced by slot index; slots live on the object
  ([11](11-scene-graph-and-objects.md) §2) and per-face `material_index` on the
  mesh ([02](02-attribute-and-mesh-representations.md) §3).
- Materials are shared by reference; editing a shared material updates every user
  until made single-user ([11](11-scene-graph-and-objects.md) §5).
- The material is declarative; evaluated shader programs and thumbnails are
  derived and disposable.

## 2. Shader graph

A small data-flow graph of typed nodes and sockets, evaluated to a preview
shading program. It is deliberately a closed, typed subset — enough to describe
appearance, not a general compute language.

```rust
pub struct ShaderGraph {
    pub nodes: Arena<ShaderNode>,
    pub links: Vec<SocketLink>,
    pub output: SocketRef,             // the surface socket
}
pub struct ShaderNode {
    pub id: NodeId,
    pub kind: ShaderNodeKind,
    pub inputs: Vec<Socket>,
    pub outputs: Vec<Socket>,
}
pub struct Socket {
    pub name: String,
    pub ty: SocketType,                // Float | Color | Vector | Shader | Texture
    pub default: Value,
    pub connected: Option<SocketRef>,
}

pub enum ShaderNodeKind {
    // surface
    Principled, Emission, Transparent, Mix, Add,
    // inputs
    BaseColor, Metallic, Roughness, Specular, NormalMap, Alpha, Opacity,
    ImageTexture, UVMap, Mapping, GeometryNormal,
    // procedural (preview)
    Noise, Gradient, Checker, Fresnel,
    // math
    Math, VectorMath, ColorRamp, Combine, Separate,
}
```

Rules:

- Sockets are typed; linking validates type compatibility. Vector↔Color is
  explicit via `Combine`/`Separate`, not implicit.
- One surface output; a node graph that does not terminate in a surface is
  rejected.
- Cycles are rejected (it is a DAG).
- The graph is persisted structurally (nodes, sockets, links, defaults), never as
  compiled shader text.
- Evaluation lowers the graph to the preview shader ([08](08-preview-viewport-and-gpu.md)
  §3); unsupported nodes degrade to a declared fallback and emit a diagnostic,
  never a crash or a wrong image.

## 3. Surface parameters

The preview surface follows a small metallic/roughness model (the "PBR-lite" of
[08](08-preview-viewport-and-gpu.md) §6):

| Parameter | Meaning |
|---|---|
| base_color | Albedo, linear. |
| metallic | 0 = dielectric, 1 = metal. |
| roughness | Microfacet roughness. |
| specular | Dielectric specular level. |
| normal | Tangent-space normal perturbation. |
| emission | Emissive colour × strength. |
| alpha | Opacity, with the material's blend mode. |

- Values are linear; the display transform handles sRGB output
  ([08](08-preview-viewport-and-gpu.md) §6).
- A default material is present on every mesh; missing slots fall back to it with
  a warning, never a checker crash.

## 4. Textures and images

```rust
pub struct Image {
    pub id: EntityId,
    pub name: String,
    pub width: u32, pub height: u32,
    pub format: ImageFormat,          // 8-bit sRGB, 8-bit linear, 16-bit, HDR
    pub color_space: ColorSpace,      // SRGB | Linear | NonColor
    pub source: ImageSource,          // Embedded(bytes) | File(Path) | Generated
    pub mips: bool,
}
```

Rules:

- Color space is explicit per image; base-colour textures default to sRGB,
  normal/roughness/metallic to linear.
- Embedded source keeps documents portable; file source records a relative path
  and a content hash for relinking.
- Decoding and upload run as jobs ([14](14-jobs-scheduling-and-main-loop.md));
  the frame never blocks on image decode.
- Generated textures are deterministic from a seed; no unseeded randomness.

## 5. UV mapping

- UVs are a corner-domain attribute ([02](02-attribute-and-mesh-representations.md)
  §3); multiple UV layers per mesh are allowed with a named active layer.
- A `UVMap` node selects a layer; `Mapping` applies translation/rotation/scale.
- Unwrapping operators are mesh operators ([05](05-topology-edit-mesh-and-operations.md))
  and are optional in early phases; a primitive supplies a default UV layer.
- UV seams are edge attributes; they drive unwrap but do not affect shading alone.

## 6. Material slots and assignment

- Object slot list maps slot index → material entity. Mesh faces carry
  `material_index` into that list.
- Assign/slot operations are commands: add slot, remove slot (reindex faces),
  assign selected faces, link object slots to data slots.
- Removing a slot that faces reference must reindex or block with a typed error;
  never leave dangling indices.

## 7. Preview shading shortcut

- The viewport's solid mode can ignore materials and show a neutral studio shade
  by normal; material mode lowers the graph.
- Material thumbnail/preview is rendered offscreen with the same preview pipeline
  ([08](08-preview-viewport-and-gpu.md) §12), cached by graph hash.
- No global illumination, caustics or path tracing; ambient/sky or IBL only.

## 8. Interchange

| Direction | Policy |
|---|---|
| glTF import | Map base color/metallic/roughness/normal/emissive/alpha into a Principled node graph; keep image references. Report unmappable extensions. |
| glTF export | Lower the supported subset back to glTF PBR; bake or drop unsupported nodes with a report. |
| STEP/DXF | No appearance in the geometry exchange; appearance is document-only. |

- Every import/export records what was preserved, approximated or lost
  ([09](09-io-testing-and-roadmap.md) §1).

## 9. Determinism and validation

- Graph evaluation order is deterministic (topological, tie-break by stable node
  id).
- All texture sampling that feeds geometry (if any) uses defined seams and
  filtering; appearance must not affect geometry.
- Material, node and link changes are commands and undoable.

## 10. Acceptance for this document

- [ ] A default material is present; a missing slot falls back with a warning.
- [ ] Type-incompatible socket links are rejected; graph cycles are rejected.
- [ ] An unsupported node degrades with a diagnostic, not a crash or wrong image.
- [ ] Image colour space drives sampling; decode runs off the frame thread.
- [ ] Multiple UV layers resolve correctly; a `Mapping` node transforms UVs.
- [ ] Removing a referenced slot reindexes or errors, never dangles.
- [ ] glTF material round-trips the supported subset with a loss report.
- [ ] Material thumbnails render offscreen and cache by graph hash.
