//! How a program writes each row's arguments, as JSON Schema for an agent's tools: what each command's own module says it
//! takes, in one list, and the parts the schemas share. Only native hosts name it.

use crate::{COMMANDS, fields};
use ludwig_sketchbook::tool::catalogue::{Arguments, Takes};

/// The drafting rows' arguments (docs/AGENT.md "The port").
pub const ARGUMENTS: Arguments = Arguments { references: crate::call::REFERENCES, parts: PARTS, rows: &ROWS };

// Rows of the session itself, which have no module here.
const EDIT_PAPER: Takes = Takes {
    id: "edit_paper",
    does: "Sets the paper's format, direction and scale.",
    reads: false,
    fields: &[fields::FORMAT, fields::LANDSCAPE, fields::SCALE],
};
const UNDO: Takes =
    Takes { id: "undo", does: "Takes back your last change, if nothing changed since.", reads: false, fields: &[] };
const DELETE: Takes = Takes {
    id: "delete",
    does: "Takes items off the sheet, on the person's yes.",
    reads: false,
    fields: &[fields::ITEMS],
};
const GROUP: Takes = Takes {
    id: "group",
    does: "Ties items, so that they are picked and moved as one.",
    reads: false,
    fields: &[fields::ITEMS],
};
const UNGROUP: Takes =
    Takes { id: "ungroup", does: "Takes a group apart into its items.", reads: false, fields: &[fields::ITEMS] };
const MATCH: Takes = Takes {
    id: "match",
    does: "Gives items or solids another's look and layer.",
    reads: false,
    fields: &[
        (
            "like",
            r#"{"type":"string","minLength":1,"description":"The id of the item or solid whose look they take."}"#,
        ),
        fields::ITEMS,
        fields::PARTS,
    ],
};
const TO_FRONT: Takes =
    Takes { id: "to_front", does: "Lays items above all others on the sheet.", reads: false, fields: &[fields::ITEMS] };

const TO_BACK: Takes =
    Takes { id: "to_back", does: "Lays items under all others on the sheet.", reads: false, fields: &[fields::ITEMS] };

/// In the order of the catalogue: the commands of this crate, then the session's own.
const ROWS: [Takes; COMMANDS.len() + 8] = {
    let mut rows = [EDIT_PAPER; COMMANDS.len() + 8];
    let mut i = 0;
    while i < COMMANDS.len() {
        rows[i] = Takes {
            id: COMMANDS[i].entry.id,
            does: COMMANDS[i].does,
            reads: COMMANDS[i].entry.reads(),
            fields: COMMANDS[i].fields,
        };
        i += 1;
    }
    // What fills the rest is the paper's row.
    rows[i] = MATCH;
    rows[i + 2] = UNDO;
    rows[i + 3] = DELETE;
    rows[i + 4] = GROUP;
    rows[i + 5] = UNGROUP;
    rows[i + 6] = TO_FRONT;
    rows[i + 7] = TO_BACK;
    rows
};

const PARTS: &str = r##"{
"point":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":2,"maxItems":2,"description":"[x, y] in the sheet's units."},
"curve":{"type":"object","properties":{"item":{"type":"string","minLength":1},"span":{"type":"integer","minimum":0,"description":"Its place in the path as first drawn, from 0; a cut keeps it."}},"required":["item"],"additionalProperties":false},
"guide":{"type":"object","properties":{"through":{"$ref":"#/$defs/point"},"deg":{"type":"number"}},"required":["through","deg"],"additionalProperties":false},
"curve_or_guide":{"anyOf":[{"$ref":"#/$defs/curve"},{"$ref":"#/$defs/guide"}]},
"construction":{"type":"object","properties":{"on":{"enum":["end","intersection","middle","centre","quadrant","perpendicular","tangent","nearest","guides","guide_curve","along"]},"curve":{"$ref":"#/$defs/curve"},"a":{"$ref":"#/$defs/curve_or_guide"},"b":{"$ref":"#/$defs/curve_or_guide"},"guide":{"$ref":"#/$defs/guide"},"t":{"type":"number"},"t1":{"type":"number"},"t2":{"type":"number"},"quarter":{"enum":[0,1,2,3]},"from":{"$ref":"#/$defs/point"},"d":{"type":"number"}},"required":["on"],"additionalProperties":false},
"ref":{"anyOf":[{"$ref":"#/$defs/point"},{"$ref":"#/$defs/construction"}]},
"pick":{"type":"object","description":"Without a span, the side of the path that is nearest to near.","properties":{"curve":{"$ref":"#/$defs/curve"},"near":{"$ref":"#/$defs/point"}},"required":["curve","near"],"additionalProperties":false}
}"##;
