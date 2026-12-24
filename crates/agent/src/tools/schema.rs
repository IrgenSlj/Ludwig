//! The five tools as a model reads them: a name, a title, what the tool does, and JSON Schemas (2020-12) for its
//! arguments and its answer. Hosts frame these and never describe a tool again.

/// One tool of the table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// The arguments' JSON Schema, an object schema. `propose`'s `args` is the catalogue's: see `Table::input`.
    pub input: &'static str,
    /// The answer's JSON Schema, an object schema.
    pub output: &'static str,
    /// It leaves the document as it is.
    pub read_only: bool,
    /// Calling it again with the same arguments changes nothing more.
    pub idempotent: bool,
}

pub const ROWS: Tool = Tool {
    name: "rows",
    title: "Drawing rows",
    description: "The rows you can draw with. Without arguments: every row's id and what it does. With ids: those \
                  rows whole, each with the tool that runs it (measure or propose), the schema of its args and an \
                  example, and how to write a point reference. With find: the rows that everyday words mean, whole. \
                  Ask for a row before you first call it.",
    input: r#"{"type":"object","properties":{"ids":{"type":"array","items":{"type":"string"},"description":"Row ids."},"find":{"type":"string","description":"What you want to do, in everyday words."}},"additionalProperties":false}"#,
    output: r#"{"type":"object","properties":{"does":{"type":"object"},"rows":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"name":{"type":"string"},"tool":{"enum":["measure","propose"]},"example":{"type":"object"},"args":{"type":"object"}},"required":["id","name","tool","example","args"]}},"references":{"type":"string"},"$defs":{"type":"object"}}}"#,
    read_only: true,
    idempotent: true,
};

pub const INSPECT: Tool = Tool {
    name: "inspect",
    title: "Inspect the drawing",
    description: "Read the sheets, the active sheet's items in pages of 64, one item with its exact length and \
                  bounds, the parts, the solids made from figures, or those that `asks` finds, or the project's layers or levels. Name a sheet to work on it from then on. Every \
                  answer gives the revision and the active sheet to propose on, and the sheet's units; \
                  `since` in the record names what others drew, changed or removed since you last read.",
    input: r#"{"type":"object","properties":{"what":{"enum":["sheets","items","item","parts","layers","levels"],"description":"sheets: the sheet stack, each page with its paper's lower left and upper right corner, [x0, y0, x1, y1]; items: the active sheet's items, a view and a copy of a block with the sheet it shows; item: one item; parts: the book's solids, by the paths they are made from; layers: the project's layers, each with its kind and look; levels: its named heights, in mm"},"offset":{"type":"integer","minimum":0,"description":"The first row of the page (sheets, items, parts, layers, levels)."},"id":{"type":"string","minLength":1,"description":"The item's id (item)."},"sheet":{"type":"string","minLength":1,"description":"A sheet's id: it becomes the active sheet. Beside a person, only the sheet they have open."}},"required":["what"],"additionalProperties":false}"#,
    output: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["revision","sheet","record"]}"#,
    read_only: true,
    idempotent: true,
};

pub const MEASURE: Tool = Tool {
    name: "measure",
    title: "Measure the drawing",
    description: "Run a reading row, such as area, on the revision and sheet you inspected. The answer gives each \
                  exact value with its units; the drawing and your latest proposal stay as they are.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"The revision your inspection returned."},"sheet":{"type":"string","description":"The sheet your inspection returned."},"row":{"type":"string","description":"A row id from rows whose tool is measure."},"args":{"type":"object","description":"The row's arguments: what rows gives for it, and no other field."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"values":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"value":{"anyOf":[{"type":"number"},{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2}]},"units":{"type":"string"},"method":{"enum":["exact"]}},"required":["name","value","units","method"]}}},"required":["revision","sheet","values"]}"#,
    read_only: true,
    idempotent: true,
};

pub const PROPOSE: Tool = Tool {
    name: "propose",
    title: "Propose a drawing call",
    description: "Run a row dry on the revision and sheet you inspected; the drawing does not change. The answer \
                  lists what the call would make and change, exact lengths, and a verdict per check. Send a check \
                  for each length you intend: a proposal with a failed check cannot be committed. A newer proposal \
                  replaces this one.",
    input: r#"{"type":"object","properties":{"revision":{"type":"integer","minimum":0,"description":"The revision your inspection returned."},"sheet":{"type":"string","description":"The sheet your inspection returned."},"row":{"type":"string","description":"A row id from rows whose tool is propose."},"args":{"type":"object","description":"The row's arguments: what rows gives for it, and no other field."},"checks":{"type":"array","items":{"type":"object","properties":{"item":{"type":"integer","minimum":0,"description":"Which of the items this call makes, counted from 0 within this call, not the sheet. A rectangle or any polyline is one item, not one per side; its length is that of all its sides together."},"length":{"type":"number","description":"Its intended length in the sheet's units."}},"required":["item","length"],"additionalProperties":false}},"layer":{"type":"string","minLength":1,"description":"The layer the call's new marks go on, by name; the row layer makes one. Leave it out for the layer kept for what the row makes, or else the one the person has picked."}},"required":["revision","sheet","row","args"],"additionalProperties":false}"#,
    output: r#"{"type":"object","properties":{"proposal":{"type":"string"},"ok":{"type":"boolean"},"revision":{"type":"integer","minimum":0},"sheet":{"type":"string"},"record":{"type":"object"}},"required":["proposal","ok","revision","sheet","record"]}"#,
    read_only: true,
    idempotent: false,
};

pub const COMMIT: Tool = Tool {
    name: "commit",
    title: "Commit a proposal",
    description: "Apply your latest proposal, named by its id. It is refused if the drawing changed since you \
                  inspected (inspect and propose again), if a newer proposal replaced it, or if a check failed. \
                  The answer is the new revision.",
    input: r#"{"type":"object","properties":{"proposal":{"type":"string","minLength":1,"description":"The id propose returned."}},"required":["proposal"],"additionalProperties":false}"#,
    output: r#"{"type":"object","properties":{"proposal":{"type":"string"},"revision":{"type":"integer","minimum":0}},"required":["proposal","revision"]}"#,
    read_only: false,
    idempotent: true,
};
