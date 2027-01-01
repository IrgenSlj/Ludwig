//! Another value for what a recipe made (3.16, V489). The recipe runs twice apart, as it `was` run and as it is run `now`, and each thing
//! of the project is held against the first ([`weigh`]). So nothing has to be written down of what a person changed.

use super::weigh::Weighed;
use super::{Changes, moved, over};
use ludwig_book::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields};
use ludwig_book::model::{Book, PartId, SheetId};
use ludwig_book::used::{UseDef, UseId};
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Came, Over, Rows, Settle};

/// `{"use": "a-12", "values": [{"name": "height", "to": 2800}], "take": ["a-14"]}`: the run is named by any thing that it made.
pub(super) fn again(f: &Fields, cx: &Cx) -> Result<Rows, String> {
    let read = || Ok::<_, Error>((f.req::<String>("use")?, f.opt::<Changes>("values")?, f.or("take", Vec::new())?));
    let (of, changes, take): (_, _, Vec<String>) = read().map_err(|e| e.to_string())?;
    for key in ["name", "at", "degrees", "rise"] {
        if f.get(key).map_err(|e| e.to_string())?.is_some() {
            return Err("a run stays where it is: give `values`, or `take`".into());
        }
    }
    let found = cx.book.live_uses().find(|(used, _)| used.meta.id == of || used.def.made.contains(&of));
    let (used, recipe) = found.ok_or_else(|| format!("no recipe made `{of}`"))?;
    let (id, def) = (used.id(), &recipe.def);
    def.can_run(cx.book)?;
    if let Some(none) = take.iter().find(|id| !used.def.made.contains(id)) {
        return Err(format!("`{none}` is none of what {} made", def.name));
    }
    let mut next = used.def.clone();
    if let Some(changes) = changes {
        changes.to(&mut next.values);
    }
    let runs = [def.steps_at(&used.def.values)?, def.steps_at(&next.values)?];
    if runs[0] == runs[1] && take.is_empty() {
        return Ok(Rows::Try { each: Vec::new(), edits: Vec::new(), proof: None });
    }
    let (on, called) = (next.on.clone(), def.name.clone());
    if cx.book.sheet(&on).is_none_or(|sheet| sheet.head.meta.deleted) {
        return Err(format!("the drawing that {called} was placed on is gone"));
    }
    let over = over(cx.book, def.base, &next)?;
    let settle = Box::new(Changed { id, used: next, base: def.base, called: called.clone(), take });
    Ok(Rows::Again { called, on, runs, over, settle })
}

struct Changed {
    id: UseId,
    /// With its new values, and with what it made before.
    used: UseDef,
    base: Point2,
    called: String,
    take: Vec<String>,
}

impl Settle for Changed {
    fn elsewhere(&mut self, book: &Book, was: &Came) -> Result<Option<Vec<Over>>, String> {
        let pairs = self.used.made.iter().zip(&was.things).map(|(mine, (_, was))| (&**mine, &**was));
        let Some(there) = moved::moved(book, &was.book, &self.used, pairs) else { return Ok(None) };
        self.used = there;
        over(book, self.base, &self.used).map(Some)
    }

    fn edits(self: Box<Self>, book: &Book, [was, now]: [&Came; 2]) -> Result<(Vec<Edit>, Vec<String>), String> {
        let Changed { id, mut used, called, take, .. } = *self;
        if was.things.len() != used.made.len() {
            return Err(format!("{called} no longer makes what it made then: place it anew"));
        }
        let pairs = paired(was, now);
        let mut all = Weighed::new(book, [was, now], &used.made, &pairs, &take);
        for (pair, (_, id)) in pairs.iter().zip(&now.things) {
            match pair {
                Some(i) => all.hold(&used.made[*i], &was.things[*i].1, id),
                None => all.add(id),
            }
        }
        let mut goes = vec![true; used.made.len()];
        pairs.iter().flatten().for_each(|i| goes[*i] = false);
        let gone = (0..used.made.len()).filter(|i| goes[*i]);
        all.let_go(gone.map(|i| (&*used.made[i], &*was.things[i].1)).collect());
        let (mut edits, notes, made) = all.done();
        used.made = made;
        edits.push(Edit::SetUse { id, def: used });
        Ok((edits, notes))
    }
}

/// For each thing of the second run its place among those of the first. Two are the same thing when the same steps lead to them, they are of
/// one kind, and as many of those come before them. So another number of one of them is another number there, and nothing for the rest.
fn paired(was: &Came, now: &Came) -> Vec<Option<usize>> {
    // The ways are few, as a recipe has few steps; the things of one may be thousands.
    let mut ways: Vec<(&[usize], u8, Vec<usize>, usize)> = Vec::new();
    for (i, (path, id)) in was.things.iter().enumerate() {
        let kind = kind(&was.book, id);
        match ways.iter_mut().find(|way| way.0 == &**path && way.1 == kind) {
            Some(way) => way.2.push(i),
            None => ways.push((path, kind, vec![i], 0)),
        }
    }
    let nth = |(path, id): &(Vec<usize>, String)| {
        let kind = kind(&now.book, id);
        let way = ways.iter_mut().find(|way| way.0 == &**path && way.1 == kind)?;
        way.3 += 1;
        way.2.get(way.3 - 1).copied()
    };
    now.things.iter().map(nth).collect()
}

fn kind(book: &Book, id: &str) -> u8 {
    match id {
        id if book.sheet(&SheetId(id.into())).is_some() => 0,
        id if book.part(&PartId(id.into())).is_some() => 1,
        _ => 2,
    }
}
