//! What takes long in a large project is done ahead, a little at a time, while the page goes on: what asks for all the solids finds them ready.

use ludwig_book::least::MadeFrom;
use ludwig_book::model::Book;

use crate::Host;

impl Host {
    /// Takes the book in `text` to make its solids ahead of [`Host::follow`] and [`Host::cut`], a few with each [`Host::grow`].
    pub fn begin(&mut self, text: &[u8]) -> Result<(), String> {
        let came = Book::new("").arrived(&MadeFrom::default(), text).map_err(|e| e.to_string())?;
        self.coming = Some(came.ok_or("it is not all of a book")?.0);
        Ok(())
    }

    /// Makes `many` of them, from the one numbered `from` on; whether there are more.
    pub fn grow(&mut self, from: usize, many: usize) -> bool {
        let more = self.coming.as_ref().is_some_and(|book| self.solids.grow(book, from, many));
        if !more {
            self.coming = None;
        }
        more
    }
}
