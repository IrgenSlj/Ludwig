//! What the hand changed since the agent last read the drawing: `since` in an inspection. Without it a model takes the
//! drawing it remembers for the drawing there is, and undoes the person's work.

use crate::effects;
use crate::port::Scope;
use ludwig_book::inspect::Changes;
use ludwig_book::json;
use ludwig_book::model::Book;
use serde_json::{Map, Value};

/// The book as the agent knows it: as last read, or as its own commit left it. Then the one before that commit, until it is told
/// what the commit did.
#[derive(Default)]
pub(crate) struct Told(Option<(u64, u64, Book)>, Option<Book>);

impl Told {
    /// `book` is known from now on, at this scope.
    pub(crate) fn knows(&mut self, scope: &Scope, book: &Book) {
        if !self.at(scope) {
            self.0 = Some((scope.session, scope.revision, book.clone()));
        }
    }

    /// Its own commit made `book` of `before`.
    pub(crate) fn committed(&mut self, scope: &Scope, before: Book, book: &Book) {
        self.knows(scope, book);
        self.1 = Some(before);
    }

    /// What that commit did beyond what was `asked` for; told once.
    pub(crate) fn effects(&mut self, asked: &str) -> Map<String, Value> {
        let before = self.1.take();
        before.zip(self.0.as_ref()).map_or_else(Map::new, |(before, (_, _, after))| effects::of(&before, after, asked))
    }

    /// What `book` holds on the scope's sheet that the agent does not know yet; none on the first read.
    pub(crate) fn since(&self, scope: &Scope, book: &Book) -> Option<Value> {
        let (_, _, known) = self.0.as_ref().filter(|_| !self.at(scope))?;
        let changes = Changes::between(known, book, &scope.sheet);
        let text = (!changes.is_empty()).then(|| json::to_string(&changes))?;
        Some(serde_json::from_str(&text).expect("the pad writes JSON"))
    }

    /// The book as the agent knew it when it made a step at this scope.
    pub(crate) fn then(&self, scope: &Scope) -> Option<&Book> {
        self.0.as_ref().filter(|_| self.at(scope)).map(|(_, _, book)| book)
    }

    fn at(&self, scope: &Scope) -> bool {
        self.0.as_ref().is_some_and(|(session, revision, _)| (*session, *revision) == (scope.session, scope.revision))
    }
}
