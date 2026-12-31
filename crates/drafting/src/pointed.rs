//! Leader and Level mark (F4): marks that point at one thing. Both are dimensions, so the point stays on its curve and is
//! read through a placed view as a dimension's are ([`crate::dimension`]).
//!
//! `{"a": ref, "at": ref, "text": "..."}` is a leader: an arrow to `a`, its words at `at`. `{"a": ref, "at": ref}` is a
//! level mark: it stands level with `a`, beside it where `at` is, and gives the height of `a` in the figure's own
//! coordinates, or over `"zero"`, a point of a curve. `"text"` types the number instead. With `"view": id`, `a` and
//! `zero` are points of the figure that view shows; `at` is always on the page.
//!
//! By hand: the point, then the place. A leader's words are typed there. Tab makes a level mark count from a point that is
//! picked first.

use crate::CONTROLS;
use crate::Command;
use crate::dimension::{add, kept};
use crate::fields;
use crate::look::{self, Look};
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, hand};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer;
use ludwig_book::model::{Anchor, Dimension, DimensionKind, ItemId, Number, Place};
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::snap::Snap;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Dimensioner, Draft, Outcome, Status, Tool};

pub(crate) const LEADER_COMMAND: Command = Command::new(
    "An arrow to a point, with words.",
    Entry::tool(
        &ludwig::LEADER,
        leader_tool,
        Call::new(
            leader_call,
            r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"at":[-300,400],"text":"Oak, oiled"}"#,
        ),
    )
    .controls(CONTROLS)
    .makes(layer::Kind::Dimension),
    &[fields::VIEW, fields::A, fields::AT, fields::TEXT],
);

pub(crate) const LEVEL_MARK_COMMAND: Command = Command::new(
    "A mark that gives a point's height.",
    Entry::tool(
        &ludwig::LEVEL_MARK,
        level_tool,
        Call::new(level_call, r#"{"a":{"on":"end","curve":{"item":"beam"},"t":1},"at":[-300,0],"text":"+2.700"}"#),
    )
    .controls(CONTROLS)
    .makes(layer::Kind::Dimension),
    &[
        fields::VIEW,
        fields::A,
        fields::AT,
        (
            "zero",
            r##"{"$ref":"#/$defs/ref","description":"A point of a curve whose height counts as zero; left out, the figure's own zero."}"##,
        ),
        fields::TEXT,
    ],
);

/// What a call reads and the hand's picks build.
struct Args {
    a: Ref,
    at: Ref,
    zero: Option<Ref>,
    text: Option<String>,
}

const APART: &str = "the words stand off the point they are about";
const NO_ZERO: &str = "a sheet has no zero to count heights from: read the point through a view, or say what is zero";
const LOOSE: &str = "what counts as zero is a point of a line, so that it stays there";

pub(crate) fn leader_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    call(args, true, cx)
}

pub(crate) fn level_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    call(args, false, cx)
}

fn call(args: &Value, leader: bool, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| {
        let text = f.opt::<String>("text")?.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
        let view = f.opt::<String>("view")?.map(ItemId);
        Ok::<_, Error>((view, Args { a: f.req("a")?, at: f.req("at")?, zero: f.opt("zero")?, text }))
    };
    let (view, args) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    if args.text.as_ref().is_some_and(|t| t.contains('\n')) {
        return Err("its text is one line".into());
    }
    let look = Look::at(cx, view.as_ref())?;
    let d = made(&args, leader, &look, cx)?;
    cx.aim.saw(None, d.a);
    if d.text.is_empty() {
        let why =
            if leader { "a leader needs its words" } else { "the sheet is not to scale: give the height as text" };
        return Err(why.into());
    }
    Ok(vec![add(cx, d).1])
}

/// The mark `args` name on the curves of `look`, in the pen at this zoom.
fn made(args: &Args, leader: bool, look: &Look, cx: &Cx) -> Result<Dimension, String> {
    let (a, at) = (look.point(&args.a, "a")?, look.stands(&args.at, "at", cx)?);
    let on = Box::new([kept(&args.a), args.zero.as_ref().and_then(kept), None]);
    let mut d = if leader {
        if args.zero.is_some() {
            return Err("zero is for a level mark".into());
        }
        if a.distance(at) <= TOL.mm() {
            return Err(APART.into());
        }
        Dimensioner::laid(DimensionKind::Leader, a, at, None, Number::Typed, cx)
    } else {
        let zero = match &args.zero {
            Some(_) if on[1].is_none() => return Err(LOOSE.into()),
            Some(r) => look.point(r, "zero")?,
            None => {
                let page = |s: &ludwig_book::model::Sheet| matches!(s.head.anchor, Anchor::Page { .. });
                if args.text.is_none() && look.sheet(cx).is_none_or(page) {
                    return Err(NO_ZERO.into());
                }
                look.here(Point2::ORIGIN)
            }
        };
        let up = look.here(Point2::new(0.0, 1.0)) - look.here(Point2::ORIGIN);
        let kind = DimensionKind::Level(up * (1.0 / up.length()));
        let mut d = Dimensioner::laid(kind, a, zero, None, Number::Plain, cx);
        d.at = Some(at);
        d
    };
    look.read(&mut d);
    d.on = on;
    if leader || args.text.is_some() {
        d.number = Number::Typed;
        d.text = args.text.clone().unwrap_or_default();
    }
    Ok(d)
}

pub(crate) fn leader_tool() -> Box<dyn Tool> {
    hand(Pointing { leader: true, ..Pointing::default() })
}

pub(crate) fn level_tool() -> Box<dyn Tool> {
    hand(Pointing::default())
}

/// The picks: what counts as zero if that is chosen, the point, and where the mark stands.
#[derive(Clone, Debug, Default)]
struct Pointing {
    leader: bool,
    /// Whether the first pick is what counts as zero, kept for the next mark.
    zero: bool,
    /// The view the first pick was made in; `None` on the sheet's own curves.
    view: Option<ItemId>,
    picks: Vec<(Point2, Ref)>,
    /// The pad's text field, open on the words or on a height that cannot be measured.
    typing: Dimensioner,
}

impl Pointing {
    fn placing(&self) -> bool {
        self.picks.len() == 1 + usize::from(self.zero)
    }

    fn aim(&self, p: Point2, cx: &mut Cx) -> Result<(Look, Option<Snap<usize>>), &'static str> {
        let last = self.picks.last().map(|x| x.0);
        if self.placing() {
            let own = Look::own(cx);
            let hit = own.target(p, cx, last);
            return Ok((own, hit));
        }
        if self.picks.is_empty() { Ok(look::find(p, cx, last)) } else { look::again(p, self.view.as_ref(), cx, last) }
    }

    /// The mark with its place at `at`.
    fn laid(&self, at: Ref, cx: &Cx) -> Result<Dimension, String> {
        let look = Look::at(cx, self.view.as_ref())?;
        let zero = self.zero.then(|| self.picks[0].1.clone());
        let a = self.picks[usize::from(self.zero)].1.clone();
        made(&Args { a, at, zero, text: None }, self.leader, &look, cx)
    }

    fn pick(&mut self, p: Point2, cx: &mut Cx) -> Outcome {
        let (look, hit) = match self.aim(p, cx) {
            Ok(aim) => aim,
            Err(message) => return Outcome::refusal(message),
        };
        let next = look.taken(p, hit.as_ref());
        if !self.placing() {
            let first = self.picks.is_empty();
            if first && self.zero && kept(&next.1).is_none() {
                return Outcome::refusal(LOOSE);
            }
            if first {
                self.view = look.seen.as_ref().map(|s| s.id.clone());
            }
            self.picks.push(next);
            // A point that cannot be marked is refused now, not where the mark would stand.
            if self.placing() && !self.leader && self.laid(Ref::At(p), cx).is_err() {
                self.forget();
                return Outcome::refusal(NO_ZERO);
            }
            return self.show(p, cx);
        }
        let Ok(d) = self.laid(next.1, cx) else {
            return Outcome::refusal(if self.leader { APART } else { NO_ZERO });
        };
        self.forget();
        let pen = cx.style.pen;
        let (id, edit) = add(cx, d.clone());
        let shown = if d.text.is_empty() { self.typing.open(id, d, pen) } else { Outcome::clear() };
        Outcome { edits: vec![edit], ..shown }
    }

    /// The draft: the mark as the next pick would lay it, and the target's mark.
    fn show(&self, p: Point2, cx: &mut Cx) -> Outcome {
        let Ok((aimed, hit)) = self.aim(p, cx) else { return Outcome::clear() };
        let next = aimed.taken(p, hit.as_ref());
        let laid = if self.placing() { self.laid(next.1, cx).ok() } else { None };
        let mut parts = laid.map(|d| paint::dimension(&d, cx.style.pen, &Place::IDENTITY)).unwrap_or_default();
        parts.extend(hit.as_ref().map(|s| aimed.mark(s, cx)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Steps for Pointing {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take { self.pick(at, cx) } else { self.show(at, cx) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        if *act != Act::Cycle || self.leader {
            return Heard::Not;
        }
        self.zero = !self.zero;
        self.forget();
        Heard::Again
    }

    fn field(&mut self) -> Option<&mut Dimensioner> {
        Some(&mut self.typing)
    }

    fn written(&self) -> Option<&Dimensioner> {
        Some(&self.typing)
    }

    fn back(&mut self) {
        self.picks.pop();
    }

    fn forget(&mut self) {
        self.picks.clear();
        self.view = None;
    }

    fn begun(&self) -> bool {
        !self.picks.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: (!self.leader).then_some([usize::from(self.zero), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        if self.leader {
            return Talk::new(match self.placing() {
                false => "Pick what it is about, then where the words stand",
                true => "Pick where the words stand",
            });
        }
        let wants = match (self.zero, self.picks.is_empty()) {
            _ if self.placing() => "Pick where the mark stands",
            (true, true) => "Pick what counts as zero, the point, then where the mark stands",
            (true, false) => "Pick the point, then where the mark stands",
            (false, _) => "Pick the point, then where the mark stands",
        };
        Talk::new(wants).is(&["zero"], "From a zero I pick", self.zero)
    }
}
