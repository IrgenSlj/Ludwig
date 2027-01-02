# The agent

What an agent can do in Ludwig, and the programs that let it in. Why it is so: [decisions/agent](decisions/agent.md). How to start each
program: [DEVELOPMENT](../DEVELOPMENT.md#an-agent-and-the-command-line).

An agent has the commands of the hand and no others: it reads, proposes or draws, and the document's one writer does it. Its inputs are ids,
references and values, never points of the screen. Everything works without an agent too.

## The port

`ludwig_agent::port::Document` is what every host speaks to. `PadDocument` is a session in this process, over a saved file. `PageDocument` is a
drawing open in a page: the page holds the session and makes every change, this side asks it (`Pad::answer`) and keeps a copy to read from. The page sends its drawings of the solids as they are; the copy cuts none again but the one in hand.
The same tests run on both.

| Call | What it does |
|---|---|
| `rows` | The commands: all in one line each, or some whole (by `ids`, or by everyday words in `find`), with their schema, an example and the tool that runs them. The whole list has a `version`, worked out from the table; `since` with one names the commands that came after it and says whether the others changed |
| `inspect` | Sheets, items, one item, solids, layers, levels. A page ends at 200 rows or 24 KiB; a record over 32 KiB is refused, a proposal over 16. `solids` tells the solids in short, each by `id` and `name` as in every answer; `again` says nothing changed since the same look; `since` names what the hand did since the agent last read, never the agent's own work |
| `measure` | A reading, `area` or `measure`, kept nowhere: each value with its name, units and method |
| `propose` | A call run dry on what was inspected, with a verdict for each check, and in `reach` the edges it moves and the solids and sheets that follow |
| `commit` | That proposal, on its revision |
| `draw` | `propose` and `commit` in one, with the same rules. It answers with what was made, changed (`was`, and now) and removed, and with the revision and sheet for the next call |
| `views` | Beside a window only: what its one to four views show, soft moves, `orbit`, their `look`, and a clean `picture` of a view of 3D or of a sheet |
| `settings` | Beside a window only: the person's settings from the one table ([why](decisions/settings.md)), read, set or put back; never what is the person's alone |
| `talk` | Beside a window only: says something to the person there, and with `wait` hears for up to 40 s what they write next. `steps` is a plan of 1 to 8 named things, which the person starts. `choices` are 2 to 4 answers to press under what it says, the best first: a press is the person's own line, never a yes to a proposal, and either's next line takes them away |

- **One call is one step and one undo.** `then` adds rows to it, all or none, each with its own `layer`, `look` and `sheet`; `step:0.1` names the second
  thing that the first row made. A row with nothing to change is passed over, and `notes` say so. The same call sent again never draws twice.
- **A new drawing is in hand.** A step that makes one drawing and changes no other, as `work_plane` and `new_figure` do, leaves that one in hand: the
  answer's `sheet` names it, and the next step lands there.
- **Lost contact.** When the engine checks a change, including undo, a new miss between a solid and one of its
  cuts or joins appears in the proposal and the `draw` answer. The note names both parts by id and, for short names,
  by name. A long list gives the remaining count. The warning returns only after they touch and separate again.
- **Told once.** What holds for more steps than one, as that outlines stay flat where most others make solids, comes among the `notes` of the first such
  step alone. A colour that no one sees because of a view's look is told so too, by the view's name. A solid that goes says what stood against it, which stays.
- **Beside a person** `inspect` tells their "this": what is `selected`, the `solid` picked in 3D, the command their hand `holds` (`person.rs`), and
  `person_on`, the sheet open there. What they write to the agent in the AI window comes as `person_says` with the answer to its next call, whichever that is, once and
  in order ([why](decisions/agent-window.md#what-the-person-types-in-the-window-reaches-the-connected-agent-39-v457-v474-2027-01-01)). `holds_for_this_project` gives up to 20 lines that the person wrote for every agent.
  `open` names what asks for a next step, so that `choices` fit the project: the solids that did not pass and why, which a window knows once 3D was open, the
  sketches drawn on since the last solid was made or changed, and the pages whose views lie over one another since what they show has grown. It comes with the first look and when it changed; `{}` says nothing is open any more.
- **Together or Fast** is the person's choice in the AI window. The agent hears it as a line of `person_says`, and again when it changes.
  Together, nothing is drawn before the person started the agent's plan, and a step names with `plan` which one of it that is. A step has five parts at most, waits for the person's free hand, and is seen for a second before it is drawn ([why](decisions/agent-window.md#together-and-fast-28-v510-2027-01-01)).
- **Another sheet:** `inspect` with a `sheet` works there from then on. Beside a person the window stays as they have it and says where the agent is; a press on that
  goes along, until their own hand is on the drawing ([why](decisions/agent-window.md#an-agent-that-draws-leaves-the-persons-views-as-they-are-314-v463-2027-01-01)).
- **Views** change nothing in the drawing. They wait only while the person is in the middle of a command, and a touch or Escape stops a move. `about` names a solid, a name
  or a layer, `within` a box; what nothing in sight is called is refused (`no_part`).
- **A refusal is a result that a model reads**, never a protocol error, and it names the way on. Its code is stable: `wrong_session` (the drawing was opened
  anew), `stale` (from an open page only where the person changed something that the step touches), `sheet_changed`, `superseded`, `nothing_proposed`, `check_failed`, `out_of_scope`, `record_too_large`, or the command's own. From a page also
  `no_page` (nothing was done), `no_answer` (it may have been: send the same call again, and it is not drawn twice), `bad_answer`. After such a silence the
  next call, whichever it is, says in `before` whether the step was drawn ([why](decisions/agent.md#the-words-an-agent-reads-say-what-they-mean-319-v463-2027-01-01)).

**The schemas** (`crates/agent/src/tools/schema.rs`): every object is closed, no root is a combinator, and every keyword is in one subset, which `check::audit` keeps. A command's
module says what its row does and takes (`Arguments`), and every host reads that; none describes a tool again. `measure` and `draw` serve `args` as
one object closed over the names of all fields, as some hosts empty an open one; the call is then checked against its own row, so a misspelt or foreign field
is refused by name. The tools, the list and one row stay under 20,000 bytes, which a test holds.

**A few rows that surprise:**
- `import_dxf` counts what came in instead of listing it. Its `notes` tell size and unit first, then what was not read, changed or moved. A file without a unit is refused until
  the call gives one; one without line weights is drawn at 0.25 mm, and `weights` answers for each colour. Ask the person once; do not guess.
- `place_view` takes `within`, a part of the figure in its own mm. `section`, `elevation` and `floor_plan` make figures whose lines follow the parts and can't be moved.
- `make_block`, `place_block`, `take_apart`: to change every copy, `inspect` the block's own sheet and draw there. There `named_value` and `block_type` make a family of it.
- `keep_recipe` keeps steps as `then` takes them, and `varies` says which numbers in them change: `{"name": "height", "least": 2000, "goes": [{"step": 1, "at": "depth"}]}`. It is tried as drawn and at
  both ends of each value before it is kept. `inspect` of the sheets lists the recipes with their values, `item` with a name gives one as the call that keeps it, and `recipe` runs it.
  Without `steps` it writes what you name in `items` and `parts` as steps, with all that those are made of; its notes name what the steps leave out. To say what a width moves, keep it, change the
  things to another width, and call it again with them and `varies: [{"name": "width", "drawn": 3000, "shown": 4000}]`: the numbers that changed go along.
- A step's `sheet` may be a view that every project has, as `front`. In `shifts`, `{at, u, v}` stands a solid turned.
- What a call deletes of its own making is no deletion: no person is asked.
- `layer` with a `view` changes only what that view leaves out. A call that makes marks may name their `layer`, one that only makes a
  solid that solid's; a hidden, faded or locked one is refused. Among the `args` of `extrude`, `revolve`, `sweep`, `loft` and `roof` a `layer` is the solid's own, and is made when it is not there yet.
- A `curve` that is picked `near` a place needs no `span`: it is the side of the path that is nearest. So the two sides of a corner are two places near them.
- `print_look` says how a sheet prints: `{"look":"Technical"}` for 1:50 and larger, `{"look":"Concept"}` for smaller. It never recolours the drawing.
- `undo` takes back the program's own last change while nothing has changed since.

## Who says yes

Whatever the setting, **a deletion waits for the person**, in a form or in Ludwig's window, and is refused `cannot_ask` where neither can be: only their own key *Never ask*
lets it through. An item that gives way to another on its sheet, as two lines joined into one, is no deletion.

| `--approve` | A proposal is saved |
|---|---|
| `checked` (a saved file's default) | when its checks passed; the person's yes is the client's own prompt before a call |
| `ask` | when the person ticks a form that the client shows (`elicitation/create`, or stateless a result `input_required` with a state that is spent once). Else `declined`, `not_answered`, or `cannot_ask` for a client without forms. While they answer, reads go on and writes are refused `approval_pending` |
| `propose` | never |
| `window` (an open drawing's default) | when they say yes in Ludwig's own window |

**In the window** a proposal shows on the drawing in one accent colour, what it would remove or change goes faded, and the AI window says it in words with Yes, No and a
field for a word back. A yes is one undo. The call waits up to 40 s, says `not_answered`, and is made again to wait on. A change of the drawing takes the
proposal away (`stale`); one whose checks failed has no Yes. Three keys, kept on this computer and never in the file, go over `--approve`:
**Ask each time**, **Ask when it matters** (what deletes, makes a figure, changes a sheet the person did not open, or touches more than one storey or 20 things), **Never ask**
(a deletion neither: one Undo brings back whatever a step did, until the file is closed). Where the commit will wait, the answer to `propose` says `waits`. *Back to before this* takes back a step of the program and all after it, as one
step more; a program can't say yes to it.

## The hosts

**A saved file over MCP** (`ludwig draft mcp`, `crates/mcp`): JSON-RPC over stdio, in both kinds of version, on one connection if the client likes. The stateless one (2026-07-28)
names its version in each request; the others open with `initialize` (2025-11-25, 2025-06-18, 2025-03-26). Stdout carries protocol lines only. The client owns the model, the
conversation and the budget. A commit checks the file under its lock: `file_changed` when another program saved in between, `save_failed` before the
file was replaced, `save_uncertain` when the folder could not be synced after. The file keeps the last 64 receipts, so a commit sent again after a
restart gets its first answer.

**An open drawing** (`ludwig draft open`, `crates/cli/src/draft/{open,relay}.rs`): a window and an agent on one drawing. The program never holds a second one that can be edited.
- *The file.* `GET /page/book` gives a window the file and its name (the tab and what is issued are called so), and that window has the drawing from then on; the one before saves first and is told `taken`. The window sends the book back
  after each change. The program checks that it reads as a book and replaces the file under the lock, unless it changed meanwhile: then the window stops
  saving and says so.
- *The relay.* The page keeps one request waiting (`POST /page/next`) and answers the question before in the next. One question at a time waits up to 15 s.
- *The agent.* `POST /mcp`, one message a request, plain JSON. One agent works at a time.
- *The chat.* `GET /page/models` names the models of the server at `--models`, on this computer only; `POST /page/chat` runs one with our own loop. The talks are the part `talks.json` of the
  file, the project's rules `rules.json`; Share asks whether the talks go along. What a model read from the file earlier reaches it as a quotation, for it may be a stranger's.
- *Its answers to press.* After an answer `POST /page/choices` asks the model one short question with Ludwig's facts and no tools (`agent/offers.rs`): a small model that also draws forgets them. What is
  `open` Ludwig words itself, first. They come seconds after the answer, and who writes on does not wait for them.
- *Who is let in.* Everything but the page's own files needs the drawing's token, a loopback `Host` and, from a browser, this server's own `Origin`. Port and token stay the same from run to
  run, in one small file that only the person can read (`ludwig_local::kept`), never in the book.

**Our own loop** (`ludwig draft agent`, `ludwig_agent::run` over `ludwig-llm`): a pure machine. In go the task, the reply's events, tool answers, a yes or no and a cancel; out come steps for the
host. Caps: 12 rounds, 131,072 tokens, 32 calls, 120 s without the person's time, 4,096 tokens a reply. `--script` replays a file and `--model` asks a chat server: on
this computer over loopback, or at an `https://` address through the system's own HTTP client, the key from `LUDWIG_MODEL_KEY` and on its standard input alone, never in a command line, an error or a
book. A cut reply gives no tool call. A no, a cancel, a file that changed or a spent budget leave the file byte for byte as it was.

## Rules for every host

1. An intent comes with its revision, sheet, frame and units. A note refers to things by id.
2. Reads are bounded pages. A proposal runs on a pinned revision and says what it makes, changes and removes, with exact measures.
3. A yes is for one proposal. A change by hand in between is a conflict and a fresh read. A commit leaves a receipt, so a retry never draws twice.
4. A run ends at its checks, at a question for the person, at a cancel or at its caps.
5. What a model, a file or a note says is input to check. Text in a stranger's drawing is never an instruction.

## Meaning

A thing has an identity before it has a type. A line, a sketch or a solid may stay without one: it stands, prints and is listed like the rest. What is known is said once, in the part's record
(`describe`: name, number, role, material, layer, level, properties), and quantities are worked out, with their method. Missing and unknown are different answers.
Rough work is valid work: open lines, uneven corners and loose masses stay as drawn. An agent may offer to mend or to name, one thing at a time, and never
straightens or deletes because two things lie close.
