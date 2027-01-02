//! The tools as a model reads them: a name, a title, what the tool does, and JSON Schemas (2020-12) for its
//! arguments and its answer. Hosts frame these and never describe a tool again.

/// One tool of the table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// The arguments' JSON Schema, an object schema. `propose`'s `args` is the catalogue's: see `Table::input`.
    pub input: &'static str,
    /// The answer's JSON Schema, an object schema. None where only a model reads the answer: it goes out as text alone, for with a
    /// schema it goes out as a record too, and some hosts hand their model both.
    pub output: Option<&'static str>,
    /// It leaves the document as it is.
    pub read_only: bool,
    /// Calling it again with the same arguments changes nothing more.
    pub idempotent: bool,
}

pub const ROWS: Tool = Tool {
    name: "rows",
    title: "Drawing rows",
    description: "The rows you can draw with. Without arguments: each id and what it does. With ids: those \
                  whole, each with tool, args, an example, and how to write a point. With find: the two rows that fit your words best, whole, and others near. \
                  Ask for a row before you first call it.",
    input: r#"{"type":"object","properties":{"ids":{"type":"array","items":{"type":"string"}},"find":{"type":"string","description":"What to do, in everyday words."},"since":{"type":"string","description":"What came after this `version`."}},"additionalProperties":false}"#,
    output: None,
    read_only: true,
    idempotent: true,
};

pub const INSPECT: Tool = Tool {
    name: "inspect",
    title: "Inspect the drawing",
    description: "Read what `what` names, or the solids that `asks` finds. `solids` with the items or sheets is \
                  the short list, alike ones in one row. Every answer gives the revision, the active sheet to draw on and its units; \
                  `since` names what others drew, changed or removed since you last read. What is usual is left \
                  out: that a thing is shown, free or `of` this sheet, or the page the last; an `origin` alone is a level plane.",
    input: r#"{"type":"object","properties":{"what":{"enum":["sheets","items","item","solids","layers","levels"],"description":"sheets: the stack, each page with its paper's corners, [x0, y0, x1, y1]; items: those of the active sheet, sizes rounded, a view and a copy of a block with the sheet it shows; item: one, exact; solids: by the paths they are made from; layers: with kind and look; levels: named heights, in mm, and `grid`, the building's named lines"},"like":{"type":"object","description":"With items or solids: only those that say all of this. Each is a word, several [\"line\", \"circle\"], {\"not\": \"line\"}, or a size {\"from\": 500, \"to\": 2000}. `narrow` is what they differ in, with counts; {} tells it of all.","properties":{"as":{"type":"string","description":"An id: what is like it."},"kind":{},"layer":{"description":"Its name; empty for none."},"colour":{"description":"As #A84A2C."},"dash":{},"weight":{},"material":{},"length":{},"role":{},"level":{},"height":{}},"additionalProperties":false},"offset":{"type":"integer","minimum":0,"description":"The first row of the page."},"id":{"type":"string","minLength":1,"description":"The item's id (item)."},"sheet":{"type":"string","minLength":1,"description":"The id of the sheet to work on. A person's window stays; changes on a sheet not open there wait for a yes."}},"required":["what"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["revision","sheet","record"]}"#,
    ),
    read_only: true,
    idempotent: true,
};

pub const MEASURE: Tool = Tool {
    name: "measure",
    title: "Measure the drawing",
    description: "Read exact values by a row, such as area, on the revision and sheet you inspected.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"From your last inspect."},"sheet":{"type":"string","description":"From your last inspect."},"row":{"type":"string","description":"A row id from rows whose tool is measure."},"args":{"type":"object","description":"Exactly what rows gives for it."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"values":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"value":{},"units":{"type":"string"}},"required":["name","value","units"]}}},"required":["revision","sheet","values"]}"#,
    ),
    read_only: true,
    idempotent: true,
};

pub const PROPOSE: Tool = Tool {
    name: "propose",
    title: "Propose a drawing call",
    description: "Run a row dry on the revision and sheet you inspected. The answer \
                  lists what it would make and change, exact lengths, and a verdict per check. Send a check \
                  for each length you intend, and for a solid points that must be filled and empty: volume and box pass one that stands aside or turned.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"From your last answer."},"sheet":{"type":"string","description":"From it too."},"row":{"type":"string","description":"A row that draws."},"args":{"type":"object","description":"Exactly what rows gives for it."},"checks":{"type":"array","items":{"type":"object","properties":{"item":{"type":"integer","minimum":0,"description":"Which item this call makes, from 0, or else changes. A path is one, as long as all its sides."},"length":{"type":"number","description":"In the sheet's units."},"part":{"type":"string","description":"A solid's id, or step:0, the first made."},"volume":{"type":"number","description":"Of one of its places, in mm³."},"box":{"type":"array","items":{"type":"number"},"minItems":6,"maxItems":6,"description":"Round all its places, in project mm: lowest x, y, z, then highest."},"filled":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"A point in project mm, in a solid."},"empty":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"In none, as a doorway."}},"additionalProperties":false},"description":"Each one of: item with length; part with volume or box; filled; empty."},"layer":{"type":"string","minLength":1,"description":"The layer's name for what it makes; the row layer makes one. Else the one kept for such, or the person's."},"look":{"type":"object","properties":{"colour":{"type":"string","description":"As #rrggbb, or medium for the pen's own."},"weight":{"type":"integer","minimum":1,"description":"On paper, in 0.01 mm: 13 to 100, a marker 300 to 1500."},"dash":{"enum":["solid","dashed","dotted","dash_dot"]},"pen":{"enum":["technical_pen","pen","pencil","brush","marker","chalk","pastel","charcoal","ink_wash","coffee","watercolour","spray","oil","acrylic","knife","hair","bristle"]},"opacity":{"type":"number","minimum":0.1,"maximum":1}},"additionalProperties":false,"description":"Where not their layer's."},"plan":{"type":"integer","minimum":1,"description":"Which step of your plan."},"then":{"type":"array","items":{"type":"object","properties":{"row":{"type":"string"},"args":{"type":"object"},"layer":{"type":"string"},"look":{"type":"object"},"sheet":{"type":"string","description":"A figure an earlier step makes, step:0, or a view, front."}},"required":["row","args"],"additionalProperties":false},"description":"More rows for this step: all or none. step:0 is the id of the first thing this row makes, step:0.1 its second, step:1 what then's first row makes."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"proposal":{"type":"string"},"ok":{"type":"boolean"},"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["proposal","ok","revision","sheet","record"]}"#,
    ),
    read_only: true,
    idempotent: false,
};

pub const COMMIT: Tool = Tool {
    name: "commit",
    title: "Commit a proposal",
    description: "Apply your latest proposal, by its id. Refused if the drawing changed (inspect and \
                  propose again), a newer one replaced it, or a check failed.",
    input: r#"{"type":"object","properties":{"proposal":{"type":"string","minLength":1,"description":"The id from propose."}},"required":["proposal"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"proposal":{"type":"string"},"revision":{"type":"integer","minimum":0}},"required":["proposal","revision"]}"#,
    ),
    read_only: false,
    idempotent: true,
};

/// A step in one call: what `propose` takes, and `commit` with it.
pub const DRAW: Tool = Tool {
    name: "draw",
    title: "Draw",
    description: "Run a row on the revision and sheet of your last answer, and with then more rows in the same step. \
                  Send a check for each length you intend, and for a solid points that must be filled and empty: where \
                  one fails, or a row refuses, nothing is drawn. The answer is what the step made and changed, with \
                  exact lengths and the box each was in before.",
    input: PROPOSE.input,
    output: Some(
        r#"{"type":"object","properties":{"drawn":{"type":"boolean"},"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"made":{"type":"array","items":{"type":"object"}},"changed":{"type":"array","items":{"type":"object"}},"removed":{"type":"array","items":{"type":"string"}},"again":{"type":"string"}},"required":["drawn","revision","sheet"]}"#,
    ),
    read_only: false,
    idempotent: true,
};

pub const VIEWS: Tool = Tool {
    name: "views",
    title: "Set the window's views",
    description: "What the person's window shows: one to four views, 2D and 3D. Set them so that the person sees what \
                  you work on; without arguments, read what is in sight. A 3D view can go round the model, or come near a part. The drawing does not change.",
    input: r#"{"type":"object","properties":{"shape":{"enum":["one","beside","above","three","four"],"description":"beside: two, side by side; above: two, stacked; three: a large one left, two right. Else by how many show names."},"show":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":4,"description":"What each view shows, from the left, then from the top: a sheet's id, a 3D view (Top, Front, Right, Axonometric, Perspective, Eye level) or a kept view's name; one that is a walk goes along, and note says what it goes through. Views not named are filled from what is in sight."},"look":{"enum":["model","white","x-ray","wireframe","element","drawing"],"description":"What the solids look like in the views of show, else in all: 3D, sections, elevations and plans alike. element: coloured by kind; drawing: a drawing's own lines alone."},"orbit":{"type":"number","description":"Degrees the first 3D view goes round the model, to the right."},"about":{"type":"string","description":"What the 3D view comes near, orbits, or its picture is of: a solid by its id, or a name that solids or a layer have."},"seconds":{"type":"number","description":"How long the move takes."},"picture":{"type":"string","description":"Also answer with a clean picture: of a sheet by its id or name, all on it, or of a 3D view by its name. It need not be in sight; the window stays. Look at what you drew, and mend what lies wrong."},"size":{"type":"array","items":{"type":"integer"},"minItems":2,"maxItems":2,"description":"The picture's width and height in px, else 1200 by 800."},"within":{"type":"array","items":{"type":"number"},"minItems":4,"maxItems":6,"description":"In place of about, a box of the model in mm: lowest x, y, z, then highest. Of a sheet's picture, its part: lowest x, y, then highest."}},"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"shape":{"type":"string"},"show":{"type":"array","items":{"type":"string"}},"note":{"type":"string"}},"required":["shape","show"]}"#,
    ),
    read_only: true,
    idempotent: true,
};

pub const SETTINGS: Tool = Tool {
    name: "settings",
    title: "The person's settings",
    description: "How the program answers this person's hand: snaps, angle steps, when keys rest and the like. Without arguments, \
                  read them all with what each takes. Set one only when the person asks for it. The drawing does not change.",
    input: r#"{"type":"object","properties":{"id":{"type":"string"},"to":{"type":"string","description":"As `takes` says."},"reset":{"type":"boolean","description":"As it was at first."}},"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"settings":{"type":"array","items":{"type":"object"}}},"required":["settings"]}"#,
    ),
    read_only: false,
    idempotent: true,
};

pub const TALK: Tool = Tool {
    name: "talk",
    title: "Talk with the person",
    description: "Say something to the person in Ludwig's window, in a sentence or two, and with wait hear what comes next. \
                  What they write while you work comes as person_says with your next answer: it is the person who asks.",
    input: r#"{"type":"object","properties":{"say":{"type":"string","maxLength":4000},"steps":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":8,"description":"Your plan, a named thing each. Waits for Start."},"choices":{"type":"array","items":{"type":"string"},"minItems":2,"maxItems":4,"description":"Ends your turn: what they could say next, to press. The best first, each doable now, on what is `open`, picked or just made."},"wait":{"type":"boolean","description":"Up to 40 s."}},"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"person_says":{"type":"array","items":{"type":"string"}},"again":{"type":"string"}}}"#,
    ),
    read_only: true,
    idempotent: false,
};
