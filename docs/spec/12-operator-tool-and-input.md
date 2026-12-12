# 12 — Operators, tools and input

The shell (10) and the engine
([07](07-document-commands-undo.md)) meet at the operator: the unit that turns an
intent ("extrude this face by 50 mm") into a validated command and a transaction.
This document defines the operator model, context resolution, the modal event
lifecycle, tools, keymaps, repeat/last-operator, macro operators and how the UI,
the command palette and the AI client all share one dispatch path.

## 1. Operator contract

An operator is a typed descriptor with a poll, an execute path and an optional
modal loop. It is the only place UI input becomes a command.

```rust
pub struct OperatorDesc {
    pub id: OperatorId,               // stable, namespaced: "mesh.extrude_region"
    pub label: String,
    pub props: &'static [PropertyDef],// params schema (doc 07 §3)
    pub flags: OperatorFlags,         // REGISTER | UNDO | MODAL | MACRO | ...
    pub poll: fn(&Context) -> bool,
    pub invoke: InvokeFn,             // interactive start; may enter modal
    pub exec: ExecFn,                 // non-interactive; one-shot
}

pub type ExecFn = fn(&mut OpCall) -> Result<OpStatus>;
pub type InvokeFn = fn(&mut OpCall) -> Result<OpStatus>;

pub enum OpStatus { Finished, Cancelled, Running /* modal keeps going */ }
```

Rules:

- `poll` is pure and cheap; it decides availability from the active context
  (mode, target, selection). The UI greys out, the AI planner filters, and the
  command palette hides the same way.
- `exec` must be deterministic and side-effect-free until it submits a command.
- An operator with `UNDO` produces exactly one transaction per finished call
  (multiple commands inside one transaction are allowed).
- Parameters come from the schema, are unit-bearing where declared, and validate
  before submission.
- Operators never mutate the document directly; they build a `Command` and call
  the engine dispatcher ([07](07-document-commands-undo.md) §4).

## 2. Context resolution

The context answers "what is the operator acting on, in which mode, from which
editor".

```rust
pub struct Context {
    pub mode: Mode,                    // doc 10 §7
    pub scene: EntityId,
    pub active_object: Option<EntityId>,
    pub selected_objects: Vec<EntityId>,
    pub edit_target: Option<EditTarget>,   // mesh/curve/sketch data + selection
    pub area: EditorKind,
    pub region: Option<RegionId>,          // viewport vs panel
    pub settings: ToolSettings,
    pub units: Units,
    pub cursor: Option<Cursor3D>,          // exact world cursor when in 3D
}
```

Rules:

- Context is derived, never stored as a second source of truth; it is rebuilt
  each call from session + engine snapshot.
- 2D sketch operators read the construction plane; 3D operators read the cursor
  and orientation ([08](08-preview-viewport-and-gpu.md) §9).
- `poll` failures return a typed reason for the command palette and planner, not
  a silent no-op.

## 3. Modal lifecycle

Interactive operators (drag, draw, grab, rotate, scale, knife) run a modal loop
fed by the main loop's event pump.

```text
invoke(op):
    build initial state from context and mouse
    return Running          # modal owns input
modal_event(ev):
    update transient state  # never mutates the document
    on confirm (release/Enter): exec → submit command(s) → Finished
    on cancel (Esc/right): discard transient → Cancelled
```

Rules:

- Transient previews are disposable; cancel leaves the document byte-identical.
- Only one modal operator is active per area. A new invocation finishes the
  running one (what it made is kept, as on Enter), then starts; only Esc discards.
- Modal operators honour the cancel token and never block the frame loop.
- Numeric entry during a modal overrides the pointer-derived value and must
  reproduce the exact transform (05 §7.13).

## 4. Tools versus operators

- An **operator** runs once and finishes (extrude, delete, apply transform).
- A **tool** is a persistent mode-like operator that stays active across many
  invocations (select, move-widget, draw-line, measure). A tool may itself invoke
  operators per gesture.

```rust
pub struct ToolDesc {
    pub id: ToolId,
    pub label: String,
    pub settings: &'static [PropertyDef],   // tool settings, session-scoped
    pub activate: fn(&mut ToolState, &Context),
    pub deactivate: fn(&mut ToolState, &Context),
    pub handle_input: fn(&mut ToolState, &InputEvent, &Context) -> InputResult,
}
```

- Tool settings are session state, not document state (snap on/off, offsets,
  radius). Tools may expose a settings bar in the header.
- Switching tools finishes any in-progress gesture and keeps it.
- An **aid** (a drafting instrument, a guide) is laid by a command and outlives
  it as session state. Esc while its own command is current removes it; Enter
  and a new command leave it; a double tap on its body removes it. Only the
  current command shows as pressed; an aid that is out has its own quiet mark.
- At rest, Enter repeats the last command (§6).
- The active tool per area is part of the serialized UI state.

## 5. Input events and keymap

```rust
pub enum InputEvent {
    Key { code: KeyCode, pressed: bool, modifiers: Mods, repeat: bool },
    Pointer { pos: PVec2, button: Option<MouseButton>, pressed: bool, modifiers: Mods },
    Wheel { delta: f32, modifiers: Mods },
    Text { ch: char },
    // window, file-drop, ime handled by shell
}
```

Keymap: an ordered rule list mapping `(event, area, mode, modifiers)` to an
operator id and, optionally, parameter bindings.

Rules:

- Resolution order: active modal tool → focused area keymap → mode keymap →
  global keymap → unhandled.
- User overrides shadow presets without deleting them; presets are versioned.
- Conflicts are detected and reported; the UI shows which binding wins.
- Text entry and IME require a focused text field; the keymap is disabled while a
  text field owns the keyboard.
- The keymap is data, not code, so the command palette, help and AI planner can
  enumerate the same actions.

## 6. Repeat, last-operator and redo panel

- Every finished operator records its id and parameter values as the
  "last operator".
- Repeat re-runs the last operator with the same parameters in the new context
  (or re-invokes if it was modal).
- The redo panel lets the user adjust the last operator's parameters and
  re-executes it as one transaction replacing the previous one (undo the prior,
  apply the new).
- Repeat is blocked when `poll` fails in the new context; it returns the reason.

## 7. Macro operators and scripts

- A macro is an ordered list of operator calls with named parameter bindings,
  executed as one transaction; failure of any step rolls back the whole macro.
- Macros and the AI plan ([15](15-ai-and-agent-integration.md)) use the same
  executor so a planned multi-step edit is atomic.
- A macro records nothing that depends on transient UI state; inputs are
  explicit.

## 8. Command palette

- Enumerates operators, tools, modes, workspaces and commands whose `poll`
  passes, with labels, shortcuts and category.
- Selecting an entry invokes the operator with defaults or opens its parameter
  dialog.
- The palette is generated from the same registry the AI planner reads; there is
  no separate hand-maintained action list.

## 9. Selection, picking and gizmos

- Selection operators consume `PickResult` ([08](08-preview-viewport-and-gpu.md)
  §7) and update element selection on the working copy.
- Gizmo drag is a modal operator; on release it submits one transform command.
- Gizmo handle definitions and hit-testing live in the viewport editor, but the
  resulting transform is an ordinary command.

## 10. Dialog and popup operators

- Operators may request a small parameter dialog (confirm/cancel) when invoked
  without interactive input (e.g. from the palette or AI).
- Dialogs validate parameters before execution and never mutate the document
  while open.

## 11. AI and external invocation

- The registry exposes, per operator: id, label, poll reason, schema-driven
  parameter definition, and whether it is safe to run headless.
- The AI planner ([15](15-ai-and-agent-integration.md)) may only invoke operators
  that pass `poll` in the current context and that are marked headless-safe.
- External invocation goes through the same `exec` path so validation, units and
  undo are identical to a person's click.

## 12. Acceptance for this document

- [ ] Every UI action maps to an operator with a poll and a schema.
- [ ] `poll` gates UI, palette and planner identically, with a reason on failure.
- [ ] A cancelled modal operator leaves the document byte-identical.
- [ ] Numeric entry during a modal reproduces the exact transform.
- [ ] Keymap conflicts are detected; user overrides shadow presets.
- [ ] Repeat and redo-panel adjustment produce one correct transaction each.
- [ ] A macro fails atomically: any step failure rolls back all steps.
- [ ] The same operator invoked by click, palette and AI yields identical results.
