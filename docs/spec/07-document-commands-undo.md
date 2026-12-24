# 07 — Document, commands, revisions and undo

This document defines how a change is proposed, checked, committed, undone and reported. The project document itself is the
drawing book (decision "The project is a book, and a page shows a figure through a placed view"): its form is the crate `book`,
its layers are in [SKETCHBOOK](../SKETCHBOOK.md#layers), and parts join it as plain records at PLAN L4. The numbering keeps
its gaps so older references still hold.

## 4. Commands, proposals and commit

```rust
pub struct Command {
    pub op: OpKind,
    pub targets: Vec<EntityId>,
    pub base_revision: u64,
    pub params: ParamMap,             // typed, unit-bearing
}

pub enum Outcome {
    Preview(Proposal),
    Committed { revision: u64, affected: Vec<EntityId> },
    Rejected { error: Error, diagnostics: Vec<Diagnostic> },
}

pub struct Proposal {
    pub id: ProposalId,
    pub scope: Scope,
    pub affected: Vec<EntityId>,
    pub changes: Vec<ChangeSummary>,   // per entity: geometry delta, dimension delta
    pub diagnostics: Vec<Diagnostic>,  // warnings, unresolved references
    pub base_revision: u64,
}
```

Lifecycle:

1. **Validate**: schema + units + targets exist + `base_revision == doc.revision`.
   Stale → `Error::StaleRevision`, no change.
2. **Prepare** the proposal on a private candidate. Return the affected entities and diagnostics.
3. **Commit** the approved candidate after checking the base, scope and invariants. Increment the revision
   once and record one history entry.
4. **Report** a receipt with the outcome and diagnostics.

Rules:

- UI and MCP share this dispatcher and validation exactly.
- Commit revalidates the proposal identity, approval scope, checks and base revision.
- A failed commit leaves the document and revision untouched.
- Preview and commit use the same code path for geometry, so preview cannot
  disagree with commit.

Command kinds (minimum): create/edit/delete entity; set parameter; add/remove/
reorder feature; sketch edit; move/transform instance; boolean; section;
measure; import/export; undo/redo.

## 5. Versioned persistence

- The file names its schema version. An older file is upgraded on read and gets defaults for new fields.
- A file with an unknown field is refused, and the refusal says where the field stands (O11). Read without it, the next save would lose it.
- A `.mies` file is a zip of stored parts, in this order: `mimetype` (`application/x-mies`), `manifest.json` (its version, the
  oldest version that may read it, and each part's name, type, size and SHA-256), `book.json`, then the others by name:
  `media/<SHA-256>` for a picture, and any part a program adds. A part that is not known is kept when the file is saved, save
  one under `cache/`, which is let go. A part that differs from its line in the list refuses the file.
- Exact geometry, stable IDs, units and tolerance are stored. GPU buffers, tessellations and caches are not.
- Follow the [save protocol](../ARCHITECTURE.md#evaluation-recovery-and-growth): check the base under the document's lock, and
  test interruption, lost acknowledgement and retries.

## 6. Revisions, conflicts and staleness

- `revision` is monotonic per document.
- Every command carries `base_revision`; mismatch → `StaleRevision`.
- Concurrent clients (UI, MCP) must re-preview after a stale rejection.
- Evaluated data is tagged with the revision that produced it; a stale evaluated
  buffer is never shown as current.

## 7. Undo and redo

One published transaction makes one history entry. Retain bounded snapshots of authored data with
shared unchanged definitions. A gesture can revise or discard its private candidate before commit.

```rust
pub struct UndoStack { entries: Vec<UndoEntry>, cursor: usize, limit: usize }
pub struct UndoEntry {
    pub revision: u64,
    pub label: String,
    pub changed: Vec<EntitySnapshot>,   // CoW snapshots of touched entities
    pub selection_before: SelectionState,
}
```

Rules:

- Undo and redo each publish a fresh revision. Undoing the opening edit restores all six volumes.
  Allocated IDs remain reserved even if their objects disappear.
- Redo re-applies the redo branch; a new command after undo truncates redo.
- Undo is deterministic and bounded; document the memory budget.
- Sharing: unchanged entities are not snapshotted (CoW), so undo stays cheap on
  large documents.

## 8. References, dimensions and unresolved state

- Dimensions and constraints reference stable point/segment/topological IDs (doc
  03, doc 04), not array indices.
- After regeneration, resolve each reference; if no unique successor exists,
  mark `Unresolved` and surface it in the proposal diagnostics.
- Never silently rebind to a different element.
- Deleting a referenced entity either cascades (documented) or blocks with
  `Error::Referenced`, naming referrers.

## 9. Shared definitions, instances, overrides

- Parameters exposed by a definition are addressable by path; instances inherit
  unless an override sets a value.
- Editing a shared parameter updates all non-overriding instances in one
  transaction (fixture: opening 980 → 1000 updates six instances, moves no other
  face).
- Override resolution and conflicts are reported; an override referencing a
  removed parameter becomes unresolved, not silently dropped.

## 10. MCP adapter mapping

MCP frames the [shared tool table](../AGENT-HOSTS.md#hosts). Discover with `rows`, then `inspect`,
`measure`, `propose` and `commit`. Approval names the exact held proposal. An edit through MCP and
the same edit by hand must produce the same result and undo boundary.

## 11. Diagnostics and errors

```rust
pub struct Diagnostic {
    pub severity: Severity,        // Info | Warning | Error
    pub code: &'static str,
    pub message: String,
    pub targets: Vec<EntityId>,
    pub detail: Option<String>,
}
```

- Every warning and failure is attached to the outcome and surfaced to all
  clients.
- Errors are typed (doc 01 §9) with context; diagnostics add human-readable
  detail and target IDs.
- Logging is structured and redacts anything sensitive.

## 12. Acceptance for this document

A ticked box names the test that proves it, as `crate: test`. An open one says nothing about the code.

- [x] Save/reopen reproduces stable IDs, units, tolerance and exact geometry.
      `book: a_path_reads_back_from_the_file_bit_for_bit`; `engine: six_frames_follow_the_drawing_and_one_undo_takes_both_back`
- [ ] Old schema opens via upcasters; new fields default; unknown fields handled
      per policy.
- [x] Interrupted atomic write never corrupts the last good document.
      `local: interrupted_before_replacement_keeps_the_old_bytes_and_allows_a_retry`
- [x] Preview leaves revision and entities unchanged; commit bumps revision once.
      `agent: a_line_is_proposed_dry_then_committed_by_its_id_alone`; `book: a_refused_batch_changes_nothing`
- [x] Stale base revision is rejected with no change.
      `agent: an_intervening_hand_edit_refuses_propose_and_commit`
- [x] Undo step restores prior volumes on all six instances; revision behaves as
      specified.
      `engine: six_frames_follow_the_drawing_and_one_undo_takes_both_back`
- [ ] Editing a shared parameter updates all non-overriding instances.
- [ ] Missing face/edge reference becomes unresolved and is reported.
- [ ] UI and MCP produce identical results for the same command.
