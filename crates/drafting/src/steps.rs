//! The steps of a hand tool (G5). A tool says what its next step takes and what it makes of it; here is the one place that
//! finds it under the pointer, tells a look from a pick, shows it again after Tab or a number, and lets it all go. So every
//! tool that lists its steps picks, hints and leaves in the same way.

use crate::cut::nearest;
use crate::extrude;
use crate::height::Upright;
use crate::mark;
use crate::refs::curves;
use crate::refs::{CurveRef, Curves, Reach, Ref};
use crate::region;
use crate::tool::{Placed, add, place};
use crate::touch::{Touch, then};
use ludwig_book::grid::{Grid, GridId};
use ludwig_book::json;
use ludwig_book::layer::LayerDef;
use ludwig_book::model;
use ludwig_book::model::{Book, ItemId, PartId};
use ludwig_book::paint::{self, Part};
use ludwig_book::places::PlaceId;
use ludwig_plane::path::Path;
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::taps::Pairs;
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{
    Act, Away, Cx, Dimensioner, Draft, Event, Outcome, PlanePick, Seeks, Shift, Status, Tool,
};

/// What a step takes from under the pointer.
pub(crate) enum Takes {
    /// A place, drawn to what is near it, and to the directions from a place taken before.
    Place(Option<Point2>),
    /// The nearest curve within reach.
    Curve,
    /// The same, or the innermost closed path round the pointer: in 3D on the height where one shows.
    Outline,
    /// A side: the place itself, drawn to nothing.
    Side,
    /// The area round the pointer: the same, and in 3D on the height where one shows.
    Area,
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
    pub(crate) fn by(at: Point2, takes: &Takes, cx: &Cx) -> Self {
        const NO_CURVE: &str = "this step takes no curve";
        let px = cx.units_per_px;
        match *takes {
            Takes::Place(from) => {
                let Placed { at, of, hit, curves } = place(at, cx, from, &[], None);
                Self { at, of, curve: Err(NO_CURVE), curves, mark: hit.map(|s| mark::mark(&s, px)) }
            }
            Takes::Curve | Takes::Outline => {
                let curves = curves(cx);
                let curve = nearest(&Reach::own(cx, &curves), at, cx.aperture()).cloned();
                let on = curve.as_ref().ok().and_then(|key| curves.curve(key)?.nearest(at));
                let mark = on.map(|(t, at)| mark::mark(&Snap { at, on: On::Nearest { curve: (), t } }, px));
                Self { at, of: Ref::At(at), curve, curves, mark }
            }
            Takes::Side | Takes::Area => {
                let held = cx.hold(None, at, at);
                // It looks at nothing, but for the line that a typed first side holds it to.
                if held != at {
                    cx.aim.saw(None, held);
                }
                let of = Ref::At(held);
                Self { at: held, of, curve: Err(NO_CURVE), curves: Curves::default(), mark: None }
            }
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
    /// What it was given to work on is for these steps: they go on in its place.
    Instead(Box<dyn Steps>, Outcome),
}

/// A tool as its steps. What every tool does alike is not here but in [`Hand`].
pub(crate) trait Steps {
    /// What the next step takes.
    fn takes(&mut self, cx: &Cx) -> Takes;

    /// The step with what was found: `take` when it is picked, else it is only pointed at and the outcome shows it.
    fn step(&mut self, found: Found, take: bool, cx: &mut Cx) -> Outcome;

    /// What the step asked to see ([`Tool::tried`]).
    fn tried(&mut self, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    /// Tab, or a number or word that the step or a setting reads.
    fn heard(&mut self, _act: &Act, _cx: &mut Cx) -> Heard {
        Heard::Not
    }

    /// Enter: what was picked is kept where that is enough for something. Letting go comes after it.
    fn enter(&mut self, _cx: &mut Cx) -> Option<Outcome> {
        None
    }

    /// Lets go what was picked. A tool that takes one thing at a time holds nothing.
    fn forget(&mut self) {}

    /// Undo with something picked: lets the last pick go.
    fn back(&mut self) {
        self.forget();
    }

    /// Whether anything is picked.
    fn begun(&self) -> bool {
        false
    }

    /// A drag from `from`, where it does more than a pick at its end; `take` when it ends.
    fn drag(&mut self, _from: Point2, _to: Point2, _take: bool, _cx: &mut Cx) -> Option<Outcome> {
        None
    }

    /// Whether Shift is down for the step or the drag that comes now.
    fn shifted(&mut self, _down: bool) {}

    /// Whether a press picks as it goes down, so a drag picks at both its ends.
    fn pressed(&self) -> bool {
        false
    }

    /// The field the tool types in after its last pick.
    fn field(&mut self) -> Option<&mut Dimensioner> {
        None
    }

    /// The same, to read.
    fn written(&self) -> Option<&Dimensioner> {
        None
    }

    /// Takes what was selected when the tool was taken up (V219). One that cannot use it says so with [`unused`]; only a tool that
    /// draws something new says nothing.
    fn given(&mut self, _items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn selection(&self) -> Vec<ItemId> {
        Vec::new()
    }

    /// The lines in hand that lie on other drawings ([`Tool::away`]).
    fn away(&self) -> Option<Vec<Away>> {
        None
    }

    fn status(&self) -> Status {
        Status::default()
    }

    /// The solids in hand ([`Tool::solids`]).
    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        None
    }

    /// Whether each pick is a solid that is there.
    fn picks_solids(&self) -> bool {
        false
    }

    /// The grid as it would be now ([`Tool::grid_now`]).
    fn grid_now(&self) -> Option<(&Grid, &Shift)> {
        None
    }

    /// Whether it can be given a reference now ([`Tool::refers`]).
    fn refers(&self) -> bool {
        false
    }

    /// Whether a place can be held to one way from the one before ([`Tool::locks`]).
    fn locks(&self) -> bool {
        false
    }

    /// Whether C is its own now ([`Tool::closes`]).
    fn closes(&self) -> bool {
        false
    }

    /// Whether what it holds stays in hand after it made something.
    fn stays(&self) -> bool {
        false
    }

    /// Whether all it made is one undo step once it is put away ([`Tool::one_step`]).
    fn one_step(&self) -> bool {
        false
    }

    /// Whether a click in a 3D view is for the next step ([`Tool::aims`]): so it is unless the tool waits for a solid.
    fn aims(&self) -> bool {
        !self.picks_solids()
    }

    /// From where the next step asks how high something goes ([`Tool::upright`]).
    fn upright(&self) -> Option<Upright> {
        None
    }

    fn plane_pick(&self) -> Option<PlanePick> {
        None
    }

    /// How what it makes is drawn, as [`Tool::look`] says.
    fn look(&self, _book: &Book) -> Option<(LayerDef, Option<GridId>)> {
        None
    }

    fn talk(&self, at: &Where) -> Talk;
}

/// A hand on a tool's steps: the one way from a pointer, a key or a number to a step.
pub(crate) struct Hand {
    steps: Box<dyn Steps>,
    /// Where the pointer was last, or a finger.
    over: Option<Point2>,
    /// Where the press that is down began.
    from: Option<Point2>,
    /// Whether the contact there is now picks as it goes down: what it began as holds until it ends.
    press: Option<bool>,
    /// Whether the last pick made something: undo takes that back, and not a pick before it that stays in hand.
    made: bool,
    touch: Touch,
}

/// A tool of these steps, for the catalogue.
pub(crate) fn hand<T: Steps + 'static>(steps: T) -> Box<dyn Tool> {
    Box::new(Hand { steps: Box::new(steps), over: None, from: None, press: None, made: false, touch: Touch::default() })
}

impl Hand {
    fn go(&mut self, at: Point2, take: bool, cx: &mut Cx) -> Outcome {
        self.over = Some(at);
        let found = Found::by(at, &self.steps.takes(cx), cx);
        let out = self.steps.step(found, take, cx);
        if take { self.taken(out) } else { out }
    }

    fn taken(&mut self, out: Outcome) -> Outcome {
        if out.refusal.is_none() {
            self.made = !out.edits.is_empty();
        }
        out
    }

    /// Shows the step as it is now, where the pointer was last.
    fn again(&mut self, cx: &mut Cx) -> Outcome {
        self.over.map_or_else(Outcome::clear, |at| self.go(at, false, cx))
    }
}

/// A path as it would be drawn, in the pen in hand.
pub(crate) fn drawn(cx: &Cx, path: Path) -> Part {
    paint::path(&model::Path::new(path, cx.nib()), cx.style.pen, model::Place::IDENTITY)
}

/// What the numbers of a tool are typed as: one alone, or all in their order; none where a text is no number.
pub(crate) fn numbers(text: &str) -> Vec<Option<f64>> {
    json::from_str(text).unwrap_or_else(|_| vec![json::from_str(text).ok()])
}

/// The path drawn.
pub(crate) fn kept(cx: &mut Cx, path: Path) -> Outcome {
    Outcome::commit(vec![add(cx, cx.style.pen, cx.nib(), path)])
}

/// What a tool says of things selected before it that it cannot use.
pub(crate) fn unused(items: &[ItemId], why: &'static str) -> Outcome {
    if items.is_empty() { Outcome::default() } else { Outcome::refusal(why) }
}

/// What a step shows: its mark, and what it would make.
pub(crate) fn shown(mark: Option<Part>, made: impl IntoIterator<Item = Part>) -> Outcome {
    Outcome::draft(Draft { parts: made.into_iter().chain(mark).collect(), hidden: Vec::new() })
}

impl Tool for Hand {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        if let Some(field) = self.steps.field().filter(|f| f.busy()) {
            // A press elsewhere keeps what is typed; its release picks.
            return if let Event::Begin { .. } = ev { field.finish(cx) } else { Outcome::default() };
        }
        if let Event::Begin { p, .. } | Event::Move { p } | Event::Hover { p } | Event::End { p, .. } = ev {
            self.steps.shifted(p.mods.shift);
        }
        if let Event::Begin { .. } = ev {
            self.press = Some(self.steps.pressed());
        }
        let press = self.press.unwrap_or_else(|| self.steps.pressed());
        if matches!(ev, Event::End { .. } | Event::Cancel) {
            self.press = None;
        }
        if press {
            let points = self.touch.points(ev, cx.units_per_px).into_iter().flatten();
            let out = points.fold(Outcome::default(), |out, (at, take)| then(out, self.go(at, take, cx)));
            return if let Event::Cancel = ev { self.again(cx) } else { out };
        }
        let from = self.from;
        if matches!(ev, Event::End { .. } | Event::Cancel) {
            self.from = None;
        }
        match *ev {
            Event::Begin { p, .. } => {
                self.from = Some(p.at);
                Outcome::default()
            }
            Event::End { p, tap } => {
                let dragged = from.filter(|_| tap.is_none()).and_then(|from| self.steps.drag(from, p.at, true, cx));
                match dragged {
                    Some(out) => self.taken(out),
                    None => self.go(p.at, true, cx),
                }
            }
            Event::Move { p } | Event::Hover { p } => {
                self.over = Some(p.at);
                let dragged = from.and_then(|from| self.steps.drag(from, p.at, false, cx));
                dragged.unwrap_or_else(|| self.go(p.at, false, cx))
            }
            // Two fingers to zoom, or a palm: what was picked before stays.
            Event::Cancel => self.again(cx),
            _ => Outcome::default(),
        }
    }

    fn tried(&mut self, cx: &mut Cx) -> Outcome {
        self.steps.tried(cx)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if let Some(field) = self.steps.field().filter(|f| f.busy()) {
            return field.act(act, cx);
        }
        if *act == Act::Back {
            self.steps.back();
            return self.again(cx);
        }
        match self.steps.heard(act, cx) {
            Heard::Not => Outcome::default(),
            Heard::Again => self.again(cx),
            Heard::Done(out) => self.taken(out),
            Heard::Instead(steps, out) => {
                (self.steps, self.over) = (steps, None);
                self.taken(out)
            }
        }
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let out = self.steps.given(items, cx);
        self.taken(out)
    }

    fn selection(&self) -> Vec<ItemId> {
        self.steps.selection()
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        let made = self.steps.enter(cx);
        self.steps.forget();
        self.over = None;
        if let Some(made) = made {
            return made;
        }
        self.steps.field().map_or_else(Outcome::clear, |field| field.finish(cx))
    }

    fn backs(&self) -> bool {
        self.steps.begun() && !self.made && !self.steps.written().is_some_and(Tool::busy)
    }

    fn closes(&self) -> bool {
        self.steps.closes()
    }

    fn stays(&self) -> bool {
        self.steps.stays()
    }

    fn one_step(&self) -> bool {
        self.steps.one_step()
    }

    fn abort(&mut self) -> Outcome {
        self.steps.forget();
        self.over = None;
        self.steps.field().map_or_else(Outcome::clear, Tool::abort)
    }

    fn busy(&self) -> bool {
        self.steps.begun() || self.steps.written().is_some_and(Tool::busy)
    }

    fn status(&self) -> Status {
        self.steps.written().filter(|f| f.busy()).map_or_else(|| self.steps.status(), Tool::status)
    }

    fn look(&self, book: &Book) -> Option<(LayerDef, Option<GridId>)> {
        self.steps.look(book)
    }

    fn talk(&self, at: &Where) -> Talk {
        self.steps.written().filter(|f| f.busy()).map_or_else(|| self.steps.talk(at), |field| field.talk(at))
    }

    fn latching(&self) -> bool {
        false
    }

    /// Two quick clicks close together are two places: a bar that stands, or an origin beside the line that was picked (V440).
    fn pairs(&self) -> Pairs {
        Pairs::Never
    }

    fn away(&self) -> Option<Vec<Away>> {
        self.steps.away()
    }

    fn solids(&self) -> Option<Vec<(PartId, Option<PlaceId>)>> {
        self.steps.solids()
    }

    fn picks_solids(&self) -> bool {
        self.steps.picks_solids()
    }

    fn grid_now(&self) -> Option<(&Grid, &Shift)> {
        self.steps.grid_now()
    }

    fn locks(&self) -> bool {
        self.steps.locks()
    }

    fn refers(&self) -> bool {
        self.steps.refers()
    }

    fn aims(&self) -> bool {
        self.steps.aims() && !self.steps.written().is_some_and(Tool::busy)
    }

    fn seeks(&mut self, cx: &Cx) -> Seeks {
        match self.steps.takes(cx) {
            Takes::Place(_) => Seeks::Place,
            Takes::Curve | Takes::Outline => Seeks::Line,
            Takes::Side => Seeks::Side,
            Takes::Area => Seeks::Area,
        }
    }

    fn encloses(&mut self, at: Point2, cx: &Cx) -> bool {
        match self.steps.takes(cx) {
            Takes::Outline => cx.active().is_some_and(|sheet| extrude::around(cx, sheet, at).is_some()),
            Takes::Area => region::over(cx, at, cx.aperture()).is_ok(),
            _ => false,
        }
    }

    fn upright(&self) -> Option<Upright> {
        self.steps.upright()
    }

    fn plane_pick(&self) -> Option<PlanePick> {
        self.steps.plane_pick()
    }

    /// A step finds its own place; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
