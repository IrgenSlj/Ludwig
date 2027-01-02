# Decisions: agents

How an agent reaches Ludwig, what it may do and where it runs. What it does in the open window, beside the person, is in
[agent-window.md](agent-window.md). The index is [DECISIONS.md](../DECISIONS.md).

## The words an agent reads say what they mean (3.19, V463, 2027-01-01)

- **Decision:** a list of solids is asked for as `solids`, and a cut is undone with `apart`. What holds for many steps is a hint with a key, and the
  agent's table passes each on once in a session. After a silence of the page the next call says whether the step before it was drawn. A
  solid that goes names what stood against it. A colour that a view in sight does not show is told with that view's name.
- **Why:** in a night of drawing a house the same note came with each of some forty outlines, `remove` was read as a deletion, and after a silence
  the agent had to read the whole drawing to know where it stood.
- **Where a rule is:** the session writes hints (`pad/hints.rs`), and only the table knows what was told. The look is judged in `Dress::hides`: paper shows
  the change and this look does not. What stands against a solid the engine says, of the book before the step.
- **A page that was loaded again has no receipts.** It answers `wrong_session` rather than that nothing was drawn.
- **`parts` is still understood** by `inspect`, for a solid is a `part` in every command. The tool's text names `solids` alone.
- **Rejected:** sending the last answer again by itself after a silence: it may be long, and the agent asked for something else.

## What took an agent two calls takes one (3.18, V463, 2027-01-01)

- **Decision:** a step that makes one drawing and changes no other leaves that one in hand, and its answer names it, as after a person's own. A solid takes
  its layer in the call that makes it. A path's side is named by a place near it, without its number. An edge of a path may be an arc through a point.
  `delete_solid` takes several `places` of a solid at once, all or none.
- **Why:** these are the calls that failed or came twice in a night of drawing a house with an agent. Each is now one call and one Undo.
- **Only one new drawing, and nothing else changed:** a step that draws on the sheet in hand too goes on there, so a batch is never moved off its sheet.
- **A layer is made by its name only where the call lays one thing on it:** among the `args` of a solid, and in `describe`. The step's own `layer` still
  refuses a name that is not there, for a slip in it would put a whole drawing on a layer nobody sees.
- **Rejected:** guessing the sheet from the last answer on the agent's side: then two agents on one book would not agree.

## The version of the commands is worked out from their table (3.2, V312, 2026-12-31)

- **Decision:** the list of `rows` ends with a `version`: how many commands have come, and a print of all that a program reads of them. `rows` with
  `since` names the later ones and says whether the others changed. The server's own version carries the number.
- **Why:** a new row changes it by itself. `ops/src/table/came.rs` keeps the ids in order of arrival (its test adds new ones); a gone id stays,
  so the number keeps its meaning.
- **Rejected:** a date or hand-written number (forgotten once, wrong for good); a mark per row in the version (long, paid at each look);
  a list of old versions with their texts (grows without end).

## What only a model reads goes out once (OC11h, 2026-12-27)

- **Decision:** the answers of `rows` go out as text alone, without a schema. A tool with a schema must send a record too, and hosts hand their
  model the record, the text, or both; text alone always reaches it. Other tools keep their record, as programs read it.
- **Measured:** what is read before the first line, at most, fell from 24,968 to 18,339 bytes. The guard is 20,000.
- **Would reverse:** a host that drops text alone.

## An answer leaves out what is as usual, and a field says what holds for its command (LC8, OC11, 2026-12-25)

- **Decision:** what an agent reads leaves out what is as always: the format's name, a last page's empty `next_offset`, that a thing is
  shown and free, the axes of a level plane, what is said twice (`crates/agent/src/tools/plain.rs`). `inspect` says so once. The document's
  records stay whole, for programs. A field shared by commands has words that hold for all, and `for` some of them words of their own
  (`crates/drafting/src/fields.rs`).
- **Measured** on the smallest hosted model: 11 % fewer characters a run, as many right.
- **A trap:** dropping `kind: path` too made the model take an outline's `length` for its beam's (right 1 time in 5, before 5 in 5; one run
  per job would not have shown it). So a closed outline's length is called `perimeter`.
- **Rejected:** short field names (the model must be told what they mean); leaving out ids (every next step needs them).
- **Would reverse:** a job a model gets wrong because something was left out, measured in at least five runs.

## A refusal names the most that works, and an unknown command the nearest (LC6, 2026-12-25)

- **A wall, rim, offset or chamfer that is too large** is refused with a size that works ("up to 39.99 works"), a one-length chamfer for each
  side. It is found by halving, in hundredths of a mm, with the same operation (`most` in `math/src/num.rs`). A fillet is instead made as
  large as fits, with a note.
- **Nothing is named** where a thousandth of the asked size fails too: something else is wrong, such as a sharp corner no round can turn.
- **The hand** reads it for walls and rims, in the engine's reason. For an offset or chamfer its picture goes away at the limit, the words unchanged.
- **An unknown command** gets the names one or two letters away, then those its words may mean (`nearest` in `ops/src/table`), the same for an
  agent, `ludwig draft call` and a later step.
- **Tests:** `crates/cli/tests/cli/limits.rs` draws what each refusal names, and is refused a little above it.

## An agent draws a step in one call (OC11f, V211, 2026-12-24)

- **Status:** built; the direct loop and both MCP servers serve it.
- **Decision:** `draw` checks a row, draws it and answers with what stands now, in place of `propose` and `commit`, under the same rules: a
  failed check draws nothing, a step waits for the person where a commit would, a deletion always. The answer names revision and sheet, so
  no look is needed in between. The same call sent again never draws twice. `--steps two` keeps two calls for a host with its own
  proposal window.
- **Measured** on the smallest hosted model: as many right both ways, 7 calls against 10 on the tuned jobs.
- **Rejected:** two calls for all (each step is read twice, and a small model loses the thread); one call without the person's yes (the yes
  belongs to the step, not the number of calls).
- **Would reverse:** more wrong drawings with one call than with two on the same jobs.

## A solid goes with its outline: moved, copied and deleted with it (OC11d, V211, 2026-12-24)

- **Decision:** the outline on a plan is the solid seen from above, so what is done to it is done to the solid. A copied, mirror-copied or
  repeated outline gets its own solid, made from the copied line and named "Post copy". Deleting an outline (hand, eraser or call) deletes its
  solid in the same step, and what was made with that solid is made without it; a deleted hole only fills up. The answer says so ("its solid is
  copied too: Post", "its solid goes too: Post"); one undo restores all. A solid comes along only when all it is made from is copied: its
  holes, the line it is turned about, the lines it is split by, the solids it is cut or joined with. If not, the answer names it and how to copy it.
- **Why:** copying left the solid out, and deleting left a bodiless one still named in lists and counts, which misled models. A note in the
  answer alone was not enough: a small model got a whole frame right in one try of three with it, three of three with the rule.
- **Where:** `crates/book/src/gone.rs`, for `Pad::commit` and `Pad::run_step`; `along` in `crates/drafting/src/solids.rs`.
- **Rejected:** a note alone; copying what a solid needs unasked, which draws lines nobody named.
- **Would reverse:** people who often copy an outline to draw something else from it, then must delete its solid.

## A solid takes along what was made for it alone (2.26, V415, V424, 2026-12-31)

- **Decision:** a line made in one step with a solid is the solid's own, and goes when the solid is deleted (a box's foot, a bar's section,
  a half ball's half). It stays if it was there before, draws a solid that stays, or lies on a locked layer. A solid used up in a Subtract,
  Union or Intersect goes with the result, unless another solid is still made with it. One undo restores all.
- **How it is known:** the book notes `own` with a solid as it is written, from the step that made the line; a solid that shares an own line
  owns it too. No command or copy says so itself, so none can forget. In an older book, line and solid are matched by the step in their
  records while neither changed since; a box moved there leaves its outline.
- **Why:** a deleted box left a rectangle nobody drew, and a deleted Subtract brought back the solid it had used up.
- **Where:** `crates/book/src/edit/own.rs`, `delete` and `along` in `crates/book/src/gone.rs`.
- **Rejected:** a mark each command sets (twelve of them and every copy would carry it); the name "Box 3" as proof.
- **An agent's step** of several rows is one step: an outline drawn and extruded in it is the solid's own.
- **Would reverse:** people who delete a solid to keep its foot.

## The house is played from a file of its calls (FH6, V151, 2026-12-24)

- **Decision.** A house's chapters are kept as the calls that made them (`fixtures/play/concrete-house-steps.json`), written by the tests that build
  it. `Pad::play` runs the next like a program's call: checked, told in the same words, one undo. The page adds the beat and a bar
  (`apps/pad/play.js`); an agent can read the file as an example.
- **In the page** the house stands above and the figure drawn on below (a narrow window: the house alone). Rows with nothing to see play along
  with the next. A press on the drawing pauses. The drawing is an ordinary one, apart from the person's own and the finished house; reopened,
  it rests until asked to build, which replaces what was drawn, so it takes two presses.
- **A script brings its own page:** Ludwig's new drawing starts with a figure and the pad's with paper, so the script sets the empty start.
- **Decided without the owner:** each step is told in the bar, not the command line's panel, which would cover the drawing.
- **Evidence:** `crates/cli/tests/house/main.rs` (`the_chapters_play_to_the_same_concrete_house`), `tools/pad-check/play.mjs`.
- **No project in the page's list has steps now** (V549): the older house went with its own; the check plays the concrete one.
- **Tasks for an agent** (`fixtures/agent/house.json`): terrace, column, four columns, a girder's ring, paved porch, each in plain words with
  its known answer. `crates/cli/tests/house/tasks.rs` scores a book by the volume and extent of what stands, whatever commands made it; no
  task's book passes for another. No model has run them yet.
- **Rejected:** a film (nobody can stop it and draw on); the finished book taken apart (it no longer knows its commands).
- **Would reverse:** steps that need a person's hand between them.

## G4, commands with one core: its receipt (V155, 2026-12-24)

- **Done:** a command is one record in its own module (`crates/qualify/tests/qualify/commands.rs` keeps it so), from which hand, command line,
  agent tools and help are made. Every change of the book has a way by hand and by program, or a reason why not; several rows go in one
  call; an agent works on any sheet;
  New sheet, New figure and Orbit have names; words are offered while typing; an agent reads under 25 KB before it draws; and the AI window. The entries below say how.
- **Files a new command touches:** 11, 3 of them generated (the goal was under 12).

## An agent reads a short list first, and a command's fields when it asks (X11, 2026-12-24)

- **Decision:** `rows` with nothing asked lists each command's id, name and what it does; with ids or everyday words, those commands whole.
  A tool's `args` stay closed, over the field names alone. What an agent reads before it draws stays under 25 KB (was 83 KB); a test holds it.
- **Measured** on one local model: no worse than before, with about half the tokens.
- **Would reverse:** a host that shows its model the list and never the fields.

## Every change can be made by hand and by a program (G4, V146, V155, 2026-12-24)

- **Decision:** the book's kinds of edit are one list; each has a way by hand and a row for a program, or a written reason why not.
  `crates/drafting/tests/drafting/edits.rs` reads the kinds from the source, so a new one fails until it has both; `options.rs` beside it does
  the same for every field of a call.
- **An agent's deletion waits for a person's yes**, whatever the approval setting. A deletion leaves nothing in the removed thing's place;
  two lines joined into one is none.
- **An agent's undo** takes back only its own last changes, while nobody has changed the drawing since. It needs no yes: it leaves the drawing
  as the person last saw it before the program worked.
- **From the terminal** `ludwig draft new` and `ludwig draft call` run one command through the same table, checks and save as an agent's.
  A deletion is asked at the terminal, and a piped yes is no person's.
- **Each command says once what it does**, in its record; the typing search, the agent's list and `docs/COMMANDS.md` read that.
- **Rejected:** an undo past the program's own steps (it would take back a person's work unseen).
- **Would reverse:** agents that undo and redo in circles, seen in a trial: then an undo asks as well.

## A solid stands in many places by one call, and a long list is counted (FH5, 2026-12-24)

- **Decision:** Array takes `part` for `items`: the solid gets more places, no line is copied, its outline stays the drawn one. By hand, Array
  has two more ways where a solid's outline is selected. Every place turns about the one centre given.
- **A record names up to 8 places of a part and counts more** (`place_count`), so the answer for the house's 392 stones is under 2 KB, within
  the port's 16. The file has them all.
- **A proposal names up to 8 new solids and counts more** (`part_count`, OC15a), and names bars of one profile together.
- **An answer tells each solid it makes or changes** (`solids`, LC2): the `volume` of one place in mm³, the `box` round all, `pieces` where it
  was cut apart; up to 8, then `solid_count`. A solid that only follows (its outline moved) is told too. The box is exact or left out: a
  round thing that stands askew has none.
- **A call says what its solids should come to** (`checks`, LC4): beside an item's length, a part's `volume` or `box`, a point that must be
  `filled` and one that must be `empty`. One fails and nothing is drawn. Points catch what volume and box pass (a door cut a metre aside, a roof
  the wrong way round). A point on a face fails either way and says so. A volume holds within a ten-thousandth, a box side within 0.01 mm. A
  new part is named `step:0`; a call that touches no solid may ask too. `crates/cli/tests/cli/checked_solids.rs`.
- **Evidence:** `crates/cli/tests/house` builds the house through the agent's port, its paving by three such calls.
- **Rejected:** a higher record limit (a model reads all it is sent, and 392 origins tell it nothing).
- **Would reverse:** an agent that must name one place among many: then places get their own page to read.

## Several rows are one step in one call, all or none (G4, 2026-12-24)

- **Decision:** `propose` takes `then`, more rows after the first; the terminal has `--then`. Each row reads the book as the earlier ones left
  it; together they are one proposal, yes and undo. A refused row leaves nothing and is named by its number. `step:0` is the first thing the
  first row makes, `step:0.1` its second; `sheet: "step:0"` draws on a new figure.
- **One set of rules.** A row runs as it does alone. Deletions are looked for in each row, so nothing drawn beside one hides it. Checks measure
  the drawing after the last row. Undo and readings stay calls of their own.
- **Refused:** a call whose one commit would differ from its rows committed in turn (a row that changes what follows an earlier mark). The
  answer says to send that row by itself.
- **Evidence:** `drafting/tests/drafting/steps.rs`.
- **Rejected:** a transaction opened and closed by calls (a program stopping halfway leaves it open); a small language of its own (a second way
  to say every command).

## The direct loop and the owner's agent host over the same table (V7, 2026-12-15; answered 2026-12-16)

- **Status:** accepted (owner); design in `docs/AGENT.md`, "The hosts".
- **Decision:**
  - The direct loop is ours and sans-I/O (does no input or output itself): provider stream (`ludwig-llm`) and loop (`ludwig-agent::run`),
    copied from the owner's agent host with their tests; the table in process; the host carries out the loop's steps. Hosted models are
    reached by HTTPS through the system's own HTTP client run as a process: no new crate, system certificates and proxies, key on its
    standard input.
  - The owner's agent host links `ludwig-agent` into its process (the owner's choice over a process boundary): one program, the two
    repositories' versions tied. That needs the tool table as a versioned interface, the file host moved from `cli` into `ludwig-agent`, and
    the host pinned to a Ludwig revision. Until then it spawns the stdio server (stateless, `--approve checked`), which works today.
  - The host asks the person through its own write gate; Ludwig only checks the proposal (`checked`).
  - Every served schema stays closed, inside one subset, with local `$defs`; a host resolves them.
- **Rejected:** a second tool description per host (the table is the one source); the owner's host writing through anything but `commit`
  (one writer); keys in the book or on a command line; our own TLS; a TLS crate (a new dependency); local models only.
- **Would reverse:** a provider without a streaming tool-call dialect (then a non-streaming request in the same loop); a version tie that costs
  more than the process boundary saved.

## Agents reach Ludwig through one tool table, served over stdio MCP first (V6, V7, 2026-12-15)

- **Status:** accepted by the owner. Build: PLAN N2; the two other hosts are drafted at N3.
- **Decision:** the agent tools (`rows`, `inspect`, `measure`, `propose`, `commit`) are one table in `ludwig-agent`, with schemas and
  dispatcher, over the `Document` port. Hosts frame it and never describe a tool again:
  - stdio MCP first (`ludwig draft mcp BOOK`), our own JSON-RPC over serde_json, no new dependency;
  - later a direct model loop in the app, the transport at the host;
  - the owner's agent host, which spawns the MCP server or links `ludwig-agent` in process.

  Approval is the server's policy (`checked` by default, `ask` through the client, `propose` for read-only). The host saves after each commit
  and refuses a file another writer changed.
- **Rejected:** copying an agent loop into Ludwig first (a model client and HTTP before any host needs it); linking the owner's host by path
  dependency first (ties two repositories' versions and toolchains); tool schemas inside the MCP crate (each later host would describe the
  tools again).
- **Would reverse:** a host the owner uses that cannot spawn a process (then the same JSON-RPC over loopback HTTP), or an MCP revision that
  drops stdio.

## An agent drives the 2D commands by references and batches, the hand by tools (D5, 2026-12-13)

- **Status:** accepted at the M2 review (`docs/PLANE.md`). Built: `drafting::refs` (references and batch), line and polyline tools through it,
  and the dry call (`Pad::call` proposes, `Pad::commit_proposal` commits on the proposal's base).
- **Decision:** two equal surfaces over one set of command rows: the architect's hand (tools, snaps, pen) and an agent (batches). Neither gains
  an edit the other lacks.
  - An agent's input is a value or a reference resolved once: a curve named by item and span, its end, or where two curves meet, never a screen
    point. A reference is a snap's construction (`plane::snap::On`) carried to the sheet's names, so a click on a crossing and an agent's
    "where the wall meets the beam" store the same thing.
  - The hand's picks build through the same functions. Four picks and the typed batch of the same references make the same items, bit for bit
    (tested for line and closed polyline).
  - A batch runs dry by default, answering with a proposal: new items' names, paths and exact measures, and a verdict on each check sent with
    it ("length of B = 3000"). The commit is a second call on the proposal's base version (`docs/ARCHITECTURE.md` "Edits, proposals and history").
  - No persistent constraint yet: a reference resolves when its batch runs.
- **Rejected:**
  - Screen points for an agent: they depend on the view and miss the snaps.
  - An agent API with its own commands: it would drift from the hand's.
  - Persistent constraints now: in the research (`lab/research/agent-access/`), checks at claim time cut an agent's silent failures, while
    constraints lowered its first-try success.
- **Would reverse:**
  - an agent that fails more often with references than with another input, on the same tasks;
  - constraints that must hold across edits (dimensions following their constructions, M12, are the first case).
