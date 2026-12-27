# The agent: tools and hosts

[AGENT-MODEL](AGENT-MODEL.md) says what a drawing means and what the evidence is; this page is the contract of the tools and of
each program that serves them. [PLAN](../PLAN.md#now-and-next) owns the queue.

## Hosts

One document port, one tool table, three hosts. The order is [PLAN](../PLAN.md#now-and-next) N2 (built first),
then N3 (approved design, implementation after N11). Manual commands and scripts use the same writer when no agent runs.

- **The port** (`ludwig_agent::port::Document`): `rows`, `inspect` (sheets, items, one item, parts, layers; a page ends at 64
  rows or 10 KiB, so that a long list comes in pieces; a record of more than 16 KiB is refused. Items carry their shape and rounded
  size, a path the name of the solid it makes; `solids` beside items and sheets tells the solids in short, alike ones in one row,
  and `again` that nothing changed since the same look), `propose` (the row's call run dry on the inspected scope, with a verdict per check and, in
  `reach`, the edges it moves and the solids and other sheets that follow)
  and `commit` (the approved proposal on its scope). `PadDocument` adapts a pad session with the drafting
  catalogue. `then` adds rows to the same proposal, all or none. `PageDocument` (N3.7) is the same port for a drawing open in a page: the page holds the session and
  makes every change, this side asks it (`Pad::answer`) and keeps a copy of the book only to read from. The same
  tests run on both. An inspection's `since` names what the hand drew, changed or removed since the agent last read,
  and never the agent's own commits. In an open page `person` says what the person has `selected`, the `solid` they picked in 3D, with its place
  where it has several, and the command their hand `holds` (OC17a, `person.rs`): their "this". A refusal has a stable code: `wrong_session` (the drawing was opened anew, or
  another in its place: nothing read before holds), `stale`, `sheet_changed`, `superseded`,
  `nothing_proposed`, `check_failed`, `out_of_scope`, `record_too_large`, or the call's own; for a page also
  `no_page`, `no_answer` (the question may still have been met: commit again and the page gives its receipt) and
  `bad_answer`.
- **Another sheet** (L5): `inspect` with a `sheet` works on it from then on, so a program with a saved book draws in a
  figure and on the page that shows it. It stays there when the file is read again. Beside a person it
  starts where they are, and their window goes along to what it opens until their own hand is on the drawing (V166; `person_on` names the
  sheet that is open there). A change on a sheet they did not open themselves waits for their yes, unless their key says Never ask (V157, V204).
  A call edits the sheet it is made on. One thing goes further: a grid taken apart (`take_apart` with `grid`) leaves its lines
  as new marks on every figure that showed them, and as a deletion it waits for the same yes; `restore` takes them off again as the grid comes back.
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
  open window it waits for the person's yes, as `import_dxf` does.
- **A file's blocks** come in with `import_dxf` as blocks on sheets of their own, each named in the proposal (R3).
- **A file read in** (D2d): the row `import_dxf` makes a figure of a DXF file's text. The page's own module holds no reader: beside an open window the program reads the text and hands the page the drawing, as the page's files module does for a file opened by hand. The proposal counts the
  figure's items in place of listing them, and its `notes` tell the size and unit first, as a file may state the wrong one, then what was not read, changed or moved. A file that states no
  unit is refused until the call gives one. A file that states no line weights, as many leave them to a table outside it, is drawn at 0.25 mm;
  the notes name those lines' colours, and `weights` answers with a weight for each. Ask the person once; do not guess. The
  file's layers come in too, and one whose name is there already keeps the look it has here. A big file goes in by the terminal, or by hand in the page: a model
  would have to write out its text.
- **The page's side** (N3.7b, `apps/pad/beside.js`): opened by the program with a token in the address fragment, the
  page keeps one request waiting, `POST /page/next` with `X-Ludwig-Session`. The body is `{page, who, id, answer}` for the
  question before, `{page, who}` alone at first, where `who` is `mcp` or `local`: whose questions the open tab takes; the reply is the next question `{id, question}`, `{save: true}` (another window opens the drawing: write it first), 204 (none yet, ask
  again), 409 (another window holds the drawing) or 403 (token not known), and the last two end it. An answer whose
  request failed is sent again, so the program tells a repeat by its `id`. A commit may land while the hand is in the
  middle of a line, a stroke or a drag: the hand goes on, and each undo takes back one of the two.
- **The open drawing** (N3.7c, `ludwig draft open`, `crates/cli/src/draft/{open,relay}.rs`): the program never holds a
  second drawing that can be edited.
  - *The file.* `GET /page/book?page=ID` gives a window the file as it is now, and that window has the drawing from
    then on; the one before saves first, for which it has a second, and is told 409 `taken`. The window sends the book back (`POST`) after each change, pictures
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
    window. The AI window says it in words, with Yes, No and a field for a word back. A yes saves it at once as one
    undo; the call waits up to 40 s for that, then says `not_answered`, and is made again to wait on. A no is `declined` with the
    person's words. A change of the drawing takes the proposal away (`stale`). One whose checks failed has no Yes.
  - *Back to before this* (N3.8e, `sketchbook/src/pad/back.rs`). A step of the program that is drawn has a key at its line in the talk.
    It asks, whichever of the three keys below is pressed: what would go is faded, and the question says how many steps go and how
    many of them are the person's. "Go back" takes them back as one step more, so one undo brings all of them again. It lasts as
    long as undo does: until the file is closed (N3.8a). A program cannot say yes to it.
  - *Three keys* (N3.8b, V204), under MCP and Local model alike, say which steps wait: **Ask each time**, **Ask when it
    matters** (what deletes, makes a figure, changes a sheet the person did not open, or touches more than one storey or more
    than 20 things) and **Never ask** (only a deletion, until undo
    survives closing the file, N3.8a). The person's key goes over `--approve`, and is kept on this computer, never in the file.
    With none pressed yet the host decides: `window` shows as the first key, `checked` as the second.
  - *The window's views* (`apps/pad/windows.js`). Beside a window the table has a sixth tool, `views`: a shape of one to four
    views, and what each shows, a sheet by its id or a view of 3D by its name. What is not named comes from what is in sight,
    and a view that is there already stays as the person turned it. Without arguments it reads. The page answers this one
    itself, for it alone knows what lies where; the pad says whether the window may change (`look`). While the person's hand is
    on the drawing the views wait: the answer says so in a `note`, and they come when the person goes along again. They change
    nothing in the drawing and are never taken for the person's hand. `orbit` has the first view of 3D go round so many degrees
    (PLAN CAM1), in so many `seconds`; a view of 3D in sight goes to another place softly. What
    only moves in such a view waits for nobody, and a touch or Escape stops it.
    `about` names what a view of 3D goes round, or comes near where there is no `orbit`: a solid by its id, or a name that solids or
    a layer have; `within` names a box of the model in its place, the lowest x, y, z, then the highest. What nothing in sight is called
    is refused (`no_part`).
    `picture` names a view of 3D, in sight or not, and the answer holds a clean picture of it beside its text (CAM5 a): the solids on
    paper with no key, grid or pick, `size` px wide and high; or a sheet, by its id or name. `about` and `within` are then the
    picture's: that solid, layer or box alone, or of a sheet the part `within` four numbers. The window stays as it is; a run on a
    model of text alone leaves it out.
  - *The chat* (T6, `draft/agent/chat.rs`, `apps/pad/chat.js`). `GET /page/models` names the models of the server at `--models`, a
    loopback address (else 502 `no_models`). `POST /page/chat` with `{page, model, text, before}` is answered when the run ends:
    `{outcome, text}`, as `draft agent` ends. Its calls reach the page over the same relay, as `local`, and each commit waits
    for the person as long as they need. `POST /page/stop` ends the run and the model's reply; so does another window.
    The page keeps the talks (`apps/pad/talks.js`), as the part `talks.json` of the project's file, and sends with a text what was
    said `before`: up to eight `{text, answer, read}`. What it `read` from the file may be a stranger's: the model gets it as a
    quotation. Share asks whether the talks go along; a talk that is deleted is gone from the file.
  - **What holds for the project** (N3.8g, `apps/pad/rules.js`, `agent::rules`): up to 20 lines of up to 200 characters that the person writes in the
    window, as the part `rules.json` of the file. Both ports give them as `holds_for_this_project` in the first inspection and again when they changed;
    a longer list, or a part of another version, is not told. An agent cannot write one yet.
  - *Who is let in.* Everything but the page's own files needs the drawing's token (`X-Ludwig-Session`, or
    `Authorization: Bearer`), a loopback `Host` and, from a browser, this server's own `Origin`; else 403, before the
    body is read. The server is our own, one request a connection (`crates/local/src/http.rs`).
  - *The address that stays* (N3.7e, `ludwig_local::kept`). One small file for each drawing in the person's settings, known by where
    the drawing lies: its port and token, never in the book. Only the person can read it (0600, in a 0700 folder); one others
    can read is not used, and that is said. The token goes to a terminal or to the program that started this one
    (`--until stdin-closes`); a log gets the name of the file instead. A drawing that is moved gets a new address. Where the system
    is no Unix nothing is kept yet, and each run has its own address. The window's link holds the token after `#`, so the browser's
    history has it; it opens nothing from another computer.
- **The tool table** (`ludwig_agent::tools`, N2.1): `rows`, `inspect`, `measure` and `draw`, and `views` beside a
  window, each with a JSON Schema for its input and its output, and one dispatcher. A refusal is a result the model reads, never
  a protocol error. Every host uses this table and none describes a tool again; a new drafting row reaches every
  host through `rows`, which names the tool that runs it and says each field in one line; `find` gives the two likeliest rows whole and
  others near them by what they do. `draw` (OC11f, `tools/draw.rs`) is a `propose` and its `commit` in
  one call, with the same rules: it works on the sheet the call names, draws nothing when a check fails, waits for the person where a
  commit would, and answers with what was made, changed (`was`, and now) and removed and with the revision and sheet for the next call.
  `look` is how its new marks look where that is not their layer's: in a sketch, which has no layers, all they have. `then` holds more
  rows for the same step, all or none, each with its own `layer`, `look` and `sheet`; `step:0.1` names the second thing the first row
  makes. A row with nothing to change is passed over, and the answer's `notes` say so. `describe` takes many solids in one row, `parts`:
  their ids, or a name they share.
  The same call sent again goes on waiting, or gives its first answer: it never draws twice. With `--steps two` a host is served
  `propose` and `commit` in its place; so is a script, and one that only proposes. `commit` names only the proposal: the host keeps its
  scope and the port refuses it once stale. `measure` (11.4) runs a reading row such as `area` on the scope
  inspected and keeps nothing, not even a change to the latest proposal: each value has its name, its units (the
  sheet's, `^2` for an area) and its method, `exact`. A reading is never proposed (`row_reads`), and a row that
  makes is never measured (`row_not_reading`).
- **Argument schemas** (N2.6): every object is closed (`additionalProperties: false`), no root is a combinator,
  and every keyword is in one subset (`ludwig_agent::check::KEYWORDS`), which `check::audit` keeps and
  `check::check` checks. Each command's module says what its row does and takes (`Arguments`: the parts the schemas
  share, and each row's fields). `rows` lists every row by what it does; with `ids`, or everyday words in `find`, it
  gives those rows whole: their arguments' schema, an example, and as `$defs` the parts these name. `measure` and
  `draw` serve `args` as one object closed over the names of the fields alone, as some hosts empty an open one; a
  call is checked against its own row's schema before the document sees it, so a misspelt or foreign field is refused
  by name. The tools, the list and one row are under 25 KB together, which a test holds (PLAN X11).
- **MCP** (N2): `ludwig draft mcp BOOK [--approve ask|checked|propose] [--steps one|two]` serves the table over stdio JSON-RPC, in
  both kinds of MCP version, on one connection if the client likes. The stateless one (2026-07-28) needs no
  handshake: each request names its version and the client's capabilities in `_meta`, `server/discover` lists the
  versions, results carry `resultType`, lists `ttlMs` and `cacheScope`, an unknown version is refused -32022 with
  the versions served. The others open with `initialize` (2025-11-25, 2025-06-18, 2025-03-26, each answered in
  its own version). Stdout carries protocol lines only, logs go to stderr. The client owns the model, the
  conversation and the budget. Approval:
  - whatever the setting, **a deletion waits for the person's yes** (V146): a proposal whose record says `deletes` is
    asked about as under `ask`, or in Ludwig's window where a page is open, and refused `cannot_ask` where neither can
    be. An item that gives way to another on its sheet, as two lines joined into one, is no deletion, nor is `undo`,
    which takes back the program's own last change while nothing has changed since;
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
  - `propose`: inspect and propose only.

  What is said here of `commit` holds for `draw`, which holds one.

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
