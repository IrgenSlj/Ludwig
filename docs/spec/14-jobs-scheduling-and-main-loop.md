# 14 — Jobs, scheduling and concurrency

Everything expensive must be interruptible and off the frame path: tessellation,
evaluation, import/export, image decode, autosave, thumbnails, and any future AI
calls. This document defines the job model, the scheduler, the thread and
mutability rules, progress and cancellation, and how background results re-enter
the main loop without breaking determinism.

## 1. Concurrency model

Two kinds of work, strictly separated:

- **Main-thread work**: input, UI, layout, engine commands, the document commit,
  and the swap-in of evaluated results. The document is mutated only here, only
  through the dispatcher ([07](07-document-commands-undo.md) §4).
- **Job work**: pure, input-snapshot computations that may run on a thread pool
  (native) or an async queue (web). A job receives immutable inputs and produces
  an immutable result; it never touches the document, GPU state or UI.

```text
main thread:  events → update → submit job → ... → integrate result → render
worker pool:  job(inputs) → result
```

Rules:

- Jobs are `Send`; results are `Send + 'static`. No shared mutable state between a
  job and the main thread except channels and atomics for progress/cancel.
- The engine's evaluation graph ([06](06-procedural-modifiers-and-evaluation-graph.md))
  may parallelise internally within one job; that is not the job scheduler.
- Never block the main thread waiting on a job; present the last good revision
  until the result lands.

## 2. Job model

```rust
pub struct JobDesc {
    pub id: JobId,
    pub kind: JobKind,
    pub priority: Priority,        // Interactive | Normal | Background
    pub cancel: CancelToken,       // shared atomic (doc 01 §7)
    pub progress: ProgressSink,    // channel of Progress{ current, total, note }
}

pub enum JobKind {
    Evaluate(EvalRequest),         // doc 06 contexts
    Tessellate(TessRequest),       // doc 04 §8
    Import(ImportRequest),         // doc 09
    Export(ExportRequest),
    DecodeImage(ImageRequest),     // doc 13 §4
    Thumbnail(MaterialKey),
    Autosave(SnapshotRef),
    Compute(ComputeRequest),       // hashes, bounds, measurements
}

pub enum JobOutcome { Ok(Box<dyn Any + Send>), Cancelled, Failed(Error) }
```

Rules:

- A job is a pure function of its inputs; running it twice yields the same result
  (determinism, doc 01 §7).
- Each job carries a `CancelToken`; cancellation is cooperative at grain
  boundaries and leaves no partial output.
- Progress is advisory and monotone; the UI shows it, never gates on it.

## 3. Scheduler

```rust
pub struct JobScheduler {
    pool: ThreadPool,               // rayon-backed on native; tasks on web
    queue: BinaryHeap<QueuedJob>,   // by priority then FIFO
    inflight: VecMap<JobId, InFlight>,
    results: Receiver<(JobId, JobOutcome)>,
    limits: Limits,                 // max concurrent, per-kind caps
}
```

Rules:

- Priority ordering with FIFO tie-break; **no starvation**: a background job
  eventually runs even under steady interactive load (aging or a reserved lane).
- Per-kind caps prevent one kind (e.g. thumbnails) from starving evaluation.
- Deduplicate: an identical in-flight request (same input hash, same context)
  joins the existing job instead of queuing a duplicate.
- Coalesce: a newer request that supersedes an older one for the same target
  cancels the older job.
- Backpressure: when the queue is full, drop `Background` work first, then
  `Normal`, never `Interactive`; report the drop.

## 4. Integration back into the main loop

```text
poll_jobs():
    for (id, outcome) in results.try_recv():
        match outcome:
            Ok(result)  → validate revision still relevant; swap in
            Cancelled   → drop; keep last good
            Failed(e)   → surface diagnostic; keep last good
```

Rules:

- A result is tagged with the revision/context it was computed for; if the
  document moved past it, discard it (stale) rather than display it.
- Swap-in is O(1) (publish a `Shared` buffer handle,
  [02](02-attribute-and-mesh-representations.md) §7), never a deep copy on the
  main thread.
- Integrating a result never mutates the document; it only updates evaluated
  caches and triggers uploads ([08](08-preview-viewport-and-gpu.md) §5).
- Errors from jobs become diagnostics with stable codes; they never panic the
  loop.

## 5. Autosave and persistence jobs

- Autosave is a background job that snapshots copy-on-write references and writes
  atomically ([07](07-document-commands-undo.md) §5).
- The snapshot is consistent for one revision; a concurrent edit does not corrupt
  it.
- On crash, the last complete autosave plus the journal is recoverable; a corrupt
  temp file is ignored.
- Autosave never blocks interactive editing; if it cannot start, it is deferred
  and reported.

## 6. Cancellation and responsiveness

- Every long job polls its token at fixed grain boundaries (doc 01 §7).
- User actions that invalidate a job (move a slider, cancel a dialog, close a
  document) cancel the dependent jobs immediately.
- A cancelled job must release buffers promptly; no leaks across repeated
  cancel/retry.
- Shutdown cancels all jobs and joins within a bounded time; unfinished work is
  abandoned.

## 7. Thread-safety invariants

- The document, GPU device and UI are main-thread-only (enforced by type wrappers
  or module discipline).
- Evaluated geometry, images and results are immutable and shareable across
  threads.
- Atomics are used only for cancel and progress; never for floating-point
  accumulation (doc 01 §7).
- Lock ordering is documented where a lock is unavoidable; prefer channels and
  ownership transfer over shared locks.

## 8. Observability

- Per-job timing, queue wait, run time and outcome are recorded.
- The status bar and a job log show active work, progress and failures.
- Long-run memory is sampled; a job that exceeds its budget is cancelled with a
  diagnostic rather than exhausting memory.

## 9. Acceptance for this document

- [ ] No job touches the document, GPU or UI; results re-enter only via integration.
- [ ] Stale results (older revision/context) are discarded, never displayed.
- [ ] A superseding request cancels the older job for the same target.
- [ ] Background work cannot starve; per-kind caps hold.
- [ ] Cancel releases buffers; repeated cancel/retry does not leak.
- [ ] Autosave writes atomically and does not block editing; crash recovery works.
- [ ] Swap-in of a completed job is O(1) and does not deep-copy on the main thread.
- [ ] Determinism: the same job run twice yields identical output.
