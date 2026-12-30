//! Places and lengths typed in the command line (V150, T3): `500,200` a place, `@500,200` from the last one, `3000<45`
//! a length and an angle, `3000` a length towards the pointer. A typed place reaches the tool as a tap exactly there,
//! drawn aside by nothing, so the same drawing by hand, by line and by call is the same to the bit.

use super::Pad;
use super::lock::Axis;
use super::sight::Deep;
use crate::gesture::{Gesture, Mods, Point, PointerInput};
use crate::taps::Pointer;
use crate::tool::talk::{Step, Talk, Unit, Val};
use crate::tool::{Act, Aim, Event, Sight, polar};
use crate::{Point2, Vec2};
use ludwig_book::measure::{Worked, length, sum};
use ludwig_math::angle;
use ludwig_math::tol::{EXTENT, Tol, in_plane};
use ludwig_ops::REST;
use ludwig_ops::modes::Mode;
use ludwig_plane::guide::Guide;

const HALF: &str = "A place has two numbers, such as 500,200.";
const NO_BASE: &str = "There is no place to measure from yet: type one, such as 500,200.";
const WHICH_WAY: &str = "Say which way: 3000<45, or point there first.";
/// What the step of a tool that says nothing else is called.
const LENGTH: &str = "Length";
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
        return Some(Form::Along(length(n)?, sum(degrees)?));
    }
    let Some((x, y)) = rest.split_once(',') else {
        return length(rest).filter(|_| from_last).map(Form::Length);
    };
    let half = Half { from_last, x: length(x)? };
    if y.trim().is_empty() { Some(Form::Half(half)) } else { length(y).map(|y| half.and(y)) }
}

/// A place typed whole, as `500,200`.
pub(super) fn absolute(text: &str) -> Option<Point2> {
    match read(text)? {
        Form::At(at) if in_plane(at) => Some(at),
        _ => None,
    }
}

/// The place `n` from `base` at an angle. A whole degree is a guide, which keeps its x or its y where it is upright or
/// level.
fn along(base: Point2, n: f64, degrees: f64) -> Option<Point2> {
    if degrees.fract() == 0.0 && degrees.abs() <= f64::from(i32::MAX) {
        return Some(Guide { through: base, deg: degrees as i32 }.at(n));
    }
    Some(base + angle::direction(degrees)?.vec() * n)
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
enum Means {
    /// A measure the tool makes something of itself.
    Own(&'static str),
    /// The same, and no length.
    Bare(&'static str),
    /// Its setting, by its place in the list.
    Set(usize),
    Corner,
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
    /// The last place taken on this sheet, by hand or typed, and how high over the figure it was.
    last: Option<Point2>,
    level: f64,
    /// Where the pointer is while it is over a 3D view.
    deep: Option<Deep>,
    /// Where the pointer is, screen px: a mouse or a pen, as a finger is nowhere once it is lifted.
    pub(super) pointer: Option<Point>,
    /// What the hand last pointed with.
    hand: Option<Pointer>,
    half: Option<Half>,
    pub(super) axis: Option<Axis>,
}

impl Places {
    /// The way along the sheet that the lock leaves; none at all for upright in 3D.
    pub(super) fn lock(&self) -> Option<Vec2> {
        self.axis.map(|axis| axis.way(self.deep.is_some()))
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

    /// How high the last place was.
    pub(super) fn level(&self) -> f64 {
        self.level
    }

    /// Lets go of a place half typed; whether there was one.
    pub(super) fn let_half_go(&mut self) -> bool {
        self.half.take().is_some()
    }

    /// Another tool is in hand; the last place stays, and what points.
    pub(super) fn renew(&mut self) {
        *self = Self { last: self.last, hand: self.hand, pointer: self.pointer, ..Self::default() };
    }

    /// Another sheet is open.
    pub(super) fn forget(&mut self) {
        *self = Self { hand: self.hand, pointer: self.pointer, ..Self::default() };
    }

    /// Notes what an event was to the tool: `seen` where it looked, else its `anchor` and the place itself.
    pub(super) fn note(&mut self, ev: &Event, aim: &Aim, anchor: Option<Point2>) {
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
        (self.sight, self.looked) = (Some(last), aim.seen().is_some());
        if taken {
            (self.last, self.level) = (Some(first.at), self.high().unwrap_or(0.0));
        }
    }
}

impl Pad {
    /// Takes a place or a length typed for the tool in hand and says why, where it is not taken. `None` where the text is
    /// neither.
    pub(super) fn placed(&mut self, text: &str) -> Option<String> {
        if matches!(self.talk().step, Step::Each(_)) && text.contains([',', 'x']) && !text.starts_with('@') {
            return Some(match self.no_place() {
                Some(why) => why,
                None => {
                    self.look();
                    self.heard(|pad| pad.act(&Act::Steps(text.into())))
                }
            });
        }
        let form = read(text)?;
        Some(self.place(form))
    }

    /// The second number of a place, or why it is none; `None` where no place was begun. One that several words begin with is
    /// not said yet: the place waits.
    pub(super) fn rest_of_place(&mut self, text: &str) -> Option<String> {
        let y = length(text);
        if y.is_none() && text.contains(char::is_whitespace) {
            return None;
        }
        let half = self.places.half.take()?;
        match y {
            Some(y) => Some(self.place(half.and(y))),
            None => text.is_empty().then(|| HALF.into()),
        }
    }

    fn place(&mut self, form: Form) -> String {
        self.line.asks = None;
        if let Some(why) = self.no_place() {
            return why;
        }
        if let Form::Half(half) = form {
            self.places.half = Some(half);
            return String::new();
        }
        self.look();
        let from = self.base().or(self.places.last).ok_or(NO_BASE);
        let at = match form {
            Form::At(at) => Ok(at),
            Form::By(by) => from.map(|from| from + by),
            Form::Along(n, degrees) => from.and_then(|from| along(from, n, degrees).ok_or(WHICH_WAY)),
            Form::Length(n) => from.and_then(|from| self.towards(from, n, LENGTH)),
            Form::Half(_) => Err(HALF),
        };
        at.map_or_else(str::to_owned, |at| self.tap(at))
    }

    /// Takes a number typed alone, for what it is to the tool in hand now.
    pub(super) fn lone(&mut self, typed: Worked) -> String {
        let n = typed.n;
        let no_place = self.no_place();
        // A line of the grid that a drag holds is where it was seen last, and the number is how far that goes.
        if no_place.is_none() && self.tool.grid_now().is_none() {
            self.look();
        }
        let talk = self.talk();
        match (self.means(&talk), no_place) {
            (Means::Set(i), _) => {
                let i = self.after(&talk, i);
                self.numbered(&talk, i, typed)
            }
            (_, Some(why)) => why,
            (Means::Bare(name), _) if typed.length => format!("{name}: a number without a unit."),
            _ if self.lifts() => self.lift(n),
            (Means::Own(_) | Means::Bare(_), _) => self.heard(|pad| pad.act(&Act::Measure(n))),
            // As `@3000,` does: the first side, along the sheet's x; the next number is the other one.
            (Means::Corner, _) => self.place(Form::Half(Half { from_last: true, x: n })),
            (Means::Length(name, base), _) => match self.towards(base, n, name) {
                Ok(at) => self.tap(at),
                Err(why) => why.into(),
            },
            (Means::Nothing, _) => NO_BASE.into(),
        }
    }

    /// Which count a number typed alone sets where `first` would be it: the one after what was typed so just before.
    fn after(&self, talk: &Talk, first: usize) -> usize {
        let count =
            |i: usize| matches!(&talk.settings.get(i)?.value, Val::Number(n) if n.unit == Unit::Count).then_some(i);
        let was = self.line.counted.and_then(|name| talk.settings.iter().position(|s| s.name == name));
        was.and_then(|i| count(i).and_then(|i| count(i + 1))).unwrap_or(first)
    }

    fn means(&self, talk: &Talk) -> Means {
        let set = |every: bool| {
            let fits = |v: &Val| matches!(v, Val::Number(n) if every || n.pointer);
            talk.settings.iter().position(|s| fits(&s.value)).map(Means::Set)
        };
        match (talk.step, self.base()) {
            (Step::Own(name) | Step::Each(name), _) => Means::Own(name),
            (Step::Bare(name), _) => Means::Bare(name),
            (Step::Corner, _) => Means::Corner,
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
        if self.line.asks.is_some() || !self.works() || talk.wants.is_empty() {
            return String::new();
        }
        match self.means(talk) {
            Means::Own(name) | Means::Bare(name) => format!("{name}, or a place"),
            Means::Set(i) => format!("{}, or a place", talk.settings[i].name),
            Means::Corner => "Its first side, or @4000,3000".into(),
            Means::Length(name, _) => format!("{name}, @500,200 or 3000<45"),
            Means::Nothing => "A place, such as 500,200".into(),
        }
    }

    /// The sign between the first number typed now and the second one, where there may be one.
    pub(super) fn goes_on(&self, talk: &Talk) -> Option<char> {
        let waits =
            self.life.current() != REST && self.places.half.is_none() && self.line.asks.is_none() && self.works();
        match self.means(talk) {
            Means::Length(..) if waits => Some('<'),
            Means::Corner if waits => Some(','),
            _ => None,
        }
    }

    /// Why nothing can be placed now.
    fn no_place(&mut self) -> Option<String> {
        if !self.works() {
            return Some(format!("Places are typed in {}.", self.program.word(Mode::Design)));
        }
        if self.life.current() == REST && !self.layer_waits() {
            return Some("Start a command first, such as Line.".into());
        }
        if self.talk().wants.is_empty() {
            return Some(format!("{} takes no typed place.", self.current().name));
        }
        let why = self.blocked()?;
        Some(self.heard(|pad| pad.refuse(why)))
    }

    /// Where a length starts: the place the tool draws from, or the last one where it is in the middle of something.
    pub(super) fn base(&self) -> Option<Point2> {
        let from = self.places.sight.and_then(|s| s.from);
        from.or_else(|| self.places.last.filter(|_| self.places.looked && self.tool.busy()))
    }

    /// The place `n` from `base` to where the hand points. A length called by another name, such as a radius, is measured round
    /// a middle: with nothing pointing it goes along the sheet's x.
    fn towards(&self, base: Point2, n: f64, name: &str) -> Result<Point2, &'static str> {
        if let Some(at) = self.along_lock(base, n) {
            return Ok(at);
        }
        let there = self.places.sight.and_then(|s| towards(base, s.at, n));
        there.or_else(|| (name != LENGTH).then(|| along(base, n, 0.0))?).ok_or(WHICH_WAY)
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
    fn tap(&mut self, at: Point2) -> String {
        self.tap_at(at, None)
    }

    /// The same, so high over the figure.
    pub(super) fn tap_at(&mut self, at: Point2, high: Option<f64>) -> String {
        if !in_plane(at) || !high.is_none_or(|h| h.abs() <= EXTENT) {
            return TOO_FAR.into();
        }
        let scale = self.places.scale().unwrap_or(1.0 / self.view.px_per_unit);
        self.line.counted = None;
        let square = self.places.deep.and_then(|d| d.square);
        self.places.deep = high.map(|high| Deep { at, high, scale, square });
        // What is typed is exact: no lock draws it aside.
        let axis = self.places.axis.take();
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
        said
    }

    /// Does something for the tool in hand, shows the pointer what it draws now, and says what a notice says of it.
    fn heard(&mut self, run: impl FnOnce(&mut Self)) -> String {
        let (name, before) = (self.current().name, self.last_notice());
        run(self);
        let said = if self.last_notice() == before { String::new() } else { self.done(name, before) };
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
        Point { at, pressure: 0.5, tilt_deg: 0.0, t_ms: self.now_ms, pointer: Pointer::Mouse, mods }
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
        assert_eq!(["3000", "5,6,7", "5<", "<45", "a,b", ",5", "@x", "1:50"].map(read), [None; 8]);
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
