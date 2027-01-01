//! Places and lengths typed in the command line (V150, T3): `500,200` a place, `@500,200` from the last one, `3000<45`
//! a length and an angle, `3000` a length towards the pointer. A typed place reaches the tool as a tap exactly there,
//! drawn aside by nothing, so the same drawing by hand, by line and by call is the same to the bit.

use super::Pad;
use super::line::Told;
use super::lock::Axis;
use super::sight::Deep;
use crate::gesture::{Gesture, Mods, Point, PointerInput};
use crate::taps::Pointer;
use crate::tool::talk::{Setting, Step, Talk, Unit, Val};
use crate::tool::{Act, Aim, Assist, Event, Hold, PlanePick, Seeks, Sight, along, polar};
use crate::{Point2, Vec2};
use ludwig_book::Point3;
use ludwig_book::frame::Frame;
use ludwig_book::measure::{Worked, length, sum};
use ludwig_book::scale;
use ludwig_math::angle;
use ludwig_math::tol::{EXTENT, Tol, in_plane};
use ludwig_ops::REST;
use ludwig_plane::guide::Guide;
use ludwig_plane::snap::Kind;

const HALF: &str = "A coordinate has two numbers, such as 0,0.";
const ANGLE: &str = "An angle alone holds a line from its first place: pick or type that one first.";
const TOO_FAR: &str = "That is further off than a drawing reaches.";

/// What was typed, by its form.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    At(Point2),
    /// From the last place; `@` alone is that place itself.
    By(Vec2),
    /// How far, and the angle counter-clockwise from the sheet's x.
    Along(f64, f64),
    /// `@3000`: how far, towards the pointer.
    Length(f64),
    /// `500,`: a space sent it before its second number.
    Half(Half),
    /// `<45`: the angle alone; how far is still open.
    Turn(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Half {
    from_last: bool,
    x: f64,
}

impl Half {
    fn and(self, y: f64) -> Form {
        if self.from_last { Form::By(Vec2::new(self.x, y)) } else { Form::At(Point2::new(self.x, y)) }
    }
}

fn read(text: &str) -> Option<Form> {
    let (from_last, rest) = text.strip_prefix('@').map_or((false, text), |rest| (true, rest.trim()));
    if from_last && rest.is_empty() {
        return Some(Form::By(Vec2::ZERO));
    }
    if let Some((n, degrees)) = rest.split_once('<') {
        let degrees = sum(degrees)?;
        return if n.trim().is_empty() {
            Some(Form::Turn(degrees))
        } else {
            length(n).map(|n| Form::Along(n, degrees))
        };
    }
    let Some((x, y)) = rest.split_once(',') else {
        return length(rest).filter(|_| from_last).map(Form::Length);
    };
    let half = Half { from_last, x: length(x)? };
    if y.trim().is_empty() { Some(Form::Half(half)) } else { length(y).map(|y| half.and(y)) }
}

/// A place with a third number, how high over the figure it is, as `500,200,900` or `@0,0,900`: the two before it, and that.
fn with_height(text: &str) -> Option<(Form, f64)> {
    let (flat, high) = text.rsplit_once(',').filter(|(flat, _)| flat.contains(','))?;
    Some((read(flat)?, length(high)?))
}

/// A place typed whole, as `500,200`.
pub(super) fn absolute(text: &str) -> Option<Point2> {
    match read(text)? {
        Form::At(at) if in_plane(at) => Some(at),
        _ => None,
    }
}

/// The place `n` from `base` towards `at`; `None` where that is no direction.
fn towards(base: Point2, at: Point2, n: f64) -> Option<Point2> {
    let by = at - base;
    let far = by.length();
    if far <= Tol::RESOLUTION.mm() {
        return None;
    }
    Some(match polar(by) {
        Some(deg) => Guide { through: base, deg }.at(n),
        None => base + by * (n / far),
    })
}

/// What a number typed alone is now.
pub(super) enum Means {
    /// A measure the tool makes something of itself.
    Own(&'static str),
    /// The same, and no length.
    Bare(&'static str),
    /// Its setting, by its place in the list.
    Set(usize),
    Corner,
    /// The size after the first place, which is not picked yet.
    First(&'static str),
    /// A length from here, by the name it has.
    Length(&'static str, Point2),
    Nothing,
}

/// What the pad knows of the places the tool in hand takes.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// What the tool saw last, and whether it looks for what is near.
    sight: Option<Sight>,
    looked: bool,
    /// The last place taken on this sheet, by hand or typed, and how high over the figure what goes on from it lies: as high as that
    /// place, or as the first one of what is drawn level.
    last: Option<Point2>,
    level: f64,
    /// Whether the tool in hand began at a place, and not with a line that it works on.
    begun: bool,
    /// Where the pointer is while it is over a 3D view.
    deep: Option<Deep>,
    /// Where the pointer is, screen px: a mouse or a pen, as a finger is nowhere once it is lifted.
    pub(super) pointer: Option<Point>,
    /// What the hand last pointed with.
    hand: Option<Pointer>,
    /// A place half typed, and the x that it says.
    half: Option<(Half, f64)>,
    /// The angle that was typed for the next place, degrees.
    turned: Option<f64>,
    pub(super) axis: Option<Axis>,
    /// The snap that was asked for the next place alone.
    pub(super) once: Option<Once>,
    /// Whether what the tool saw last was drawn to something.
    pub(super) drawn: bool,
}

/// One kind of snap for one place; none, that nothing draws it aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Once(pub Option<Kind>);

impl Places {
    /// Whether the tool in hand looks for what is near its place.
    pub(super) fn looks(&self) -> bool {
        self.looked
    }

    /// What helps the hand with the next place.
    pub(super) fn helped(&self, now: Assist) -> Assist {
        self.once.map_or(now, |once| once.assist(now))
    }

    /// What the next place is held to: what was typed for it, else the lock.
    pub(super) fn hold(&self) -> Option<Hold> {
        let side = self.half.map(|(_, x)| Hold::Side(x));
        let lock = || self.axis.map(|axis| Hold::Way(axis.way(self.deep.is_some())));
        side.or(self.turned.map(Hold::Turn)).or_else(lock)
    }

    /// Whether a first side is typed already, and the second one is asked.
    pub(super) fn sided(&self) -> bool {
        self.half.is_some()
    }

    /// What a number goes along: the lock, or the way ortho holds the pointer to in 3D.
    pub(super) fn along(&self) -> Option<Axis> {
        self.axis.or_else(|| self.deep.and_then(|d| d.square))
    }

    pub(super) fn sight(&self) -> Option<Sight> {
        self.sight
    }

    pub(super) fn hand(&self) -> Pointer {
        self.hand.unwrap_or(Pointer::Mouse)
    }

    /// What points now, where a click says so and is no place.
    pub(super) fn picks(&mut self, by: Pointer) {
        self.hand = Some(by);
    }

    pub(super) fn point(&mut self, input: &PointerInput) {
        (self.hand, self.deep) = (Some(input.pointer), None);
        self.pointer = (input.pointer != Pointer::Touch).then(|| Point { mods: Mods::default(), ..Point::of(input) });
    }

    /// The pointer is over a 3D view, and nowhere on the drawing.
    pub(super) fn see(&mut self, deep: Deep, by: Pointer) {
        (self.deep, self.hand, self.pointer) = (Some(deep), Some(by), None);
    }

    /// How high over the figure the pointer is; a drawing says nothing of it.
    pub(super) fn high(&self) -> Option<f64> {
        self.deep.map(|d| d.high)
    }

    /// Sheet units to a px where the pointer is in a 3D view.
    pub(super) fn scale(&self) -> Option<f64> {
        self.deep.map(|d| d.scale)
    }

    /// How high the last place was, or the first one of what is drawn level.
    pub(super) fn level(&self) -> f64 {
        self.level
    }

    /// Whether the tool in hand began at a place.
    pub(super) fn begun(&self) -> bool {
        self.begun
    }

    /// How high over the figure what is drawn lies: as its first place; none where that was no place, or on the figure.
    pub(super) fn lies(&self) -> Option<f64> {
        self.held().filter(|_| self.begun)
    }

    /// The height that what goes on from the last place keeps, where it is over the figure.
    pub(super) fn held(&self) -> Option<f64> {
        (self.level != 0.0).then_some(self.level)
    }

    /// Lets go of a place half typed, or of its angle, or of the snap asked for it; whether there was one.
    pub(super) fn let_half_go(&mut self) -> bool {
        self.half.take().is_some() | self.turned.take().is_some() | self.once.take().is_some()
    }

    /// Another tool is in hand; the last place stays, and what points.
    pub(super) fn renew(&mut self) {
        *self = Self { last: self.last, hand: self.hand, pointer: self.pointer, ..Self::default() };
    }

    /// Another sheet is open.
    pub(super) fn forget(&mut self) {
        *self = Self { hand: self.hand, pointer: self.pointer, ..Self::default() };
    }

    /// Notes what an event was to the tool: `seen` where it looked, else its `anchor` and the place itself. `begins` says what the
    /// tool sought there, where nothing was begun before; `flat`, that it draws level, as high as its first place; `there`, how high what
    /// is at a place of the drawing lies, where the pointer says no height.
    pub(super) fn note(
        &mut self,
        ev: &Event,
        aim: &Aim,
        anchor: Option<Point2>,
        (begins, flat): (Option<Seeks>, bool),
        there: impl FnOnce(Point2) -> Option<f64>,
    ) {
        let (p, taken) = match *ev {
            Event::Begin { p, count, .. } => (p.at, count == 1),
            Event::End { p, tap } => (p.at, tap.is_none() || aim.seen().is_some()),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel | Event::Settled { .. } => return,
        };
        // The release of a tap is where its press was.
        if aim.seen().is_none() && matches!(ev, Event::End { tap: Some(_), .. }) {
            return;
        }
        let [first, last] = aim.seen().unwrap_or([Sight { from: anchor, at: p }; 2]);
        (self.sight, self.looked, self.drawn) = (Some(last), aim.seen().is_some(), aim.drawn());
        if taken {
            self.last = Some(first.at);
            if begins.is_some() || !flat {
                self.level = self.high().or_else(|| there(first.at)).unwrap_or(0.0);
            }
            if let Some(sought) = begins {
                self.begun = sought != Seeks::Line;
            }
            // A finger's press only shows the place; its release takes it.
            let shows = matches!(ev, Event::Begin { p, .. } if p.pointer == Pointer::Touch);
            if self.looked && !shows {
                self.let_half_go();
            }
        }
    }
}

impl Pad {
    /// Takes a place or a length typed for the tool in hand and says why, where it is not taken. `None` where the text is
    /// neither.
    pub(super) fn placed(&mut self, text: &str) -> Option<Told> {
        if matches!(self.talk().step, Step::Each(_)) && text.contains([',', 'x']) && !text.starts_with('@') {
            return Some(match self.no_place() {
                Some(why) => Err(why),
                None => {
                    self.look();
                    self.heard(|pad| pad.act(&Act::Steps(text.into())))
                }
            });
        }
        if let Some((form, high)) = with_height(text) {
            return Some(self.place(form, Some(high)));
        }
        let form = read(text)?;
        Some(self.place(form, None))
    }

    /// The second number of a place, or why it is none; `None` where no place was begun. One that several words begin with is
    /// not said yet: the place waits.
    pub(super) fn rest_of_place(&mut self, text: &str) -> Option<Told> {
        let y = length(text);
        if y.is_none() && text.contains(char::is_whitespace) {
            return None;
        }
        let (half, _) = self.places.half.take()?;
        match y {
            Some(y) => Some(self.place(half.and(y), None)),
            None => text.is_empty().then(|| Err(HALF.into())),
        }
    }

    /// The tool takes a place of the model: the one that lies there on the drawing in hand, or so `high` over it.
    fn place_in_model(&mut self, at: Point2, high: Option<f64>) -> Told {
        let frame = self.figure().unwrap_or(Frame::plan(Point3::ORIGIN));
        let (Some(foot), Frame::Plane { u, v, .. }) = (frame.to_world(at), frame) else { return Err(TOO_FAR.into()) };
        let place = foot + u.cross(v) * high.unwrap_or(0.0);
        self.places.last = Some(at);
        self.heard(|pad| pad.refers_to(&Act::Position(place), None))
    }

    /// Taps there, `high` over the figure where that was typed too: over the last place, for one that is said from it.
    fn place(&mut self, form: Form, high: Option<f64>) -> Told {
        self.line.asks = None;
        if let Some(why) = self.no_place() {
            return Err(why);
        }
        let flat = self.flat();
        if high.is_some() && flat && !self.draws() {
            return Err(format!("{} works flat on the drawing: type two numbers, such as 0,0.", self.current().name));
        }
        let high = match form {
            // Without a height it lies on the figure, also after a place that was over it; on a flat view, on what is there.
            Form::At(_) if !(flat && self.tool.busy()) => {
                high.or(self.places.held().filter(|_| self.in_space).map(|_| 0.0))
            }
            Form::At(_) => high.or(self.places.held()),
            _ => high.map(|h| self.places.level + h).or(self.places.held()),
        };
        if flat && self.tool.busy() && high.is_some_and(|high| high != self.places.level) {
            let lies = scale::read(self.places.level);
            return Err(format!("{} is level: it lies at {lies}. Type two numbers, such as 0,0.", self.current().name));
        }
        if let Form::Half(half) = form {
            let from = if half.from_last { self.base().or(self.places.last).map_or(0.0, |from| from.x) } else { 0.0 };
            self.places.half = Some((half, from + half.x));
            self.see_again();
            return Ok(String::new());
        }
        self.look();
        if let Form::Turn(degrees) = form {
            return self.turns(degrees);
        }
        // Before the first place it is measured from 0,0.
        let from = self.base().or(self.places.last).unwrap_or(Point2::ORIGIN);
        let at = match form {
            Form::At(at) => Some(at),
            Form::By(by) => Some(from + by),
            Form::Along(n, degrees) => along(from, n, degrees),
            Form::Length(n) => self.towards(from, n),
            Form::Half(_) | Form::Turn(_) => return Err(HALF.into()),
        };
        let Some(at) = at else { return Err(TOO_FAR.into()) };
        if self.in_space && self.tool.plane_pick() == Some(PlanePick::Point) {
            return self.place_in_model(at, high);
        }
        if let Some(said) = self.takes_standing(at, high) {
            return said;
        }
        let stands = |pad: &Self| (pad.talk().wants, pad.revision, pad.life.current());
        let before = stands(self);
        let said = self.tap_at(at, high)?;
        // A command that is in the middle of something may go on in the same words; else the place did nothing.
        if !said.is_empty() || self.tool.busy() || stands(self) != before || self.takes_round(at) {
            return Ok(said);
        }
        Err(format!("{}: there is nothing to pick at that place.", self.current().name))
    }

    /// Holds the next place to an angle from the last one, until it is taken.
    fn turns(&mut self, degrees: f64) -> Told {
        if !matches!(self.means(&self.talk()), Means::Length(..)) {
            return Err(ANGLE.into());
        }
        self.places.turned = Some(degrees);
        self.changed.chrome = true;
        self.see_again();
        Ok(String::new())
    }

    /// Takes a number typed alone, for what it is to the tool in hand now.
    pub(super) fn lone(&mut self, typed: Worked) -> Told {
        let n = typed.n;
        let no_place = self.no_place();
        // A line of the grid that a drag holds is where it was seen last, and the number is how far that goes.
        if no_place.is_none() && self.tool.grid_now().is_none() {
            self.look();
        }
        let talk = self.talk();
        let means = self.means(&talk);
        // Nothing is nought wide: where no place is picked yet, a nought that cannot be the size asked for is the place 0,0.
        if n == 0.0 && no_place.is_none() && self.base().is_none() && !self.tool.busy() {
            let nought = match means {
                Means::First(_) | Means::Nothing => true,
                Means::Set(i) => match self.set_number(&talk, self.after(&talk, i), typed) {
                    Ok(said) => return Ok(said),
                    Err(_) => true,
                },
                _ => false,
            };
            if nought {
                return self.place(Form::At(Point2::ORIGIN), None);
            }
        }
        match (means, no_place) {
            (Means::Set(i), _) => {
                let i = self.after(&talk, i);
                self.set_number(&talk, i, typed)
            }
            (_, Some(why)) => Err(why),
            (Means::Bare(name), _) if typed.length => Err(format!("{name}: a number without a unit.")),
            _ if self.lifts() => self.lift(n),
            (Means::Own(name) | Means::Bare(name), _) => {
                let said = self.heard(|pad| pad.act(&Act::Measure(n)))?;
                // Kept for what is still to be picked, it says what it is now.
                let kept = |s: &Setting| s.name == name && matches!(&s.value, Val::Number(v) if v.now == Some(n));
                let kept = self.talk().settings.iter().position(kept).filter(|_| said.is_empty() && !self.tool.busy());
                Ok(kept.map_or(said, |i| self.set_to(i)))
            }
            // As `@3000,` does: the first side, along the sheet's x; the next number is the other one.
            (Means::Corner, _) => self.place(Form::Half(Half { from_last: true, x: n }), None),
            (Means::First(_), _) => self.at_nought(typed),
            (Means::Length(_, base), _) => {
                self.towards(base, n).map_or_else(|| Err(TOO_FAR.into()), |at| self.tap_at(at, self.places.held()))
            }
            (Means::Nothing, _) => Err(format!("{} takes no number here: {}", self.current().name, talk.wants)),
        }
    }

    /// A size typed before any place: the thing stands at 0,0, and a line goes from there to the right, wherever the pointer is.
    fn at_nought(&mut self, typed: Worked) -> Told {
        let said = self.tap(Point2::ORIGIN)?;
        let talk = self.talk();
        match self.means(&talk) {
            _ if !said.is_empty() => Ok(said),
            Means::First(_) => Ok(String::new()),
            Means::Length(_, base) => self.tap(Point2::new(base.x + typed.n, base.y)),
            _ => self.lone(typed),
        }
    }

    /// Which count a number typed alone sets where `first` would be it: the one after what was typed so just before.
    fn after(&self, talk: &Talk, first: usize) -> usize {
        let count =
            |i: usize| matches!(&talk.settings.get(i)?.value, Val::Number(n) if n.unit == Unit::Count).then_some(i);
        let was = self.line.counted.as_ref().and_then(|name| talk.settings.iter().position(|s| s.name == *name));
        was.and_then(|i| count(i).and_then(|i| count(i + 1))).unwrap_or(first)
    }

    pub(super) fn means(&self, talk: &Talk) -> Means {
        let set = |every: bool| {
            let fits = |v: &Val| matches!(v, Val::Number(n) if every || n.pointer);
            talk.settings.iter().position(|s| fits(&s.value)).map(Means::Set)
        };
        match (talk.step, self.base()) {
            (Step::Own(name) | Step::Each(name), _) => Means::Own(name),
            (Step::Bare(name), _) => Means::Bare(name),
            (Step::Corner, _) => Means::Corner,
            // How many there are, such as the sides of a polygon, is asked before how large it is.
            (Step::First(name), _) => {
                let count = |s: &Setting| matches!(&s.value, Val::Number(n) if n.unit == Unit::Count);
                let first = talk.settings.iter().position(count);
                let open = first.filter(|i| self.line.counted.as_ref() != Some(&talk.settings[*i].name));
                open.map_or(Means::First(name), Means::Set)
            }
            (step, base) => set(false).unwrap_or_else(|| match (step, base) {
                (Step::Length(name), Some(base)) => Means::Length(name, base),
                _ => set(true).unwrap_or(Means::Nothing),
            }),
        }
    }

    /// What can be typed now, for the empty line to say.
    pub(super) fn takes(&self, talk: &Talk) -> String {
        if self.zoom_waiting() {
            return self.zoom_talk(false).wants.into_owned();
        }
        if self.life.current() == REST {
            // What an empty Enter starts, by `typed`: one done at once, else the tool that was in hand.
            let last = self.line.at_once.map(|n| n.name).or_else(|| Some(self.life.again()?.name));
            return last.map_or_else(|| "Type a command".into(), |name| format!("Enter repeats {name}"));
        }
        if self.places.half.is_some() {
            return "The second number".into();
        }
        let now = |name: &str| {
            let of = |s: &Setting| matches!(&s.value, Val::Number(n) if s.name == name && n.now.is_some());
            talk.settings.iter().position(of).map(|i| self.set_to(i))
        };
        // Asked for by its name, it says what an empty Enter keeps.
        if let Some(kept) = self.line.asks.as_deref().and_then(now) {
            return format!("{kept}: Enter keeps it");
        }
        if self.line.asks.is_some() || talk.wants.is_empty() {
            return String::new();
        }
        match self.means(talk) {
            Means::Own(name) | Means::Bare(name) | Means::First(name) => format!("{name}, or a coordinate"),
            Means::Set(i) => {
                let name = &*talk.settings[i].name;
                format!("{}, or a coordinate", now(name).unwrap_or_else(|| name.into()))
            }
            Means::Corner => "Its first side, or @4000,3000".into(),
            Means::Length(name, _) if self.places.turned.is_some() => format!("{name} at that angle, or a click"),
            Means::Length(name, _) => format!("{name}, @500,200 or 3000<45"),
            Means::Nothing => "A coordinate, such as 0,0".into(),
        }
    }

    /// The sign between the first number typed now and the second one, where there may be one.
    pub(super) fn goes_on(&self, talk: &Talk) -> Option<char> {
        let waits = self.life.current() != REST && self.places.half.is_none() && self.line.asks.is_none();
        match self.means(talk) {
            Means::Length(..) if waits => Some('<'),
            Means::Corner if waits => Some(','),
            _ => None,
        }
    }

    /// Why nothing can be placed now.
    fn no_place(&mut self) -> Option<String> {
        if self.life.current() == REST && !self.layer_waits() {
            let such = if !self.in_space { "Line" } else { "Box" };
            return Some(format!("Start a command first, such as {such}."));
        }
        if self.talk().wants.is_empty() {
            return Some(format!("{} takes no typed place.", self.current().name));
        }
        let why = self.blocked()?;
        self.heard(|pad| pad.refuse(why)).err()
    }

    /// Where a length starts: the place the tool draws from, or the last one where it is in the middle of something.
    pub(super) fn base(&self) -> Option<Point2> {
        // Words are being written: no place is asked for.
        if self.status.editing.is_some() {
            return None;
        }
        let from = self.places.sight.and_then(|s| s.from);
        from.or_else(|| self.places.last.filter(|_| self.places.looked && self.tool.busy()))
    }

    /// The place `n` from `base` to where the hand points; with nothing pointing it goes along the sheet's x.
    fn towards(&self, base: Point2, n: f64) -> Option<Point2> {
        let there = || self.places.sight.and_then(|s| towards(base, s.at, n));
        if let Some(degrees) = self.places.turned {
            let way = angle::direction(degrees)?.vec();
            let back = self.places.sight.is_some_and(|s| (s.at - base).dot(way) < 0.0);
            return along(base, if back { -n } else { n }, degrees);
        }
        self.along_lock(base, n).or_else(there).or_else(|| along(base, n, 0.0))
    }

    /// Has the tool look where the pointer is, or at the last place where there is none, so that what it saw is of now.
    /// What the hand began is let go first.
    fn look(&mut self) {
        self.release();
        // It looked just now, from where a 3D view has the pointer.
        if self.places.deep.is_some() {
            return;
        }
        let last = self.places.last.map(|at| self.typed_point(self.view.to_screen(at)));
        if let Some(p) = self.places.pointer.or(last) {
            self.dispatch(&mut vec![Gesture::Hover { p }]);
        }
    }

    /// A tap exactly there: no aid, no instrument and nothing near draws it aside.
    fn tap(&mut self, at: Point2) -> Told {
        self.tap_at(at, None)
    }

    /// The same, so high over the figure.
    pub(super) fn tap_at(&mut self, at: Point2, high: Option<f64>) -> Told {
        if !in_plane(at) || !high.is_none_or(|h| h.abs() <= EXTENT) {
            return Err(TOO_FAR.into());
        }
        let scale = self.places.scale().unwrap_or(1.0 / self.view.px_per_unit);
        self.line.counted = None;
        let square = self.places.deep.and_then(|d| d.square);
        self.places.deep = high.map(|high| Deep { at, high, scale, square });
        // What is typed is exact: no lock draws it aside.
        let axis = self.places.axis.take();
        self.places.let_half_go();
        let said = self.heard(|pad| {
            if let Some(why) = pad.barred_at(at) {
                return pad.refuse(why);
            }
            let p = pad.typed_point(at);
            let begin = Event::Begin { p, count: 1, latched: false };
            for ev in [begin, Event::End { p, tap: Some(1) }, Event::Settled { count: 1, at }] {
                let out = pad.run(Some(&ev), Aim::exact());
                pad.apply(out);
            }
        });
        if self.tool.locks() && self.life.current() != REST {
            self.places.axis = axis;
        }
        // The pointer over a drawing is at no height, also after a place that was typed with one.
        if !self.in_space {
            self.places.deep = None;
        }
        said
    }

    /// Does something for the tool in hand, shows the pointer what it draws now, and says what a notice says of it.
    pub(super) fn heard(&mut self, run: impl FnOnce(&mut Self)) -> Told {
        let (name, before) = (self.current().name, self.last_notice());
        run(self);
        let said = if self.last_notice() == before { Ok(String::new()) } else { self.done(name, before) };
        self.see_again();
        said
    }

    /// The tool in hand looks again at where the pointer is.
    pub(super) fn see_again(&mut self) {
        if let Some(p) = self.places.pointer {
            self.dispatch(&mut vec![Gesture::Hover { p }]);
        }
    }

    pub(super) fn typed_point(&self, at: Point2) -> Point {
        let mods = Mods::default();
        Point { at, pressure: 0.5, tilt_deg: 0.0, toward_deg: 0.0, t_ms: self.now_ms, pointer: Pointer::Mouse, mods }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_a_person_types_it() {
        let at = |x, y| Some(Form::At(Point2::new(x, y)));
        let by = |x, y| Some(Form::By(Vec2::new(x, y)));
        assert_eq!(["500,200", "-5,.5", "500, 200"].map(read), [at(500.0, 200.0), at(-5.0, 0.5), at(500.0, 200.0)]);
        assert_eq!(["@500,-200", "@"].map(read), [by(500.0, -200.0), by(0.0, 0.0)]);
        assert_eq!(
            ["3000<45", "@3000<-22.5"].map(read),
            [(3000.0, 45.0), (3000.0, -22.5)].map(|(n, a)| Some(Form::Along(n, a)))
        );
        assert_eq!(read("@3000"), Some(Form::Length(3000.0)));
        assert_eq!(read("500,"), Some(Form::Half(Half { from_last: false, x: 500.0 })));
        assert_eq!(["3000", "5,6,7", "5<", "<", "a,b", ",5", "@x", "1:50"].map(read), [None; 8]);
        assert_eq!(read("<45"), Some(Form::Turn(45.0)));
    }

    #[test]
    fn a_length_goes_the_pointers_way_and_a_negative_one_back() {
        let base = Point2::new(100.1, 200.2);
        assert_eq!(towards(base, base + Vec2::new(7.0, 0.0), 3000.0), Some(Point2::new(base.x + 3000.0, base.y)));
        assert_eq!(towards(base, base + Vec2::new(7.0, 0.0), -50.0), along(base, 50.0, 180.0));
        assert_eq!(towards(base, base + Vec2::new(-3.0, -3.0), 10.0), along(base, 10.0, 225.0));
        assert_eq!(towards(base, base + Vec2::new(3.0, 4.0), 10.0), Some(base + Vec2::new(6.0, 8.0)));
        assert_eq!(towards(base, base, 10.0), None);
        assert_eq!(along(base, 3000.0, 90.0), Some(Point2::new(base.x, base.y + 3000.0)));
    }
}
