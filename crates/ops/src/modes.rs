//! Modes: which groups of commands a program shows (V11–V17, N6). A mode is a profile: named groups
//! of rows, in rail order. Each group is one key with its last used command on top and the rest beside it; a row
//! the program has not built holds its place and stays hidden, and a group with nothing built hides.
//!
//! A row in two modes is one command. Where both programs host it, the mode says whose gesture it takes, as a host
//! does (`table`): Sketch the pad's hand mark, Design Ludwig's exact one. A row's modes are read from the profiles
//! ([`modes`]), so each fact is written once.
//!
//! Select, Draw (with Shapes beside it in Sketch), Transform, Edit, Tools, Annotate, More.
//! Omit groups with nothing to show (V320, V347).
//!
//! A mode is keys and nothing else: which view is in hand, 3D or a drawing, the session knows apart from it (V411).
//!
//! A project stage, a studio role and a subscription are never drawing modes. Rank existing commands for
//! frequent workflows here. The host checks access separately. See docs/COMMANDS.md.

use crate::spec::CommandSpec as C;
use crate::table::{ludwig as l, pad as p, shared as s};

/// A mode a program offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The hand: the media, exact shapes, the instruments, notes, and what paints, cuts and glows (V272).
    Sketch,
    /// Exact 2D: drawing, modifying and transforming lines, annotating, issuing sheets.
    Design,
    /// The parts as solids.
    Solid,
}

impl Mode {
    /// Every mode, in the order a program lists them.
    pub const ALL: [Mode; 3] = [Mode::Sketch, Mode::Design, Mode::Solid];

    /// The id commands and settings use.
    pub const fn id(self) -> &'static str {
        match self {
            Mode::Sketch => "sketch",
            Mode::Design => "design",
            Mode::Solid => "3d",
        }
    }

    /// The word on its key.
    pub const fn name(self) -> &'static str {
        match self {
            Mode::Sketch => "Sketch",
            Mode::Design => "Design",
            Mode::Solid => "3D",
        }
    }

    /// The mode with this id. Art was a mode until Sketch took its tools: what was kept in it opens in Sketch.
    pub fn of(id: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.id() == id || (id == "art" && *m == Mode::Sketch))
    }

    /// Its groups.
    pub const fn profile(self) -> &'static Profile {
        match self {
            Mode::Sketch => &SKETCH,
            Mode::Design => &DESIGN,
            Mode::Solid => &SOLID,
        }
    }
}

/// One key on the rail: a named group of rows, in the order its column lists them.
#[derive(Debug)]
pub struct Group {
    /// Unique across every profile, so a program keeps one last used command for each; modes may share a group.
    pub id: &'static str,
    pub name: &'static str,
    pub rows: &'static [&'static C],
}

/// A mode's groups, in rail order.
#[derive(Debug)]
pub struct Profile {
    pub mode: Mode,
    pub groups: &'static [&'static Group],
    /// The group that makes what the mode is for: the mode opens with its last used tool in hand, where it has one.
    pub draws: Option<&'static Group>,
    /// False while a mode waits for its work: its key does not show.
    pub awake: bool,
    /// The rows of no group that run here, for a mode that shows no drawing: the others act on a drawing, or on the
    /// tool in hand there, and nobody would see what they did. `None` where the drawing is in sight: every one runs.
    pub alone: Option<&'static [&'static C]>,
}

impl Profile {
    /// The group holding this row, if the mode shows it.
    pub fn group_of(&self, row: &C) -> Option<&'static Group> {
        self.groups.iter().copied().find(|g| g.rows.iter().any(|r| r.id == row.id))
    }

    /// Whether the mode shows a drawing for a tool to work on.
    pub const fn on_drawing(&self) -> bool {
        self.alone.is_none()
    }

    /// Whether a row runs in the mode by its key: one of its groups', or one of no mode's that works here.
    pub fn runs(&self, row: &C) -> bool {
        let free = || match self.alone {
            Some(rows) => rows.iter().any(|r| r.id == row.id),
            None => modes(row).next().is_none(),
        };
        self.group_of(row).is_some() || free()
    }
}

/// A program: the modes it offers, and the words its keys read where they differ from the mode's name.
#[derive(Debug)]
pub struct Program {
    pub id: &'static str,
    pub modes: &'static [Mode],
    pub words: &'static [(Mode, &'static str)],
}

impl Program {
    /// The program with this id.
    pub fn of(id: &str) -> Option<&'static Program> {
        PROGRAMS.into_iter().find(|p| p.id == id)
    }

    /// The word a mode's key reads in this program.
    pub fn word(&self, mode: Mode) -> &'static str {
        self.words.iter().find(|(m, _)| *m == mode).map_or(mode.name(), |(_, w)| w)
    }
}

pub static PAD: Program = Program { id: "pad", modes: &[Mode::Sketch, Mode::Design], words: &[] };
/// Ludwig's Design reads 2D, beside its 3D.
pub static LUDWIG: Program =
    Program { id: "ludwig", modes: &[Mode::Sketch, Mode::Design, Mode::Solid], words: &[(Mode::Design, "2D")] };
pub static PROGRAMS: [&Program; 2] = [&PAD, &LUDWIG];

/// First in every mode that shows a drawing: select, the hand, match properties, and the group of what is selected.
pub static SELECT: Group = Group {
    id: "select",
    name: "Select",
    rows: &[&s::SELECT, &l::CHOOSE, &s::PAN, &s::MATCH, &s::GROUP, &s::UNGROUP, &s::TO_FRONT, &s::TO_BACK],
};

/// In each drawing mode: what is chosen stands elsewhere, or once more.
static TRANSFORM: Group = Group {
    id: "transform",
    name: "Transform",
    rows: &[&l::MOVE, &l::COPY, &l::ROTATE, &l::MIRROR, &l::SCALE, &l::ALIGN, &l::ARRAY],
};

static MEDIA: Group = Group {
    id: "draw",
    name: "Draw",
    rows: &[
        &p::PENCIL,
        &p::FREE,
        &p::PEN,
        &p::INK,
        &p::BRUSH,
        &p::MARKER,
        &p::CHALK,
        &p::PASTEL,
        &p::CHARCOAL,
        &p::INK_WASH,
        &p::COFFEE,
        &p::WATERCOLOUR,
        &p::SPRAY,
        &p::OIL,
        &p::ACRYLIC,
        &p::KNIFE,
        &p::HAIR,
        &p::BRISTLE,
    ],
};

/// Exact on a sketch too: a host that draws exactly brings them, also the ones the hand has a way of its own for.
pub static SHAPES: Group = Group {
    id: "shapes",
    name: "Shapes",
    rows: &[
        &s::LINE,
        &l::POLYLINE,
        &l::RECTANGLE,
        &l::POLYGON,
        &l::CIRCLE,
        &l::ARC,
        &l::ELLIPSE,
        &l::SMOOTH_CURVE,
        &l::CONSTRUCTION_LINE,
    ],
};

/// Whether what this row draws in Sketch lies on a sketch, never on the drawing under it: all that makes a mark, and not what
/// changes one that is there.
pub fn on_a_sketch(row: &C) -> bool {
    let makes = |g: &&Group| matches!(g.id, "draw" | "shapes" | "notes" | "craft");
    let changes = [s::EDIT_PAPER.id, l::SCISSORS.id].contains(&row.id);
    !changes && SKETCH.groups.iter().filter(|g| makes(g)).any(|g| g.rows.iter().any(|r| r.id == row.id))
}

/// Pencils and exact shapes on one sheet: a picture has both (V134, V272).
pub static SKETCH: Profile = Profile {
    mode: Mode::Sketch,
    groups: &[
        &SELECT,
        &MEDIA,
        &SHAPES,
        &TRANSFORM,
        &Group { id: "rub", name: "Edit", rows: &[&p::ERASER, &l::TRIM, &l::EXTEND, &l::OFFSET, &l::JOIN] },
        &Group {
            id: "instruments",
            name: "Tools",
            rows: &[
                &p::RULE,
                &p::SQUARE45,
                &p::SQUARE60,
                &p::HEAD,
                &p::PROTRACTOR,
                &p::TEMPLATE,
                &p::COMPASS,
                &p::GLASSES,
                &p::COCKTAIL,
            ],
        },
        &Group {
            id: "notes",
            name: "Annotate",
            rows: &[&s::TEXT, &p::STICKY, &l::TYPEWRITER, &s::DIMENSION, &s::HATCH, &p::TAPE, &p::STENCIL],
        },
        &Group {
            id: "craft",
            name: "More",
            rows: &[&l::CUT_PAPER, &l::SCISSORS, &l::SCREEN_PRINT, &l::LASER, &l::NEON, &l::LEDS, &s::EDIT_PAPER],
        },
    ],
    draws: Some(&MEDIA),
    awake: true,
    alone: None,
};

static SOLIDS: &[&C] = &[
    &l::EXTRUDE,
    &l::REVOLVE,
    &l::BAR,
    &l::BOX,
    &l::CYLINDER,
    &l::CONE,
    &l::SPHERE,
    &l::RING,
    &l::HELIX,
    &l::TYPES,
    &l::STAIR,
    &l::LOFT,
    &l::ROOF,
    &l::SITE,
    &l::PANEL,
    &l::SWEEP,
    &l::UNION,
    &l::SUBTRACT,
    &l::INTERSECT,
    &l::SPLIT,
    &l::SHELL,
    &l::RIM,
    &l::DELETE_SOLID,
    &l::GRID,
];

static LINES: Group = Group {
    id: "lines",
    name: "Draw",
    rows: &[
        &s::LINE,
        &l::POLYLINE,
        &l::RECTANGLE,
        &l::POLYGON,
        &l::CIRCLE,
        &l::ARC,
        &l::ELLIPSE,
        &l::SPIRAL,
        &l::SMOOTH_CURVE,
        &l::CONSTRUCTION_LINE,
    ],
};

pub static DESIGN: Profile = Profile {
    mode: Mode::Design,
    groups: &[
        &SELECT,
        &LINES,
        &TRANSFORM,
        &Group {
            id: "modify",
            name: "Edit",
            rows: &[
                &l::TRIM,
                &l::EXTEND,
                &l::BREAK,
                &l::JOIN,
                &l::EQUAL_PARTS,
                &l::COMBINE,
                &l::FILLET,
                &l::CHAMFER,
                &l::OFFSET,
                &l::MOVE_EDGE,
                &l::STRETCH,
            ],
        },
        // Made from an outline that is picked on the drawing; a program without 3D does not show it.
        &Group { id: "solids", name: "Tools", rows: SOLIDS },
        &Group {
            id: "annotate",
            name: "Annotate",
            rows: &[
                &s::DIMENSION,
                &l::LEVEL_MARK,
                &l::LEADER,
                &s::TEXT,
                &s::HATCH,
                &l::BOUNDARY,
                &l::AREA,
                &l::MEASURE,
            ],
        },
        &Group {
            id: "more",
            name: "More",
            rows: &[
                &l::PLACE_BLOCK,
                &l::MAKE_BLOCK,
                &l::NAMED_VALUE,
                &l::TAKE_APART,
                &l::RESTORE,
                &l::RECIPE,
                &l::KEEP_RECIPE,
                &s::EDIT_PAPER,
                &l::PLACE_VIEW,
                &l::PART_LIST,
                &l::FLOOR_PLAN,
                &l::SECTION,
                &l::ELEVATION,
            ],
        },
    ],
    draws: Some(&LINES),
    awake: true,
    alone: None,
};

/// First in a mode without a drawing. A press picks a part there with any tool; the key puts down what runs, so that one does.
/// What is selected on the drawing waits behind it.
pub static PICK: Group = Group { id: "pick", name: "Select", rows: &[&s::SELECT, &l::CHOOSE, &s::GROUP, &s::UNGROUP] };

/// The whole window is the solids' (decision "2D and 3D each have the whole window"), so its keys work without a drawing.
pub static SOLID: Profile = Profile {
    mode: Mode::Solid,
    groups: &[
        &PICK,
        &Group {
            id: "make",
            name: "Draw",
            rows: &[
                &l::BAR,
                &l::TYPES,
                &l::EXTRUDE,
                &l::REVOLVE,
                &l::SWEEP,
                &l::LOFT,
                &l::ROOF,
                &l::SITE,
                &l::STAIR,
                &l::PANEL,
                &l::BOX,
                &l::CYLINDER,
                &l::CONE,
                &l::SPHERE,
                &l::RING,
                &l::HELIX,
            ],
        },
        // Their places are taken in the view itself.
        &Group {
            id: "stand",
            name: "Transform",
            rows: &[&l::MOVE, &l::COPY, &l::ROTATE, &l::MIRROR, &l::SCALE, &l::STRETCH, &l::ALIGN, &l::ARRAY],
        },
        &Group {
            id: "shape",
            name: "Edit",
            rows: &[&l::UNION, &l::SUBTRACT, &l::INTERSECT, &l::SPLIT, &l::SHELL, &l::RIM, &s::MATCH, &l::DELETE_SOLID],
        },
        &Group { id: "view", name: "Tools", rows: &[&l::ORBIT, &l::WORK_PLANE, &l::MOVE_DRAWING, &l::MEASURE] },
        &Group {
            id: "blocks",
            name: "More",
            rows: &[
                &l::PLACE_BLOCK,
                &l::MAKE_BLOCK,
                &l::NAMED_VALUE,
                &l::TAKE_APART,
                &l::RESTORE,
                &l::RECIPE,
                &l::KEEP_RECIPE,
            ],
        },
    ],
    draws: None,
    awake: true,
    alone: Some(&[
        &s::UNDO,
        &s::REDO,
        &s::SAVE,
        &s::OPEN,
        &s::EXPORT,
        &l::LAYERS,
        &l::LOOK_DRAWING,
        &l::LOOK_PAPER,
        &l::LOOK_WHITE,
        &l::LOOK_SEE_THROUGH,
        &l::LOOK_LINES,
        &l::LOOK_ELEMENT,
        &s::FULL_SCREEN,
        &s::PRESENT,
        &s::ZOOM_IN,
        &s::ZOOM_OUT,
        &s::ZOOM_FIT,
        &s::ZOOM,
        &s::ZOOM_ALL,
        &s::ZOOM_EXTENTS,
        &s::ZOOM_SELECTION,
        &s::ZOOM_WINDOW,
        &s::ZOOM_HOME,
        &s::ZOOM_PREVIOUS,
        &s::ZOOM_NEXT,
        &l::PREVIOUS,
        &l::SELECT_ALL,
        &l::SAME_LAYER,
        &l::SAME_TYPE,
        &l::SAME_MATERIAL,
        &s::DELETE,
        &l::LOCK_AXIS,
        &l::HORIZONTAL,
        &l::VERTICAL,
        &l::REFERENCE,
        &p::CLOSE,
        &l::LAYER_ALONE,
        &l::HIDE_LAYER,
        &l::LOCK_LAYER,
        &l::WORK_ON_LAYER,
        &l::PUT_ON_LAYER,
        &l::SHOW_LAYERS,
        &l::HIDE,
        &l::LOCK,
        &l::HIDE_OTHERS,
        &l::LOCK_OTHERS,
        &l::SWAP_HIDDEN,
        &l::SWAP_LOCKED,
        &l::SHOW_SOME,
        &l::UNLOCK_SOME,
        &l::SHOW_ALL,
        &l::UNLOCK_ALL,
        &l::PROPERTIES,
        &l::VIEW,
        &l::MATERIAL,
        &l::ORTHO,
        &l::POLAR,
        &l::OSNAP,
        &l::LINE_WEIGHTS,
        &l::AT_POINTER,
        &l::POINTS,
        &l::ASSIST,
    ]),
};

/// Hide and lock on top of the window at the pointer: what is chosen and turned about, and under those the rest (V621).
pub static SHOWS: Group = Group {
    id: "shows",
    name: "Show",
    rows: &[
        &l::HIDE,
        &l::SWAP_HIDDEN,
        &l::LOCK,
        &l::SWAP_LOCKED,
        &l::HIDE_OTHERS,
        &l::SHOW_ALL,
        &l::LOCK_OTHERS,
        &l::UNLOCK_ALL,
    ],
};
/// What chooses all that is as what is chosen, at its foot.
pub static SAMES: Group =
    Group { id: "sames", name: "Same", rows: &[&l::SAME_LAYER, &l::SAME_TYPE, &l::SAME_MATERIAL] };
/// The layers there.
pub static LAYS: Group = Group {
    id: "lays",
    name: "Layer",
    rows: &[&l::PUT_ON_LAYER, &l::WORK_ON_LAYER, &l::LAYER_ALONE, &l::HIDE_LAYER, &l::LOCK_LAYER, &l::SHOW_LAYERS],
};
/// What makes one of several there, or several of one, and what lies over what.
pub static TIES: Group = Group {
    id: "ties",
    name: "Together",
    rows: &[
        &s::GROUP,
        &l::MAKE_BLOCK,
        &l::JOIN,
        &s::UNGROUP,
        &l::TAKE_APART,
        &l::UNION,
        &s::TO_FRONT,
        &s::TO_BACK,
        &l::RESTORE,
    ],
};
/// Those of them that are for several solids.
pub static OF_SOLIDS: [&C; 1] = [&l::UNION];
/// The window at the pointer over what is chosen (V246, V557): these groups, always in this order, then Choose by, Delete and Properties.
/// A group with nothing for what is chosen is left out. In one that stands, a key that would change nothing is grey, so none moves.
pub static AT_CHOSEN: [&Group; 3] = [&SHOWS, &LAYS, &TIES];
/// What deletes: whatever is picked, and solids alone.
pub static DELETES: [&C; 2] = [&s::DELETE, &l::DELETE_SOLID];
/// What a drag of a solid on a drawing begins, and what with Alt held.
pub static DRAGS_SOLIDS: [&C; 2] = [&l::MOVE, &l::COPY];
/// What a drag of a point of a line begins, and what where the whole line goes with the point.
pub static DRAGS_POINT: [&C; 2] = [&l::STRETCH, &l::MOVE];

static USUAL_DRAWN: [&C; 24] = [
    &s::LINE,
    &l::RECTANGLE,
    &l::CIRCLE,
    &l::ARC,
    &l::MOVE,
    &l::COPY,
    &l::ROTATE,
    &l::MIRROR,
    &l::OFFSET,
    &l::TRIM,
    &s::DIMENSION,
    &l::EXTRUDE,
    &s::GROUP,
    &s::UNGROUP,
    &l::MAKE_BLOCK,
    &l::PLACE_BLOCK,
    &l::TAKE_APART,
    &l::CHOOSE,
    &l::PUT_ON_LAYER,
    &l::WORK_ON_LAYER,
    &l::HIDE_LAYER,
    &l::LOCK_LAYER,
    &l::LAYER_ALONE,
    &l::SHOW_LAYERS,
];
static USUAL_SOLIDS: [&C; 24] = [
    &l::BOX,
    &l::CYLINDER,
    &l::BAR,
    &l::PANEL,
    &l::MOVE,
    &l::COPY,
    &l::ROTATE,
    &l::MIRROR,
    &l::UNION,
    &l::SUBTRACT,
    &l::SHELL,
    &l::MEASURE,
    &s::GROUP,
    &s::UNGROUP,
    &l::MAKE_BLOCK,
    &l::PLACE_BLOCK,
    &l::TAKE_APART,
    &l::CHOOSE,
    &l::PUT_ON_LAYER,
    &l::WORK_ON_LAYER,
    &l::HIDE_LAYER,
    &l::LOCK_LAYER,
    &l::LAYER_ALONE,
    &l::SHOW_LAYERS,
];

/// What a click of the wheel brings to the pointer in a mode, whatever is chosen (V393): what one takes most, then groups, blocks and layers (V396). Sketch has its latest
/// alone.
pub fn usual(mode: Mode) -> &'static [&'static C] {
    match mode {
        Mode::Sketch => &[],
        Mode::Design => &USUAL_DRAWN,
        Mode::Solid => &USUAL_SOLIDS,
    }
}

/// The modes that show a row.
pub fn modes(row: &C) -> impl Iterator<Item = Mode> + '_ {
    Mode::ALL.into_iter().filter(move |m| m.profile().group_of(row).is_some())
}
