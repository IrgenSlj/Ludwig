//! The settings: one row for each value a person keeps (V259). A row has the words, the kind of value, where it stands in the
//! record of what is kept, and who may change it. The window, the search, the command line and the agents read these rows, so
//! nothing can be set in one place and be unknown in another. What is kept and is no setting is in [`KEPT`] with its reason.

/// What a setting can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Switch,
    /// One of these: as it is kept, and as it reads.
    Choice(&'static [(&'static str, &'static str)]),
    /// One of these numbers.
    Step(&'static [u32], &'static str),
    /// A number from the first to the second with its unit. `apart` is what no number, or 0 below the first, reads as.
    Number {
        low: f64,
        high: f64,
        unit: &'static str,
        apart: Option<Apart>,
    },
}

/// A value beside the range of a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Apart {
    /// 0, by this word: a time of 0 is never.
    Zero(&'static str),
    /// Nothing kept, by this word.
    None(&'static str),
}

/// Who may change a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Anyone,
    /// The person alone: what an agent may do, and which model answers.
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// What is typed, and what an agent names.
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    /// Other words it is looked for by.
    pub words: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub kind: Kind,
    pub who: Who,
    /// Where it stands in the record, names with dots between.
    pub at: &'static str,
}

const fn row(
    (id, name, group): (&'static str, &'static str, &'static str),
    words: &'static str,
    about: &'static str,
    kind: Kind,
    at: &'static str,
) -> Setting {
    Setting { id, name, group, words, about, kind, who: Who::Anyone, at }
}

const DRAWING: &str = "Drawing";
const LOOK: &str = "Look and keys";
const PEN: &str = "Pen and touch";
const LINE: &str = "Commands";
const AI: &str = "AI and agents";

const fn seconds(low: f64, high: f64) -> Kind {
    Kind::Number { low, high, unit: "s", apart: Some(Apart::Zero("never")) }
}

use crate::display::{GROUP_S, IDLE_S, NEAR, TURN};
use Kind::{Choice, Number, Step, Switch};

pub static SETTINGS: &[Setting] = &[
    row(("ortho", "Ortho", DRAWING), "square level upright", "Lines run level or upright", Switch, "assist.ortho"),
    row(
        ("polar", "Angle steps", DRAWING),
        "polar tracking",
        "Lines catch at steps of an angle",
        Switch,
        "assist.polar",
    ),
    row(
        ("polar_step", "Size of a step", DRAWING),
        "polar angle",
        "How far the steps are apart",
        Step(&[5, 10, 15, 30, 45, 90], "°"),
        "assist.step",
    ),
    row(("polar_lines", "Steps for lines", DRAWING), "polar", "A line is drawn to the steps", Switch, "assist.lines"),
    row(
        ("polar_instruments", "Steps for instruments", DRAWING),
        "polar ruler",
        "A ruler turns by the steps",
        Switch,
        "assist.instruments",
    ),
    row(
        ("osnap", "Snap", DRAWING),
        "object snap catch",
        "The pointer catches ends, middles and the like",
        Switch,
        "assist.osnap",
    ),
    row(
        ("line_weights", "Line weights", DRAWING),
        "thickness lwt",
        "A drawing shows how thick its lines print",
        Switch,
        "assist.weights",
    ),
    row(
        ("at_pointer", "Values at pointer", DRAWING),
        "dynamic input length angle",
        "Length and angle stand beside the pointer",
        Switch,
        "assist.values",
    ),
    row(
        ("points", "Points", DRAWING),
        "grips handles corners ends",
        "Where the one thing that is picked shows its points",
        Choice(&[("flat", "drawings"), ("all", "every view"), ("off", "nowhere")]),
        "assist.points",
    ),
    row(
        ("keys_rest", "Keys rest", LOOK),
        "hide fade",
        "How long after the last input all keys go",
        seconds(IDLE_S.0, IDLE_S.1),
        "display.rest.idle_s",
    ),
    row(
        ("tool_keys_rest", "Tool keys rest", LOOK),
        "hide fade",
        "How long after the pointer left them",
        seconds(GROUP_S.0, GROUP_S.1),
        "display.rest.group_s",
    ),
    row(
        ("plain_keys_rest", "Plain keys rest", LOOK),
        "hide fade",
        "How long after the pointer left them",
        seconds(GROUP_S.0, GROUP_S.1),
        "display.rest.plain_s",
    ),
    row(
        ("keys_wake", "Keys wake", LOOK),
        "near distance",
        "How near the pointer brings them back",
        Number { low: NEAR.0, high: NEAR.1, unit: "keys", apart: None },
        "display.rest.near",
    ),
    row(
        ("screen_scale", "Screen size", LOOK),
        "calibrate dpi",
        "How many dots of this screen make a millimetre",
        Number { low: 1.0, high: 40.0, unit: "dots", apart: None },
        "px_per_mm",
    ),
    row(
        ("letters", "Letters beside keys", LOOK),
        "shortcuts",
        "Each key shows the letter that presses it",
        Switch,
        "display.shown.letters",
    ),
    row(
        ("scale_bar", "Scale bar", LOOK),
        "ruler",
        "How the bar at the foot looks",
        Choice(&[("blocks", "blocks"), ("line", "line"), ("none", "none")]),
        "display.shown.bar",
    ),
    row(
        ("scale_bar_length", "Scale bar length", LOOK),
        "ruler",
        "How long that bar is",
        Choice(&[("short", "short"), ("medium", "medium"), ("long", "long")]),
        "display.shown.bar_length",
    ),
    row(
        ("plot_instruments", "Plot instruments", LOOK),
        "print ruler",
        "What lies on a sketch is plotted with it",
        Switch,
        "display.shown.plotted",
    ),
    row(
        ("speed_readings", "Speed readings", LOOK),
        "numbers fps frames quick",
        "How quick this device opens and moves a view",
        Switch,
        "display.shown.speed",
    ),
    row(
        ("turning", "Turning in 3D", PEN),
        "orbit rotate speed sensitivity mouse trackpad stiff slow fast",
        "How far a drag or a slide turns the view, 1 is the usual",
        Number { low: TURN.0, high: TURN.1, unit: "times", apart: None },
        "display.hand.turn",
    ),
    row(("command_line", "Command line", LINE), "type cli", "It is open in 2D and 3D", Switch, "line.open"),
    row(
        ("command_line_sketch", "Command line in Sketch", LINE),
        "type cli",
        "It is open in Sketch",
        Switch,
        "line.sketch",
    ),
    row(
        ("latch_lift", "A latched pen lifts with", PEN),
        "double tap",
        "What ends a line begun by a double tap",
        Choice(&[("press", "one tap"), ("double_tap", "double tap")]),
        "lift",
    ),
    row(
        ("double_tap", "Double tap", PEN),
        "speed slow quick",
        "The longest pause between its two taps",
        Number { low: 250.0, high: 1200.0, unit: "ms", apart: None },
        "tap_gap_ms",
    ),
    row(
        ("ink_at_edge", "Ink at an edge", PEN),
        "ruler instrument",
        "Which side of the ink touches a ruler",
        Choice(&[("outer", "outer"), ("centerline", "centerline"), ("inner", "inner")]),
        "instrument_edge",
    ),
    row(
        ("steady", "Steady strokes", PEN),
        "stabilization smooth",
        "How much a stroke is calmed",
        Number { low: 0.0, high: 100.0, unit: "%", apart: Some(Apart::None("by medium")) },
        "stabilization",
    ),
    row(
        ("painters_keys", "Painter's keys", PEN),
        "shortcuts brush paint",
        "Shift and a click draw straight from the last end, Alt and a click take a colour, two digits are one percent",
        Switch,
        "painter",
    ),
    Setting {
        who: Who::Person,
        ..row(
            ("ask", "Agents ask", AI),
            "allow permission yes",
            "When an agent asks before it changes the project",
            Choice(&[("each", "each time"), ("matters", "what matters"), ("never", "never")]),
            "ai.ask",
        )
    },
];

/// What is kept and is no setting, each with its reason: whoever adds a value to the record puts it here or makes a row.
pub static KEPT: &[(&str, &str)] = &[
    ("tool", "where one was"),
    ("last", "where one was"),
    ("mode", "where one was"),
    ("sheet", "where one was"),
    ("layer", "where one was"),
    ("scale", "where one was"),
    ("desk", "the instruments that lie out, and their sizes"),
    ("style", "what the tool in hand draws with, set beside it"),
    ("settings", "what each command was last set to, beside it"),
    ("paper", "how the last page was cut, set in the window of a sheet"),
    ("trace", "how the last sketch was cut, set in the window of a sheet"),
    ("own_modes", "made in a window of their own"),
    ("own_keys", "kept from the window at the pointer"),
    ("line.used", "what was typed last"),
    ("assist.off", "the kinds of snap, each with its sign in the Assist window"),
    ("ai.open", "where one was"),
    ("ai.tab", "where one was"),
    ("ai.model", "the model talked to last, picked in the AI window"),
    ("display.look", "kept and not drawn yet"),
    ("display.scale", "kept and not drawn yet"),
    ("display.motion", "stops the keys from resting, which their own rows do"),
    ("display.contrast", "kept and not drawn yet"),
];

/// The setting of that id or name, whatever the capitals.
pub fn find(id: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.id == id || s.name.eq_ignore_ascii_case(id))
}
