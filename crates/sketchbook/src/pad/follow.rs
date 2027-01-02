//! How the drawings follow the solids: an engine of the host cuts them, and what it says goes into the book. A program's pad has all of them
//! brought up with each change. A window has those in sight ([`Pad::cuts_what_shows`]): one that is opened is cut then, and who reads the
//! book as a whole asks for the rest first ([`Pad::follow_all`]). In a large project nobody waits for what nobody sees.

use super::checks::Tried;
use super::{Effects, Pad};
use ludwig_book::edit::{Followed, Follower, History, Stamp, Views};
use ludwig_book::model::{Book, SheetId};
use ludwig_book::section::{self, Built};
use ludwig_book::sight;
use ludwig_ops::CommandSpec;
use ludwig_ops::table::ludwig::{LAY_OUT, PLACE_VIEW};
use std::collections::HashSet;

/// How much work of an engine a window waits for in one go ([`ludwig_math::effort::Effort`]): a phone is done with it before a hand feels it.
const GO: u32 = 400_000;

/// What a window has in sight beside the drawing in hand.
#[derive(Default)]
pub(super) struct InSight {
    beside: Vec<Option<SheetId>>,
    /// A program reads the book, and all that is on it.
    read: bool,
    /// 3D was in hand after the last call.
    space: bool,
    /// The engine has cut what was in sight since the book was loaded, to the end.
    cut: bool,
}

impl Pad {
    /// Has the views cut by the host from now on, in the step of each change (S1b).
    pub fn follow_with(&mut self, follower: Follower) {
        self.follower = Some(follower);
    }

    /// Has only those views cut that are in sight, as in a window.
    pub fn cuts_what_shows(&mut self) {
        self.shows = Some(InSight::default());
    }

    /// The `nth` view beside the drawing in hand shows this sheet now, or nothing.
    pub fn beside(&mut self, nth: usize, sheet: Option<SheetId>) {
        let Some(InSight { beside, .. }) = &mut self.shows else { return };
        if beside.len() <= nth {
            beside.resize(nth + 1, None);
        }
        beside[nth] = sheet;
    }

    /// Brings up the views behind the solids without a change of the book, as the host's engine has just come. Of a window those in sight, a part
    /// at a time: as long as the effects say that there are more.
    pub fn follow(&mut self) -> Effects {
        self.follows(false)
    }

    /// The same for all views, also those out of sight of a window: someone is to read the book as a whole.
    pub fn follow_all(&mut self) -> Effects {
        self.follows(true)
    }

    fn follows(&mut self, all: bool) -> Effects {
        if let Some(seen) = self.views_in_sight() {
            let views = if all { self.all_views() } else { seen };
            self.brings_up(Views::These(&views, Some(GO)));
            return self.finish_call();
        }
        let stamp = self.stamp();
        if self.cut(Views::All, Some(stamp)).changed {
            self.book_changed();
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.changed.chrome = true;
        }
        self.finish_call()
    }

    /// A drawing of a window comes in sight: the views that show there are cut first, where they are behind. No person changed the book by it.
    pub fn comes_in_sight(&mut self, sheet: &SheetId) {
        if self.views_in_sight().is_some() {
            let views = sight::views(&self.book, [sheet]);
            self.brings_up(Views::These(&views, Some(GO)));
        }
    }

    /// Another book was loaded: none of its views were cut here yet.
    pub(super) fn cuts_afresh(&mut self) {
        if let Some(shows) = &mut self.shows {
            shows.cut = false;
        }
    }

    /// Whether lines of this view are still to come, as a file leaves them out ([`Book::to_saved`]).
    pub(super) fn awaits_lines(&self, sheet: &SheetId) -> bool {
        self.shows.as_ref().is_some_and(|shows| !shows.cut) && self.book.sheet(sheet).is_some_and(section::follows)
    }

    /// Whether a drawing that came in sight since the last call is still behind: [`Pad::follow`] goes on with it.
    pub fn has_more(&self) -> bool {
        self.changed.more
    }

    /// The same for all at once, as in a view of 3D that shows what is drawn.
    pub fn all_come_in_sight(&mut self) {
        if self.views_in_sight().is_some() {
            let views = self.all_views();
            self.brings_up(Views::These(&views, None));
        }
    }

    /// The command looks at drawings that may be out of sight, as it does where it places one: they are brought up before.
    pub(super) fn looks_further(&mut self, cmd: &CommandSpec) {
        if [&PLACE_VIEW, &LAY_OUT].contains(&cmd) {
            self.all_come_in_sight();
        }
    }

    /// A program reads the book, or none does any more. While one does all views are brought up with each change, so that what it read stays.
    pub(super) fn read_whole(&mut self, read: bool) {
        let Some(shows) = self.shows.as_mut().filter(|shows| shows.read != read) else { return };
        shows.read = read;
        if read {
            let views = self.all_views();
            self.brings_up(Views::These(&views, None));
        }
    }

    fn all_views(&self) -> Vec<SheetId> {
        section::views(&self.book).map(|view| view.0.id()).collect()
    }

    /// Brings these up in a window, as no step of anyone's. Only where a solid is another by it is there something to save.
    fn brings_up(&mut self, views: Views) {
        let done = self.cut(views, None);
        if done.changed {
            self.revision += 1;
            self.came = true;
            self.changed.book |= done.solids;
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.changed.chrome = true;
        }
    }

    /// 3D was left since the last call: the drawing in hand is in sight again.
    pub(super) fn leaves_space(&mut self) {
        let Some(shows) = &mut self.shows else { return };
        if std::mem::replace(&mut shows.space, self.in_space) && !self.in_space {
            self.comes_in_sight(&self.sheet.clone());
        }
    }

    /// The views in sight; `None` where all are kept up. While 3D is in hand the window shows the sheet in hand only if it lies beside it.
    fn views_in_sight(&self) -> Option<Vec<SheetId>> {
        let shows = self.shows.as_ref().filter(|shows| !shows.read)?;
        let in_hand = (!self.in_space).then_some(&self.sheet);
        Some(sight::views(&self.book, in_hand.into_iter().chain(shows.beside.iter().flatten())))
    }

    /// Brings up what follows the step made at `stamp`, as a part of it.
    pub(super) fn cut_again(&mut self, stamp: Stamp) {
        match self.views_in_sight() {
            None => self.cut(Views::All, Some(stamp)),
            Some(seen) => self.cut(Views::These(&seen, Some(GO)), Some(stamp)),
        };
    }

    /// With a `step` it is a part of the last one, which was made then.
    fn cut(&mut self, views: Views, step: Option<Stamp>) -> Followed {
        let stamp = step.unwrap_or_else(|| self.stamp());
        let Some(follower) = &mut self.follower else { return Followed::default() };
        let history: Option<&mut History> = step.map(|_| &mut self.history);
        let mut done = follower.follow(&mut self.book, history, views, stamp);
        self.changed.more |= done.more;
        if let Some(shows) = self.shows.as_mut().filter(|_| done.changed || done.more) {
            shows.cut = !done.more;
        }
        if let Some(why) = done.notice.take() {
            self.refuse(why);
        }
        done
    }

    /// Why `to` cannot stand in the book's place: a part of it has no solid that has one now. What the engine leaves open is
    /// a note: a part that had none before, or that it is not there yet to answer. The solids there would be come with it, and
    /// what lies at `points`. A call that touches no part does not ask, unless `asked` to.
    pub(super) fn unbuilt(&mut self, to: &Book, asked: bool, points: &[[f64; 3]]) -> Result<Tried, String> {
        let asks = |_: &&mut Follower| asked || !to.parts.is_empty() && to.made_from() != self.book.made_from();
        let Some(engine) = self.follower.as_mut().filter(asks) else { return Ok(Default::default()) };
        let Some(Built { left, solids, held, apart, .. }) = engine.built(to, points) else {
            let note = Some("not tried as a solid yet: the engine is still loading".into());
            return Ok(Tried { note, ..Tried::default() });
        };
        let mut tried = Tried { solids: Some(solids), held, ..Tried::default() };
        if !left.is_empty() || !apart.is_empty() {
            let was = engine.built(&self.book, &[]).unwrap_or_default();
            if let Some(new) = left.iter().find(|l| !was.left.iter().any(|w| w.part == l.part)) {
                return Err(new.why.clone());
            }
            tried.note = left.first().map(|l| format!("still without a solid, {}", l.why));
            let mut seen: HashSet<_> = was.apart.into_iter().collect();
            for pair in apart {
                if seen.insert(pair.clone()) {
                    tried.missed.push(pair);
                }
            }
        }
        Ok(tried)
    }
}
