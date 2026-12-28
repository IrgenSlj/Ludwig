# What Ludwig is for

The direction every module serves. The order of work is in the [plan](../PLAN.md), how it is built in [ARCHITECTURE](ARCHITECTURE.md).

## In short

- **One program, from the first pencil line to the issued drawing.** An architect starts with a sketch, a measured profile or a rough volume. Each is useful alone; precision, information and
  coordination come in when the design asks for them.
- **Sketch, 2D and 3D are three ways into one project,** each with its own tools in hand. A sketch may stay a sketch.
- **One model grows through every stage.** Nothing is drawn again in another tool: a volume gets floors, a floor's edge becomes walls, a wall gets layers, then its parts. Each step is a command that keeps what was
  meant before, and its names.
- **It works offline and needs no agent.** An agent uses the same commands, checks and undo as the hand.
- **What is used most is nearest.** Exact 2D and 3D made from drawings are the everyday work (V139): a key, a short name, repeat, good first values. The rest is found by its everyday word.

## What to preserve when improving the tools (V338)

**Core Ludwig.** A mark can grow into a measured part and an issued drawing without being drawn again.
One book holds the intention. A command has the same result by hand and by call. A revision ties every
measured quantity to its source. A preview is disposable. Editing, undo and saving work offline.

**Familiar by choice.** Keep picking before or after a command, typed distances, snaps, repeat, Enter and Esc
predictable. Test an experienced drafter on the same small task before and after a change. Record missed
picks, corrections and breaks in the sequence. Protect a learned sequence even when a new one is shorter.

**Particular to Ludwig.** A sketch can lie over the live building. The outline on paper and the solid it makes
are two ways to edit the same thing. A person can watch, refuse and undo an agent's work in the same window.
Judge a proposed shortcut by whether it preserves that continuity across Sketch, 2D and 3D.

**The owner's decisions.** Keep the established keys, gestures, tool order, language, visual identity and
defaults unless a change is agreed. Bring a concrete comparison to the owner where habits conflict. Show
the same task on a keyboard and with a pen, including what happens on cancel and repeat. Keep personal
preferences out of saved geometry and the meaning of a typed call.

## How a design comes about

Countries, building types and offices change the details: what a stage is called, which drawings it needs, when the permit is filed. The way itself stays. It comes from the owner's practice and was held against the published national frameworks and the standards on information
management; the comparison lies in the ignored `lab/research/design-process/`.

- **Many options early, then fewer and in more detail.** At each stage something is frozen, and what is still open is worked out further.
- **A stage ends with a decision** by the client, an authority or a contract. After that a change is still possible, but it has a price.
- **Inside a stage it goes round:** explore, show, hear, change. Drawings, pictures and models are how decisions are made.
- **Many hands:** architecture, structure, services, fire, facade, cost, authorities, suppliers, builders. Each owns a part and needs to see the others' round it.

| Stage | Purpose | What the model holds | What is frozen | What decides |
|---|---|---|---|---|
| 0 Brief | Needs, budget, time, site | The site, if anything | Areas, programme, targets | |
| 1 Feasibility | Does it make sense, legally, technically, in money | Site, setbacks, heights, test volumes | Go or no | Buildable area, plot ratio, cost an area |
| 2 Concept | Volumes compared, one chosen | Simple solids, then floors | Volume, footprint, floors, character | Areas by floor and use, volume, facade and glass, rough cost |
| 3 Schematic | The concept tried in every direction | Walls, slabs, roofs, cores, stairs, placeholders | Layout, structure, main systems | Escape distances, net to gross, rooms against the brief, spans |
| 4 Development | Every system, material and size, coordinated | Types with layers, routes, materials | The design | Quantities, clashes, cost, energy |
| 5 Technical | Exact details and specifications | Exact types and joints | What is issued: permit or tender | Quantities one can price, completeness of the set |
| 6 Tender | Prices, a contract | As issued; answers are revisions | The contract | Bids |
| 7 Making | Shop drawings, orders, fabrication | Each part to be made, with tolerances | | Ordered against billed, cost, time |
| 8 Handover | What was really built | As built, checked on site | | |
| 9 Use | Did it work as asked; the record | | | |

Many places file the permit between 4 and 5; either order works.

**Threads through all of them**

| Thread | From | To |
|---|---|---|
| Options | Volumes | Options of a part, then variants in the tender |
| Information | Generic | Specific, then ready to make: for each element, not for the whole model |
| Cost | By area | By element, then priced quantities, then control |
| Rules | Setbacks and heights | Fire and access, building code, the permit's conditions |
| Coordination | Laid over each other | Clashes, interfaces, shop drawings |
| Changes | Free | Recorded, with a reason and a price |
| Packages | What a stage hands out | What was issued, from which revision, to whom |

## What follows for Ludwig

- **How far an element is worked out is a property of the element.** A stair may be ready to build while a facade is generic.
- **A stage is a preset of the project:** what is expected, checked and shown. It changes no geometry and hides no command from search. People copy, change and make their own.
- **What is frozen** takes a change only as a recorded one, with its reason and, if one likes, its cost.
- **Options are versions of the whole project** that can be laid side by side on the same measures.
- **A quantity says what it stands on:** unit, method, revision. An estimate never looks like a measurement.
- **A package pins what went into it,** and keeps a receipt of what was issued. A later one leaves the earlier as it was.
- **Rules of a place are data:** zoning, fire, codes, drawing standards and element types come as packs, loaded when a project needs them.
- **Each discipline owns its elements** and sees the others' in place. People and agents propose against a revision, by the same rules.

## What it should be good at

| Work | What it needs beyond the common model | How we know it works |
|---|---|---|
| Sketch and concept | Tracing, options, rough volumes, notes | The first marks survive every later step |
| Drawing sets | Details, dimensions, a list of sheets, revisions | One change moves two scales; an earlier issue stays as it was |
| Building information | Roles, properties, lasting ids, lists | A quantity leads back to the right part, option and revision |
| Printed models | A tolerance and a check of the mesh | Another program finds it closed and of the right size |
| Cutting and milling | Stock, datum, tool and machine, reviewed paths | Units, offsets and setup checked independently before anything runs |
| Pictures and film | A camera's way, time, what is shown | One frame comes out the same again; playing changes no model |

A workflow is a small series of commands with what it needs, what it checks and what comes out. It has no second store of geometry and goes round no command.

## A studio's own records

Later, and only beside the model: a register of projects by lasting id, with milestones, tasks, decisions and packages. It points at revisions and can't write geometry. A task names its project and revision, what it is about,
who does it, who looks at it and what is expected; when what it stands on changes, it is looked at again. An agent can't approve its own work. Preparing, approving, publishing and delivering are four different acts.
