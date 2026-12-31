# Decisions: agents

How an agent reaches Ludwig, what it may do and where it runs. The index is [DECISIONS.md](../DECISIONS.md).

## The version of the commands is worked out from their table (3.2, V312, 2026-12-31)

- **Decision:** the list of `rows` ends with a `version`: how many commands have come, and a print of all that a program reads of them. `rows` with
  `since` names those that came later and says whether the others changed. The server's own version carries the number.
- **Why:** nobody has to think of it: a new row changes the version by itself. `ops/src/table/came.rs` keeps the ids in the order they came, and its test
  adds new ones; an id that is gone stays, so that the number keeps its meaning.
- **Rejected:** a date or a hand-written number (forgotten once, wrong for good); a mark for each row in the version (long, and each look pays for it);
  a list of old versions with their texts (grows without end, to say what a second look says).

## What only a model reads goes out once (OC11h, 2026-12-27)

- **Decision:** the answers of `rows` go out as text alone, without a schema. A tool with a schema has to send a record too, and what a host
  hands its model differs: the record alone, the text alone, or both. Text alone reaches the model in each. The other tools keep their
  record, for programs read it.
- **Measured:** what is read before the first line, counted at its most: 24,968 bytes before, 18,339 after, of which the tools are 12,085.
  Not a word that a model reads is another one, so no job was played again. The guard goes down from 25,000 to 20,000.
- **Would reverse:** a host that drops text alone.

## An answer leaves out what is as usual, and a field says what holds for its command (LC8, OC11, 2026-12-25)

- **Decision:** what an agent reads leaves out what is as always: the format's name, a last page's empty `next_offset`, that a thing is
  shown and free, the axes of a level plane, and what is said twice (`crates/agent/src/tools/plain.rs`). `inspect` says so once. The
  document's own records stay whole, for programs. A field that several commands share has words that hold for all of them, and `for` some of
  them words of their own (`crates/drafting/src/fields.rs`).
- **Measured** with the smallest hosted model. The same saved talks, answered the new way: 18.0 % fewer characters over 54 runs. Played anew,
  three runs of each of the 18 jobs: 54 of 54 right before and after, 11 % fewer characters a run (it chose other calls), the usual job
  5,580 against 6,716.
- **A trap found by it:** the first cut dropped `kind: path` as well, and the model took an outline's `length` for the length of the beam
  that it makes: right 1 time in 5, before 5 in 5. One run of each job would have passed for chance. The length of a closed outline is
  called its `perimeter` now, which says more than the word that was dropped.
- **Rejected:** short names for the fields (the model has to be told what they mean); leaving out ids (every next step needs them).
- **Would reverse:** a job that a model gets wrong because something was left out, measured in at least five runs.

## A refusal names the most that works, and an unknown command the nearest (LC6, 2026-12-25)

- **A wall, a rim, an offset or a chamfer that is too large** is refused with the size that would do: "up to 39.99 works", a chamfer with
  one length for each side. The size is found by halving, in hundredths of a millimetre, with the same operation (`most` in
  `math/src/num.rs`), and what is named was made once. A fillet was already made as large as fits, with a note.
- **Nothing is named** where a thousandth of the size asked for fails as well: then something else is wrong, such as a sharp corner that no
  round can turn.
- **The hand** reads it for walls and rims, in the engine's own reason. For an offset or a chamfer its picture goes away at the limit, and
  the words stay as they were.
- **An unknown command** is answered by the names one or two letters away, then by those its words may mean (`nearest` in
  `ops/src/table`), the same for an agent, for `ludwig draft call` and for a step after the first.
- **Tests:** `crates/cli/tests/cli/limits.rs` draws what each refusal names, and is refused a little above it.

## The AI window asks, talks and remembers (N3.8, V178, 2026-12-24)

- **Status:** decided; the steps are PLAN N3.8a to h. Built: the three keys (N3.8b, V204, 2026-12-24), but that Never ask still asks for a
  deletion until N3.8a. The owner answered the four open questions on 2026-12-24.
- **Three keys, the owner's words for them kept:** Ask each time, Ask when it matters, Never ask. The pad decides by rule what
  matters, as `Pad::asks` does now; no model judges. **Never means never, deletions too** (it changes V146 for this key alone), and so
  undo must first survive closing the file. The middle key still asks for deletions. Every step keeps Undo and a field for a
  word, whichever key is on: most refusals steer, few come from fear. The key and the allowed folders are kept on this computer,
  never in the file, so that no file from a stranger brings "Never ask" with it. The program's option for an agent that
  may only propose is `--approve propose`, no longer `never`. The person's key goes over what the program was started with.
- **What matters** (V256, 2026-12-25, `book/src/wide.rs`): a deletion, a new figure, a sheet the person did not open, more than one
  storey, more than 20 things. A thing is a place of a solid, or a mark that no counted solid is drawn with; only what is not as
  it was counts. A step whose own checks fail is not asked about: it has no Yes, and the agent mends it first. Rules that hold for
  the project will ask, once there are any.
- **Files:** an agent reads them only in folders the person allowed once, in a window.
- **The talk is kept whole, in the project's own file.** Share and Export leave it out unless it is ticked. A request is kept in the
  person's words, a step with one line from whoever draws it, for a line that Ludwig writes alone tells what was done and never why;
  Ludwig adds when, where, what changed and between which revisions. No model sums it up: what a summary drops, a search still finds.
- **One search** for people and models, ranked, over pieces of three letters, so that a typing error does no harm. No vectors.
- **Undo by request:** "Back to before this" shows first what would go, "Undo only this" where nothing of it was changed since. The talk is
  never cut; going back is one more line in it. What someone else changed since stays as it is.
- **The chat** follows only while one is at its end, has tabs for open talks and one list with search for all. What is typed there reaches
  an outside agent with the answer to its next call.
- **The window follows the agent again only by its label**, as now (V166).
- **What holds for this project,** up to 20 lines, goes to every agent at the start; an agent adds to it only with the person's yes. An old
  talk is given to a new agent as a quotation, never as an instruction.
- **Rejected:** a model that decides what needs a yes (it is wrong in a share of cases that a rule is not); a memory of summaries or of
  vectors alone; going back that cuts the talk or takes the person's own later work along unasked; talks in a folder beside the file, which are lost
  when it is sent or moved.
- **What would change it:** fewer than nine right answers to ten questions about a hundred requests, or more than 1,500 tokens for one.

## An agent draws a step in one call (OC11f, V211, 2026-12-24)

- **Status:** built; the direct loop and both MCP servers serve it.
- **Decision:** `draw` checks a row, draws it and answers with what stands now, in place of `propose` and `commit`. The rules are
  the same: a failed check draws nothing, a step waits for the person where a commit would, and a deletion always does. The answer names
  the revision and the sheet, so the next step needs no look in between. The same call sent again never draws twice.
  `--steps two` keeps the two calls for a host that has its own window for a proposal.
- **Measured** with one program both ways, the smallest hosted model, medians. Twelve runs on the jobs it was tuned on: all right both
  ways, 7 calls against 10, 104,786 tokens against 176,722, 19 s against 24 s. Six runs on the jobs kept apart: all right both ways, and
  no real difference (56,336 tokens against 58,225).
- **Rejected:** two calls for all (each step is read twice, and a small model loses the thread between them); one call without the
  person's yes (the yes belongs to the step, not to the number of calls).
- **Would reverse:** more wrong drawings with one call than with two on the same jobs.

## A solid goes with its outline: moved, copied and deleted with it (OC11d, V211, 2026-12-24)

- **Decision:** the outline on a plan is the solid seen from above, so what is done to the outline is done to the solid. An outline
  that is copied, copied in a mirror or repeated has a solid of its own there, made from the copied line and named "Post copy".
  When an outline is deleted, by hand, by the eraser or by a call, its solid goes in the same step, and what was made with that
  solid is made without it; a hole that is deleted only fills up. The answer says so ("its solid is copied too: Post", "its solid
  goes too: Post"), and one undo has all of it back. A solid comes along only when all it is made from is copied: its holes, the line
  it is turned about, those it is split by and the solids it is cut or joined with. If not, the answer names it and how it is copied.
- **Why:** moving an outline always moved its solid; copying left it out and deleting left it behind without a body, still named in
  lists and counts. On the first bench a model deleted three outlines and then read "6 posts", and a small one copied outlines and
  told the person of "a new beam". A note in the answer alone helped with one beam and not with a whole frame: the small model had
  the frame right in one of three tries with the note, and in three of three with this rule.
- **Where:** `crates/book/src/gone.rs`, for `Pad::commit` and `Pad::run_step`; `along` in `crates/drafting/src/solids.rs`.
- **Rejected:** a note alone, see above; copying what a solid needs unasked, which draws lines that nobody named.
- **Would reverse:** people who often copy an outline to draw something else from it and then have to delete its solid.

## A solid takes along what was made for it alone (2.26, V415, V424, 2026-12-31)

- **Decision:** a line that is made in one step with a solid is that solid's own, and goes when the solid is deleted: the foot of a
  box, the section of a bar, the half of a ball. A line that was there before stays, and so does one that a solid that stays is drawn by, or that
  lies on a locked layer. A solid that was used up in a Subtract, a Union or an Intersect goes with the result, unless another solid is still
  made with it. One undo has all of it back.
- **How it is known:** the book notes `own` with a solid as it is written, from the step that made the line; a solid that shares an own line owns
  it too. No command and no copy says so itself, so none can forget it. In a book saved before, line and solid are known by the step in
  their records while neither was changed since; a box that was moved in such a book leaves its outline.
- **Why:** a box that was deleted left a rectangle that nobody drew, and a deleted Subtract brought back the solid it had used up.
- **Where:** `crates/book/src/edit/own.rs`, `delete` and `along` in `crates/book/src/gone.rs`.
- **Rejected:** a mark that each command sets, which twelve of them and every copy would have to carry; the name "Box 3" as proof.
- **An agent's step** of several rows is one step: an outline drawn and extruded in it is the solid's own.
- **Would reverse:** people who delete a solid to keep its foot.

## The house is played from a file of its calls (FH6, V151, 2026-12-24)

- **Decision.** The house's chapters are kept as the calls that made them (`apps/pad/steel-house-steps.json`), written by the tests
  that build it. `Pad::play` runs the next one the way of a program's call: checked as one, told in the same words, taken back by one undo.
  The page adds the beat and a bar (`apps/pad/play.js`); an agent can read the same file as an example.
- **In the page** the house stands above and the figure drawn on below, all of it in sight; a narrow window has the house alone. Rows with nothing
  to see are played along with the next one. A press on the drawing pauses. The drawing is an ordinary one, kept apart from the person's own
  and from the finished house; opened again it rests until it is asked to build. That takes the place of what was drawn, so it takes two presses.
- **A script brings its own page.** Ludwig's new drawing starts with a figure and the pad's with a sheet of paper; the steps name what
  they draw on, so the empty drawing they start from is the script's.
- **Decided without the owner:** each step is told in the bar, not in the command line's panel, which would cover the drawing.
- **Evidence:** `crates/cli/tests/house/main.rs` (`the_chapters_play_to_the_same_house`), `tools/pad-check/play.mjs`. Without its pauses the
  page plays all 311 steps in 3.8 s, a frame for each that shows.
- **Tasks for an agent** (`fixtures/agent/house.json`): the terrace, a column, four columns, a girder's ring and a paved porch, each in plain
  words with its known answer. `crates/cli/tests/house/tasks.rs` scores a book by the volume and extent of what stands in it, whatever
  commands made it; no task's book passes for another. No model has run them yet.
- **Rejected:** a film (nobody can stop it and draw on); the finished book taken apart (it no longer knows its commands).
- **Would reverse:** steps that need a person's hand between them.

## G4, commands with one core: its receipt (V155, 2026-12-24)

- **Done:** a command is one record in its own module: what it does, its entry and the fields of its call. The hand, the command line,
  the agent's tools and the help are made from it. Every change of the book has a way by hand and by a program, or a reason why
  not; several rows go in one call; an agent works on any sheet; New sheet, New figure and Orbit have names; words are offered while
  typing; an agent reads under 25 KB before it draws; and the AI window. The entries below say how.
  `crates/qualify/tests/qualify/commands.rs` keeps a command in one module.
- **Files a new command touches:** 11, and 3 of them are generated (29 for the floor plan before; the goal was under 12).
- **The tests in the full check,** on `112f519d`, other programs running: the workspace done 195 s after the start, wasm 378 s after it; the browser checks 75 s alone.
- **Lines,** from `71c3612b`: 6,089 in, 2,101 out, tests and goldens counted in.

## The AI window: no AI at first, a model on this computer, or another program (T5, T6, 2026-12-24)

- **Decision:** a key over the command line's opens a window at the right, which stays until the key is pressed. Its tab
  says who may ask the drawing, one at a time:
  - *No AI*, on at first: nothing is loaded, asked or sent (`tools/pad-check/ai.mjs` counts the requests);
  - *Local model*: the person writes, and a model on this computer answers through the loop of `draft agent`, run by the
    program that opened the page. The public page has no such program and says so in one line;
  - *MCP*: whether another program is connected, and what it proposes.

  Every proposal has its yes, its no and a word back in this one place, and a model asks for each change whatever
  `--approve` allows programs. Another tab turns down what waits.
- **Kept small:** the page asks the program for the models there are and never names an address, so no page can send the
  program elsewhere. The model hears the last eight texts and answers again, not the calls between: it reads the drawing anew.
  An empty reply is answered twice with a request to go on, since small models often end on thoughts alone.
- **Decided without the owner:** a page that a program opened starts on MCP until the person chooses.
- **Would reverse:** a person who needs a program and a chat at once; hosted models, which come after the owner has
  tried these two.

## An agent reads a short list first, and a command's fields when it asks (X11, 2026-12-24)

- **Decision:** `rows` with nothing asked lists each command's id, name and what it does; with ids or everyday words it
  gives those commands whole. A tool's `args` stay closed, over the names of the fields alone. What an agent reads before
  it draws went from 83 KB to under 25 KB, and a test holds it there.
- **Measured:** five tasks with one local model of 9B, once each on a busy computer: 3 of 5 books right after, 1 of 5 before,
  with 117,011 tokens read and written in place of 234,889. Three of the runs before ended for want of time, so this shows
  that it is no worse, not by how much it is better.
- **Would reverse:** a host that shows its model the list and never the fields.

## Every change can be made by hand and by a program (G4, V146, V155, 2026-12-24)

- **Decision:** the book's kinds of edit are one list, and each has a way by hand and a row for a program, or a written reason why
  not. `crates/drafting/tests/drafting/edits.rs` reads the kinds from the source, so a new one fails until it has both.
  `options.rs` beside it does the same for every field of a call.
- **An agent's deletion waits for a person's yes**, whatever the approval setting. A deletion is what leaves the drawing with nothing
  in its place; two lines joined into one is none.
- **An agent's undo** takes back only its own last changes, and only while nobody has changed the drawing since. It needs no yes: it
  leaves the drawing as the person last saw it before the program worked.
- **From the terminal** `ludwig draft new` and `ludwig draft call` run one command through the same table, checks and save as an
  agent's. A deletion there is asked at the terminal, and a yes that is piped in is no person's.
- **Each command says once what it does**, in its record; the search while typing, the agent's list and `docs/COMMANDS.md` read that.
- **Rejected:** an undo that reaches past the program's own steps (it would take back a person's work unseen).
- **Would reverse:** agents that undo and redo in circles, seen in a trial: then an undo asks as well.

## A solid stands in many places by one call, and a long list is counted (FH5, 2026-12-24)

- **Decision:** Array takes `part` for `items`. The solid gets more places and no line is copied: its outline stays the one that is
  drawn. By hand, Array has two more ways where the outline of a solid is selected. Every place turns about the one centre given.
- **A record names up to 8 places of a part and counts more** (`place_count`), so the answer for the house's 392 stones is under
  2 KB and not over the port's 16. The file always has them all.
- **A proposal names up to 8 new solids and counts more** (`part_count`, OC15a), and says bars of one profile in one breath.
- **An answer tells each solid it makes or changes** (`solids`, LC2): the `volume` of one of its places in mm³, the `box` round all of them, and
  `pieces` where it was cut apart; up to 8, then `solid_count`. A solid that only follows, as when its outline moves, is told too. The box is
  exact or left out: a round thing that stands askew has none.
- **A call says what its solids should come to** (`checks`, LC4): beside an item's length, a part's `volume` or `box`, a point that must be `filled`
  and one that must be `empty`. One that fails, and nothing is drawn. Volume and box let a door pass that is cut a metre aside, and a roof the wrong
  way round; a point in the doorway does not. A point on a face fails either way and says so. A volume holds within a ten-thousandth, a side of a box
  within 0.01 mm. A new part is named `step:0`; a call that touches no solid may ask as well. `crates/cli/tests/cli/checked_solids.rs`.
- **Evidence:** the house is built through the agent's own port, its paving by three such calls (`crates/cli/tests/house`); the book that
  comes out has every place where it was.
- **Rejected:** a higher limit for the record (a model reads what it is sent, and 392 origins tell it nothing).
- **Would reverse:** an agent that has to name one place among many: then the places get a page of their own to read.

## An agent opens any sheet, and changes elsewhere wait for a yes (V104, V157, G4, 2026-12-24)

- **Decision:** in an open window an agent works on the sheet it names, and until then on the person's. It reads and measures there
  freely; what the person draws stays as it is. What it changes on a sheet that they did not open themselves waits for a
  yes, as a deletion does, whatever the host allows. The proposal names the sheet and has a key that goes there; going is no yes.
- **What counts as elsewhere:** another sheet than the one the person opened last, when it is proposed or when it is to be saved; a new figure or a file read in;
  and taking back a step that was made on another sheet. A section, a plan or a block that a row makes beside its own work is
  told in the proposal and waits for nothing more.
- **Where:** the pad decides it (`Pad::propose_on`, `Pad::asks`), so no host can leave it out. The refusal `other_sheet` is gone.
- **Since then:** the window goes along with the agent ([below](#the-window-goes-along-with-the-agent-until-the-persons-hand-is-on-it-v166-2026-12-24)).

## The window goes along with the agent until the person's hand is on it (V166, 2026-12-24)

- **Decision:** the window opens the sheet the agent works on, from the start and with no key pressed, so that the person sees what it
  does. A press, a scroll or a command of theirs keeps the window where it is from then on. A label under the view's name then says
  where the agent is ("The agent is on Plan"), and a press on it takes the window along again. In a window of several parts the part
  that shows the agent's sheet is worked on, and each part keeps what it shows.
- **Why:** the owner, at the first test with an agent: "the user needs to see what the ai is doing in real time, this is team work". The hand that pauses it
  meets the old objection, a drawing taken from under the hand.
- **Its views too (V167):** beside a window an agent sets how many views there are and what each shows (`views`), whether its steps wait for a
  yes or are drawn at once. While the person's hand is on the drawing the views wait, and the same label says so.
- **What it does not change:** a yes. A sheet the window went to with the agent is not one the person opened, so a change there still waits for them.
- **Where:** the pad (`pad/agent.rs`, `Along`); the program says its sheet with every `read` (`on`).
- **Would reverse:** people who are moved while they only look: then a window follows on request, or again after a quiet while.

## Several rows are one step in one call, all or none (G4, 2026-12-24)

- **Decision:** `propose` takes `then`, more rows after the first; the terminal has `--then`. Each row reads the book as the rows
  before left it; together they are one proposal, one yes and one undo. A row that is refused leaves nothing and is named by
  its number. `step:0` is the first thing the first row makes, `step:0.1` its second; `sheet: "step:0"` draws on a new figure.
- **One set of rules.** A row runs as it does alone. A deletion is looked for in each row, so nothing drawn beside it hides it.
  Checks measure the drawing as the last row leaves it. Taking back and readings stay calls of their own.
- **Refused:** a call whose one commit would differ from its rows committed in turn (a row that changes what follows an earlier
  mark). The answer says to send that row by itself.
- **Evidence:** a plate with a hole is drawn, made solid, repeated and described in one call; `drafting/tests/drafting/steps.rs`.
  What an agent reads before it draws stays under 25 KB, as a test holds.
- **Rejected:** a transaction opened and closed by calls (a program that stops halfway leaves it open); a small language of
  its own (a second way to say every command).

## The person answers an agent in the window, on the drawing itself (N3.7d, 2026-12-23)

- **Status:** built; the look waits for the owner. They chose one accent colour and a panel at the side (V138).
- **Decision:** the pad, the one writer, also holds what is proposed and who said what. A proposal is one more item over the sheet
  in the accent (`pad/agent.rs`, `ACCENT`, no pen's colour), and what it would remove or change is sent again faded, so the painter has no
  rule for it and hits, files and prints never see it. A yes commits there and then; the agent's `commit` waits, and finds it by
  its receipt. A no is a refusal, `declined`, with the person's words. The program asks the page again every 0.4 s; the page
  holds no state of its own.
- **Default:** `ludwig draft open` asks in the window. `checked`, `ask` and `never` stay as flags; over a saved book `checked`
  stays the default, since nobody may be looking.
- **Rejected:** the client's own form (few clients have one, and it cannot show the drawing); a yes that only allows a later commit
  (the drawing may change in between); before and after side by side (two drawings to compare by eye).
- **Would reverse:** proposals too big to read as one colour, which need parts to be taken one by one.

## The open page holds the drawing; the program beside it only relays (V87, 2026-12-22)

- **Status:** accepted by the owner (N3.7 as recommended). Built: N3.7a to c.
- **Decision:** when a person and an agent work on one open drawing, the writer is the session the hand draws in. The
  native program gives the page its file, takes the book back, and asks the page on the agent's behalf over
  same-origin HTTP on 127.0.0.1; the page keeps one request waiting there. The last window opened has the drawing.
- **Why:** a stroke never waits on another process, there is one command table and one undo history, and a stale
  proposal is refused where the drawing is. A call costs a few milliseconds against seconds of model time.
- **Our own HTTP reader** replaces the server library: its queue could leave a new connection waiting behind a held
  one (12 s seen in a browser), and it read a refused body to its end on the one thread. We need one request a
  connection, read and answered on threads of their own. Five packages fewer.
- **Rejected:** the program as the writer with the page showing it (every stroke crosses a process, or the page
  predicts and reconciles); a web socket (a protocol of our own to write, for no gain at this rate).
- **Would reverse:** several people on one drawing at once.

## The direct loop and the owner's agent host over the same table (V7, 2026-12-15; answered 2026-12-16)

- **Status:** accepted (owner, 2026-12-16); the design is in `docs/AGENT.md`, "The hosts".
- **Decision:**
  - The direct loop is ours and sans-I/O: provider stream (`ludwig-llm`) and loop (`ludwig-agent::run`), copied
    from the owner's agent host with their tests; the table in process; the host carries out the loop's steps.
    Hosted models reach the host through HTTPS run by the system's own HTTP client as a process: no new crate,
    the system's certificates and proxies, the key on its standard input.
  - The owner's agent host links `ludwig-agent` into its process (the owner's choice, over a process boundary):
    one program, the two repositories' versions tied. That needs the tool table as a versioned interface, the file
    host moved from `cli` into `ludwig-agent`, and the host pinned to a Ludwig revision. Until then it spawns the
    stdio server (stateless, `--approve checked`), which works today.
  - The host asks the person through its own write gate; Ludwig only checks the proposal (`checked`).
  - Every served schema stays closed, inside one subset, with local `$defs`; a host resolves them.
- **Rejected:** a second tool description per host (the table is the one source); the owner's host writing
  through anything but `commit` (one writer); keys in the book or on a command line; our own TLS; a TLS crate (a
  new dependency); local models only.
- **Would reverse:** a provider without a streaming tool-call dialect (then a non-streaming request in the same
  loop); a version tie that costs more than the process boundary saved.

## Agents reach Ludwig through one tool table, served over stdio MCP first (V6, V7, 2026-12-15)

- **Status:** accepted by the owner (Q-A of the plan review). Build: PLAN N2; the two other hosts are drafted at N3.
- **Decision:** the agent tools (`rows`, `inspect`, `measure`, `propose`, `commit`) are one table in `ludwig-agent`, with
  their schemas and dispatcher, over the `Document` port. Hosts frame it and never describe a tool again:
  - stdio MCP first (`ludwig draft mcp BOOK`), our own JSON-RPC over serde_json, no new dependency;
  - a direct model loop in the app later, the transport at the host;
  - the owner's agent host, which spawns the MCP server or links `ludwig-agent` in process.

  Approval is the server's policy (`checked` by default, `ask` through the client, `propose` for read-only). The host
  saves after each commit and refuses a file another writer changed.
- **Rejected:** copying an agent loop into Ludwig first (a model client and HTTP before any host needs it); linking
  the owner's host by path dependency first (ties two repositories' versions and toolchains); tool schemas inside
  the MCP crate (each later host would describe the tools again).
- **Would reverse:** a host the owner uses that cannot spawn a process (then the same JSON-RPC over loopback HTTP),
  or an MCP revision that drops stdio.

## An agent drives the 2D commands by references and batches, the hand by tools (D5, 2026-12-13)

- **Status:** accepted at the M2 review (`docs/PLANE.md`). Built: `drafting::refs` (references and the batch) and
  line and polyline tools that build through it; the dry call (3.2): `Pad::call` proposes, with a verdict per
  check, `Pad::commit_proposal` commits on the proposal's base, and line and polyline answer it to the hand's bit.
- **Decision:** Ludwig serves two equal surfaces over one set of command rows:
  - the architect's hand, through tools, snaps and the pen;
  - an agent, through batches.

  Neither gains an edit the other lacks.
  - An agent's input is a value or a reference resolved once: a curve named by item and span, its end, or where two
    curves meet. It is never a screen point. A reference is a snap's construction (`plane::snap::On`) carried to
    the sheet's names, so a click on a crossing and an agent's "where the wall meets the beam" store the same thing.
  - The hand's picks build through the same functions. Four picks and the typed batch of the same references make
    the same items, bit for bit; this is tested for line and closed polyline.
  - A batch runs dry by default. Its answer is a proposal: the new items' names, their paths and exact measures,
    and a verdict on each check sent with it ("length of B = 3000"). The commit is a second call on the proposal's
    base version (`docs/ARCHITECTURE.md` "Edits, proposals and history").
  - There is no persistent constraint yet: a reference resolves when its batch runs.
- **Rejected:**
  - Screen points for an agent: they depend on the view and miss the snaps.
  - An agent API with commands of its own: it would drift from the hand's.
  - Persistent constraints now: in the research (`lab/research/agent-access/`), checks at claim time cut an
    agent's silent failures, while constraints lowered its first-try success.
- **Would reverse:**
  - an agent that fails more often with references than with another input, measured on the same tasks;
  - constraints that must hold across edits (dimensions that follow their constructions, M12, are the first case).
