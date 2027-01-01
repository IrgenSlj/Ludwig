//! What a recipe makes now against what it made before, and both against the project, thing by thing and field by field. What is as it
//! came takes the new one. What a person changed stays, and is told where the recipe changes it as well, unless it is to be taken.

use crate::extrude::laid;
use crate::transform::relay;
use crate::written::told::{Told, told, unlike};
use crate::written::written_as;
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::gone;
use ludwig_book::json::{FromJson, Value};
use ludwig_book::model::{Body, Book, GroupId, Item, ItemId, LayerId, Part, PartId, Path, Place, Sheet, SheetId, View};
use ludwig_book::part::Definition;
use ludwig_book::placed;
use ludwig_sketchbook::tool::catalogue::Came;
use std::collections::{HashMap, HashSet};

/// So many are told one by one.
const TOLD: usize = 8;

/// What a pen has, by what its fields are called in a record.
const PEN: [&str; 9] = ["medium", "size", "dash", "colour", "opacity", "outline", "light", "burn", "rubs"];

/// The ids of a run and those of the same things in the project.
type Names = HashMap<String, String>;

/// What is to be changed, in the order in which it can be: a solid is made of lines that are there.
#[derive(Default)]
struct Found {
    sheets: Vec<Edit>,
    lines: Vec<Edit>,
    solids: Vec<Edit>,
    /// Once every solid is there, for one may be made with another.
    made_of: Vec<Edit>,
    /// The drawings that hold outlines and nothing else, once all is drawn on them.
    outlines: Vec<Edit>,
    gone: Vec<Edit>,
}

pub(super) struct Weighed<'a> {
    book: &'a Book,
    was: &'a Came,
    now: &'a Came,
    /// With the lines that a solid among them is drawn by.
    take: Vec<String>,
    /// The solid that is drawn by a line, both as the project calls them.
    drawn: Names,
    /// Of the first run, and of the second.
    names: [Names; 2],
    /// What the project calls the groups of the second run.
    groups: Names,
    /// What the project has of the second run, in its order.
    made: Vec<String>,
    found: Found,
    /// The things that stay, each once, by its id and its name.
    kept: Vec<(String, String, Why)>,
}

impl<'a> Weighed<'a> {
    /// `pairs` has for each thing of the second run its place among those of the first, which the project calls `made`.
    pub fn new(
        book: &'a Book,
        [was, now]: [&'a Came; 2],
        made: &[String],
        pairs: &[Option<usize>],
        take: &[String],
    ) -> Self {
        let mut names: [Names; 2] = Default::default();
        let first = was.things.iter().zip(made).map(|((_, id), mine)| (id.clone(), mine.clone()));
        names[0].extend(first);
        let mut drawn = Names::new();
        for (_, id) in &was.things {
            let Some(part) = was.book.part(&PartId(id.clone())) else { continue };
            let lines = part.def.drawn().filter_map(|line| names[0].get(&line.0));
            drawn.extend(lines.map(|line| (line.clone(), names[0][id].clone())));
        }
        let of_taken = drawn.iter().filter(|(_, of)| take.contains(of)).map(|(line, _)| line);
        let take: Vec<String> = take.iter().chain(of_taken).cloned().collect();
        let mut groups = Names::new();
        for (pair, (_, id)) in pairs.iter().zip(&now.things) {
            let Some(i) = *pair else {
                names[1].insert(id.clone(), id.clone());
                continue;
            };
            let (mine, first) = (&made[i], &was.things[i].1);
            // What was taken away keeps its id, so it comes again under another.
            let anew = !live(book, mine) && (take.contains(mine) || !live(&was.book, first));
            names[1].insert(id.clone(), if anew { id } else { mine }.clone());
            if let (Some((_, mine)), Some((_, item))) = (line(book, mine), line(&now.book, id))
                && let (Some(mine), Some(group)) = (&mine.tied, &item.tied)
            {
                groups.insert(group.0.clone(), mine.0.clone());
            }
        }
        // What a project has once, as a layer, came of both runs where it was gone.
        let [first, second] = [was, now].map(|came| came.edits.iter().filter_map(added_once).collect::<Vec<_>>());
        names[0].extend(first.iter().map(|id| id.to_string()).zip(second.iter().map(|id| id.to_string())));
        let made = now.things.iter().map(|(_, id)| names[1][id].clone()).collect();
        let mut all =
            Self { book, was, now, take, drawn, names, groups, made, found: Found::default(), kept: Vec::new() };
        if second.len() > first.len() || all.made.iter().any(|id| !live(book, id)) {
            let once = |edit: &&Edit| added_once(edit).is_some() || matches!(edit, Edit::StandView { .. });
            all.found.sheets.extend(now.edits.iter().filter(once).cloned());
        }
        let sets =
            |edit: &&Edit| matches!(edit, Edit::SetLevel { .. } | Edit::SetGrid { .. }) && !was.edits.contains(edit);
        all.found.sheets.extend(now.edits.iter().filter(sets).cloned());
        all
    }

    /// Holds a thing of the project, called `mine`, against the two that are the same thing of the recipe.
    pub fn hold(&mut self, mine: &str, was: &str, now: &str) {
        match [live(self.book, mine), live(&self.was.book, was), live(&self.now.book, now)] {
            [true, true, true] => self.change(mine, was, now),
            [true, true, false] => self.let_go(vec![(mine, was)]),
            [false, _, true] if self.names[1][now] == now => self.add(now),
            [false, true, true] => {
                let (Some(was), Some(now)) = (self.told(0, was), self.told(1, now)) else { return };
                if !self.unlike([(&was, Some(0)), (&now, Some(1))]).is_empty() {
                    self.tell(mine, &now.name, Why::TookAway);
                }
            }
            _ => {}
        }
    }

    /// A thing that the recipe makes now and did not make before.
    pub fn add(&mut self, id: &str) {
        let came = &self.now.book;
        if let Some(sheet) = came.sheet(&SheetId(id.into())).filter(|s| !s.head.meta.deleted) {
            let head = &sheet.head;
            let (id, name) = (sheet.id(), head.name.clone());
            self.found.sheets.push(Edit::AddSheet { id, name, kind: head.kind, anchor: head.anchor.clone() });
            if placed::is_outlines(sheet) {
                self.found.outlines.push(Edit::KeepOutlines { sheet: sheet.id() });
            }
        } else if let Some(part) = came.part(&PartId(id.into())).filter(|p| !p.meta.deleted) {
            let Some(part) = self.renamed(part) else { return };
            let (id, def) = (part.id(), part.def);
            let alone = Definition { with: Vec::new(), ..def.clone() };
            self.found.solids.push(Edit::AddPart { id: id.clone(), def: alone });
            if !def.with.is_empty() {
                self.found.made_of.push(Edit::SetPart { id, def });
            }
        } else if let Some((on, item)) = line(came, id).filter(|(_, item)| !item.meta.deleted) {
            let (sheet, pen) = (self.sheet(on), came.pen(item));
            let Some(item) = self.renamed(item) else { return };
            self.found.lines.extend(added(&sheet, item, pen, &self.groups));
        }
    }

    /// Things that the recipe made and makes no more, by their ids in the project and of the first run. One that a person changed stays,
    /// with all that it is made of.
    pub fn let_go(&mut self, things: Vec<(&str, &str)>) {
        let things: Vec<(&str, &str)> =
            things.into_iter().filter(|(mine, was)| live(self.book, mine) && live(&self.was.book, was)).collect();
        let changed: HashSet<&str> = things
            .iter()
            .filter(|(mine, was)| !self.takes(mine) && self.changed(mine, was))
            .map(|(mine, _)| *mine)
            .collect();
        let part = |id: &str| self.book.part(&PartId(id.into()));
        let (mut stays, mut goes) = (changed.clone(), Vec::new());
        for part in things.iter().filter_map(|(mine, _)| part(mine)) {
            let drawn = || part.def.drawn().map(|line| &*line.0);
            if changed.contains(&*part.meta.id) || drawn().any(|line| changed.contains(line)) {
                stays.extend(drawn().chain([&*part.def.of.0, &*part.meta.id]));
            } else {
                goes.push(part);
            }
        }
        let mut lines = Vec::new();
        for (mine, _) in things.iter().filter(|(mine, _)| !stays.contains(mine) && part(mine).is_none()) {
            if let Some((on, _)) = line(self.book, mine) {
                lines.push(Edit::Delete { sheet: on.id(), id: ItemId((*mine).into()) });
            }
        }
        lines.extend(gone::delete(self.book, &goes, &[&*self.found.made_of, &lines].concat()));
        let goes = |id: &str| lines.iter().any(|e| matches!(e, Edit::Delete { id: gone, .. } if gone.0 == id));
        let empty = |on: &&Sheet| on.own().all(|item| goes(&item.meta.id));
        let sheets = things.iter().filter(|(mine, _)| !stays.contains(mine));
        let sheets = sheets.filter_map(|(mine, _)| self.book.sheet(&SheetId((*mine).into())).filter(empty));
        let sheets: Vec<Edit> = sheets.map(|sheet| Edit::DeleteSheet { sheet: sheet.id() }).collect();
        lines.extend(sheets);
        for (id, _) in things.iter().filter(|(mine, _)| changed.contains(mine)) {
            let Some(mine) = self.mine(id) else { continue };
            self.tell(id, &mine.name, Why::NoMore);
        }
        self.found.gone.extend(lines);
    }

    /// The edits in the order in which they can be made, what there is to say, and what the project has of the run now.
    pub fn done(self) -> (Vec<Edit>, Vec<String>, Vec<String>) {
        let Found { sheets, lines, solids, made_of, outlines, gone } = self.found;
        let mut kept: Vec<String> = self.kept.iter().map(|(id, name, why)| why.said(id, name)).collect();
        if kept.len() > TOLD {
            let more = kept.len() - TOLD;
            kept.truncate(TOLD);
            kept.push(format!("and {more} more that you changed stay as they are"));
        }
        let mut edits = sheets;
        [lines, solids, made_of, outlines, gone].into_iter().for_each(|next| edits.extend(next));
        (edits, kept, self.made)
    }

    /// Why this one stays. Of a line that a solid is drawn by, the solid is told: that is what a person sees.
    fn tell(&mut self, id: &str, name: &str, why: Why) {
        let of = self.drawn.get(id).filter(|of| live(self.book, of) != (why == Why::TookAway));
        let Some((of, told)) = of.and_then(|of| Some((of.clone(), self.mine(of)?.name))) else {
            return self.kept.push((id.into(), name.into(), why));
        };
        let why = if let Why::Changed(_) = why { Why::Changed(vec!["outline".into()]) } else { why };
        match (self.kept.iter_mut().find(|(known, ..)| *known == of), why) {
            (Some((_, _, Why::Changed(all))), Why::Changed(more)) => {
                all.extend(more);
                all.dedup();
            }
            (Some(_), _) => {}
            (None, why) => self.kept.push((of, told, why)),
        }
    }

    fn told(&self, run: usize, id: &str) -> Option<Told> {
        let came = [self.was, self.now][run];
        let among: Vec<&str> = came.things.iter().map(|(_, id)| &**id).collect();
        told(&came.book, id, &among)
    }

    fn mine(&self, id: &str) -> Option<Told> {
        let among: Vec<&str> = self.names[0].values().map(|id| &**id).collect();
        told(self.book, id, &among)
    }

    /// The fields that say another thing in two records, each of a run by its number or of the project. Which lines are tied together is
    /// none of them: that is the group's.
    fn unlike(&self, [(a, of_a), (b, of_b)]: [(&Told, Option<usize>); 2]) -> Vec<String> {
        let named = |id: &str, of: Option<usize>| -> String {
            of.and_then(|run| self.names[run].get(id)).map_or(id, |name| name).to_owned()
        };
        let same = |a: &str, b: &str| a == b || named(a, of_a) == named(b, of_b);
        let mut all = unlike(&a.fields, &b.fields, &same);
        all.retain(|key| key != "group");
        all
    }

    /// Whether a person wants it as the recipe makes it.
    fn takes(&self, mine: &str) -> bool {
        self.take.iter().any(|id| id == mine)
    }

    fn changed(&self, mine: &str, was: &str) -> bool {
        let (Some(mine), Some(was)) = (self.mine(mine), self.told(0, was)) else { return false };
        !self.unlike([(&mine, None), (&was, Some(0))]).is_empty()
    }

    fn change(&mut self, id: &str, was: &str, now: &str) {
        let (Some(mine), Some(old), Some(new)) = (self.mine(id), self.told(0, was), self.told(1, now)) else { return };
        let takes = self.takes(id);
        let goes = self.unlike([(&old, Some(0)), (&new, Some(1))]);
        if goes.is_empty() && !takes {
            return;
        }
        let other = self.unlike([(&mine, None), (&new, Some(1))]);
        let yours = if takes { Vec::new() } else { self.unlike([(&mine, None), (&old, Some(0))]) };
        let (mut clash, fields): (Vec<String>, Vec<String>) =
            other.into_iter().filter(|key| takes || goes.contains(key)).partition(|key| yours.contains(key));
        let mut record = self.names_in(&new.fields);
        let mut fields = fields;
        if let Some(at) = clash.iter().position(|key| key == "places")
            && let Some((rows, all)) = self.places([&mine, &old, &new])
        {
            record.put("places", rows);
            fields.push("places".into());
            if all {
                clash.remove(at);
            }
        }
        if !clash.is_empty() {
            self.tell(id, &mine.name, Why::Changed(clash));
        }
        if fields.is_empty() {
            return;
        }
        if let Some(part) = self.book.part(&PartId(id.into())) {
            // No number is ever given twice.
            let next = [&mine, &new].map(|told| told.fields.get("next_place").and_then(Value::as_f64));
            if let Some(next) = next.into_iter().flatten().reduce(f64::max) {
                record.put("next_place", Value::Uint(next as u64));
                fields.push("next_place".into());
            }
            if let Some(part) = taken::<Part>(written_as(part), &record, &fields) {
                self.found.made_of.push(Edit::SetPart { id: part.id(), def: part.def });
            }
        } else if let Some(sheet) = self.now.book.sheet(&SheetId(now.into())) {
            let id = SheetId(id.into());
            if fields.iter().any(|key| key == "frame")
                && let Some(frame) = ludwig_book::section::zero(sheet)
            {
                self.found.sheets.push(Edit::PlaceSheet { sheet: id.clone(), frame });
            }
            if fields.iter().any(|key| key == "outlines") && placed::is_outlines(sheet) {
                self.found.outlines.push(Edit::KeepOutlines { sheet: id });
            }
        } else if let (Some((on, mine)), Some((_, new))) = (line(self.book, id), line(&self.now.book, now)) {
            let Some(new) = self.renamed(new) else { return };
            match set(&on.id(), mine, &new, &fields) {
                Some(edits) => self.found.lines.extend(edits),
                // No edit gives it another body: it is made anew, in its place.
                None => {
                    self.found.gone.push(Edit::Delete { sheet: on.id(), id: ItemId(id.into()) });
                    self.made.iter_mut().filter(|made| **made == id).for_each(|made| now.clone_into(made));
                    self.names[1].insert(now.into(), now.into());
                    self.add(now);
                }
            }
        }
    }

    /// The places of a solid where a person moved some of them and the recipe moves others, and whether all of its own could be had.
    fn places(&self, records: [&Told; 3]) -> Option<(Value, bool)> {
        let rows = records.map(|told| told.fields.get("places").and_then(Value::as_array));
        let [Some(mine), Some(was), Some(now)] = rows else { return None };
        if mine.len() != was.len() || was.len() != now.len() {
            return None;
        }
        let mut all = true;
        let one = |((mine, was), now): ((&Value, &Value), &Value)| {
            let same = |a: &Value, b: &Value, run: [Option<usize>; 2]| {
                let [a, b] = [a, b].map(|fields| Told { name: String::new(), fields: fields.clone() });
                self.unlike([(&a, run[0]), (&b, run[1])]).is_empty() && a.fields.get("id") == b.fields.get("id")
            };
            if same(was, now, [Some(0), Some(1)]) {
                return mine.clone();
            }
            if same(mine, was, [None, Some(0)]) {
                return self.names_in(now);
            }
            all &= same(mine, now, [None, Some(1)]);
            mine.clone()
        };
        let rows = mine.iter().zip(was).zip(now).map(one).collect();
        Some((Value::Arr(rows), all))
    }

    /// The sheet of the project that is this one of the second run.
    fn sheet(&self, on: &Sheet) -> SheetId {
        self.names[1].get(&*on.head.meta.id).map_or_else(|| on.id(), |id| SheetId(id.clone()))
    }

    /// A thing of the second run with the names that the project has for all that it names.
    fn renamed<T: FromJson + ludwig_book::json::ToJson>(&self, thing: &T) -> Option<T> {
        T::read(&self.names_in(&written_as(thing))).ok()
    }

    fn names_in(&self, v: &Value) -> Value {
        match v {
            Value::Str(s) => Value::Str(self.names[1].get(s).unwrap_or(s).clone()),
            Value::Arr(all) => Value::Arr(all.iter().map(|v| self.names_in(v)).collect()),
            Value::Obj(all) => {
                // What a person reads is no name of a thing.
                let words = |key: &str| matches!(key, "name" | "text");
                let field = |(key, v): &(_, Value)| {
                    let key: &ludwig_book::json::Key = key;
                    (key.clone(), if words(key) { v.clone() } else { self.names_in(v) })
                };
                Value::Obj(all.iter().map(field).collect())
            }
            _ => v.clone(),
        }
    }
}

/// Why a thing is not as the recipe makes it.
#[derive(PartialEq)]
enum Why {
    /// The recipe changes these of it, and so did a person.
    Changed(Vec<String>),
    TookAway,
    /// The recipe makes it no more, and a person changed it.
    NoMore,
}

impl Why {
    fn said(&self, id: &str, name: &str) -> String {
        // A line has no other name than its id.
        let who = if name.ends_with(id) { name.to_owned() } else { format!("{name} {id}") };
        match self {
            Why::Changed(fields) => {
                let those: Vec<String> = fields.iter().map(|key| format!("`{key}`")).collect();
                let those = joined(&those.iter().map(|s| &**s).collect::<Vec<_>>(), ", ");
                let stays = if fields.len() > 1 { "those stay" } else { "that stays" };
                format!("{who}: you changed its {those}, so {stays}; `take` it to have it as the recipe does")
            }
            Why::TookAway => format!("{who}: you took it away, so it stays away; `take` it to have it again"),
            Why::NoMore => format!("{who}: you changed it, so it stays; the recipe makes it no more"),
        }
    }
}

/// The record with these fields of another one.
fn taken<T: FromJson>(mine: Value, other: &Value, fields: &[String]) -> Option<T> {
    let (Value::Obj(mut all), Value::Obj(other)) = (mine, other) else { return None };
    let takes = |key: &str| fields.iter().any(|field| field == key);
    all.retain(|(key, _)| !takes(key));
    all.extend(other.iter().filter(|(key, _)| takes(key)).cloned());
    T::read(&Value::Obj(all)).ok()
}

/// What gives a line these fields of another one; none where its body can't become the other.
fn set(sheet: &SheetId, mine: &Item, new: &Item, fields: &[String]) -> Option<Vec<Edit>> {
    let (on, id) = (|| sheet.clone(), || ItemId(mine.meta.id.clone()));
    let has = |key: &str| fields.iter().any(|field| field == key);
    let mut all = Vec::new();
    if has("layer") {
        let (layer, own) = new.on.as_ref().map(|on| (on.layer.clone(), on.own)).unzip();
        all.push(Edit::Lay { sheet: on(), id: id(), layer, own: own.unwrap_or_default() });
    }
    if PEN.iter().any(|key| has(key)) {
        let pen = taken::<Item>(written_as(mine), &written_as(new), fields)?.pen();
        all.push(Edit::Restyle { sheet: on(), id: id(), pen });
    }
    if has("high") {
        all.push(Edit::Lift { sheet: on(), id: id(), high: new.high });
    }
    let (body, place) = (has("body"), if has("place") { new.place } else { mine.place });
    let placed = || Edit::Place { sheet: on(), id: id(), place };
    match &new.body {
        _ if !body => all.extend(has("place").then(placed)),
        // It goes along with the lines that it measures.
        Body::Dimension(d) if d.on.iter().any(Option::is_some) => {}
        Body::Path(_) => {
            let body = Body::Path(Path::new(laid(new)?, 1.0));
            all.push(relay(sheet, mine, Item { body, place: Place::IDENTITY, ..new.clone() }));
        }
        Body::Hatch(hatch) => {
            all.push(Edit::Recut { sheet: on(), id: id(), hatch: hatch.clone() });
            all.push(placed());
        }
        Body::View(View { scale, mirrored, fit, copy: true, .. }) => {
            all.push(Edit::FitView { sheet: on(), id: id(), fit: fit.clone() });
            all.push(Edit::Resize { sheet: on(), id: id(), scale: *scale, mirrored: *mirrored, place });
        }
        _ => return None,
    }
    Some(all)
}

/// What draws a line that is new in the project.
fn added(sheet: &SheetId, item: Item, pen: ludwig_book::pen::Pen, groups: &Names) -> Vec<Edit> {
    let (on, id) = (|| sheet.clone(), ItemId(item.meta.id.clone()));
    let layer: Option<LayerId> = item.on.map(|on| on.layer);
    let mut all = vec![Edit::Add { sheet: on(), id: id.clone(), pen, layer, body: item.body }];
    if !item.place.is_identity() {
        all.push(Edit::Place { sheet: on(), id: id.clone(), place: item.place });
    }
    if item.high.is_some() {
        all.push(Edit::Lift { sheet: on(), id: id.clone(), high: item.high });
    }
    if let Some(group) = item.tied {
        let group = groups.get(&group.0).map_or(group, |mine| GroupId(mine.clone()));
        all.push(Edit::Tie { sheet: on(), id, group: Some(group) });
    }
    all
}

/// The thing that a project has once and that this edit adds.
fn added_once(edit: &Edit) -> Option<&str> {
    match edit {
        Edit::AddLayer { id, .. } => Some(&id.0),
        Edit::AddLevel { id, .. } => Some(&id.0),
        Edit::AddType { id, .. } => Some(&id.0),
        Edit::AddMaterial { id, .. } => Some(&id.0),
        Edit::AddView { id, .. } => Some(&id.0),
        _ => None,
    }
}

/// A line, a hatch or another item, and the sheet that it lies on.
fn line<'a>(book: &'a Book, id: &str) -> Option<(&'a Sheet, &'a Item)> {
    let id = ItemId(id.into());
    book.sheets.iter().find_map(|sheet| sheet.item(&id).map(|item| (sheet, item)))
}

/// Whether the thing of this id is there, of whatever kind.
fn live(book: &Book, id: &str) -> bool {
    if let Some(part) = book.part(&PartId(id.into())) {
        return !part.meta.deleted;
    }
    match book.sheet(&SheetId(id.into())) {
        Some(sheet) => !sheet.head.meta.deleted,
        None => line(book, id).is_some_and(|(on, item)| !on.head.meta.deleted && !item.meta.deleted),
    }
}
