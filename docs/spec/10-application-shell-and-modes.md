# 10 — Application shell, workspaces and modes

Documents 01–09 define the geometry, document and preview cores. This document
defines the shell that turns those crates into a usable application: the main
loop, the UI framework contract, screens/workspaces/areas, the property and
outliner editors, modes, preferences, notifications and undo history. It is the
layer an AI client and a person both sit on top of.

The shell never owns document state. It renders evaluated snapshots and submits
commands through the engine dispatcher ([07](07-document-commands-undo.md)). It
never mutates geometry, never reaches into a kernel handle, and never bypasses
command validation.

## 1. Application object

```rust
pub struct App {
    pub engine: EngineClient,          // command dispatcher (doc 07)
    pub session: Session,              // open document(s), active scene, mode
    pub ui: UiState,                   // workspaces, areas, focus, tool settings
    pub prefs: Preferences,
    pub jobs: JobScheduler,            // doc 14
    pub keymap: Keymap,
    pub platform: PlatformServices,    // files, clipboard, dialogs, time
    pub clock: FrameClock,
}
```

Rules:

- One `App` per process/window. A document may be open in more than one window
  through the same engine session, but only one owns the edit lock.
- `App` is not serialized; `Preferences` and `UiState` layout are.
- The engine may run in-process (native) or behind a session-scoped loopback
  endpoint (browser); the shell speaks the same command interface either way.

## 2. Main loop

A single, fixed-order frame loop. Input is coalesced; update is deterministic;
rendering never mutates the document.

```text
loop {
    pump_platform_events();       // input, window, files, device events
    dispatch_input_to_ui();       // keymap → operators/tools (doc 12)
    run_modal_tools();            // active modal operator gets events first
    poll_jobs();                  // integrate completed background work (doc 14)
    apply_evaluated_snapshots();  // swap in new evaluated meshes by revision
    layout_ui();
    render_frame();               // doc 08 viewport + UI paint
    present();
}
```

Contracts:

- **Input order**: active modal tool → focused area → global keymap → default.
  A handler that consumes an event stops propagation unless it declares
  pass-through.
- **Coalescing**: pointer motion may be coalesced within a frame; button and key
  edges are never dropped.
- **Determinism**: the update step is a pure function of `(state, events,
  completed_jobs)`. No wall-clock-dependent geometry.
- **Frame budget**: interactive orbit holds the 16.7 ms p95 target from
  [08](08-preview-viewport-and-gpu.md); UI paint is budgeted separately and
  measured.
- **Redraw on demand** is allowed (idle frames do no work) but the loop must
  still poll jobs and platform events.

## 3. Platform services

Everything platform-specific is behind one trait so native and web builds share
the shell.

```rust
pub trait PlatformServices {
    fn now(&self) -> Instant;
    fn clipboard_text(&self) -> Option<String>;
    fn set_clipboard_text(&self, s: &str);
    fn open_file_dialog(&self, filter: &[FileFilter]) -> Option<PathBuf>;
    fn save_file_dialog(&self, suggested: &str, filter: &[FileFilter]) -> Option<PathBuf>;
    fn read_file(&self, path: &Path) -> Result<Vec<u8>>;
    fn write_file_atomic(&self, path: &Path, bytes: &[u8]) -> Result<()>;
    fn open_url(&self, url: &str);
    fn window_scale(&self) -> f32;
}
```

Rules:

- Web implements these with the browser APIs; native with the OS. The shell never
  calls `std::fs` directly.
- File dialogs and I/O run through jobs ([14](14-jobs-scheduling-and-main-loop.md))
  so the frame never blocks on disk.
- No platform type leaks above this trait.

## 4. Screens, workspaces and areas

The window is a tree of areas; a workspace is a named area layout.

```rust
pub struct Workspace { pub name: String, pub root: AreaNode }
pub enum AreaNode {
    Split { dir: SplitDir, ratio: f32, a: Box<AreaNode>, b: Box<AreaNode> },
    Leaf(Area),
}
pub struct Area {
    pub kind: EditorKind,     // Viewport, Outliner, Properties, Timeline, Console, ...
    pub state: EditorState,   // per-editor UI state, serialized
}
```

Rules:

- Serialize the workspace layout by name; restore on launch. Unknown editor kinds
  fall back to a placeholder, never crash.
- Default workspaces: **Model** (viewport + outliner + properties), **Sketch**
  (2D viewport + constraints + properties), **Preview** (viewport + material
  preview), **AI** (viewport + conversation/plan panel — see
  [15](15-ai-and-agent-integration.md)).
- An area can be maximized, split, swapped; layout changes are UI state, never
  document state.
- Keyboard focus is explicit and restored with the layout.

## 5. Editors

Each editor implements a common contract.

```rust
pub trait Editor {
    fn kind(&self) -> EditorKind;
    fn draw(&mut self, ui: &mut Ui, ctx: &EditorContext);
    fn handle_input(&mut self, ev: &InputEvent, ctx: &EditorContext) -> InputResult;
    fn save_state(&self) -> UiStateBlob;
    fn restore_state(&mut self, blob: &UiStateBlob);
}
```

Editor kinds in scope:

| Editor | Responsibility |
|---|---|
| Viewport | Camera, selection, tools, gizmos, overlays (docs 08, 12). |
| Outliner | Scene/collection/object tree, visibility, selection, rename, drag-reparent (doc 11). |
| Properties | Schema-driven property tabs for the active entity (section 6). |
| Sketch / constraints | 2D profile editing and the constraint list (doc 03). |
| Material / node | Material slots and a node graph for preview appearance (doc 13). |
| History | Undo/redo stack with labels, jump-to-state. |
| Console / diagnostics | Structured diagnostics, warnings, job log. |
| Conversation / plan | AI plan, proposals, diffs and approvals (doc 15). |

## 6. Schema-driven property editor

The property editor is generated from the runtime property schema
([07](07-document-commands-undo.md) §3), never hand-coded per entity.

- Group properties by declared group and order.
- Render typed widgets from `PropType` and validate with `Value` conversion.
- Unit-bearing properties show and accept the document unit; conversion happens
  at the widget edge.
- Editing a property emits a one-property command (or an in-progress drag that
  previews and commits on release).
- Array/collection properties (material slots, modifiers) render reorderable
  lists with add/remove.
- Read-only, hidden and conditional flags come from the schema.

## 7. Modes

A mode is an explicit editing state that changes what tools, operators and
selection mean. Modes are a stack, not ad-hoc booleans.

```rust
pub enum Mode { Object, EditMesh, EditCurve, Sketch, Material, Preview }
pub struct ModeStack { stack: Vec<Mode> }
```

Rules:

- The active mode and its target (which object, which data) are part of the
  session, resolvable as the **context** an operator polls (doc 12).
- Entering/exiting a mode flushes pending drags, snapshots edit state for
  edit-mode undo ([07](07-document-commands-undo.md) §7), and updates the UI.
- Mode switch never mutates geometry; it only changes the edit target and tool
  set.
- Object mode edits placements and document structure; mesh/curve/sketch modes
  edit one target's data.

## 8. Selection model

Two tiers:

- **Document selection** (persisted, per scene): object-level selected set and
  active object. This is what commands target.
- **Element selection** (transient, edit mode): vertices/edges/faces or sketch
  points, stored in an `IndexMask`/flags on the working copy (docs 02, 05).

Rules:

- Changing mode converts or clears element selection per a declared rule.
- The active element is distinct from "selected" so an operator can act on an
  active-but-unselected element.
- Selection is never the authority for what is saved; it is session state, though
  it may be snapshotted for undo UX.

## 9. Notifications, status and progress

- A single notification channel shows info/warning/error with a stable code and
  an optional action ("Show in outliner", "Undo").
- Background jobs report progress and cancellation in the status bar
  ([14](14-jobs-scheduling-and-main-loop.md)).
- Diagnostics from proposals and commits surface identically in the UI and the AI
  panel ([07](07-document-commands-undo.md) §11).
- The console retains a bounded, structured log; sensitive values are redacted.

## 10. Preferences

```rust
pub struct Preferences {
    pub units: Units,
    pub theme: Theme,
    pub keymap: KeymapId,
    pub viewport: ViewportPrefs,      // nav style, defaults
    pub autosave: AutosavePrefs,
    pub ai: AiPrefs,                  // doc 15
    pub accessibility: A11yPrefs,
}
```

Rules:

- Preferences are user-scoped, persisted atomically, and validated; a corrupt
  file falls back to defaults with a warning.
- Document units/tolerance remain document state, not preferences; preferences
  only seed new documents and the UI display.
- Changing preferences never mutates open documents.

## 11. History UI

- Show undo/redo entries with labels, revision, and author (person or agent).
- Jump-to-state applies an inverse chain or restores a snapshot; the chosen
  semantics match [07](07-document-commands-undo.md) §7 exactly.
- The history is read from the engine, not reconstructed in the UI.

## 12. Native and web parity

- One shell, one editor set, one theme model. Platform differences are confined
  to `PlatformServices` and the GPU backend.
- The web build must not depend on blocking file dialogs or synchronous I/O.
- Feature detection gates optional capabilities (clipboard variants, file system
  access) with graceful degradation.

## 13. Acceptance for this document

- [ ] Main loop order is fixed; input is coalesced; button/key edges are never
      dropped; idle frames do no work.
- [ ] An area can be split, maximized and restored; layout round-trips by name.
- [ ] Property editor is generated from the schema; a schema change appears
      without per-editor code.
- [ ] Entering and leaving each mode preserves document state and converts or
      clears element selection per the declared rule.
- [ ] The console shows every proposal/commit diagnostic with a stable code.
- [ ] Preferences persist atomically and never mutate documents.
- [ ] The same workspace renders and behaves on native and web targets.
- [ ] Interactive orbit holds the 16.7 ms p95 budget on the reference laptop.
