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
    description: "The rows you can draw with. Without arguments: every row's id and what it does. With ids: those \
                  rows whole, each with the tool that runs it, its args, each said in a line, an \
                  example, and how to write a point. With find: the two rows that everyday words mean most, whole, and what others near them do. \
                  Ask for a row before you first call it.",
    input: r#"{"type":"object","properties":{"ids":{"type":"array","items":{"type":"string"},"description":"Row ids."},"find":{"type":"string","description":"What to do, in everyday words."}},"additionalProperties":false}"#,
    output: None,
    read_only: true,
    idempotent: true,
};

pub const INSPECT: Tool = Tool {
    name: "inspect",
    title: "Inspect the drawing",
    description: "Read the sheets, the active sheet's items, one item with its exact length and bounds, the solids, or \
                  those that `asks` finds, the layers, or the levels and the grid. With `like` only the items that are what it says. `solids` with the items or sheets is \
                  the short list, alike ones in one row. Every \
                  answer gives the revision and the active sheet to draw on, and the sheet's units; \
                  `since` in the record names what others drew, changed or removed since you last read. What is as usual is left \
                  out: that a thing is shown, free or `of` this sheet, or the page the last; an `origin` alone is a plane that lies level.",
    input: r#"{"type":"object","properties":{"what":{"enum":["sheets","items","item","parts","layers","levels"],"description":"sheets: the stack, each page with its paper's corners, [x0, y0, x1, y1]; items: those of the active sheet, sizes rounded, a view and a copy of a block with the sheet it shows; item: one of them; parts: the solids, by the paths they are made from; layers: each with its kind and look; levels: named heights, in mm, and `grid`, the building's named lines"},"like":{"type":"object","description":"With items: only those that say all of this, as `kind` line and `dash` dashed. `narrow` in the record is what they differ in, with counts; {} tells it of all.","properties":{"kind":{"type":"string"},"layer":{"type":"string","description":"Its name; empty for none."},"colour":{"type":"string","description":"As #A84A2C."},"dash":{"type":"string"},"weight":{"type":"string","description":"As `0.35 mm`."},"material":{"type":"string","description":"What fills a hatch."}},"additionalProperties":false},"offset":{"type":"integer","minimum":0,"description":"The first row of the page."},"id":{"type":"string","minLength":1,"description":"The item's id (item)."},"sheet":{"type":"string","minLength":1,"description":"The sheet to work on, by its id. A person's window goes along until they draw; changes on a sheet not open there wait for a yes."}},"required":["what"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["revision","sheet","record"]}"#,
    ),
    read_only: true,
    idempotent: true,
};

pub const MEASURE: Tool = Tool {
    name: "measure",
    title: "Measure the drawing",
    description: "Run a reading row, such as area, on the revision and sheet you inspected. The answer gives each \
                  exact value with its units, and nothing changes.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"From your last inspect."},"sheet":{"type":"string","description":"From your last inspect."},"row":{"type":"string","description":"A row id from rows whose tool is measure."},"args":{"type":"object","description":"What rows gives for it, and no other field."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"values":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"value":{"anyOf":[{"type":"number"},{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2}]},"units":{"type":"string"},"method":{"enum":["exact"]}},"required":["name","value","units","method"]}}},"required":["revision","sheet","values"]}"#,
    ),
    read_only: true,
    idempotent: true,
};

pub const PROPOSE: Tool = Tool {
    name: "propose",
    title: "Propose a drawing call",
    description: "Run a row dry on the revision and sheet you inspected; the drawing does not change. The answer \
                  lists what the call would make and change, exact lengths, and a verdict per check. Send a check \
                  for each length you intend, and for a solid points that must be filled and empty: volume and box \
                  alone let one pass that stands aside or the wrong way round. A proposal with a failed check \
                  cannot be committed.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"From your last answer that gives one."},"sheet":{"type":"string","description":"From the same answer."},"row":{"type":"string","description":"The id of a row that draws."},"args":{"type":"object","description":"What rows gives for it, and no other field."},"checks":{"type":"array","items":{"type":"object","properties":{"item":{"type":"integer","minimum":0,"description":"Which item of those this call makes, from 0; where it makes none, of those it changes. A rectangle or polyline is one item, not one per side, as long as all its sides together."},"length":{"type":"number","description":"Its intended length in the sheet's units."},"part":{"type":"string","description":"A part's id, or step:0 for the first thing this row makes; with volume or box."},"volume":{"type":"number","description":"Of one of its places, in mm³."},"box":{"type":"array","items":{"type":"number"},"minItems":6,"maxItems":6,"description":"Round all its places, in project mm: lowest x, y, z, then highest."},"filled":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"A point in project mm that must be inside a solid."},"empty":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"One that must be in none, as in a doorway."}},"additionalProperties":false},"description":"Each one of: item with length; part with volume; part with box; filled; empty."},"layer":{"type":"string","minLength":1,"description":"The layer for its new marks, by name; the row layer makes one. Left out: the one kept for what the row makes, or the person's."},"look":{"type":"object","properties":{"colour":{"type":"string","description":"As #rrggbb, or medium for the pen's own."},"weight":{"type":"integer","minimum":1,"description":"How wide its lines are on paper, in hundredths of a mm: 13 to 100 are usual, 300 to 1500 a marker's."},"dash":{"type":"string","description":"solid, dashed, dotted or dash_dot."},"pen":{"enum":["technical_pen","pen","pencil","brush","marker"]},"opacity":{"type":"number","minimum":0.1,"maximum":1}},"additionalProperties":false,"description":"How its new marks look, where that is not their layer's: at once, with no row to restyle them. In a sketch, which has no layers, all they have."},"then":{"type":"array","items":{"type":"object","properties":{"row":{"type":"string"},"args":{"type":"object"},"layer":{"type":"string"},"look":{"type":"object"},"sheet":{"type":"string","description":"A figure an earlier step makes: step:0."}},"required":["row","args"],"additionalProperties":false},"description":"More rows for the same step: all happen or none. In them step:0 is the id of the first thing this row makes, step:0.1 of its second, step:1 of what then's first row makes."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"proposal":{"type":"string"},"ok":{"type":"boolean"},"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["proposal","ok","revision","sheet","record"]}"#,
    ),
    read_only: true,
    idempotent: false,
};

pub const COMMIT: Tool = Tool {
    name: "commit",
    title: "Commit a proposal",
    description: "Apply your latest proposal, named by its id. It is refused if the drawing changed since you \
                  inspected (inspect and propose again), if a newer proposal replaced it, or if a check failed. \
                  The answer is the new revision.",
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
    description: "Draw: run a row on the revision and sheet of your last answer, and with then more rows in the same \
                  step. It is checked first: send a check for each length you intend, and for a solid points that must \
                  be filled and empty. Where one fails, or the row refuses, nothing is drawn. The answer is what stands now: what the step made and changed, each with \
                  its exact length and the box it was in before, and the revision and sheet for your next call, so \
                  you need no look in between.",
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
    input: r#"{"type":"object","properties":{"shape":{"enum":["one","beside","above","three","four"],"description":"beside: two, side by side; above: two, stacked; three: a large one left, two right. Left out, it goes by how many show names."},"show":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":4,"description":"What each view shows, from the left, then from the top: a sheet's id, a 3D view (Top, Front, Side, Axonometric, Perspective, Eye level) or a kept view's name. Views you do not name are filled from what is in sight."},"orbit":{"type":"number","description":"Degrees the first 3D view goes round the model, to the right: 360 is once round."},"about":{"type":"string","description":"What the 3D view comes near, orbits, or its picture is of: a solid by its id, or a name that solids or a layer have."},"seconds":{"type":"number","description":"How long the move takes."},"picture":{"type":"string","description":"Also answer with a clean picture: of a sheet, by its id or name, all that is on it, or of a 3D view by its name. It need not be in sight; the window stays. Look at what you drew, and mend what lies wrong."},"size":{"type":"array","items":{"type":"integer"},"minItems":2,"maxItems":2,"description":"Of the picture: width and height in px, 1200 by 800 if left out."},"within":{"type":"array","items":{"type":"number"},"minItems":4,"maxItems":6,"description":"In place of about, a box of the model in mm: the lowest x, y, z, then the highest. Of a sheet's picture, its part: the lowest x, y, then the highest."}},"additionalProperties":false}"#,
    output: Some(
        r#"{"type":"object","properties":{"shape":{"type":"string"},"show":{"type":"array","items":{"type":"string"}},"note":{"type":"string"}},"required":["shape","show"]}"#,
    ),
    read_only: true,
    idempotent: true,
};
