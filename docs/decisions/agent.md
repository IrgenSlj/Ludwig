# Decisions: agents

How an agent reaches Ludwig, what it may do and where it runs. The index is [DECISIONS.md](../DECISIONS.md).

## A local model is asked for its answers to press on their own (3.22, V529, 2027-01-02)

- **Decision:** after a model on this computer has answered, the host asks it one short question without tools or thinking, with the solids, the sheets, what
  is picked and what was said (`agent/offers.rs`). Its lines become 2 to 4 keys. What is open Ludwig words itself, before them: "Make Sketch 1 a solid".
  The answer shows at once, the keys when they come, and who writes on stops the question. A press is the person's own line, as with a program.
- **Why:** told to end its answer with such lines, the small model copied the example, and gave none where a new sketch waited. Asked alone it gave
  fitting ones in 9 of the bench's 10 cases by its patterns, 1 to 6 s after the answer. In the tenth it came to no answer. The words were
  mended once after that run, and the three cases they concern fitted twice each. By eye its own lines are
  plainer than a hosted model's: one in a few asks for what nobody needs.
- **The open points are not left to the model:** in trials beside the window it did not offer to make the new sketch a solid. Ludwig knows them exactly.
- **The page keeps the keys for the visit only,** by talk; the file does not have them.
- **Rejected:** a `talk` tool in our own loop, one more thing to forget for a model that also draws.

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

## On "Never ask" nothing that one Undo brings back is asked (3.12, V489, 2027-01-01)

- **Decision:** with this key an agent deletes at once. Any step of an agent is one revision of the book, so one Undo brings back whatever it took: a
  line, a solid or one place of it, a layer with all that lies on it, a drawing. So with this key nothing waits but what the person asked for themselves,
  *Back to before this*. The owner's answer: no question for what one Undo brings back.
- **Where a commit will wait, the answer to `propose` says `waits`**, so an agent can first do all that does not.
- **Limit:** Undo ends with the session. A file closed after a deletion does not bring it back; that waits for the record in the file (3.8).
- **Rejected:** asking before a layer with things on it goes: one Undo brings them back as well, and then the rule has no exception to remember.
- **The other two keys, and a saved file without a window,** ask before each deletion as before (V146).
- **Would reverse:** work lost because a file was closed before the deletion was seen.

## An agent that draws leaves the person's views as they are (3.14, V463, 2027-01-01)

- **Decision:** whatever an agent draws, the window stays as the person has it: the same drawing, the same views, 2D or 3D in hand as before. Under
  the view's name it says where the agent is; a press on that goes along until the person's hand is on the drawing. Views that an agent asks for
  by name (`views`) come at once, and wait only while the person is in the middle of a command, which they would end. In the AI window a step is
  one line, what it was; a press opens how many, how large and which checks.
- **Why:** in a sitting of some hundred steps the window went to another sheet or split while the owner was only looking, and the steps filled the talk.
  That is what the decision of V166 named as its reversal. Views by name stay: they are set to show something, not by the way.
- **Rejected:** following after a quiet while (the window moves when nobody asked); views that wait for a press (the agent can't show anything).
- **Where:** `pad/agent.rs` (`Along`), `talkview.js` (`lineOf`); page check `steps`.
- **Would reverse:** people who miss what an agent draws because it is on another sheet: then the step's own line goes there.

## Together and Fast (2.8, V510, 2027-01-01)

The owner wants to take part in what an agent draws, at a pace a person can follow, or to let it run.

- **One switch, two words.** Fast is how it was and stays the first choice. Together asks the agent to say its steps first and to draw one named thing at a time. It is
  kept over a visit, as the other choices of the window are.
- **Told once, and when it changes,** as a line of `person_says`, for it is the person who chose it. It costs an agent that is fast nothing, and no word of its guide.
- **What goes on is said, not guessed.** A line in the talk has the last thing the program asked and, after ten seconds, how long ago: *looked at the drawing · 40 s ago*. The
  page can't know whether it still thinks, so it doesn't say so, and after five minutes the line goes. The page keeps the clock: no frame is drawn for it.
- **A wait holds up nothing.** Calls of a program are met one at a time. A `talk` that waited for a word held up its other calls for up to 40 s (one look took 30.7 s, and
  0.08 s without); now the next call ends the wait.
- **Ludwig keeps the pace, not the agent's goodwill (2.8 b).** In Together a step is refused when it has more than five parts, with the word to split it. It waits while the
  person is in the middle of something, a line begun or anything dragged, for 40 s at most, and then says so. Before it is drawn it stands for about a second in the colour
  of a proposal. An agent hears nothing new of this but refusals it knows: `not_answered`, and make the same call again.
- **The wait comes before the step is made,** not before it is saved. What the person finishes meanwhile changes the drawing, and the step is then made for it as it is.
- **A plan is started once (2.8 c, V525).** With `talk` and `steps` the agent sends 1 to 8 named steps, which stand in the window. The person moves one up, says
  *I do this*, skips one, and presses Start; until then `draw` is refused, also where there is no plan. One press holds for the whole plan, so a yes to each step is not
  needed. It does not change after Start: what the person wants otherwise they write, and the agent can send another plan, with a Start of its own.
- **Start is a line of the person's,** with the steps as they stand where anything was changed. So it reaches the agent as surely as what they write, and the talk keeps it.
- **A step names which one of the plan it is of** (`plan`), and Ludwig refuses one that the person does or skipped. One without a number is drawn: "a little wider" is of no step.
  The list marks where the agent is, and the ones before as done; it can't know whether they are complete.
- **Fast starts what waits.** And `talk` with `steps` sent twice, as its answer was lost, leaves the plan as the person has it.
- **Not here yet:** the view stays where it is: it goes along only after *Follow*, as before.
- **Would reverse:** five parts that cut one thing in two; people who leave a line begun and wonder why nothing comes.

## An agent draws on while the person draws (3.21 a, V525, 2027-01-01)

While the owner drew on a sketch, 5 of about 40 steps of their agent were refused as `stale`, though the two touched nothing in common.

- **A step is refused only where the two meet:** where it names, changes or is made of something the person changed, where a mark of theirs touches one that the step makes
  or changes on the same sheet, by their boxes, and after any change to what holds for the whole project (a layer, the grid, a level, a material, a recipe). How a sheet
  is framed is no change.
- **The program's side decides, the page stays strict.** The page still takes only a step made for the drawing as it is this moment. On its "stale" the program's side has
  the book as the agent knew it and as it is now, compares the two, tries the step on its copy, and sends it anew, five times at most. So nothing old is ever put into a
  newer drawing, and the page is no byte larger.
- **The answer says what the person drew meanwhile,** as `since`, as a look would.
- **And all that the step did (3.21 b):** `out_of_sight`, `seen_again` and `went_along` name the solids it did that to without being asked for them, and `all_parts` names
  every new one where the record tells only eight in full. The program's side works it out from the book before and after.
- **One way to say a place (3.21 d):** what `inspect` tells of a place, its `origin`, `u` and `v`, is taken by `origins` as it stands.
- **As before:** a step that waits for the person's yes goes when they draw, a measure is refused after any change, and so is a step on a file that no page has open.
- **Would reverse:** a step that was right by its boxes and wrong by its sense, as a dimension that should have counted in a new line beside it.

## What the person types in the window reaches the connected agent (3.9, V457, V474, 2027-01-01)

The owner typed in the AI window while another program drew, and the field was shut: "Ask in the program itself". Now the field writes to that program.

- **With its next answer.** A program over MCP is asked nothing by us: it calls, and we answer. So the session keeps what was typed, and every answer carries what
  the program has not heard yet, as `person_says`. An agent at work hears the person within one call.
- **Or while it waits.** `talk` says something to the person and waits up to 40 s for their next words, as `commit` waits for a yes: a client gives a call up after a minute.
  Each host is told to end its work so. An agent that has ended its turn hears nothing until its own person wakes it, and no server can change that.
- **Once and in order.** The answer names how far the program has heard with it (`heard`), and the program's next question says so. Until then the words are given again, so
  one lost on the way is not lost to the agent. Read means that it said so: until then the window has *Not read yet* under them.
- **The window says who reads**, by the name the program gives: *reads what you write here with its next step*, or *waits for your word*. With none the field says that none is
  connected. A program counts as connected from its first call to this page; we don't guess when one has gone, and *Not read yet* tells.
- **Kept in the session, not in the page**, beside the proposals (`pad/exchange.rs`), for what is read and what not is a rule. The talk in the file has the lines. After the page
  is loaded anew an unread line stays marked as such, and is not sent again.
- **The model in the page** has its own way to be talked to, and is never given these words.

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

## The AI window asks, talks and remembers (N3.8, V178, 2026-12-24)

- **Status:** decided; steps PLAN N3.8a to h. Built: the three keys (N3.8b, V204).
- **Three keys, in the owner's words:** Ask each time, Ask when it matters, Never ask. The pad decides by rule what matters (`Pad::asks`),
  no model judges. **Never means never, deletions too** (changes V146 for this key alone); since V489 not only once undo survives closing the file.
  The middle key still asks for deletions. Every step keeps Undo and a field for a word, whichever key: most refusals steer, few come from
  fear. The key and allowed folders are kept on this computer, never in the file, so no stranger's file brings "Never ask". The program's
  option for an agent that may only propose is `--approve propose`, no longer `never`. The person's key overrides the start options.
- **What matters** (V256, `book/src/wide.rs`): a deletion, a new figure, a sheet the person did not open, more than one storey, more than
  20 things. A thing is a place of a solid, or a mark no counted solid is drawn with; only what changed counts. A step whose own checks fail
  is not asked about: it has no Yes, and the agent mends it first. Rules that hold for the project will ask, once there are any.
- **Files:** an agent reads them only in folders the person allowed once, in a window.
- **The talk is kept whole, in the project's file.** Share and Export leave it out unless ticked. A request is kept in the person's words, a
  step with one line from whoever draws it (Ludwig alone can tell what was done, never why); Ludwig adds when, where, what changed and
  between which revisions. No model sums it up: what a summary drops, a search still finds.
- **One search** for people and models, ranked, over three-letter pieces, so a typing error does no harm. No vectors.
- **Undo by request:** "Back to before this" first shows what would go; "Undo only this" works where nothing of it changed since. The talk is
  never cut; going back is one more line in it. Others' later changes stay.
- **The chat** follows only while one is at its end, has tabs for open talks and one searchable list of all. What is typed there reaches an
  outside agent with the answer to its next call.
- **The window follows the agent again only by its label** (V166).
- **What holds for this project,** up to 20 lines, goes to every agent at the start; an agent adds only with the person's yes. A new agent gets
  an old talk as a quotation, never as an instruction.
- **Rejected:** a model deciding what needs a yes (wrong in a share of cases that a rule is not); a memory of summaries or vectors alone;
  going back that cuts the talk or takes the person's later work unasked; talks in a folder beside the file (lost when it is sent or moved).
- **What would change it:** fewer than nine right answers to ten questions about a hundred requests, or more than 1,500 tokens for one.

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

## The AI window: no AI at first, a model on this computer, or another program (T5, T6, 2026-12-24)

- **Decision:** a key above the command line's opens a window at the right, which stays until pressed again. Its tab says who may ask the
  drawing, one at a time:
  - *No AI*, on at first: nothing is loaded, asked or sent (`tools/pad-check/ai.mjs` counts the requests);
  - *Local model*: the person writes, and a model on this computer answers through the loop of `draft agent`, run by the program that
    opened the page. The public page has none and says so in one line;
  - *MCP*: whether another program is connected, and what it proposes.

  Every proposal has its yes, no and word back in this one place; a model asks for each change, whatever `--approve` allows programs.
  Switching tab turns down what waits.
- **Kept small:** the page asks the program which models there are and never names an address, so no page can send the program elsewhere.
  The model hears the last eight texts and answers, not the calls between: it reads the drawing anew. An empty reply gets a request to go
  on, twice, since small models often end on thoughts alone.
- **Decided without the owner:** a page a program opened starts on MCP until the person chooses.
- **Would reverse:** a person who needs a program and a chat at once; hosted models, which come after the owner has tried these two.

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

## An agent opens any sheet, and changes elsewhere wait for a yes (V104, V157, G4, 2026-12-24)

- **Decision:** in an open window an agent works on the sheet it names, until then on the person's. It reads and measures freely. What it
  changes on a sheet the person did not open waits for a yes, as a deletion does, whatever the host allows. The proposal names the sheet and
  has a key that goes there; going is no yes.
- **What counts as elsewhere:** a sheet other than the one the person opened last, at proposal or at save; a new figure or a file read in;
  and undoing a step made on another sheet. A section, plan or block that a row makes beside its own work is told in the proposal and waits
  for nothing more.
- **Where:** the pad decides (`Pad::propose_on`, `Pad::asks`), so no host can leave it out. The refusal `other_sheet` is gone.
- **Since then:** the window goes along with the agent ([below](#the-window-goes-along-with-the-agent-until-the-persons-hand-is-on-it-v166-2026-12-24)).

## The window goes along with the agent until the person's hand is on it (V166, 2026-12-24)

- **Decision:** the window opens the sheet the agent works on, from the start and with no key, so the person sees what it does. A press,
  scroll or command of theirs keeps the window where it is from then on. A label under the view's name says where the agent is ("The agent is
  on Plan"); pressing it follows again. In a window of several parts, the part showing the agent's sheet is worked on, each keeping what it shows.
- **Why:** the owner: "the user needs to see what the ai is doing in real time, this is team work". The hand that pauses it meets the old
  objection, a drawing taken from under the hand.
- **Its views too (V167):** beside a window an agent sets how many views there are and what each shows (`views`), whether its steps wait for a
  yes or are drawn at once. While the person's hand is on the drawing the views wait, and the label says so.
- **What it does not change:** a yes. A sheet the window followed the agent to is not one the person opened, so a change there
  still waits for them.
- **Where:** the pad (`pad/agent.rs`, `Along`); the program says its sheet with every `read` (`on`).
- **Reversed in part (3.14, V463):** people were moved while only looking, so the window follows on request: [above](#an-agent-that-draws-leaves-the-persons-views-as-they-are-314-v463-2027-01-01).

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

## The person answers an agent in the window, on the drawing itself (N3.7d, 2026-12-23)

- **Status:** built; the look waits for the owner, who chose one accent colour and a side panel (V138).
- **Decision:** the pad, the one writer, also holds what is proposed and who said what. A proposal is one more item over the sheet in the accent
  (`pad/agent.rs`, `ACCENT`, no pen's colour); what it would remove or change is sent again faded, so the painter needs no rule for it and hits,
  files and prints never see it. A yes commits at once; the agent's `commit` waits and finds it by its receipt. A no is a refusal, `declined`,
  with the person's words. The program asks the page again every 0.4 s; the page holds no state of its own.
- **Default:** `ludwig draft open` asks in the window. `checked`, `ask` and `never` stay as flags; over a saved book `checked` stays the
  default, since nobody may be looking.
- **Rejected:** the client's own form (few clients have one, and it cannot show the drawing); a yes that only allows a later commit (the drawing
  may change in between); before and after side by side (two drawings to compare by eye).
- **Would reverse:** proposals too big to read as one colour, which need parts taken one by one.

## The open page holds the drawing; the program beside it only relays (V87, 2026-12-22)

- **Status:** accepted by the owner. Built: N3.7a to c.
- **Decision:** when a person and an agent work on one open drawing, the writer is the session the hand draws in. The native program gives the
  page its file, takes the book back, and asks the page for the agent over same-origin HTTP on 127.0.0.1; the page keeps one request waiting
  there. The last window opened has the drawing.
- **Why:** a stroke never waits on another process, there is one command table and one undo history, and a stale proposal is refused where the
  drawing is. A call costs a few ms against seconds of model time.
- **Our own HTTP reader** replaces the server library, whose queue could leave a new connection waiting behind a held one, and which read a
  refused body to its end on the one thread. Each connection takes one request, on its own thread. Five packages fewer.
- **Rejected:** the program as writer with the page showing it (every stroke crosses a process, or the page predicts and reconciles); a web
  socket (our own protocol to write, for no gain at this rate).
- **Would reverse:** several people on one drawing at once.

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
