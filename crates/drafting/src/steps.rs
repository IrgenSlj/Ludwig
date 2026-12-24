//! The steps of a hand tool (G5). A tool says what its next step takes and what it makes of it; here is the one place that
//! finds it under the pointer, tells a look from a pick, shows it again after Tab or a number, and lets it all go. So every
//! tool that lists its steps picks, hints and leaves in the same way.

use crate::call::curves;
use crate::cut::nearest;
use crate::mark;
use crate::refs::{CurveRef, Curves, Ref};
use crate::tool::{APERTURE_PX, picked, target};
use ludwig_book::paint::Part;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

/// What a step takes from under the pointer.
pub(crate) enum Takes {
    /// A place, drawn to what is near it, and to the directions from a place taken before.
    Place(Option<Point2>),
    /// The nearest curve within reach.
    Curve,
    /// A side: the place itself, drawn to nothing.
    Side,
}

/// What the pointer found for the step.
pub(crate) struct Found {
    /// The place it would take.
    pub at: Point2,
    /// That place by what it was drawn to.
    pub of: Ref,
    /// The curve, where the step takes one, or why there is none.
    pub curve: Result<CurveRef, &'static str>,
    /// The curves of the sheet, for what the picks before are resolved on.
    pub curves: Curves,
    /// The mark on what it was drawn to.
    pub mark: Option<Part>,
}

impl Found {
    fn by(at: Point2, takes: &Takes, cx: &Cx) -> Self {
        const NO_CURVE: &str = "this step takes no curve";
        let px = cx.units_per_px;
        match *takes {
            Takes::Place(from) => {
                let (curves, hit) = target(at, cx, from, &[]);
                let (at, of) = picked(at, &curves, hit.as_ref());
                Self { at, of, curve: Err(NO_CURVE), curves, mark: hit.map(|s| mark::mark(&s, px)) }
            }
            Takes::Curve => {
                let curves = curves(cx);
                let curve = nearest(&curves, at, APERTURE_PX * px).cloned();
                let on = curve.as_ref().ok().and_then(|key| curves.curve(key)?.nearest(at));
                let mark = on.map(|(t, at)| mark::mark(&Snap { at, on: On::Nearest { curve: (), t } }, px));
                Self { at, of: Ref::At(at), curve, curves, mark }
            }
            Takes::Side => Self { at, of: Ref::At(at), curve: Err(NO_CURVE), curves: Curves::default(), mark: None },
        }
    }
}

/// What a key, a word or a number did to a tool.
pub(crate) enum Heard {
    /// It is not for this tool now.
    Not,
    /// It changed what the step would make: the step is shown again.
    Again,
    /// It did what a pick does.
    Done(Outcome),
}

/// A tool as its steps. What every tool does alike is not here but in [`Hand`].
pub(crate) trait Steps {
    /// What the next step takes.
    fn takes(&mut self, cx: &Cx) -> Takes;

    /// The step with what was found: `take` when it is picked, else it is only pointed at and the outcome shows it.
    fn step(&mut self, found: Found, take: bool, cx: &mut Cx) -> Outcome;

    /// Tab, or a number or word that the step or a setting reads.
    fn heard(&mut self, _act: &Act, _cx: &mut Cx) -> Heard {
        Heard::Not
    }

    /// Lets go what was picked.
    fn forget(&mut self);

    /// Whether anything is picked.
    fn begun(&self) -> bool;

    fn status(&self) -> Status {
        Status::default()
    }

    fn talk(&self, at: &Where) -> Talk;
}

/// A hand on a tool's steps: the one way from a pointer, a key or a number to a step.
pub(crate) struct Hand<T> {
    steps: T,
    /// Where the pointer was last, or a finger.
    over: Option<Point2>,
}

/// A tool of these steps, for the catalogue.
pub(crate) fn hand<T: Steps + 'static>(steps: T) -> Box<dyn Tool> {
    Box::new(Hand { steps, over: None })
}

impl<T: Steps> Hand<T> {
    fn go(&mut self, at: Point2, take: bool, cx: &mut Cx) -> Outcome {
        let found = Found::by(at, &self.steps.takes(cx), cx);
        self.steps.step(found, take, cx)
    }

    /// Shows the step as it is now, where the pointer was last.
    fn again(&mut self, cx: &mut Cx) -> Outcome {
        self.over.map_or_else(Outcome::clear, |at| self.go(at, false, cx))
    }
}

/// What a step shows: its mark, and what it would make.
pub(crate) fn shown(mark: Option<Part>, made: impl IntoIterator<Item = Part>) -> Outcome {
    Outcome::draft(Draft { parts: made.into_iter().chain(mark).collect(), hidden: Vec::new() })
}

impl<T: Steps> Tool for Hand<T> {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => {
                self.over = Some(p.at);
                self.go(p.at, true, cx)
            }
            Event::Move { p } | Event::Hover { p } => {
                self.over = Some(p.at);
                self.go(p.at, false, cx)
            }
            // Two fingers to zoom, or a palm: what was picked before stays.
            Event::Cancel => self.again(cx),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match self.steps.heard(act, cx) {
            Heard::Not => Outcome::default(),
            Heard::Again => self.again(cx),
            Heard::Done(out) => out,
        }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.steps.forget();
        self.over = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.steps.begun()
    }

    fn status(&self) -> Status {
        self.steps.status()
    }

    fn talk(&self, at: &Where) -> Talk {
        self.steps.talk(at)
    }

    fn latching(&self) -> bool {
        false
    }

    /// A step finds its own place; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
