# 16 — Extensibility, integration and settings

Ludwig should remain a stable core with clear extension points, so standard
features and later AI features grow without forking the engine. This document
defines the extension surface, the scripting/plugin boundary, custom data, the
integration protocols and the settings that govern them. It does not prescribe a
specific plugin format beyond the engineering constraints.

## 1. What is extensible

Each extension point is a typed registry with validation, versioning and a
declared capability set. Nothing extends by patching internals.

| Extension point | Registered artifact | Contract |
|---|---|---|
| Operators and tools | `OperatorDesc`, `ToolDesc` | [12](12-operator-tool-and-input.md) |
| Modifiers | `ModifierKind` + evaluator | [06](06-procedural-modifiers-and-evaluation-graph.md) |
| Shader nodes | `ShaderNodeKind` + lowerer | [13](13-materials-and-appearance.md) |
| Import/export formats | `FormatAdapter` | [09](09-io-testing-and-roadmap.md) |
| Primitive builders | `MeshPrimitive` / profile builder | [05](05-topology-edit-mesh-and-operations.md) |
| Constraints | `Constraint` + residual/Jacobian | [03](03-profile-and-2d-drafting.md) |
| AI tools | derived from operators | [15](15-ai-and-agent-integration.md) |

Rules:

- Extension artifacts carry a stable id, a version and a compatibility range; the
  loader rejects incompatible ones with a diagnostic.
- An extension declares its capabilities (read entities, write entities, spawn
  jobs, access network) and receives only those handles.
- Extension registration happens at startup and is deterministic; the same set of
  extensions yields the same ids and evaluation order.

## 2. Scripting and plugins

Two tiers, chosen for safety over convenience:

1. **Declarative macros** — recorded operator sequences
   ([12](12-operator-tool-and-input.md) §7). No code execution; portable and
   sandboxed by construction.
2. **Sandboxed plugins** — compiled to a portable, memory-safe target and loaded
   through the same capability boundary (WebAssembly-style isolation). A plugin
   talks to the core only through the command dispatcher and the typed registries.

Rules:

- The core does not embed an arbitrary language runtime in the first phases; the
  command protocol is the extension API, which keeps AI, scripts and plugins on
  one validated path.
- Plugins cannot access the document, filesystem, GPU or network directly; they
  request commands and capabilities.
- A plugin that panics, loops or exceeds its budget is terminated without
  corrupting the document or the frame loop ([14](14-jobs-scheduling-and-main-loop.md)).
- Plugin failures surface as diagnostics; the document stays consistent.

## 3. Custom data

- Custom attributes live in the typed attribute system
  ([02](02-attribute-and-mesh-representations.md) §2) with namespaced names;
  they propagate through operators via the declared contract.
- Custom properties on entities use the property schema with namespaced keys and
  are persisted, introspected and exposed to the AI surface like built-ins.
- Custom data must not collide with reserved leading-dot names; the loader
  enforces the namespace.

## 4. Integration protocols

| Protocol | Use | Constraint |
|---|---|---|
| Local command client (stdio) | Same-machine UI, CLI and MCP. | Session-scoped, no network. |
| Streamable HTTP | Hosted project workers. | Authenticated, revision-checked, same dispatcher. |
| File interchange | STEP, DXF, glTF, OBJ, STL. | Through `FormatAdapter`, loss reported ([09](09-io-testing-and-roadmap.md)). |
| AI provider | Model calls for planning. | Local-first, opt-in remote, redaction ([15](15-ai-and-agent-integration.md)). |

Rules:

- All non-file protocols speak the same command vocabulary and revision contract;
  a client cannot get a different result by changing transport.
- Remote access requires authentication and per-scope authorization; a worker sees
  only its project.
- Every protocol call is logged with origin, revision and outcome (redacted).

## 5. Configuration and settings

```rust
pub struct Settings {
    pub app: Preferences,             // doc 10 §10
    pub engine: EngineSettings,       // tolerance defaults, kernel backend
    pub extensions: ExtensionSettings,// enabled plugins, capabilities granted
    pub ai: AiPrefs,                  // doc 15 §9
    pub telemetry: TelemetryPrefs,    // opt-in only
}
```

Rules:

- Settings are user-scoped, versioned and atomically persisted; a corrupt file
  falls back to defaults with a warning.
- Enabling an extension shows the capabilities it will receive; capabilities are
  revocable at runtime.
- Engine settings seed new documents; they never silently change an open
  document's declared units or tolerance.

## 6. Versioning and compatibility

- The document schema version ([07](07-document-commands-undo.md) §5) and the
  extension API version are independent and both gated.
- An extension built for an older API is loaded only if the compatibility range
  covers the current core; otherwise it is disabled with a diagnostic.
- Removing an extension must not orphan its data: custom attributes/properties
  remain readable (as opaque) and are preserved on save.
- Deprecations are announced in the changelog and kept for at least one minor
  cycle.

## 7. Observability for extensions

- Per-extension timing, command counts and failures are recorded.
- The console attributes diagnostics to the extension id.
- A misbehaving extension can be disabled from the settings without restarting the
  document.

## 8. Acceptance for this document

- [ ] Every extension point registers with a stable id, version and capability set.
- [ ] The loader rejects incompatible artifacts with a diagnostic, no crash.
- [ ] Plugins reach the core only through the dispatcher; direct access is denied.
- [ ] A failing or runaway plugin is terminated without corrupting the document.
- [ ] Custom attributes/properties are namespaced, persisted and visible to the AI
      surface.
- [ ] All protocols produce identical results for the same command at the same
      revision.
- [ ] Disabling an extension preserves its data as opaque and readable.
- [ ] Settings persist atomically and never mutate open documents.
