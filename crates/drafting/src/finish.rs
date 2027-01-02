//! Shell and Rim, by one pick and by call: a part is hollowed out to a wall, and the edges round either of its ends are rounded
//! or cut off (K5a, K5b). Both stay values of the part, so a later call changes them and zero takes them away.

use crate::Command;
use crate::combine::{NO_PART, live, of_outlines, outline, part, under, whole};
use crate::fields;
use crate::length::Length;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::family::mm;
use ludwig_book::json::{self, Error, Fields, Value};
use ludwig_book::loft::Top;
use ludwig_book::model::{Anchor, End, How, ItemId, Part, PartId, Rim, Shell};
use ludwig_ops::table::ludwig;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const SHELL_COMMAND: Command = Command::new(
    "Hollows a solid out to a wall.",
    Entry::tool(&ludwig::SHELL, shell_tool, Call::new(shell_call, r#"{"part":"part","thick":20,"open":["front"]}"#)),
    &[
        fields::PART,
        fields::THICK,
        (
            "open",
            r#"{"type":"array","items":{"enum":["front","back"]},"description":"The ends with no wall. The back lies on the figure's plane, the front is towards the viewer: the top of what a plan draws. Closed all round when left out."}"#,
        ),
    ],
);

pub(crate) const RIM_COMMAND: Command = Command::new(
    "Rounds or cuts off the edges at one end of a solid.",
    Entry::tool(&ludwig::RIM, rim_tool, Call::new(rim_call, r#"{"part":"part","face":"front","cut":5}"#)),
    &[
        fields::PART,
        (
            "face",
            r#"{"enum":["front","back"],"description":"The end whose edges all change, round its holes too. The back lies on the figure's plane, the front is towards the viewer: the top of what a plan draws."}"#,
        ),
        (
            "round",
            r#"{"type":"number","minimum":0,"description":"The radius in mm; zero leaves the edges as drawn. Sharp corners between straight sides are fine; fillet one beside an arc first."}"#,
        ),
        (
            "cut",
            r#"{"type":"number","minimum":0,"description":"How far from the edge the slope begins on both sides, in mm; zero leaves the edges as drawn. Sharp corners are fine."}"#,
        ),
    ],
);

const SIZE: &str = "type a size first; zero takes it away";
const TURNED: &str = "a turned part has no rim to ease, nor one carried along a path: round the corner of its outline";
const NO_END: &str = "a part turned all the way round has no end to open";
const SHARP: &str = "a round cannot turn a sharp corner beside an arc: fillet the outline there first";
const SAME: &str = "it is so already: it shows in 3D";

/// How far two directions may be apart for one side to go on smoothly into the next, as the sine of the angle.
const SMOOTH: f64 = 1e-6;

/// Whether any corner of the path beside an arc is sharp. Between two straight sides a round turns it.
fn sharp(path: &Laid) -> bool {
    let curves = path.curves();
    let ends = curves.iter().zip(curves.iter().cycle().skip(1));
    let straight = |c: &Curve| matches!(c, Curve::Seg(_));
    ends.filter(|(a, b)| !(straight(a) && straight(b)))
        .map(|(a, b)| (a.tangent(1.0).vec(), b.tangent(0.0).vec()))
        .any(|(a, b)| a.dot(b) < 0.0 || a.cross(b).abs() > SMOOTH)
}

/// `of` with a wall `thick` mm wide, open at those ends; solid again at zero.
fn shell(cx: &mut Cx, of: &Part, thick: f64, open: Vec<End>) -> Result<Vec<Edit>, &'static str> {
    let path = |id| cx.book.sheet(&of.def.of).and_then(|s| s.item(id)).and_then(crate::extrude::closed);
    match &of.def.how {
        _ if open.is_empty() => {}
        How::Turn(t) if t.closes() => return Err(NO_END),
        How::Along(a) if path(&a.path).is_some() => return Err("a part on a closed path has no end to open"),
        How::Loft(l) if matches!(l.top, Top::Point(_)) && open.contains(&End::Front) => {
            return Err("a solid that ends in a point has no end there to open");
        }
        How::Roof(_) if open.contains(&End::Front) => return Err("a roof has no flat end over it to open"),
        How::Ground(_) => return Err("ground is not hollowed out: subtract what stands in it"),
        _ => {}
    }
    let mut def = of.def.clone();
    let words: Vec<&str> = open.iter().map(|e| e.word()).collect();
    def.finish.shell = (thick != 0.0).then_some(Shell { thick, open });
    if def == of.def {
        return Err(SAME);
    }
    cx.notes.push(match words[..] {
        _ if thick == 0.0 => format!("makes {} solid again", def.name),
        [] => format!("hollows {} out to a wall of {} mm, closed all round", def.name, mm(thick)),
        _ => format!("hollows {} out to a wall of {} mm, open at the {}", def.name, mm(thick), words.join(" and ")),
    });
    Ok(vec![Edit::SetPart { id: of.id(), def }])
}

/// `of` with all edges round one end eased; as drawn again at zero.
fn rim(cx: &mut Cx, of: &Part, end: End, how: Rim) -> Result<Vec<Edit>, &'static str> {
    if !matches!(of.def.how, How::Depth(_)) {
        return Err(TURNED);
    }
    let (Rim::Round(size) | Rim::Cut(size)) = how;
    let figure = cx.book.sheet(&of.def.of);
    let paths = std::iter::once(&of.def.outline).chain(&of.def.holes);
    let mut paths = paths.filter_map(|id| crate::extrude::closed(figure?.item(id)?));
    if size > 0.0 && matches!(how, Rim::Round(_)) && paths.any(|p| sharp(&p)) {
        return Err(SHARP);
    }
    let mut def = of.def.clone();
    *def.finish.rim(end) = (size != 0.0).then_some(how);
    if def == of.def {
        return Err(SAME);
    }
    let (name, end) = (&def.name, end.word());
    cx.notes.push(match how {
        _ if size == 0.0 => format!("leaves the {end} rim of {name} as drawn"),
        Rim::Round(_) => format!("rounds the {end} rim of {name} by {} mm", mm(size)),
        Rim::Cut(_) => format!("cuts the {end} rim of {name} off by {} mm", mm(size)),
    });
    Ok(vec![Edit::SetPart { id: of.id(), def }])
}

/// The part a call names, with its fields.
fn asked<'a>(args: &'a Value, cx: &Cx<'a>) -> Result<(&'a Part, Fields<'a>), String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let of: String = fields.req("part").map_err(|e| e.to_string())?;
    Ok((part(cx, &of)?, fields))
}

fn length(x: f64, name: &str) -> Result<f64, String> {
    if x.is_finite() && x >= 0.0 { Ok(x) } else { Err(format!("`{name}` is a length in mm, or zero to take it away")) }
}

/// `{"part": id, "thick": mm, "open": ["front"]}`; zero makes it solid again.
pub(crate) fn shell_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (of, fields) = asked(args, cx)?;
    let read = || Ok((fields.req("thick")?, fields.or("open", Vec::<String>::new())?));
    let (thick, words): (f64, Vec<String>) = read().map_err(|e: Error| e.to_string())?;
    let mut open = Vec::new();
    for word in &words {
        let end = End::read(word).ok_or("`open` names front, back or both")?;
        if !open.contains(&end) {
            open.push(end);
        }
    }
    shell(cx, of, length(thick, "thick")?, open).map_err(|why| format!("{}: {why}", of.def.name))
}

/// `{"part": id, "face": "front", "round": mm}`, or `"cut"` in place of `"round"`; zero leaves the rim as drawn.
pub(crate) fn rim_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (of, fields) = asked(args, cx)?;
    let read = || Ok((fields.req::<String>("face")?, fields.opt("round")?, fields.opt("cut")?));
    let (face, round, cut) = read().map_err(|e: Error| e.to_string())?;
    let face = End::read(&face).ok_or("`face` is front or back")?;
    let how = match (round, cut) {
        (Some(size), None) => Rim::Round(length(size, "round")?),
        (None, Some(size)) => Rim::Cut(length(size, "cut")?),
        _ => return Err("give `round` or `cut`, one of the two".into()),
    };
    rim(cx, of, face, how).map_err(|why| format!("{}: {why}", of.def.name))
}

pub(crate) fn shell_tool() -> Box<dyn Tool> {
    hand(Finish { rim: false, size: Length::Paper(SHELL), way: 0, of: Vec::new() })
}

pub(crate) fn rim_tool() -> Box<dyn Tool> {
    hand(Finish { rim: true, size: Length::Paper(RIM), way: 0, of: Vec::new() })
}

/// What the page's field starts with, in mm on the drawing's paper: 50 and 25 mm at 1:50.
const SHELL: f64 = 1.0;
const RIM: f64 = 0.5;

/// The ways Tab goes through: where a shell is open, and which rim is eased how.
const OPEN: [&[End]; 4] = [&[End::Front], &[End::Back], &[End::Front, End::Back], &[]];
type Way = (End, fn(f64) -> Rim);
const RIMS: [Way; 4] =
    [(End::Front, Rim::Round), (End::Front, Rim::Cut), (End::Back, Rim::Round), (End::Back, Rim::Cut)];

/// The number and the way are set, then every part that is picked takes them: by its outline, or in 3D by any face.
struct Finish {
    rim: bool,
    size: Length,
    way: usize,
    /// The parts selected before: Enter gives it to each.
    of: Vec<PartId>,
}

impl Finish {
    fn choose(&self, of: &Part, cx: &mut Cx) -> Outcome {
        self.edits(of, cx).map_or_else(Outcome::refusal, Outcome::commit)
    }

    fn edits(&self, of: &Part, cx: &mut Cx) -> Result<Vec<Edit>, &'static str> {
        match self.size.at(cx.nib()) {
            None => Err(SIZE),
            Some(size) if self.rim => {
                let (end, how) = RIMS[self.way];
                rim(cx, of, end, how(size))
            }
            Some(size) => shell(cx, of, size, OPEN[self.way].to_vec()),
        }
    }

    fn show(&self, hover: Option<&Part>, cx: &Cx) -> Outcome {
        let held = self.of.iter().filter_map(|id| cx.book.part(id));
        shown(None, held.chain(hover).flat_map(|p| outline(cx, p)))
    }
}

impl Steps for Finish {
    fn picks_solids(&self) -> bool {
        true
    }

    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match under(cx, at, None) {
            Ok(part) if take => self.choose(part, cx),
            Err(why) if take => Outcome::refusal(why),
            hover => self.show(hover.ok(), cx),
        }
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.of = of_outlines(cx, &items);
        if self.of.is_empty() { unused(&items, NO_PART) } else { self.show(None, cx) }
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        if self.of.is_empty() {
            return None;
        }
        let parts: Vec<&Part> = self.of.iter().filter_map(|id| cx.book.part(id)).collect();
        let edits: Result<Vec<_>, _> = parts.into_iter().map(|of| self.edits(of, cx)).collect();
        Some(edits.map_or_else(Outcome::refusal, |edits| Outcome::commit(edits.concat())))
    }

    fn forget(&mut self) {
        self.of.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.size = Length::Typed(json::from_str::<f64>(text).ok().filter(|n| n.is_finite() && *n >= 0.0));
                Heard::Done(Outcome::default())
            }
            Act::Cycle => {
                self.way = (self.way + 1) % OPEN.len();
                Heard::Done(Outcome::default())
            }
            Act::Parts(parts) => {
                self.of = whole(parts);
                Heard::Done(self.show(None, cx))
            }
            Act::Part(id, _) => match live(cx).find(|p| p.meta.id == id.0) {
                Some(of) => Heard::Done(self.choose(of, cx)),
                None => Heard::Not,
            },
            _ => Heard::Not,
        }
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.way, OPEN.len()]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let (what, of) =
            (if self.rim { "size" } else { "wall" }, if at.solids { "the part" } else { "the outline of the part" });
        let talk = Talk::new(match self.of.len() {
            0 => format!("Type the {what}, then pick {of} · 0 takes it away"),
            _ => format!("Type the {what} · Enter gives it to what was selected · 0 takes it away"),
        });
        let size = Number::length(self.size.at(at.nib));
        let (opens, rims) = ends(at);
        if self.rim {
            return talk.number(&["round", "cut"], "Size", size).way(&["face", "round", "cut"], "Way", self.way, rims);
        }
        talk.number(&["thick"], "Wall", size).way(&["open"], "Opening", self.way, opens)
    }
}

type Names = &'static [&'static str];

/// The ways of [`OPEN`] and [`RIMS`] in words, the ends called as they are seen on the parts that can be picked here.
fn ends(at: &Where) -> (Names, Names) {
    const UP: (Names, Names) = (
        &["Top open", "Bottom open", "Both ends open", "Closed all round"],
        &["Round top", "Cut top", "Round bottom", "Cut bottom"],
    );
    const DOWN: (Names, Names) = (
        &["Bottom open", "Top open", "Both ends open", "Closed all round"],
        &["Round bottom", "Cut bottom", "Round top", "Cut top"],
    );
    const UPRIGHT: (Names, Names) = (
        &["Front open", "Back open", "Both ends open", "Closed all round"],
        &["Round front", "Cut front", "Round back", "Cut back"],
    );
    const MIXED: (Names, Names) = (
        &["Top or front open", "Bottom or back open", "Both ends open", "Closed all round"],
        &["Round top or front", "Cut top or front", "Round bottom or back", "Cut bottom or back"],
    );
    let here =
        |p: &&Part| !p.meta.deleted && matches!(p.def.how, How::Depth(_)) && (at.solids || p.def.of == *at.sheet);
    let parts = at.book.parts.iter().filter(here);
    let mut seen = parts.flat_map(|p| p.def.places.iter()).map(|place| place.pose.frame.faces());
    let first = match seen.next() {
        Some(first) if seen.all(|other| other == first) => first,
        Some(_) => return MIXED,
        // The sheet's own plane, before there is a part.
        None => at.book.sheet(at.sheet).and_then(|s| match &s.head.anchor {
            Anchor::View { frame, .. } => frame.faces(),
            _ => None,
        }),
    };
    match first {
        Some(true) => UP,
        Some(false) => DOWN,
        None => UPRIGHT,
    }
}
