//! The book comes in, whole or what changed of it, and what is asked of it goes out: facts, cuts and the STEP file.

use super::{File, Host, Report};
use ludwig_book::json;
use ludwig_book::least::MadeFrom;
use ludwig_book::least::travel;
use ludwig_book::section::Asked;

impl Host {
    /// Follows the book in `text` (what changed of it is enough, [`ludwig_book::model::Book::travels`]): the parts as JSON, which were built anew,
    /// and the names of the kept views. A book that does not read leaves the solids as they were.
    pub fn follow(&mut self, text: &[u8]) -> Result<String, String> {
        self.read(text)?;
        let anew = std::mem::take(&mut self.anew);
        Ok(json::to_string(&Report { host: self, anew }))
    }

    /// The sections of the book in `text`, cut, and its parts that have no solid, as JSON (`ludwig_book::section::Built`), or what else is asked of it, for
    /// `Built::of_bytes`. The same book again gives the same answer at once.
    pub fn cut(&mut self, text: &[u8]) -> Result<&[u8], String> {
        // A book is one line; what else is asked follows.
        let at = travel::lines(text);
        if at == text.len() {
            self.read(text)?;
            return Ok(self
                .cuts
                .get_or_insert_with(|| json::to_string(&self.solids.built(&self.book, None)))
                .as_bytes());
        }
        let (book, lines) = (&text[..at], &text[at + 1..]);
        self.read(book)?;
        let told = match self.told.take() {
            Some(told) if told.0 == lines => told,
            _ => {
                let asked = std::str::from_utf8(lines).map_err(|e| e.to_string())?;
                let asked = Asked::of_lines(asked).map_err(|e| e.to_string())?;
                let built = self.solids.built(&self.book, Some(&asked));
                // The same question goes on with a view that took more work than it might.
                let whole = asked.views.iter().flatten().all(|id| built.cuts.iter().any(|cut| cut.sheet == *id));
                (if whole { lines.to_vec() } else { Vec::new() }, built.to_bytes())
            }
        };
        Ok(&self.told.insert(told).1)
    }

    /// The solids of the book in `text` as a STEP file made at `when`, as JSON: the file's `text`, and why each part `left` out is.
    pub fn step(&mut self, when: &str, text: &[u8]) -> Result<String, String> {
        self.read(text)?;
        let made = self.solids.step(&self.book, when).map_err(|why| why.detail)?;
        Ok(json::to_string(&File(made)))
    }

    /// A number that is another once it has read another book, by whichever way.
    pub fn reads(&self) -> u32 {
        self.reads
    }

    /// The sign of the book that a change is to be told against ([`ludwig_book::model::Book::travels`]); empty where all of it is wanted.
    pub fn has(&self) -> &MadeFrom {
        self.stood.as_ref().map_or(&self.sign, |(_, sign)| sign)
    }

    fn read(&mut self, text: &[u8]) -> Result<(), String> {
        if self.text == text {
            return Ok(());
        }
        // With the sign of the one that stood it is that one, whoever asks: what is tried on it has other stamps.
        let same = travel::sign(text).is_some_and(|sign| sign == self.has().bytes());
        if same && self.stood.is_none() {
            return Ok(());
        }
        let tried = travel::tried(text) && !same;
        let (on, had) = self.stood.as_ref().map_or((&self.book, &self.sign), |(book, sign)| (book, sign));
        let Some((book, sign)) = on.arrived(had, text).map_err(|e| e.to_string())? else {
            return Err("the change is of another book than the one here".to_owned());
        };
        self.anew.extend(self.solids.follow(&book));
        self.positions = book.parts.iter().enumerate().map(|(i, p)| (p.id(), i)).collect();
        for sight in &mut self.views {
            sight.paint(&book, &self.solids, &self.positions);
            sight.open(&book);
        }
        let was = (std::mem::replace(&mut self.book, book), std::mem::take(&mut self.sign));
        if !tried {
            (self.sign, self.stood) = (sign, None);
        } else if self.stood.is_none() && !was.1.bytes().is_empty() {
            self.stood = Some(was);
        }
        (self.text, self.cuts, self.told) = (text.to_vec(), None, None);
        self.reads = self.reads.wrapping_add(1);
        Ok(())
    }
}
