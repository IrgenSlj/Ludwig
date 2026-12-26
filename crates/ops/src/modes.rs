//! Modes: which groups of commands a program shows (BACKLOG V11–V17, PLAN N6). A mode is a profile: named groups
//! of rows, in rail order. Each group is one key with its last used command on top and the rest beside it; a row
//! the program has not built holds its place and stays hidden, and a group with nothing built hides.
//!
//! A row in two modes is one command. Where both programs host it, the mode says whose gesture it takes, as a host
//! does (`table`): Sketch the pad's hand mark, Design and Art Ludwig's exact one. A row's modes are read from the profiles
//! ([`modes`]), so each fact is written once.
//!
//! A project stage, a studio role and a subscription are never drawing modes. Rank existing commands for
//! frequent workflows here. The host checks access separately. See docs/COMMANDS.md.

use crate::spec::CommandSpec as C;
use crate::table::{ludwig as l, pad as p, shared as s};

/// A mode a program offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The pad's hand: the media, the instruments, hatch and notes by hand.
    Sketch,
    /// Exact 2D: drawing, modifying and transforming lines, annotating, issuing sheets.
    Design,
    /// Pictures: the media, exact shapes and guides; what paints, cuts and glows joins as it is built (PLAN, group 8).
    Art,
    /// The parts as solids, with the whole window and no drawing in sight.
    Solid,
}

impl Mode {
    /// Every mode, in the order a program lists them.
    pub const ALL: [Mode; 4] = [Mode::Sketch, Mode::Design, Mode::Art, Mode::Solid];

    /// The id commands and settings use.
    pub const fn id(self) -> &'static str {
        match self {
            Mode::Sketch => "sketch",
            Mode::Design => "design",
            Mode::Art => "art",
            Mode::Solid => "3d",
        }
    }

    /// The word on its key.
    pub const fn name(self) -> &'static str {
        match self {
            Mode::Sketch => "Sketch",
            Mode::Design => "Design",
            Mode::Art => "Art",
            Mode::Solid => "3D",
        }
    }

    /// The mode with this id.
    pub fn of(id: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Its groups.
    pub const fn profile(self) -> &'static Profile {
        match self {
            Mode::Sketch => &SKETCH,
            Mode::Design => &DESIGN,
            Mode::Art => &ART,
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

/// A program: the modes it offers, the first opened on a first visit, the words its keys read where they differ from
/// the mode's name, and the row its launch key runs, bottom left: Ludwig's opens the pad, its sketch supermode, in
/// front of it (decision "Ludwig is one program"). The launch key is no mode.
#[derive(Debug)]
pub struct Program {
    pub id: &'static str,
    pub modes: &'static [Mode],
    pub words: &'static [(Mode, &'static str)],
    pub launches: Option<&'static C>,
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

pub static PAD: Program =
    Program { id: "pad", modes: &[Mode::Sketch, Mode::Design, Mode::Art], words: &[], launches: None };
/// Ludwig's Design reads 2D, beside its 3D.
pub static LUDWIG: Program = Program {
    id: "ludwig",
    modes: &[Mode::Design, Mode::Solid],
    words: &[(Mode::Design, "2D")],
    launches: Some(&l::PAD),
};
pub static PROGRAMS: [&Program; 2] = [&PAD, &LUDWIG];

/// First in every mode that shows a drawing: select, the hand, match properties, and the group of what is selected.
pub static SELECT: Group = Group {
    id: "select",
    name: "Select",
    rows: &[&s::SELECT, &l::CHOOSE, &s::PAN, &s::MATCH, &s::GROUP, &s::UNGROUP, &s::TO_FRONT, &s::TO_BACK],
};

/// The media, in the hand's modes.
static MEDIA: Group = Group {
    id: "draw",
    name: "Draw",
    rows: &[&p::FREE, &p::PENCIL, &p::PEN, &p::INK, &p::BRUSH, &p::MARKER, &p::WATERCOLOUR],
};

static ERASE: Group = Group { id: "erase", name: "Erase", rows: &[&p::ERASER] };

pub static SKETCH: Profile = Profile {
    mode: Mode::Sketch,
    groups: &[
        &SELECT,
        &MEDIA,
        &Group {
            id: "instruments",
            name: "Instruments",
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
        &ERASE,
        &Group { id: "hatch", name: "Hatch", rows: &[&s::HATCH] },
        &Group { id: "notes", name: "Notes", rows: &[&s::TEXT, &p::STICKY, &p::TAPE] },
        &Group { id: "dimension", name: "Dimension", rows: &[&s::DIMENSION] },
        &Group { id: "paper", name: "Paper", rows: &[&s::EDIT_PAPER] },
    ],
    awake: true,
    alone: None,
};

static SOLIDS: &[&C] = &[
    &l::EXTRUDE,
    &l::REVOLVE,
    &l::BAR,
    &l::STAIR,
    &l::LOFT,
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

/// Snap's toggles join as a group when they are rows; SVG and PDF join Issue at N9 and N10.
pub static DESIGN: Profile = Profile {
    mode: Mode::Design,
    groups: &[
        &SELECT,
        &Group {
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
        },
        &Group {
            id: "modify",
            name: "Modify",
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
        &Group {
            id: "transform",
            name: "Transform",
            rows: &[&l::MOVE, &l::COPY, &l::ROTATE, &l::MIRROR, &l::SCALE, &l::ALIGN, &l::ARRAY],
        },
        &Group {
            id: "blocks",
            name: "Blocks",
            rows: &[&l::PLACE_BLOCK, &l::MAKE_BLOCK, &l::NAMED_VALUE, &l::TAKE_APART, &l::RESTORE],
        },
        &Group {
            id: "annotate",
            name: "Annotate",
            rows: &[&s::DIMENSION, &l::LEVEL_MARK, &l::LEADER, &s::TEXT, &s::HATCH, &l::BOUNDARY],
        },
        &Group { id: "area", name: "Area", rows: &[&l::AREA] },
        // Made from an outline that is picked on the drawing; a program without 3D does not show it.
        &Group { id: "solids", name: "Solids", rows: SOLIDS },
        &Group {
            id: "issue",
            name: "Issue",
            rows: &[&s::EDIT_PAPER, &l::PLACE_VIEW, &l::PART_LIST, &l::FLOOR_PLAN, &l::SECTION, &l::ELEVATION],
        },
    ],
    awake: true,
    alone: None,
};

/// The media on one side, exact shapes on the other: a picture has both (V134). Its layers and prints are the drawing's.
pub static ART: Profile = Profile {
    mode: Mode::Art,
    groups: &[
        &SELECT,
        &MEDIA,
        &Group {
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
            ],
        },
        &Group {
            id: "collage",
            name: "Cut and print",
            rows: &[&l::CUT_PAPER, &l::SCISSORS, &l::LASER, &l::SCREEN_PRINT],
        },
        &Group { id: "light", name: "Light", rows: &[&l::NEON, &l::LEDS] },
        &Group { id: "type", name: "Type", rows: &[&l::TYPEWRITER] },
        &Group {
            id: "guides",
            name: "Guides",
            rows: &[&l::CONSTRUCTION_LINE, &p::RULE, &p::SQUARE45, &p::SQUARE60, &p::TEMPLATE, &p::COMPASS],
        },
        &ERASE,
    ],
    awake: true,
    alone: None,
};

/// The whole window is the solids' (decision "2D and 3D each have the whole window"), so its keys work without a drawing.
pub static SOLID: Profile = Profile {
    mode: Mode::Solid,
    groups: &[
        &Group { id: "view", name: "View", rows: &[&l::ORBIT, &l::WORK_PLANE] },
        // Their places are taken in the view itself.
        &Group { id: "stand", name: "Place", rows: &[&l::MOVE, &l::COPY, &l::ROTATE, &l::BAR] },
        &Group {
            id: "shape",
            name: "Shape",
            rows: &[&l::UNION, &l::SUBTRACT, &l::INTERSECT, &l::SHELL, &l::RIM, &l::DELETE_SOLID],
        },
    ],
    awake: true,
    alone: Some(&[
        &s::UNDO,
        &s::REDO,
        &s::SAVE,
        &s::OPEN,
        &s::FULL_SCREEN,
        &s::PRESENT,
        &s::ZOOM_IN,
        &s::ZOOM_OUT,
        &s::ZOOM_FIT,
        &s::ZOOM,
        &s::ZOOM_ALL,
        &s::ZOOM_SELECTION,
        &s::ZOOM_WINDOW,
        &s::ZOOM_HOME,
        &s::ZOOM_PREVIOUS,
        &l::PREVIOUS,
        &l::LOCK_AXIS,
        &l::HORIZONTAL,
        &l::VERTICAL,
        &l::REFERENCE,
        &l::LAYER_ALONE,
        &l::HIDE_LAYER,
        &l::LOCK_LAYER,
        &l::WORK_ON_LAYER,
        &l::PUT_ON_LAYER,
        &l::SHOW_LAYERS,
        &l::PROPERTIES,
        &l::CHOOSE,
    ]),
};

/// The commands offered on what is chosen (V246), in the order of their keys. The pad shows those that would change something.
pub struct Offers {
    /// What works on several things at once, or on one.
    pub works: &'static [&'static C],
    pub delete: &'static C,
}

pub static ON_DRAWN: Offers = Offers {
    works: &[&l::JOIN, &s::GROUP, &s::UNGROUP, &l::TAKE_APART, &l::RESTORE, &s::TO_FRONT, &s::TO_BACK],
    delete: &s::DELETE,
};
pub static ON_SOLIDS: Offers = Offers { works: &[&l::UNION], delete: &l::DELETE_SOLID };

/// The modes that show a row.
pub fn modes(row: &C) -> impl Iterator<Item = Mode> + '_ {
    Mode::ALL.into_iter().filter(move |m| m.profile().group_of(row).is_some())
}
