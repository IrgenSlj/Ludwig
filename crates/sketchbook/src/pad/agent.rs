//! What the person sees of a program that works beside the hand, and how they answer it (N3.7d). The proposal that stands
//! is on the drawing in ochre, with what it would take away or change faded. The panel lists the last ones;
//! a yes there commits the one that stands, and a no goes back to the program with the person's own words.

use super::exchange::{Reader, Word};
use super::plan::Plan;
use super::steps::Steps;
use super::{Pad, PadError, ProposalRefusal};
use crate::scene::Suggested;
use ludwig_book::cache::Cache;
use ludwig_book::edit::{self, History, Stamp};
use ludwig_book::ground;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value, names};
use ludwig_book::keyed::Keyed;
use ludwig_book::model::SheetId;
use ludwig_book::paint::Rgba;
use ludwig_book::view::Viewport;
use ludwig_ops::REST;

/// What a proposal is drawn in: pencil is a proposal, ink is the model. The page's `--ochre-pencil` (`tokens.css`) is the same.
const OCHRE: Rgba = Rgba(0xb886_2bff);
/// How many proposals the panel lists.
const LISTED: usize = 20;
/// The longest answer a program is given, in characters.
const WORDS: usize = 500;

/// How a proposal stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stand {
    /// It waits for the person.
    Open,
    Saved,
    Declined,
    /// Another took its place, or the drawing has changed since.
    Gone,
}

names!(Stand { Open: "open", Saved: "saved", Declined: "declined", Gone: "gone" });

/// One proposal as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub proposal: String,
    pub summary: String,
    /// All its checks passed, so a yes saves it.
    pub ok: bool,
    /// It is of those that matter: the person is asked, unless their key says never ([`Pad::propose_on`]).
    pub asks: bool,
    pub stand: Stand,
    /// What the person said with their no.
    pub words: String,
    /// The sheet it is on.
    pub on: SheetId,
    /// The person asked for it themselves ([`Pad::ask_back`]).
    pub yours: bool,
    /// The person said yes or no to it, though it may not have had to wait for them.
    pub answered: bool,
    /// All can go back to before it.
    pub back: bool,
}

impl ToJson for Said {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field_if(self.yours, "yours", &true)
            .field_if(self.back, "back", &true)
            .field("proposal", &self.proposal)
            .field("summary", &self.summary)
            .field("ok", &self.ok)
            .field("stand", &self.stand)
            .field("on", &self.on.0)
            .field_if(!self.words.is_empty(), "words", &self.words);
    }
}

/// Who the AI window is for: a tab each.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tab {
    /// Nobody: nothing is loaded, asked or sent.
    None,
    /// A model on this computer, to talk to in the window.
    Local,
    /// Another program that drives, and whose proposals the window shows.
    Mcp,
}

names!(Tab { None: "none", Local: "local", Mcp: "mcp" });

/// Which steps of a program wait for the person's yes (N3.8b): by rule, for no model judges it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Ask {
    #[default]
    Each,
    /// What deletes, makes a figure, changes a sheet the person did not open (V146, V157) or is wide (V256).
    Matters,
    /// None: one Undo brings back whatever a step did, a deletion too (V489).
    Never,
}

names!(Ask { Each: "each", Matters: "matters", Never: "never" });

impl Ask {
    /// What a host asks for that has the `person` say yes to each step, or not.
    pub(super) fn of_host(person: bool) -> Self {
        if person { Ask::Each } else { Ask::Matters }
    }
}

/// How a program works beside the person (V510).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Pace {
    /// As large steps as it likes.
    #[default]
    Fast,
    /// One named thing at a time, each handed over as soon as it is ready.
    Together,
}

names!(Pace { Fast: "fast", Together: "together" });

/// What is kept of the AI window between visits (T5): on this computer, so no file brings a key with it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AiKept {
    pub open: bool,
    /// The person's choice; none yet is [`Tab::None`] to them.
    pub tab: Option<Tab>,
    /// The model on this computer they talked to last.
    pub model: Option<String>,
    /// The person's own key; with none the program's host decides.
    pub ask: Option<Ask>,
    pub pace: Pace,
}

impl ToJson for AiKept {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("open", &self.open).field("tab", &self.tab).field("model", &self.model).field("ask", &self.ask);
        o.field_if(self.pace != Pace::Fast, "pace", &self.pace);
    }
}

impl FromJson for AiKept {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            open: f.or("open", false)?,
            tab: f.opt("tab")?,
            model: f.opt("model")?,
            ask: f.opt("ask")?,
            pace: f.or("pace", Pace::Fast)?,
        })
    }
}

/// The AI window as it stands.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AiView {
    pub open: bool,
    pub tab: Option<Tab>,
    /// Which steps wait: the person's key, else what the host of the program asks for.
    pub ask: Ask,
    pub pace: Pace,
    /// A proposal waits for the person's yes or no.
    pub waits: bool,
    /// The sheet the program works on, where another one is open.
    pub away: Option<SheetId>,
    /// The window went along to the program's sheet, and the person's hand has not been on the drawing since.
    pub along: bool,
    /// The program asked for other views while the person is in the middle of a command: they come when it ends.
    pub views: bool,
    /// The program that reads what the person writes, once one has asked something.
    pub program: Option<Reader>,
    /// The last lines between the two, the oldest first.
    pub talk: Vec<Word>,
    /// What the program means to do, for the person to change and start.
    pub plan: Option<Plan>,
    /// Answers to its last line, for the person to press.
    pub choices: Vec<String>,
}

impl ToJson for AiView {
    fn write(&self, out: &mut Out) {
        let away = self.away.as_ref().map(|on| &on.0);
        let mut o = out.obj();
        o.field("open", &self.open).field("tab", &self.tab).field("ask", &self.ask).field("waits", &self.waits);
        o.field("pace", &self.pace);
        o.field_if(away.is_some(), "away", &away)
            .field_if(self.along, "along", &true)
            .field_if(self.views, "views", &true)
            .field_if(self.program.is_some(), "program", &self.program)
            .field_if(!self.talk.is_empty(), "talk", &self.talk)
            .field_if(self.plan.is_some(), "plan", &self.plan)
            .field_if(!self.choices.is_empty(), "choices", &self.choices);
    }
}

/// The two of them at one drawing: the window stays as the person has it, and says where the program works. One key takes them along,
/// so that they see what it does, until their own hand is on the drawing again (V463).
#[derive(Clone, Debug, Default)]
pub(super) struct Along {
    /// The sheet the program works on, once it has chosen one.
    on: Option<SheetId>,
    /// The person asked to go along, and their hand has not been on the drawing since.
    goes: bool,
    /// The sheet the person had open when the window went along: still the only one they opened themselves.
    from: Option<SheetId>,
    /// What was in sight before it went along last, for the part of the window that takes it over ([`Pad::work_in`]).
    pub(super) before: Option<(SheetId, Viewport)>,
    /// The program asked for other views in the middle of something the person draws.
    views: bool,
}

impl Pad {
    pub(super) fn ai_view(&self) -> AiView {
        let away = self.along.on.clone().filter(|on| *on != self.sheet && self.live_sheet(&on.0).is_ok());
        let ask = self.asks_for();
        let waits = self.waiting().is_some_and(|s| ask != Ask::Never || s.yours);
        let along = self.along.from.is_some();
        let (program, talk) = self.exchanged();
        let views = self.along.views && self.amid();
        let (pace, plan, choices) = (self.ai.pace, self.planned.clone(), self.exchange.choices.clone());
        AiView {
            open: self.ai.open,
            tab: self.ai.tab,
            ask,
            pace,
            waits,
            away,
            along,
            views,
            program,
            talk,
            plan,
            choices,
        }
    }

    /// How the person wants a program to work beside them. The window asks it of those that connect alone.
    pub(super) fn pace(&self) -> Pace {
        if self.ai.tab == Some(Tab::Local) { Pace::Fast } else { self.ai.pace }
    }

    /// Whether a program that works together with the person holds its next step back: their hand is in the middle of something.
    pub(super) fn holds_back(&self) -> bool {
        self.pace() == Pace::Together && (self.amid() || !self.recognizer.idle())
    }

    fn asks_for(&self) -> Ask {
        self.ai.ask.unwrap_or(self.host_asks)
    }

    /// The host of the program that asks now has the person say yes to each step, or leaves it to the pad.
    pub(super) fn hosted(&mut self, person: bool) {
        let asks = Ask::of_host(person);
        self.changed.chrome |= self.ai.open && asks != self.host_asks;
        self.host_asks = asks;
    }

    /// The program works on this sheet from now on; with none it is where the person is.
    pub(super) fn works_on(&mut self, sheet: Option<&str>) {
        let on = sheet.map(|on| SheetId(on.to_owned()));
        if self.along.on != on {
            self.along.on = on;
            self.changed.chrome = true;
        }
        if self.along.goes {
            self.go_along();
        }
    }

    /// Has the window go to the program's sheet, if that is another one.
    fn go_along(&mut self) {
        if let Some(on) = self.ai_view().away {
            self.take_along(on);
        }
    }

    fn take_along(&mut self, on: SheetId) {
        self.along.from.get_or_insert_with(|| self.sheet.clone());
        self.along.before = Some((self.sheet.clone(), self.view));
        self.put_down();
        self.turn_to(on);
    }

    /// The program has the window show other views, which the page lays out: this is whether 3D is in hand there and the sheet that
    /// is worked on, and what is absent stays. False in the middle of something the person draws, which would be lost: the window says
    /// that the views wait, and the page asks again when it is done.
    pub(super) fn show_views(&mut self, space: Option<bool>, sheet: Option<&str>) -> Result<bool, PadError> {
        let on = sheet.map(|on| self.live_sheet(on).map(|s| s.id())).transpose()?;
        let set = !self.amid();
        if let Some(space) = space.filter(|_| set) {
            self.in_space = space;
        }
        if let Some(on) = on.filter(|_| set) {
            if on != self.sheet {
                self.take_along(on.clone());
                self.along.before = None; // the page says itself what its other parts show
            }
            self.along.on = Some(on); // it is where it has the window look, no longer on the sheet it read before
        }
        self.along.views = !set;
        self.changed.chrome = true;
        Ok(set)
    }

    /// Whether the person is in the middle of something that they draw, and did not ask to go along all the same.
    fn amid(&self) -> bool {
        !self.along.goes && self.life.current() != REST && self.tool.busy()
    }

    /// The person's hand is on the drawing: the sheet that is open is theirs, and the window stays.
    pub(super) fn hand_on(&mut self) {
        self.along = Along { on: self.along.on.take(), views: self.along.views, ..Along::default() };
    }

    /// The sheet the person opened themselves last.
    pub(super) fn theirs(&self) -> &SheetId {
        self.along.from.as_ref().unwrap_or(&self.sheet)
    }

    /// Opens or shuts the AI window and chooses its tab, model and key; what is absent stays. Whoever waited under another tab
    /// is gone from the window, so what waited is turned down. With `follow` the window goes along with the program.
    pub(super) fn set_ai(
        &mut self,
        open: Option<bool>,
        tab: Option<Tab>,
        model: Option<String>,
        ask: Option<Ask>,
        pace: Option<Pace>,
        follow: Option<bool>,
    ) -> Result<(), PadError> {
        if let Some(follow) = follow {
            self.along.goes = follow;
        }
        if follow == Some(true) {
            self.go_along();
        }
        self.ai_shut = open.map_or(self.ai_shut, |open| !open);
        let left = tab.is_some() && tab != self.ai.tab;
        if left {
            (self.along.on, self.along.views, self.planned) = (None, false, None);
            self.read_whole(false);
        }
        self.ai.open = open.unwrap_or(self.ai.open);
        self.ai.tab = tab.or(self.ai.tab);
        self.ai.model = model.or(self.ai.model.take());
        self.ai.ask = ask.or(self.ai.ask);
        self.ai.pace = pace.unwrap_or(self.ai.pace);
        if pace == Some(Pace::Fast) {
            self.start_plan(); // Fast is not to wait
        }
        self.changed.chrome = true;
        match self.waiting().map(|s| s.proposal.clone()) {
            Some(id) if left => self.answer_proposal(&id, false, ""),
            _ => Ok(()),
        }
    }

    /// The program proposed what now stands: it is listed, and shown from the next [`Pad::show_proposal`] on.
    pub(super) fn list_proposal(&mut self, step: &Steps, on: &str, asks: bool) {
        let Some(p) = self.proposal() else { return };
        let rows = step.rows(|id| self.catalogue.find(id).map_or(id, |e| e.name));
        let on = SheetId(on.to_owned());
        let sheet = self.book.sheet(&on).map_or("", |s| &s.head.name);
        let said = Said {
            proposal: p.id.clone(),
            summary: p.summary(&rows, sheet),
            ok: p.ok(),
            asks,
            stand: Stand::Open,
            words: String::new(),
            on,
            yours: false,
            answered: false,
            back: false,
        };
        self.list(said);
        if self.asks_for() != Ask::Never {
            self.comes_to_person();
        }
        if self.ai.tab != Some(Tab::Local) {
            self.ai.tab = Some(Tab::Mcp);
        }
    }

    /// What a program brings opens the window; shut by the person, it stays so and its key says that something waits.
    pub(super) fn comes_to_person(&mut self) {
        self.ai.open |= !self.ai_shut;
    }

    pub(super) fn list(&mut self, said: Said) {
        if self.said.len() == LISTED {
            self.said.remove(0);
        }
        self.said.push(said);
        self.changed.chrome = true;
    }

    /// The proposal of the program that stands and waits for the person.
    fn waiting(&self) -> Option<&Said> {
        let standing = self.proposal()?;
        self.said.last().filter(|s| s.stand == Stand::Open && s.proposal == standing.id)
    }

    /// The last proposals, the oldest first.
    pub(super) fn said(&self) -> Vec<Said> {
        let open = self.waiting().map(|s| &s.proposal);
        let stands = |s: &Said| match s.stand {
            Stand::Open if open != Some(&s.proposal) => Stand::Gone,
            stand => stand,
        };
        let mut said = self.said.clone();
        for s in &mut said {
            (s.stand, s.back) = (stands(s), self.step_of(&s.proposal).is_some());
        }
        said
    }

    /// The person's yes or no to the proposal `id`. A yes commits it here, so the program finds it done. A no to one that is
    /// drawn already asks them whether all goes back to before it.
    pub(super) fn answer_proposal(&mut self, id: &str, yes: bool, words: &str) -> Result<(), PadError> {
        if self.waiting().is_none_or(|s| s.proposal != id) {
            if let Some(to) = self.step_of(id).filter(|_| !yes && self.waiting().is_none()) {
                return self.ask_back(id, to);
            }
            return Err(PadError::Proposal(ProposalRefusal::Gone));
        }
        if yes {
            self.commit_standing(id)?;
        } else {
            self.proposal = None;
            self.stands(id, Stand::Declined);
        }
        if let Some(s) = self.said.iter_mut().rev().find(|s| s.proposal == id) {
            s.answered = true;
            if !yes {
                s.words = words.trim().chars().take(WORDS).collect();
            }
        }
        Ok(())
    }

    /// Marks how a listed proposal ended.
    pub(super) fn stands(&mut self, id: &str, stand: Stand) {
        if let Some(s) = self.said.iter_mut().rev().find(|s| s.proposal == id) {
            s.stand = stand;
            self.changed.chrome = true;
        }
    }

    /// What the person said no to it with, if they did.
    pub(super) fn declined(&self, id: &str) -> Option<&str> {
        self.said.iter().find(|s| s.proposal == id && s.stand == Stand::Declined).map(|s| &*s.words)
    }

    /// Whether the listed proposal `id` waits for the person. One whose sheet they have left since is on a sheet that is
    /// not open.
    pub(super) fn asks(&self, id: &str) -> bool {
        self.said.iter().any(|s| {
            s.proposal == id
                && match self.asks_for() {
                    _ if s.yours || s.answered => true,
                    Ask::Each => true,
                    Ask::Matters => s.asks || s.on != *self.theirs(),
                    Ask::Never => false,
                }
        })
    }

    /// Whether the program must wait for the person before it commits this one.
    pub(super) fn waits(&self, id: &str) -> bool {
        self.waiting().is_some_and(|s| s.proposal == id && s.ok)
    }

    /// Has the drawing show the proposal that stands, and no other.
    pub(super) fn show_proposal(&mut self) {
        if self.scene.suggested().map(|s| &s.proposal) == self.waiting().map(|s| &s.proposal) {
            return;
        }
        let shown = self.waiting().map(|s| self.suggestion(s));
        self.scene.suggest(shown);
        self.scene.sync(&self.book, &self.sheet, &mut self.cache);
        // A proposal that has gone keeps its line in the panel, without its keys.
        self.changed.chrome = true;
    }

    /// What the proposal would change on the sheet it was made on: the marks it makes or changes, and which it replaces.
    fn suggestion(&self, said: &Said) -> Suggested {
        let (proposal, sheet) = (said.proposal.clone(), said.on.clone());
        let mut shown = Suggested { proposal, sheet, parts: vec![], faded: Keyed::default() };
        let Some(p) = self.proposal() else { return shown };
        let (mut after, mut history) = (self.book.clone(), History::default());
        // It went through once, when it was proposed.
        let done = edit::commit(&mut after, &mut history, p.edits.clone(), Stamp { nonce: 0, at_ms: 0 });
        if let Some(to) = p.to.or(p.back.then(|| self.history.depth().saturating_sub(1))) {
            after = self.before(to);
        }
        let (Ok(()), Some(old), Some(new)) = (done, self.book.sheet(&said.on), after.sheet(&said.on)) else {
            return shown;
        };
        let mut before: Keyed<String, (u32, u32)> = Keyed::default();
        before.extend(old.live().map(|i| (i.meta.id.clone(), (i.meta.version, i.meta.nonce))).collect::<Vec<_>>());
        let mut cache = Cache::default();
        for item in new.live() {
            if before.get(&item.meta.id) == Some(&(item.meta.version, item.meta.nonce)) {
                before.remove(&item.meta.id);
            } else {
                shown.parts.extend(ground::in_ink(&cache.get(&after, &said.on, item).parts, OCHRE));
            }
        }
        // What is left was taken away or is other than it was.
        let left = old.live().filter(|i| before.contains_key(&i.meta.id));
        shown.faded.extend(left.map(|i| (i.meta.id.clone(), ())).collect::<Vec<_>>());
        shown
    }
}
