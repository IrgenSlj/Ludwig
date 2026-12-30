//! The lifecycle of commands in one program, as a pure state machine (`docs/COMMANDS.md` "Lifecycle").
//!
//! The machine knows three things: the tool in hand, the current command (the one whose key shows pressed: the
//! tool, an aid just laid, or a running operator), and the aids out on the desk. A host feeds it [`Input`]s and
//! carries out the [`Step`]s it returns, in order. It never sees documents, points or screens, so both programs
//! and the tests run the same rules.
//!
//! The rules:
//! - A new command keeps what is in progress, then takes over. An aid leaves the tool in hand and goes on the
//!   desk, in place of the one that lay there: one at a time. Started while it is out, it comes into view.
//! - Enter keeps what is in progress. With nothing in progress it ends the current aid or operator, and at rest
//!   it repeats the last aid or operator.
//! - A quick secondary click finishes the command in hand and leaves it: what is in progress is kept, then the
//!   program rests in select. At rest the host starts [`Lifecycle::again`], whatever kind it is; so does Enter.
//! - Esc drops what is in progress, or keeps it and ends the command when it is whole as it stands ([`Input::Stop`]). With nothing in progress it removes the current aid, cancels the running
//!   operator, or puts the tool down: the program rests in select ([`REST`]). Esc never removes an aid that is
//!   not current.
//! - A tap on the pressed key of the tool in hand puts it down too ([`Input::Again`]), so a tool runs until Esc,
//!   that tap or another command. The key of the aid that is out takes it off the desk the same way.
//! - An aid taken away by hand (a double tap on its body) leaves the desk; if it was current, the tool is.

use crate::spec::{CommandSpec, Life};
use crate::table::shared;

type Cmd = &'static CommandSpec;

/// The tool a program rests in when a tool is put down: select, which both programs host.
pub static REST: Cmd = &shared::SELECT;

/// What the user did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A command was picked: by key, rail, palette or the agent.
    Start(Cmd),
    /// The operator goes on with what the hand began at rest, so there is nothing to keep first; nobody asked for it by name, and
    /// Enter at rest still starts the one before it.
    Lend(Cmd),
    /// The key of a command was tapped again. For the tool in hand it puts the tool down, for the aid that is out it
    /// takes it away; for anything else it is [`Input::Start`].
    Again(Cmd),
    /// Enter. `busy`: the command in hand has something in progress.
    Enter { busy: bool },
    /// A quick secondary click on an exact drawing: the command in hand is finished and left.
    Finish { busy: bool },
    /// Escape.
    Esc { busy: bool },
    /// Escape while what is in progress is whole as it stands, such as a line of two points: it is kept, and the command ends.
    Stop,
    /// An aid was taken off the desk by hand.
    Removed(Cmd),
    /// The running operator completed by itself.
    Done,
}

/// What the host does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Keep what is in progress: commit it as one undo step.
    Keep,
    /// Drop what is in progress; the document stays as it was.
    Drop,
    /// Take this tool in hand.
    Hand(Cmd),
    /// Start this operator.
    Begin(Cmd),
    /// Run this at once.
    Run(Cmd),
    /// Lay this aid on the desk, in place of the one that is out.
    Lay(Cmd),
    /// Bring this aid, already out, into view.
    Show(Cmd),
    /// Take this aid off the desk.
    Remove(Cmd),
}

/// The steps of one input: at most two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps([Option<Step>; 2]);

impl Steps {
    fn one(s: Step) -> Self {
        Self([Some(s), None])
    }

    fn two(a: Step, b: Step) -> Self {
        Self([Some(a), Some(b)])
    }

    /// `s`, after `Keep` when `keep`.
    fn after_keep(keep: bool, s: Step) -> Self {
        if keep { Self::two(Step::Keep, s) } else { Self::one(s) }
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }

    pub fn iter(&self) -> impl Iterator<Item = Step> + '_ {
        self.0.iter().flatten().copied()
    }
}

impl IntoIterator for Steps {
    type Item = Step;
    type IntoIter = std::iter::Flatten<std::array::IntoIter<Option<Step>, 2>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter().flatten()
    }
}

/// How many of the commands started are remembered.
const LATEST: usize = 6;

/// The state of one program's commands.
#[derive(Clone, Debug)]
pub struct Lifecycle {
    tool: Cmd,
    current: Cmd,
    /// The last aid or operator started, for Enter at rest.
    last: Option<Cmd>,
    /// The last command started that was not [`REST`], for a program at rest.
    again: Option<Cmd>,
    /// Those started, the last one first, each once.
    latest: Vec<Cmd>,
    /// The aid on the desk.
    out: Option<Cmd>,
}

impl Lifecycle {
    /// A session with `tool` in hand and nothing on the desk.
    ///
    /// # Panics
    /// If `tool` is not a tool.
    pub fn new(tool: Cmd) -> Self {
        assert!(tool.life == Life::Tool, "a lifecycle starts with a tool in hand");
        Self { tool, current: tool, last: None, again: (tool != REST).then_some(tool), latest: Vec::new(), out: None }
    }

    /// The tool in hand.
    pub fn tool(&self) -> Cmd {
        self.tool
    }

    /// The command whose key shows pressed.
    pub fn current(&self) -> Cmd {
        self.current
    }

    /// The command that a program at rest starts again: the last tool, aid or operator started.
    pub fn again(&self) -> Option<Cmd> {
        self.again
    }

    /// The commands started, the last one first, each once.
    pub fn latest(&self) -> &[Cmd] {
        &self.latest
    }

    /// The aid on the desk.
    pub fn out(&self) -> Option<Cmd> {
        self.out
    }

    pub fn is_out(&self, aid: &CommandSpec) -> bool {
        self.out.is_some_and(|a| a == aid)
    }

    /// Sets the aid that is out without a command laying it (a desk restored from settings). A current aid no
    /// longer out gives the key back to the tool.
    pub fn restore(&mut self, out: Option<Cmd>) {
        self.out = out.filter(|aid| aid.life == Life::Aid);
        if self.current.life == Life::Aid && !self.is_out(self.current) {
            self.current = self.tool;
        }
    }

    /// One input; the steps the host carries out, in order.
    pub fn step(&mut self, input: Input) -> Steps {
        match input {
            Input::Start(c) => self.start(c),
            Input::Lend(c) => {
                self.current = c;
                Steps::one(Step::Begin(c))
            }
            Input::Again(c) if c.life == Life::Tool && c == self.tool && c == self.current && c != REST => {
                self.rest(Step::Keep)
            }
            Input::Again(c) if self.is_out(c) => self.removed(c),
            Input::Again(c) => self.start(c),
            Input::Enter { busy } => self.enter(busy),
            Input::Finish { busy } => self.finish(busy),
            Input::Esc { busy } => self.esc(busy),
            // Under an aid the line ends and the aid keeps its turn, so that the next Esc puts it away.
            Input::Stop if self.current.life == Life::Tool => self.finish(true),
            Input::Stop => Steps::one(Step::Keep),
            Input::Removed(aid) => self.removed(aid),
            Input::Done => {
                self.current = self.tool;
                Steps::default()
            }
        }
    }

    fn start(&mut self, c: Cmd) -> Steps {
        let running = self.current.life == Life::Operator;
        if c.life != Life::Instant && c != REST {
            self.again = Some(c);
            self.latest.retain(|l| *l != c);
            self.latest.insert(0, c);
            self.latest.truncate(LATEST);
        }
        match c.life {
            Life::Instant => Steps::one(Step::Run(c)),
            Life::Tool => {
                let swap = c != self.tool;
                self.current = c;
                self.tool = c;
                match (swap, running) {
                    (true, _) => Steps::two(Step::Keep, Step::Hand(c)),
                    (false, true) => Steps::one(Step::Keep),
                    (false, false) => Steps::default(),
                }
            }
            Life::Aid => {
                self.current = c;
                self.last = Some(c);
                if self.is_out(c) {
                    Steps::after_keep(running, Step::Show(c))
                } else {
                    self.out = Some(c);
                    Steps::after_keep(running, Step::Lay(c))
                }
            }
            Life::Operator => {
                self.current = c;
                self.last = Some(c);
                Steps::two(Step::Keep, Step::Begin(c))
            }
        }
    }

    fn enter(&mut self, busy: bool) -> Steps {
        match self.current.life {
            Life::Operator => {
                self.current = self.tool;
                Steps::one(Step::Keep)
            }
            _ if busy => Steps::one(Step::Keep),
            Life::Aid => {
                self.current = self.tool;
                Steps::default()
            }
            _ => match self.last {
                Some(last) => self.start(last),
                None => Steps::default(),
            },
        }
    }

    fn finish(&mut self, busy: bool) -> Steps {
        match self.current.life {
            Life::Operator => self.enter(busy),
            Life::Tool if self.tool != REST => self.rest(Step::Keep),
            Life::Tool => Steps::default(),
            _ => {
                self.current = self.tool;
                if busy { Steps::one(Step::Keep) } else { Steps::default() }
            }
        }
    }

    fn esc(&mut self, busy: bool) -> Steps {
        match self.current.life {
            Life::Operator => {
                self.current = self.tool;
                Steps::one(Step::Drop)
            }
            Life::Aid if !busy => {
                let aid = self.current;
                self.current = self.tool;
                self.out = None;
                Steps::one(Step::Remove(aid))
            }
            Life::Tool if !busy && self.tool != REST => self.rest(Step::Drop),
            _ => Steps::one(Step::Drop),
        }
    }

    /// Puts the tool in hand down, after `first` (keep or drop what it holds), and takes up [`REST`].
    fn rest(&mut self, first: Step) -> Steps {
        self.tool = REST;
        self.current = REST;
        Steps::two(first, Step::Hand(REST))
    }

    fn removed(&mut self, aid: Cmd) -> Steps {
        if !self.is_out(aid) {
            return Steps::default();
        }
        self.out = None;
        if self.current == aid {
            self.current = self.tool;
        }
        Steps::one(Step::Remove(aid))
    }
}
