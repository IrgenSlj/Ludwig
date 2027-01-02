# Decisions: an agent in the window

How an agent and a person work in one open drawing: what is asked, what is shown, who waits for whom. How an agent reaches Ludwig, and its
tools: [agent.md](agent.md). The index is [DECISIONS.md](../DECISIONS.md).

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
