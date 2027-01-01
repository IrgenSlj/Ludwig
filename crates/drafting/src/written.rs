//! What is drawn, written as the rows that make it again (3.3). What a hand draws left no call, only what stands in the project, so a
//! recipe is kept from that: the lines first, then the solids that are made of them. Nobody has to trust the rows: they are run, and
//! [`Written::proof`] says by name what came out another way.

pub(crate) mod told;

use crate::describe;
use crate::extrude::{self, laid};
use crate::refs::TOL;
use ludwig_book::Vec3;
use ludwig_book::across;
use ludwig_book::chosen;
use ludwig_book::finish::Rim;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, ToJson, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, Book, How, Item, Part, PartId, Sheet, SheetId};
use ludwig_book::part::By;
use ludwig_book::pen::Opacity;
use ludwig_book::placed;
use ludwig_book::places::Pose;
use ludwig_book::section;
use ludwig_book::views::VIEWS;
use ludwig_plane::build::rectangle;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::Cx;

pub(crate) type Fields = Vec<(&'static str, Value)>;

/// The rows, and which of them makes what.
pub(crate) struct Written {
    pub steps: Vec<Value>,
    /// The drawing that they draw on where they name none.
    base: SheetId,
    /// Each thing by its id, and the number of the row that makes it.
    made: Vec<(String, usize)>,
    /// The drawing that the next rows draw on, where that is another one.
    on: Option<Value>,
}

pub(crate) fn record(fields: Fields) -> Value {
    Value::Obj(fields.into_iter().map(|(key, v)| (key.into(), v)).collect())
}

pub(crate) fn text(s: &str) -> Value {
    Value::Str(s.to_owned())
}

fn numbers(all: &[f64]) -> Value {
    // `-0` is no other place than 0.
    Value::Arr(all.iter().map(|n| Value::Float(n + 0.0)).collect())
}

fn point(p: Point2) -> Value {
    numbers(&[p.x, p.y])
}

impl Written {
    /// What a later row calls it.
    fn named(&self, id: &str) -> Value {
        let step = self.made.iter().find(|(known, _)| known == id).map_or(0, |(_, step)| *step);
        Value::Str(["step:", &step.to_string()].concat())
    }

    fn all<'a>(&self, ids: impl Iterator<Item = &'a str>) -> Value {
        Value::Arr(ids.map(|id| self.named(id)).collect())
    }

    fn row(&mut self, id: &str, args: Fields, beside: Fields) {
        let mut row = vec![("row", text(id)), ("args", record(args))];
        row.extend(beside);
        row.extend(self.on.clone().map(|on| ("sheet", on)));
        self.steps.push(record(row));
    }

    /// The row that makes this thing.
    fn makes(&mut self, thing: &str, id: &str, args: Fields, beside: Fields) {
        self.made.push((thing.to_owned(), self.steps.len()));
        self.row(id, args, beside);
    }
}

/// The rows that make these lines that the drawing in hand shows, and these solids with all that they are made of. They draw on the drawing
/// in hand, or where nothing of them is on that, on the one of the first.
pub(crate) fn written(cx: &Cx, items: &[String], parts: &[&Part]) -> Result<Written, String> {
    let here = cx.active().ok_or("there is no drawing in hand")?;
    let mut sheets: Vec<&Sheet> = Vec::new();
    let mut picked = Vec::new();
    for id in items {
        // A view that every project has shows the lines of the others too.
        let (on, id) = across::line_of(here, id).map_or((here.id(), &**id), |(on, id)| (SheetId(on.to_owned()), id));
        let sheet = cx.book.sheet(&on).filter(|sheet| sheet.own().any(|i| i.meta.id == id));
        let sheet = sheet.ok_or_else(|| format!("no item {id} on {}", here.head.name))?;
        picked.push((on, id));
        sheets.push(sheet);
    }
    let parts = needed(cx.book, parts);
    for part in &parts {
        sheets.push(cx.book.sheet(&part.def.of).ok_or("a solid without its drawing")?);
    }
    let base = sheets.iter().find(|sheet| sheet.id() == here.id()).or(sheets.first()).copied().unwrap_or(here);
    sheets.insert(0, base);
    let mut all = Written { steps: Vec::new(), base: base.id(), made: Vec::new(), on: None };
    let mut on = Vec::new();
    for (n, sheet) in sheets.iter().enumerate() {
        if sheets[..n].iter().any(|before| before.id() == sheet.id()) {
            continue;
        }
        all.on = None;
        all.on = opened(&mut all, cx.book, sheet, base)?;
        on.push((*sheet, all.on.clone()));
        let drawn = |id: &String| parts.iter().any(|p| p.def.of == sheet.id() && p.def.drawn().any(|d| d.0 == *id));
        let picked = |id: &String| picked.iter().any(|(on, one)| *on == sheet.id() && one == id);
        let lines: Vec<&Item> = sheet.own().filter(|i| picked(&i.meta.id) || drawn(&i.meta.id)).collect();
        for item in &lines {
            let (row, args) = line(item)?;
            all.makes(&item.meta.id, row, args, beside(cx.book, item));
        }
        lift(&mut all, sheet, &lines);
        tie(&mut all, &lines);
    }
    for part in &parts {
        let (sheet, drawing) =
            on.iter().find(|(sheet, _)| sheet.id() == part.def.of).ok_or("a solid without its drawing")?;
        all.on.clone_from(drawing);
        solid(&mut all, sheet, part)?;
    }
    // A drawing that was put away is none again: it holds what solids are made from, and no list names it.
    for (_, drawing) in on.iter().filter(|(sheet, _)| placed::is_outlines(sheet)) {
        if drawing.is_some() {
            all.on.clone_from(drawing);
            all.row("sheet", vec![("remove", Value::Bool(true))], Vec::new());
        }
    }
    all.on = None;
    say(&mut all, cx.book, &parts);
    Ok(all)
}

/// What a row calls the drawing that it draws on: nothing for the first, its name for a view that every project has, and for
/// one's own the row that makes it.
fn opened(all: &mut Written, book: &Book, sheet: &Sheet, base: &Sheet) -> Result<Option<Value>, String> {
    if sheet.id() == base.id() {
        return Ok(None);
    }
    let stands = VIEWS.iter().find(|view| view.of(book).is_some_and(|s| s.id() == sheet.id()));
    if let Some(view) = stands {
        return Ok(Some(text(view.id)));
    }
    let name = &sheet.head.name;
    let Some(frame) = section::zero(sheet) else { return Err(format!("{name} is no plane in the model")) };
    let id = sheet.id().0;
    all.makes(&id, "work_plane", vec![("name", text(name)), ("frame", written_as(&frame))], Vec::new());
    Ok(Some(all.named(&id)))
}

/// These solids and those they are made with, each after what it needs.
fn needed<'a>(book: &'a Book, parts: &[&Part]) -> Vec<&'a Part> {
    fn add<'a>(book: &'a Book, id: &PartId, all: &mut Vec<&'a Part>) {
        let Some(part) = book.part(id).filter(|p| !all.iter().any(|a| a.meta.id == p.meta.id)) else { return };
        part.def.with.iter().for_each(|with| add(book, &with.part, all));
        all.push(part);
    }
    let mut all = Vec::new();
    parts.iter().for_each(|part| add(book, &part.id(), &mut all));
    all
}

/// The row that draws it.
fn line(item: &Item) -> Result<(&'static str, Fields), String> {
    let no = |what: &str| format!("{}: {what} has no row yet, so it cannot be kept", item.meta.id);
    if let Body::Construction(c) = &item.body {
        let c = c.placed(&item.place);
        return Ok((
            "construction_line",
            vec![("from", point(c.at)), ("to", point(c.at + c.along * 1000.0)), ("one_way", Value::Bool(!c.both))],
        ));
    }
    let path = laid(item).ok_or_else(|| no(chosen::kind(item)))?;
    if let Some(circle) = path.circle() {
        return Ok(("circle", vec![("center", point(circle.center())), ("radius", Value::Float(circle.radius()))]));
    }
    let mut corners = vec![path.start()];
    corners.extend(path.spans().map(|span| span.to()));
    if let [a, _, c, ..] = corners[..]
        && rectangle(a, c, TOL).is_ok_and(|r| r == path)
    {
        return Ok(("rectangle", vec![("corners", Value::Arr(vec![point(a), point(c)]))]));
    }
    let mut arcs = Vec::new();
    for (i, curve) in path.curves().iter().enumerate() {
        match curve {
            Curve::Seg(_) => {}
            Curve::Arc(arc) => {
                arcs.push(record(vec![("end", Value::Uint(i as u64 + 1)), ("through", point(arc.at(0.5)))]));
            }
            _ => return Err(no("a smooth curve")),
        }
    }
    let closed = path.closed();
    corners.truncate(corners.len() - usize::from(closed));
    let refs = ("refs", Value::Arr(corners.into_iter().map(point).collect()));
    if path.curves().len() == 1 && arcs.is_empty() {
        return Ok(("line", vec![refs]));
    }
    let mut args = vec![refs, ("closed", Value::Bool(closed))];
    if !arcs.is_empty() {
        args.push(("arc_ends", Value::Arr(arcs)));
    }
    Ok(("polyline", args))
}

/// The layer a line lies on, and what of its look is its own. The pen is always said: who runs the recipe may have another in hand.
fn beside(book: &Book, item: &Item) -> Fields {
    let on = item.on.as_ref().and_then(|on| Some((book.layer(&on.layer)?, on.own)));
    let own = on.map_or(layer::Own { weight: true, dash: true, colour: true }, |(_, own)| own);
    let (pen, mut look) = (item.pen(), Vec::new());
    if layer::ruled(&item.body) {
        look.push(("pen", written_as(&pen.medium)));
        if own.weight {
            look.push(("weight", Value::Uint(u64::from(layer::weight(pen)))));
        }
        if own.dash {
            look.push(("dash", written_as(&pen.dash)));
        }
    }
    if let Some(colour) = pen.colour.filter(|_| own.colour) {
        look.push(("colour", written_as(&colour)));
    }
    if pen.opacity != Opacity::FULL {
        look.push(("opacity", written_as(&pen.opacity)));
    }
    let layer = on.map(|(layer, _)| ("layer", text(&layer.def.name)));
    layer.into_iter().chain((!look.is_empty()).then(|| ("look", record(look)))).collect()
}

/// A new line takes the height of one that is there where it begins, so all are drawn before any is lifted.
fn lift(all: &mut Written, sheet: &Sheet, lines: &[&Item]) {
    let high = |item: &Item| section::height(sheet, item).unwrap_or(0.0);
    let mut heights: Vec<f64> = Vec::new();
    for item in lines {
        if high(item) != 0.0 && !heights.contains(&high(item)) {
            heights.push(high(item));
        }
    }
    for rise in heights {
        let there = lines.iter().filter(|item| high(item) == rise).map(|item| &*item.meta.id);
        let args = vec![("items", all.all(there)), ("rise", Value::Float(rise))];
        all.row("move", args, Vec::new());
    }
}

/// The groups that two or more of these lines are in.
fn tie(all: &mut Written, lines: &[&Item]) {
    for (n, first) in lines.iter().enumerate() {
        let mates = |item: &&&Item| item.tied.is_some() && item.tied == first.tied;
        if lines[..n].iter().any(|item| mates(&item)) || lines[n..].iter().filter(mates).count() < 2 {
            continue;
        }
        let items = all.all(lines[n..].iter().filter(mates).map(|item| &*item.meta.id));
        all.row("group", vec![("items", items)], Vec::new());
    }
}

/// The row that makes a solid, and those that take others to it.
fn solid(all: &mut Written, sheet: &Sheet, part: &Part) -> Result<(), String> {
    let def = &part.def;
    let How::Depth(depth) = def.how else {
        return Err(format!("{}: a solid that is no extrusion has no row yet, so it cannot be kept", def.name));
    };
    let mut args = vec![
        ("outline", all.named(&def.outline.0)),
        ("depth", Value::Float(depth)),
        ("holes", all.all(def.holes.iter().map(|h| &*h.0))),
        ("name", text(&def.name)),
    ];
    let frame = section::zero(sheet).ok_or("the drawing in hand is no plane in the model")?;
    if !def.halves.is_empty() {
        return Err(format!("{}: one half of a split solid has no row yet, so it cannot be kept", def.name));
    }
    let places: Vec<Pose> = def.places.iter().map(|place| place.pose).collect();
    if places[..] != [Pose::from(&extrude::under((sheet, frame), &def.outline, &def.how))] {
        args.push(("shifts", Value::Arr(places.iter().filter_map(|pose| shift(frame, pose)).collect())));
    }
    all.makes(&part.meta.id, "extrude", args, Vec::new());
    let it = ("part", all.named(&part.meta.id));
    if let Some(shell) = &def.finish.shell {
        let open = Value::Arr(shell.open.iter().map(|end| text(end.word())).collect());
        all.row("shell", vec![it.clone(), ("thick", Value::Float(shell.thick)), ("open", open)], Vec::new());
    }
    for (end, rim) in def.finish.rims() {
        let how = match rim {
            Rim::Round(by) => ("round", Value::Float(by)),
            Rim::Cut(by) => ("cut", Value::Float(by)),
        };
        all.row("rim", vec![it.clone(), ("face", text(end.word())), how], Vec::new());
    }
    for with in &def.with {
        let row = match with.by {
            By::Join => "union",
            By::Cut => "subtract",
            By::Common => "intersect",
        };
        let mut args = vec![it.clone(), ("with", all.all([&*with.part.0].into_iter()))];
        if with.kept {
            args.push(("stays", Value::Bool(true)));
        }
        all.row(row, args, Vec::new());
    }
    Ok(())
}

/// How far a place is from where its drawing lies, along that drawing's own directions, and how it is turned from it.
fn shift(drawing: Frame, pose: &Pose) -> Option<Value> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: at, u: x, v: y }) = (drawing, pose.frame) else {
        return None;
    };
    let along = |by: Vec3| numbers(&[by.dot(u), by.dot(v), by.dot(u.cross(v))]);
    if !pose.mirrored && (x, y) == (u, v) {
        return Some(along(at - origin));
    }
    let mut stands = vec![("at", along(at - origin)), ("u", along(x)), ("v", along(y))];
    stands.extend(pose.mirrored.then_some(("mirrored", Value::Bool(true))));
    Some(record(stands))
}

/// What is said of the solids: once for all of which it is the same.
fn say(all: &mut Written, book: &Book, parts: &[&Part]) {
    let mut same: Vec<(Fields, Vec<&Part>)> = Vec::new();
    for part in parts {
        let said = describe::said(book, &part.def.about);
        match same.iter_mut().find(|(known, _)| *known == said) {
            Some((_, of)) => of.push(part),
            None => same.push((said, vec![part])),
        }
    }
    for (said, of) in same {
        let of = match &of[..] {
            [one] => ("part", all.named(&one.meta.id)),
            _ => ("parts", all.all(of.iter().map(|part| &*part.meta.id))),
        };
        tell(all, vec![of], said);
    }
    for part in parts {
        for (n, place) in part.def.places.iter().enumerate() {
            let of = vec![("part", all.named(&part.meta.id)), ("place", Value::Uint(n as u64))];
            tell(all, of, describe::said(book, &place.about));
        }
    }
}

fn tell(all: &mut Written, mut of: Fields, said: Fields) {
    if !said.is_empty() {
        of.extend(said);
        all.row("describe", of, Vec::new());
    }
}

pub(crate) fn written_as(what: &impl ToJson) -> Value {
    json::from_str(&json::to_string(what)).unwrap_or(Value::Null)
}
