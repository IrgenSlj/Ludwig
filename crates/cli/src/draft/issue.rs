//! `issue BOOK [SHEET_ID...] [--partial]`: pages issued together as one zip on standard output (`ludwig_book::issue`).

use super::fail::{Done, Fail};
use ludwig_book::issue;
use std::io::{self, Write};

const PARTIAL: &str = "--partial";

/// All pages, or those named, each once and in the order of the book. What is not as the model has it refuses the set, a line each; with `--partial` it is written
/// all the same, and the lines go to standard error as well as into the receipt.
pub fn run(args: &[String]) -> Done {
    let (flags, words): (Vec<&String>, Vec<&String>) = args.iter().partition(|a| a.starts_with("--"));
    let ([path, pages @ ..], true) = (words.as_slice(), flags.iter().all(|f| *f == PARTIAL)) else {
        return Err(Fail::usage("issue"));
    };
    let book = super::read(path)?;
    let mut set = issue::pages(&book);
    if let Some(id) = pages.iter().find(|id| !set.iter().any(|page| page.0 == ***id)) {
        return Err(Fail::refused("no_page", format!("no sheet {id:?} to issue")));
    }
    set.retain(|page| pages.is_empty() || pages.iter().any(|id| **id == page.0));
    let book = super::cut(book, &set);
    let mut solids = ludwig_engine::solids::Solids::new(Box::new(ludwig_kernel::SolidKernel::default()));
    solids.follow(&book);
    let built = solids.built(&book, None);
    let lines = |faults: &[issue::Fault]| faults.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
    let file = issue::package(&book, Some(&built), &set, !flags.is_empty()).map_err(|why| {
        let how = if set.is_empty() { String::new() } else { format!("\n{PARTIAL} writes it as it is") };
        Fail::refused("not_as_the_model", lines(&why) + &how)
    })?;
    io::stdout().lock().write_all(&file).map_err(|e| Fail::file(format!("writing the issue: {e}")))?;
    let faults = issue::faults(&book, Some(&built), &set);
    if !faults.is_empty() {
        eprintln!("{}", lines(&faults));
    }
    Ok(())
}
