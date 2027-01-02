//! What a file leaves out, as a cut makes it again when the drawing comes in sight: the lines and hatches of a view that are still as an
//! engine made them. With them a file is three times as long, and so is each save. One stays that a person gave a look, a layer or a mark of
//! its own, and one that anything in the file names, as a dimension on it: found in the text itself, so a new kind of thing that names a
//! line needs no rule here.

use super::records::Less;
use crate::across;
use crate::edit::Looks;
use crate::json::Out;
use crate::model::{Book, Item, Sheet};
use crate::section;
use std::collections::{HashMap, HashSet};

impl Book {
    /// The book as a file keeps it. [`Book::to_json`] is the whole of it, for a reader with no engine to cut with.
    pub fn to_saved(&self) -> String {
        let looks = Looks::of(self);
        let left: Vec<HashSet<&str>> = self.sheets.iter().map(|sheet| left_out(&looks, sheet)).collect();
        let write = |named: &HashSet<&str>| {
            let stays = |left: &HashSet<&str>, i: &Item| {
                let id = i.meta.id.as_str();
                !left.contains(id) || named.contains(id)
            };
            let kept = |(sheet, left)| Less { sheet, items: across::saved(sheet).filter(|i| stays(left, i)).collect() };
            let sheets: Vec<Less> = self.sheets.iter().zip(&left).map(kept).collect();
            let mut out = Out::default();
            self.write_with(&sheets, &mut out);
            out.into_string()
        };
        let text = write(&HashSet::new());
        let asked: HashSet<&str> = left.iter().flatten().copied().collect();
        if asked.is_empty() {
            return text;
        }
        // Views have names in common for their lines. One that occurs more often than lines are kept that are called so is named elsewhere too.
        let mut times: HashMap<&str, usize> = HashMap::new();
        let ids = text.split('"').filter_map(section::names_cut).filter(|id| asked.contains(id));
        ids.for_each(|id| *times.entry(id).or_default() += 1);
        for (sheet, left) in self.sheets.iter().zip(&left) {
            let called = across::saved(sheet).map(|i| i.meta.id.as_str()).filter(|id| !left.contains(id));
            for id in called {
                if let Some(n) = times.get_mut(id) {
                    *n -= 1;
                }
            }
        }
        let named: HashSet<&str> = times.into_iter().filter(|(_, n)| *n > 0).map(|(id, _)| id).collect();
        if named.is_empty() { text } else { write(&named) }
    }
}

/// The ids of what a cut makes again at the same place among what a person drew. New lines go over the highest one of a cut that is there, and new hatches
/// under the lowest, each on from the one before. So where a person drew on the sheet, the lowest line stays of those that lie over all of it, and the highest
/// hatch of those under all of it, which was made first; and so does all of a cut that lies between what they drew.
fn left_out<'a>(looks: &Looks, sheet: &'a Sheet) -> HashSet<&'a str> {
    if !section::follows(sheet) {
        return HashSet::new();
    }
    let own = |i: &Item| !section::is_cut(sheet, i) && !across::is_line(sheet, i);
    let drawn = sheet.items.iter().any(own);
    let run = |items: &mut dyn Iterator<Item = &'a Item>, fills: bool| -> Vec<&'a str> {
        let of = |i: &&Item| section::is_cut(sheet, i) && section::is_fill(i) == fills;
        // What a person drew before the first of them lies on its other side.
        let run: Vec<&Item> = items.skip_while(|i| !of(i)).take_while(|i| !own(i)).filter(of).collect();
        let stays = usize::from(drawn && !run.is_empty());
        run[..run.len() - stays].iter().filter(|i| looks.made(i)).map(|i| i.meta.id.as_str()).collect()
    };
    let lines = run(&mut sheet.items.iter().rev(), false);
    lines.into_iter().chain(run(&mut sheet.items.iter(), true)).collect()
}
