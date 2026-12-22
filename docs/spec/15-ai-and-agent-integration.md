# 15 — AI and agent integration

See [the 2D-first model, drawing and agent plan](../AGENT-MODEL.md) for current delivery order, host capabilities and tests.

Ludwig is AI-native: an assistant is a first-class client, but never a privileged
one. It sees the same document, the same schema and the same commands a person
does, and its every change passes the same validation, preview and undo path. This
document defines the AI seam so later model features are built on stable
mechanics rather than bolted on: the tool surface, the planner, the
propose/approve/commit gate, provenance, safety, the evaluation harness and the
privacy model.

## 1. Principle: the model is a command client

```text
        ┌──────────────┐   same dispatcher   ┌──────────────┐
        │  person (UI) │ ──────────────────► │              │
        └──────────────┘                     │   engine     │
        ┌──────────────┐   same schema +     │  dispatcher  │
        │  agent       │   same commands     │  (doc 07)    │
        └──────────────┘ ──────────────────► │              │
                                             └──────────────┘
```

Rules:

- The agent has no private mutation path. It uses `rows`, `inspect`, `measure`,
  `propose` and `commit` ([07](07-document-commands-undo.md) §10) exactly like the
  UI.
- The agent cannot read or write GPU buffers, caches or kernel handles.
- Any capability the agent has, the UI exposes too (and vice versa); there is no
  "AI-only" edit.
- If a capability is unsafe for the agent, it must be gated in the dispatcher, not
  hidden in a prompt.

## 2. Tool surface generated from the schema

[The shared tool table](../AGENT-MODEL.md#hosts) exposes five operations. Generate each command's
arguments and examples from its domain handler. The following metadata describes a callable command.

```rust
pub struct ToolSpec {
    pub name: String,                 // "move"
    pub description: String,
    pub parameters: JsonSchema,       // derived from PropertyDef[]
    pub requires_approval: bool,
    pub headless_safe: bool,
    pub poll_precondition: String,    // human-readable, from Context
}
```

Rules:

- The JSON schema for each tool comes from the same `PropertyDef` the UI renders;
  the two cannot drift.
- Only operators whose `poll` passes in the current context are offered, so the
  model is not tempted by unavailable actions.
- Destructive or wide-scope tools are marked `requires_approval`.
- `headless_safe` excludes anything needing an interactive viewport gesture.
- Version the operation schemas independently of the document format. Discover available handlers
  by host, inspect context and actor grant.

## 3. Inspection and measurement surface

Before planning, the agent reads structured, bounded state — never raw geometry
buffers.

```rust
pub struct InspectReport {
    pub revision: u64,
    pub units: Units,
    pub scene: SceneSummary,
    pub selection: SelectionSummary,
    pub active: Option<EntitySummary>,
    pub schema: SchemaSummary,        // available types and operators
}
pub struct MeasureReport { pub revision: u64, pub values: Vec<Measurement>, /* ... */ }
```

Rules:

- Reports are size-bounded and paginated (large scenes summarise, then drill in by
  ID).
- Reports carry the revision so the agent can detect staleness.
- A measurement carries its method, units and revision. A mesh estimate and an analytical
  result have different quality and acceptance rules ([04](04-exact-solids-and-booleans.md) §7).

## 4. The plan

The agent produces a typed plan, not free-form edits.

```rust
pub struct Plan {
    pub id: PlanId,
    pub base_revision: u64,
    pub steps: Vec<PlanStep>,
    pub rationale: String,
    pub assumptions: Vec<String>,
}
pub struct PlanStep {
    pub op: OperatorId,
    pub targets: Vec<EntityId>,
    pub params: ParamMap,             // unit-bearing
    pub expected_effect: Option<String>,
}
```

Rules:

- A plan is validated against the schema and `poll` **before** anything runs;
  invalid steps are reported back to the model to repair, not executed.
- A plan is a macro ([12](12-operator-tool-and-input.md) §7): it executes as one
  transaction or not at all.
- Steps reference stable IDs from the inspected revision; if the document moved,
  the plan is stale and must be re-planned.
- The plan is data, so it can be shown, diffed, edited by the user, saved and
  replayed.

## 5. Propose, approve, commit

```text
inspect → plan → propose(plan) → [user or policy approves proposal] → commit(proposal_id)
```

Rules:

- `propose` executes the plan against a working copy and returns a
  `Proposal` with affected entities, geometric deltas, diagnostics and the exact
  commands that would run ([07](07-document-commands-undo.md) §4).
- Approval is explicit for `requires_approval` steps; low-risk steps may be
  auto-approved by user policy (recorded in provenance).
- `commit` validates the exact proposal ID, base revision, actor grant and required checks. A stale
  proposal returns a conflict to resolve against fresh inspection.
- The proposal's diff is the review surface: the user sees measured before/after,
  not just prose.
- A failed step leaves the document untouched and returns the typed error for
  repair.

## 6. Provenance and authoring metadata

- Every transaction records an author: `Person`, `Agent { model, plan_id }`, or
  `Import { format }`.
- History shows the author and a brief reason for an agent edit. Keep private prompts outside the file.
- Provenance is persisted with the document and survives undo/redo.
- An agent edit is reversible like any other; there is no "AI cannot be undone"
  state.

## 7. Context and retrieval

The model needs the right context without dumping the whole project.

- **Schema context**: the generated tool list and property schema for the
  document version.
- **Project context**: bounded `InspectReport` for the active scope.
- **Specification context**: the engineering docs and fixtures are indexed for
  retrieval so the model can answer "how should X behave" from the same source of
  truth the implementer used.
- **Fixture context**: analytic expectations from `fixtures/` so the agent can
  self-check its own edits against known-correct numbers.

Rules:

- Retrieval returns citations (doc path + section) so the plan rationale can point
  at the rule it follows.
- Context is assembled per request, bounded by a token budget, and cached by
  content hash.
- The model never receives raw kernel/GPU data or secrets.

## 8. Safety and guardrails

Layered, in the dispatcher and the planner:

| Risk | Control |
|---|---|
| Wrong units | Parameters are `Length`/`Angle`; the schema rejects unit mismatch. |
| Stale plan | Base-revision check on propose and commit. |
| Destructive scope | `requires_approval`; dry-run diff; scope limits per plan. |
| Invalid geometry | Typed errors; failed steps roll back the whole plan. |
| Runaway loops | Per-session step and token budgets; cancellation via job tokens. |
| Prompt injection from file content | File/text content is data, not instructions; it never grants new tools or bypasses approval. |
| Data exfiltration | Local-first routing; redaction; explicit opt-in for any remote model. |

Rules:

- The agent cannot disable guardrails, widen its own scope, or approve its own
  `requires_approval` steps.
- Any tool call the UI could not make in the same context is rejected with the
  same reason.
- Guardrails are tested, not just documented.

## 9. Privacy and local-first operation

- Default routing prefers an on-device/local model; remote models require explicit
  user consent per project.
- Project data sent to a remote model is limited to the assembled context and
  redacted per policy (no file paths, no secrets, no unrelated entities).
- Offline mode disables remote calls entirely and reports reduced capability.
- Conversation and plan history are local document-adjacent artifacts with a
  retention policy; deleting them does not alter the document.

## 10. Evaluation harness

AI behaviour is measured like geometry is measured.

- **Scenario suite**: scripted inspect → plan → commit cases against the fixture
  ([09](09-io-testing-and-roadmap.md) §2): extrude, cut, instance, shared-dimension
  edit, section, undo.
- **Metrics**: plan validity rate, first-try success, repair attempts, step count,
  tool-call latency, tokens, and whether the final measured result matches the
  analytic expectation within tolerance.
- **Regression gate**: a prompt/model change must not reduce fixture success or
  break the "same edit through UI and agent is identical" invariant
  ([07](07-document-commands-undo.md) C-13).
- Runs are recorded with model id, prompt version, schema version and results;
  machine-specific runs stay in the ignored `lab/research/` directory, only summaries
  are committed.

## 11. Failure and repair

- Invalid plans return structured errors (which step, which parameter, which
  invariant) so the model can repair without guessing.
- Repair attempts are bounded; when exhausted, the agent reports what it could not
  do and leaves the document unchanged.
- The agent never silently downgrades exact intent to an approximation; if it
  cannot do the exact operation, it says so.

## 12. Acceptance for this document

A ticked box names the test that proves it, as `crate: test`. An open one says nothing about the code.

- [x] The tool list is generated from the operator registry and property schema.
      `agent: the_rows_are_the_callable_catalogue`, `the_catalogue_and_its_arguments_name_the_same_rows_and_fields`
- [ ] Only operators passing `poll` in the current context are offered.
- [x] A plan validates before execution and runs atomically or not at all.
      `drafting: a_batch_that_would_break_or_miss_an_item_carries_nothing`, `mirror_reverses_arc_winding_and_refuses_a_mixed_batch_atomically`
- [x] A stale plan is rejected at propose and at commit.
      `agent: an_intervening_hand_edit_refuses_propose_and_commit`
- [x] `requires_approval` steps cannot be self-approved by the agent.
      `agent: an_asking_table_commits_only_what_the_person_said_yes_to`
- [ ] Every agent transaction records model and plan provenance; it is undoable.
- [x] The same edit via UI and via the agent yields identical results.
      `drafting: a_line_called_is_the_hand_to_the_bit`, `move_and_copy_by_hand_match_snapped_calls_and_undo_as_one_edit`
- [ ] The scenario suite passes on the fixture and gates model changes.
- [ ] Offline mode disables remote calls; redaction and consent are enforced.
