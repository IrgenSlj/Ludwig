# The model, drawings and agent

**Now:** [N3 in PLAN](../PLAN.md#now-and-next). The five tasks replay from a script and over loopback, and one local model has run them (4 of 5 books right). A hosted model runs through the same loop (N3.6); the panel is next (N3.7).
[PLAN](../PLAN.md#now-and-next) owns the queue. The [project architecture](ARCHITECTURE.md#project-architecture)
shows how the existing 2D tools can reach a linked model. [PLANE](PLANE.md) and [KERNEL](KERNEL.md) own
geometry qualification.

## What the repository supports

A command row defines its language and lifecycle. The running host reports which rows it runs and which have typed
batch handlers. The host checks whether a given actor may use the handler. Use the existing catalogue and dispatcher
to report capabilities. Add an operation to a public schema only when there is a callable handler, documented
preconditions and an integration test.

## Geometry and document boundaries

| Owner | Stores or computes |
| --- | --- |
| `math`, `plane` and later `kernel` | Typed lengths, angles and frames, explicit tolerance policy, analytic curves, predicates, intersections, topology and diagnostics. The 3D kernel starts with oriented closed planar profiles and extrusion, then sections. |
| Document session | Stable project, item, feature, occurrence, view and annotation identities. Owns revision, units, local frame and external map transform, parameters, constraints, representation links, layer and style, ownership and relations. The session owns transactions, reference resolution and file migration. |
| Derived scene and drawing jobs | Exact vector or analytic results where supported, meshes and spatial indexes keyed by dependency revision and generation settings. Results carry their sources and numerical quality. |
| Application | View, focus, selection and transient overlays scoped to each editor. Authored comments, work requests and approval records carry persistent references to a model revision. |

Persist definitions, placements and authored design relations. Use named feature outputs for referable subgeometry. A span ordinal is useful within a revision. Across a split or regeneration resolve by recorded lineage and semantic role, and return gone or ambiguous when the correspondence broke. Refuse ambiguous writes and highlight the candidates. Allocate durable IDs outside undoable state and preserve the high-water mark on reload, undo and replay. Give grid occurrences identity at creation, independent of array order. Treat caches and render results as disposable and suppress results for obsolete revisions.

Use local computation frames even on georeferenced projects. Keep tolerance policy independent of screen snapping and printer scale, and pass it explicitly at geometry boundaries. Check sketch closure, profile orientation, containment and invalid or indeterminate intervals before lifting 2D to surfaces. Distinguish validity of geometry from measurement method, units, tolerance and uncertainty. Store analytical volume, numerical estimate and unsupported as different results. Qualify 3D commands against closed-form invariants, adversarial fixtures and observable OCCT behavior. Capture oracle version, inputs, outputs, tolerance, rounding, reuse restrictions and discrepancies. Keep source study and implementation inputs auditable under the existing clean-room process. Record cases where Ludwig intentionally chooses different semantics.

## Meaning accrues independently of shape

An item may be a line, region, sketch, solid, group or link. It has an identity before any classification. Attach typed assertions using a stable namespace, field key and schema version. Store the value and dimension or unit, author and source, assertion state (suggested, accepted, superseded or rejected), evidence references, revision and applicable option or stage. Distinguish a missing value, an explicit unknown and a policy-approved exception. Derive quantities with the method and source revision and keep user-entered values auditable. Treat paper graphics as presentation and bind their tags or annotations to assertions where useful.

Keep the project's current workflow stage, an item's approval or issue state and its construction lifecycle separate. A versioned workflow profile defines the purpose of the current review, which assertions and geometry evidence are needed, who can approve, and what outputs are expected. Requirements can vary by assignment, discipline and option. Import classifications and export mappings at the edges. Keep external identifiers scoped to the source file or linked model and its revision. Begin with a small typed field set used by a real deliverable. Add a vocabulary mapping when an exchange requires it.

An early option might label a few regions with “public route” or “clear zone,” an intended width and a note linked to the brief. If a region gets a simple volume later, the intent and discussion stay with the design item. When one region is replaced by three developed items, record explicit `derived_from` relations and review which earlier assertions still apply. The model can ask for candidates to classify, submit proposed labels with evidence, and display uncertain or missing fields on the drawing. Acceptance of a classification and approval of geometry can happen independently. A later handoff can require navigable access, confirmed construction roles or measured quantities without burdening the concept sketch with the same fields.

## Optional cleanup and object definitions

A rough study is valid authored work. Keep open lines, groups, uneven corners and provisional masses
editable. Save an unfinished outline as an outline. Only promote it to a solid after the profile and
body checks pass. Preserve the source and proposed mapping. A refusal highlights the gap or ambiguity.

For the U7 acceptance test, use a study with a duplicated stroke, a small gap and a deliberate skew. Rust reports candidates,
distances, affected references and evidence within the chosen selection. The assistant may suggest grouping,
a reusable definition or a construction role. A person can do each operation directly. Review each
geometric repair separately from labels and definition sharing. Show all affected occurrences before linking
copies. Recompute the checked proposal after a partial selection. Never straighten or delete by proximity alone.

Accept a label, decline a repair and preserve the original coordinates and loose marks on reopen. Then undo.
Test cancellation, conflicting suggestions, a changed selection and a missing provider. An approximate study
can be shared as a study. A production check requiring a closed solid must report exactly what is missing.

## Placeholders with a current use

| Kind | Contract to preserve | First proof |
| --- | --- | --- |
| Concept intent | Preserve a region, envelope or datum and its document ID. Record the role it plays in a task together with its source and state. A clearance region can stay an envelope through review. Classification and geometry can develop independently. | A saved 2D region with a linked note can be located after reopening. Add a typed intent field when that workflow needs one. |
| Geometry representation | Associate each footprint, volume, vector projection or display approximation with its source and frame. Estimate, exact result and missing data carry different meanings. | A saved item exposes its authored geometry, placement and sheet anchor. Later a section links back to a feature. |
| Open requirement | Represent intent with undecided values or an issue linked to the element and revision. Record what the document knows and let the phase profile decide which missing fields block a handoff. | An unresolved dimension or a request for one decision remains visible after reopen. |
| Extension boundary | Keep geometry, file schema, commands and policy versionable. Add a small typed CAD, BIM or CNC schema with its first real use and migration fixture. | A consumer proves purpose, units, revision and provenance. IFC type mapping or toolpath setup then enters through its own tested adapter. |

A display approximation and an intentionally abstract design object can occupy the same space and serve different purposes. Keep explicit source and representation roles so the host can choose which geometry to render, query or export. IFC includes distinct space and generic proxy concepts, and OpenUSD provides separate visualization purposes for representations. Treat those as exchange design precedents. IDS can check what an IFC recipient requires at a milestone. [IFC space](https://standards.buildingsmart.org/IFC/DEV/IFC4_3/HTML/lexical/IfcSpace.html) · [IFC building element proxy](https://standards.buildingsmart.org/IFC/DEV/IFC4_3/HTML/lexical/IfcBuildingElementProxy.html) · [OpenUSD imageable purposes](https://openusd.org/release/api/class_usd_geom_imageable.html) · [IDS](https://github.com/buildingSMART/IDS)

For now the placeholders are contracts, existing IDs and frame fields, and test fixtures with a real consumer. Wait for a workflow before adding saved fields, empty modules or command handlers. When a later schema adds fields, exercise historical files, defaults and export loss on an actual fixture.

## Saved 2D books through the CLI

`cargo run -p ludwig-cli --no-default-features -- draft capabilities` lists callable IDs, their names and an
example argument object for each. Replace example item IDs with IDs from the drawing. `reference_kinds` lists
the accepted `on` tags for structured point references. A coordinate pair also reads as a point value.
`draft normalize BOOK` validates and writes the canonical book to stdout. `draft sheets BOOK [OFFSET]` pages
live sheet IDs and anchors. `draft items BOOK SHEET_ID [OFFSET]` pages live item IDs and kinds.
`draft item BOOK SHEET_ID ITEM_ID` returns the exact saved body and item placement in its source sheet.
Use `-` for stdin. Lists contain at most 64 rows. Reuse an offset against the same saved bytes.
Invalid input goes to stderr with a failure status and the source is preserved. These commands exercise the
file reader and catalogue in a build with no 3D backend.

`ludwig draft serve BOOK [--port PORT]` opens the same book as a snapshot and prints a loopback URL and session token. Send the fragment value as `X-Ludwig-Session` with the loopback host printed in that URL. `GET /api/draft/capabilities` lists the drafting catalogue's batch operations. `POST /api/draft/inspect` accepts `{"kind":"sheets"}`, `{"kind":"items","sheet":"p1","offset":0}` or `{"kind":"item","sheet":"p1","id":"item-id"}` and returns the CLI's read results. The server loads the book once. This slice exposes inspection and discovery. Live writes belong to a future document session with explicit revision and proposal checks.

`ludwig draft mcp BOOK [--approve checked|ask|never]` draws on the book over stdio MCP and saves each commit (see
[Hosts](#hosts)). A client's server entry runs that command; the book must exist, and `-` is refused, since
standard input carries the protocol.

`ludwig draft open BOOK [--port PORT] [--new-token] [--approve window|checked|ask|never] [--page FOLDER] [--until stdin-closes]` opens the
book in a window of this computer's browser, with an agent beside the hand. It prints the window's address, and the
address and header an agent uses (MCP over HTTP POST). The page's files come from `apps/pad`, built by `tools/pad.sh`,
or from `--page`. A drawing keeps its address and token from one run to the next (V105), so an agent is set up
once; `--port` gives it another port, `--new-token` another token. A port that is taken is said. A program that starts it
adds `--until stdin-closes` and holds its input open: when that program ends, however it ends, this one does too.

The `edit_paper` row takes `{"format":"A4","scale":50}` to prepare a sheet for issue. The format is a paper
name or `endless`, `scale` is N in 1:N or `null`, and `landscape` is optional. The proposal's `paper` field
reports the resulting rectangle and anchor. Approval saves size and scale in one revision.

## Drawings and edits through drawings

Persist views and sheets now as demanded by 2D drawing work. A view has a source plane or camera, scope, clip, graphic policy and revision. A sheet has view placement, paper scale, annotation and styles. Derive a vector display list that records model-to-view and view-to-paper transforms. Each derived mark carries its source references and an edit policy. Free sheet marks remain editable in sheet space. Use this same projection result for display, picking and vector export. Later plan and section jobs supply cut contours, silhouette and hidden-line intervals with source and visibility. Keep arcs where the target format supports them. Tessellation policy belongs to output jobs.

A drawing gesture first picks a mark and resolves it to an authored operation. Moving a datum in plan can update its model-plane parameter. Editing a driving dimension changes the constraint or feature input and regenerates dependent geometry, views and schedules. A measured dimension reports a value and supports a graphics-only annotation move. A visible line may be coincident with several world edges or created by clipping. The view then offers the valid source choices or names the limitation. Track sheet-only notes independently and show orphaned references on regeneration. Version a published sheet against the model and graphic settings it used. Prototype this loop with two views of a planar model and one driving parameter before involving solids.

## Hosts

One document port, one tool table, three hosts. The order is [PLAN](../PLAN.md#now-and-next) N2 (built first),
then N3 (approved design, implementation after N11). Manual commands and scripts use the same writer when no agent runs.

- **The port** (`ludwig_agent::port::Document`): `rows`, `inspect` (sheets, items, one item, parts, layers; at most 64 rows a
  page and 16 KiB a record), `propose` (the row's call run dry on the inspected scope, with a verdict per check and, in
  `reach`, the edges it moves and the solids and other sheets that follow)
  and `commit` (the approved proposal on its scope). `PadDocument` adapts a pad session with the drafting
  catalogue. `PageDocument` (N3.7) is the same port for a drawing open in a page: the page holds the session and
  makes every change, this side asks it (`Pad::answer`) and keeps a copy of the book only to read from. The same
  tests run on both. An inspection's `since` names what the hand drew, changed or removed since the agent last read,
  and never the agent's own commits. A refusal has a stable code: `wrong_session`, `stale`, `sheet_changed`, `superseded`,
  `nothing_proposed`, `check_failed`, `out_of_scope`, `record_too_large`, or the call's own; for a page also
  `no_page`, `no_answer` (the question may still have been met: commit again and the page gives its receipt) and
  `bad_answer`.
- **Another sheet** (L5): `inspect` with a `sheet` works on it from then on, so a program with a saved book draws in a
  figure and on the page that shows it. It stays there when the file is read again. Beside a person the sheet is
  theirs to choose: any other is refused, `other_sheet`.
- **A label** (D1): the row `text` letters a text at a height, its first base line starting at a point or its box centred on
  one; with an `item` that label says something else. A character the lettering lacks is refused by name. A figure's
  label goes on the page that shows it, since a view shows no text.
- **A title block** (D1b): the row `title_block` fills in the strip at a page's bottom right, a word at a time; what is left out
  stays. Its proposal tells all the strip then says, with what it takes from another page. `remove` takes it off.
- **A kept view** (W2a): the row `view` keeps a place to look at the solids from by its name, moves, renames or removes it. A name that
  is not kept is answered with those that are.
- **A print look** (P1): the row `print_look` says how the page prints: the rest in black, grey or as drawn, and `but` the layers and
  kinds named, each in a colour or as drawn. It makes a look by its name, or changes the page's own; the proposal says the whole look and
  the other pages that print in it. It never recolours the drawing.
- **Layers** (R2b): the row `layer` makes one by its name, changes its kind, look and visibility, lays items on it or takes them
  off, and removes it; with a `view` it changes only what that view leaves out. Any call that makes marks may name the `layer` they go on;
  left out, they go where the person's own would. A hidden or locked one is refused, and the proposal says which layer it is.
- **A part of a figure** (P0): the row `place_view` takes `within`, a box in the figure's own mm as a measurement gives it; with the id
  of a placed `view` alone it changes the part that one shows, and null shows all of it again.
- **Blocks** (R3): `make_block` turns items into a block and a copy of it, `place_block` lays another copy, `take_apart` makes a copy the
  sheet's own lines. `move`, `rotate`, `mirror`, `scale` and `array` take a copy's id as any item's. To change every copy, `inspect` the
  block's sheet and draw there.
- **Families** (R5), on a block's own sheet: `named_value` names a length `across` two parallel edges, or the radius of an arc. What goes along is
  worked out from the drawing, or said in `moves`; `least` and `most` are its range. `block_type` keeps a named set of values. `copy_type` gives
  copies a type or `values` of their own, and `place_block` takes both at once. `inspect` reads the values as drawn and what each copy has.
- **Groups** (R4): `group` ties items so that the hand picks and moves them as one, `ungroup` dissolves the groups of the items named. An
  item's reading names its `group`. A call still carries what it names and no more; the proposal says when it leaves part of a group.
- **Sections** (S1b): `section` cuts the parts upright along the line `from` … `to` of a figure, seen from the right of the line, and makes a
  figure of its own. `place_view` shows it on a page. Its lines follow the parts after every call and cannot be moved or deleted.
- **A new figure** (L5): over a saved book the row `new_figure` makes one, and the proposal names its id to open it by. In an
  open window the row is not offered: the sheets are the person's to add to (`other_sheet`).
- **A file's blocks** come in with `import_dxf` as blocks on sheets of their own, each named in the proposal (R3).
- **A file read in** (D2d): over a saved book the row `import_dxf` makes a figure of a DXF file's text (the page hands it the drawing its files module read). The proposal counts the
  figure's items in place of listing them, and its `notes` tell the size and unit first, as a file may state the wrong one, then what was not read, changed or moved. A file that states no
  unit is refused until the call gives one. A file that states no line weights, as many leave them to a table outside it, is drawn at 0.25 mm;
  the notes name those lines' colours, and `weights` answers with a weight for each. Ask the person once; do not guess. The
  file's layers come in too, and one whose name is there already keeps the look it has here. A big file goes in by the terminal, or by hand in the page: a model
  would have to write out its text.
- **The page's side** (N3.7b, `apps/pad/beside.js`): opened by the program with a token in the address fragment, the
  page keeps one request waiting, `POST /page/next` with `X-Ludwig-Session`. The body is `{page, id, answer}` for the
  question before, `{page}` alone at first; the reply is the next question `{id, question}`, 204 (none yet, ask
  again), 409 (another window holds the drawing) or 403 (token not known), and the last two end it. An answer whose
  request failed is sent again, so the program tells a repeat by its `id`. A commit may land while the hand is in the
  middle of a line, a stroke or a drag: the hand goes on, and each undo takes back one of the two.
- **The open drawing** (N3.7c, `ludwig draft open`, `crates/cli/src/draft/{open,relay}.rs`): the program never holds a
  second drawing that can be edited.
  - *The file.* `GET /page/book?page=ID` gives a window the file as it is now, and that window has the drawing from
    then on; the one before is told 409 `taken`. The window sends the book back (`POST`) after each change, pictures
    included (`apps/pad/filebook.js`). The program checks that it reads as a book and replaces the file under the
    lock, unless the file is no longer the one the window read or wrote: then 409 `file_changed`, and the window
    stops saving and says so. A write that fails is tried again, and the browser asks before it leaves what is unsaved.
  - *The relay.* One question at a time waits up to 15 s for the window. `no_page` says that none had it, so nothing
    was done; `no_answer` that one had it and may have met it.
  - *The agent.* `POST /mcp`, one message a request, answered in plain JSON with no event stream
    (`ludwig_mcp::http`). A version that opens with `initialize` gets an `Mcp-Session-Id`; the next `initialize` ends
    it (404: start again), so one agent works at a time, and a new one is told nothing of the last one's reads. The
    stateless version's headers must say what its body says (400, -32020). A person's yes in a form (`ask`) needs
    the stateless version here.
  - *The person's yes* (N3.7d, `sketchbook/src/pad/agent.rs`, `apps/pad/agent.js`). With `--approve window`, the default here, a
    proposal shows on the drawing in one accent colour, and what it would remove or change goes faded, in every part of a split
    window. The panel at the side says it in words, with Yes, No and a field for a word back. A yes saves it at once as one
    undo; `commit` waits up to 40 s for that, then says `not_answered`, and is called again to wait on. A no is `declined` with the
    person's words. A change of the drawing takes the proposal away (`stale`). One whose checks failed has no Yes.
  - *Who is let in.* Everything but the page's own files needs the drawing's token (`X-Ludwig-Session`, or
    `Authorization: Bearer`), a loopback `Host` and, from a browser, this server's own `Origin`; else 403, before the
    body is read. The server is our own, one request a connection (`crates/local/src/http.rs`).
  - *The address that stays* (N3.7e, `ludwig_local::kept`). One small file for each drawing in the person's settings, known by where
    the drawing lies: its port and token, never in the book. Only the person can read it (0600, in a 0700 folder); one others
    can read is not used, and that is said. The token goes to a terminal or to the program that started this one
    (`--until stdin-closes`); a log gets the name of the file instead. A drawing that is moved gets a new address. Where the system
    is no Unix nothing is kept yet, and each run has its own address. The window's link holds the token after `#`, so the browser's
    history has it; it opens nothing from another computer.
- **The tool table** (`ludwig_agent::tools`, N2.1): `rows`, `inspect`, `measure`, `propose` and `commit`, each
  with a JSON Schema for its input and its output, and one dispatcher. A refusal is a result the model reads, never
  a protocol error. Every host uses this table and none describes a tool again; a new drafting row reaches every
  host through `rows`, which names the tool that runs it. `commit` names only the proposal: the host keeps its
  scope and the port refuses it once stale. `measure` (11.4) runs a reading row such as `area` on the scope
  inspected and keeps nothing, not even a change to the latest proposal: each value has its name, its units (the
  sheet's, `^2` for an area) and its method, `exact`. A reading is never proposed (`row_reads`), and a row that
  makes is never measured (`row_not_reading`).
- **Argument schemas** (N2.6): every object is closed (`additionalProperties: false`), no root is a combinator,
  and every keyword is in one subset (`ludwig_agent::check::KEYWORDS`), which `check::audit` keeps and
  `check::check` checks. The catalogue writes its rows' arguments (`Arguments`: each field's schema, the parts
  they share, each row's fields); `measure` and `propose` serve `args` as one closed object of every field, each
  naming its rows, with the parts as local `$defs` (point, reference, construction, pick, curve, guide). `rows` lists each
  row's fields, and a call is checked against its own row's fields before the document sees it, so a misspelt or
  foreign field is refused by name. Served, `propose` is 5.2 KB; a host that cannot read `$ref` inlines it to
  26.5 KB, so a host should resolve local references rather than copy them.
- **MCP** (N2): `ludwig draft mcp BOOK [--approve ask|checked|never]` serves the table over stdio JSON-RPC, in
  both kinds of MCP version, on one connection if the client likes. The stateless one (2026-07-28) needs no
  handshake: each request names its version and the client's capabilities in `_meta`, `server/discover` lists the
  versions, results carry `resultType`, lists `ttlMs` and `cacheScope`, an unknown version is refused -32022 with
  the versions served. The others open with `initialize` (2025-11-25, 2025-06-18, 2025-03-26, each answered in
  its own version). Stdout carries protocol lines only, logs go to stderr. The client owns the model, the
  conversation and the budget. Approval:
  - `checked`, the default: a proposal commits only when all its checks passed; the person's yes is the client's
    own prompt before each call, as for any MCP server;
  - `ask`: a checked proposal's `commit` is answered after the person: the server sends the client a form
    (`elicitation/create`, form mode) with the proposal's one-line summary (what it makes, changes and removes,
    the made lengths, its checks) and one `commit` box, and commits on accept with the box ticked only. Decline
    or an unticked box answers `declined`, a closed form `not_answered`, a client error or a client that declared
    no forms `cannot_ask`. While the person answers, `propose` and `commit` are refused `approval_pending` and
    reads go on; a cancelled call withdraws its form. Stateless, the `commit` is answered with the form
    (`resultType: input_required`, one input `commit` and a `requestState`), and the client calls `commit` again
    with the person's answer and that state. A state is spent once and names its proposal; any other state, or
    none, gets a new form. A client that declared no forms is refused -32021 with the capability it lacks. The
    file is read again before the commit, as below;
  - `never`: inspect and propose only.

  The first inspection page reads the latest complete save. Further pages require the same revision.
  A saved-book commit checks its disk base under the local file lock. A changed base gives `file_changed`.
  A failure before replacement gives `save_failed`. A failure to sync the directory after replacement gives
  `save_uncertain`. The file includes the last 64 commit receipts. Calling `commit` with a retained proposal ID
  returns its original revision after reopening. Plain book readers can open the same file. A later export
  made by a plain book reader carries the drawing alone.
- **A direct model loop** (N3, drafted; accepted 2026-12-16): Ludwig runs the model itself, in four layers, each sans-I/O
  but the last:
  1. the provider stream (`ludwig-llm`): a request encoder and a stream decoder per provider dialect, an assembler
     from stream events to a message with tool calls, a scripted model for tests;
  2. the loop (`ludwig-agent::run`): a pure machine; inputs are the task, stream events, tool answers, the
     person's yes or no and a cancel; outputs are steps for the host (send a request, call a tool, ask the person,
     finish or fail); caps on turns, tokens, time and money;
  3. the table, in process: the same five tools, `Table::input` as the model's schemas, approval by an asking
     table (`CallError::Approve`, then `Table::approved`);
  4. the transport, the host's only I/O: loopback HTTP/1.1 on `std::net` for a local model and CI replays; for a
     hosted model, HTTPS through the system's own HTTP client, run as a process with the key on its standard
     input (owner, 2026-12-16).

  The scripted model runs one reply through the assembler at different character chunk sizes. Split text
  and arguments rejoin exactly. A cut reply reports failure and keeps the raw malformed arguments for inspection.
  The chat codec uses the same assembler. The tests split the drawing stream at every byte and check the tool
  arguments, trailing usage and terminal reply. A cut, oversized frame or abort yields one terminal event.
  The loop dispatches one tool at a time. An approval names the tool sequence and exact proposal. A timed-out
  run keeps a receipt already returned by the writer. Tests check late replies, complete tool arguments in a
  truncated model turn, and stops for rounds, tokens, tool calls, time and host-reported cost.

  The scripted host, `ludwig draft agent BOOK --script TASK.json`, runs through the same file-backed document
  as MCP. The checked line reopens at exactly 3,000 mm and its saved receipt matches the run record.
  Cancelling at approval leaves the file byte for byte as it was.
  The remaining replays reopen a closed 4,000 × 3,000 mm polyline, an exact 500 mm radius circle at a line end,
  and a copy translated 1,000 mm. When a second session saves while the first is asking for approval, the
  first commit returns `file_changed`. A fresh inspection and approval save the new line beside the other
  session's line. The file retains one receipt per actual write.

  `ludwig draft agent BOOK --model NAME --url URL --task TEXT` runs a chat server on this machine through the same
  loop. Only a loopback address is opened. The stream's own end marker ends the reply, so a server that keeps the
  connection open costs no wait; a body cut before its framing ends gives no tool call. A refused request shows the
  server's message, at most 1 KiB. Each proposal is asked on stderr: only the whole word `yes` saves, and the end
  of the input cancels the run.
  An `https://` URL reaches a hosted chat server, with its key in `LUDWIG_MODEL_KEY` (N3.6, 2026-12-21). The
  system's HTTP client runs once for each reply. Its command line holds fixed flags; the address, the key and the
  request go through its standard input, and the key is taken out of its environment and out of every error. It
  opens HTTPS only, follows no redirect, reads no settings file of the person's and has the run's deadline. The five
  tasks replay against a scripted client, and one test sends a 300 KB request through the real one to the byte. No
  hosted server has been tried yet. The request caps a reply with `max_tokens`; some servers refuse that field for
  their reasoning models, and the run then ends with the server's own message. The first hosted trial decides
  whether a second field is needed.
  The system text (`ludwig_agent::tools::GUIDE`) states the units, the order of the calls and what to do after a
  refusal. A run has 12 rounds, 131,072 tokens, 32 calls and 120 s, and the time the person takes to answer is not
  counted; one reply has 4,096 tokens. The first round reads 5,400 tokens, nearly all of it the tools, and every
  round reads the conversation again. The record on stdout has one line for each reply, with its calls and tokens.
  The five tasks run on both routes against the same final books. A no, a cancel, a base another program saved over
  and a spent budget of rounds, tokens, calls or time leave the file byte for byte.

  Later comes the app's
  agent panel, whose loop runs in the native process that holds the key, while the page shows the turns and the
  proposal and sends the person's yes. Keys come from the environment or the system's key store, never from a
  book, a log or a command line. The stream and the loop are copied from the owner's agent host, whose code the
  owner allows us to copy, and keep their tests. This approval covers only that owner-supplied code.
- **The owner's agent host** (N3, drafted; accepted 2026-12-16): it owns the conversation, the model, the budget
  and the person's yes to a write; Ludwig owns the scope, the evidence and the approved write. Three forms:
  1. now: it spawns `ludwig draft mcp BOOK --approve checked` and speaks the stateless version; its own write
     gate (the effect it gives `commit`) is the person's yes, so nobody is asked twice. Tested against its
     client at the four-tool stage: all four bind and a line commits, provided its importer resolves the local `$defs` (copying
     them inline gives 26.5 KB);
  2. built (N3.7c), the drawing open in the app: the same JSON-RPC over loopback HTTP with the session token, so the
     agent's commits and the hand's edits meet in the app's one writer, and a stale proposal is refused as now;
  3. chosen (owner, 2026-12-16): linking `ludwig-agent` into its process, one program with the two
     repositories' versions tied. It needs the table published as a versioned interface, the file host moved
     into `ludwig-agent` and the host pinned to a Ludwig revision; it gives up a process boundary that cost under
     a millisecond against seconds of model time. Form 1 serves until then; form 2 stays the way to a drawing
     open in the app.

  Approval by host: an MCP client asks before each call or answers Ludwig's form (`checked` or `ask`); the owner's
  host asks through its write gate (`checked`, owner, 2026-12-16); the app's panel asks itself (an asking table).

### Principles for every host

When the agent build starts, read the role, phase and grant recipes the review of 2026-12-15 suggested
(`lab/research/engineering-review-2026-12-15.md`, "The optional AI module").

1. Capture intent with its scope: the revision, the selection, the active sheet or view, frame and units. A note
   refers to items and views by ID.
2. A small starter set: discover, inspect, measure, propose, verify. Inputs are references resolved in Rust, or
   typed values where those state the intent (D5); never screen points.
3. Reads are bounded pages with revision and cursor. A proposal runs on a pinned revision in a scratch state and
   returns what it makes, changes and removes, exact measures and a verdict per check.
4. Approval names one proposal and its scope; the single writer applies that batch or refuses it. A human edit
   in between is a conflict and a fresh read. Export and issue are gated apart from edits. A commit leaves a
   receipt (actor, command versions, evidence, approval, revision) so a retry cannot edit twice.
5. A run stops at its checks, a decision for a person, cancellation, or its caps (time, rounds, bytes). Model
   output, files and notes are inputs to validate; the application owns the state.

Each requested artifact has its own outcome after a commit, so a retry writes only what is missing. A quantity names
its representation, method, units and revision. Concurrency starts with in-process revision conflicts and offline
saves; the interface tells an agent's draft from the agreed model.

## Delivery and evidence

| Increment | Acceptance before advancing |
| --- | --- |
| 2D commands and persistence | Hand picks and typed calls yield equal results, stable identities and one-step undo. Reject superseded and failed proposals. Add bad-file/quota/two-tab recovery without overwrites, revision-safe native save and file migration fixtures. Keep Pad and drafting WASM size and input gates. |
| Numeric foundation and coverage | Reproduce circle internal tangency at tolerance, a far-origin plane intersection that crosses the bounded work area and a small profile at large coordinates. Define deterministic residual/refusal behavior. Broaden the fixture corpus with units, branch ambiguities, topology and failure/rollback cases. Test native and WASI on clean builds. |
| Editable 2D sheets | One authoritative planar figure regenerates twice on a sheet with two scales. A dimension edit and a datum edit update both views. Prove cancellation, constraint conflict, split-edge rebinding and orphan markers after reopen. Validate exported vectors with an independent reader. |
| 2D tools over MCP | A JSON-RPC transcript replays to the byte. A spawned server draws the Line fixture into a book that reopens, then five drafting tasks with their final books checked. Bounded inspection, checked dry proposals, and refusal of failed, stale, superseded, changed-file and read-only commits. Score a local model against the same tasks. |
| First native 3D feature | Extrude qualified 2D profiles and check exact orientation, volume, sections, lineage, deterministic refusal and regeneration. Include geometry-only scene invalidation, durable occurrence IDs, section cache identity and measurement quality in Preview 0 before its use as a comparison host. Qualify exchange with an independent analyser plus a receiving application, assess round-trip loss, reproducibility, memory and supported entity subset. |
| Semantics and native harness | Script annotate, classify, inspect, refine and approve across two stages in one useful workflow. Test missing and conflicting assertions, stable identity, lost approval, retry and stale selection. Measure at about 1,000, 10,000 and 100,000 items and 1, 100 and 1,000 scopes as benchmark inputs. Record p95 read/edit time, returned bytes, rebuild work and peak memory before setting SLA targets. |
| Live model evaluation and external tools | Run identical held-out tasks with a scripted baseline and pinned available models. Compare native and MCP using identical schemas, document state and permissions. Include noisy annotations, changed selections, wrong units, concise clarification, repeated edits, constrained sketches and vector interpretation. Score exact final state, satisfied intent/checks, erroneous writes, human interventions, cost, retries and median/tail latency. Establish release thresholds from the local task baseline. |
| Handoff | Validate mapped units, local and map transforms, source IDs, classifications, schedules and the published evidence from one revision. Prove a modest IFC/BCF handoff in two receiving applications before expanding project integrations. |

CI should run exact fixtures, format, lints, dependency/licence checks and native/WASI tests on the supported matrix. Run the OCCT oracle in its own pinned job, along with drift and version upgrade comparison. Measure kernel work separately from drawing and model latency. Record size, latency and launch cost for each new dependency. Keep the fixture, reproducible commands, intended behavior and observables in the repo as the team changes.
