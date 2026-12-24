//! A list of parts by pick and by call (PLAN K2g): the parts of one role, or all of them, with their size, count and
//! properties, its top left corner where it is put. The sheet keeps which parts and where; the rows are the parts' own
//! ([`ludwig_book::list`]). In the sheet's settings each kind is put on the page or taken off by the same call.

use crate::family::given;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::tool::{picked, target};
use ludwig_book::about::Role;
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::facts::Question;
use ludwig_book::json::{Fields, Value};
use ludwig_book::list::{self, List};
use ludwig_book::model::{Book, Sheet, SheetId};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::PART_LIST, tool, Call::new(call, r#"{"role":"door","at":[20,280]}"#));

/// What a program writes to call `part_list`.
pub(crate) const TAKES: Takes = Takes {
    id: "part_list",
    fields: &[
        fields::ROLE,
        (
            "asks",
            r#"{"type":"object","properties":{"name":{"type":["string","null"]},"number":{"type":["string","null"]},"role":{"type":["string","null"]},"material":{"type":["string","null"],"description":"By its catalogue name, such as LW-CONCRETE."},"layer":{"type":["string","null"]},"level":{"type":["string","null"]},"props":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"to":{"type":["string","number","boolean","null"]}},"required":["name","to"],"additionalProperties":false},"description":"Properties, such as Fire rating, each with what it is to say."}},"additionalProperties":false,"description":"Which parts, where role alone does not say it: each fact with what it is to say, and null where it is to say nothing. A place of a part may answer where its other places do not."}"#,
        ),
        fields::AT,
        fields::REMOVE,
    ],
};

const NOT_PAPER: &str = "a list of parts stands on paper with a size; edit_paper gives a page one";
const NO_PART: &str = "the book has no part to list yet: Extrude makes one";

fn paper<'a>(book: &'a Book, active: &SheetId) -> Result<&'a Sheet, &'static str> {
    let sized = |s: &&Sheet| s.head.anchor.paper_per_unit() == Some(1.0) && s.head.rect.is_some();
    book.sheet(active).filter(sized).ok_or(NOT_PAPER)
}

/// `{"role": role, "at": ref}`: the parts of that role, or without one all of them, listed with the top left corner there,
/// or at the top left of the page. `asks` says more of which parts, as a [`Question`]. The same again moves the list, and
/// `"remove": true` takes it off.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let role = given::<Role>(&f, "role")?.flatten();
        Ok((role, f.opt::<Question>("asks")?, f.opt::<Ref>("at")?, f.or("remove", false)?))
    };
    let (role, asks, at, remove) = read().map_err(|e: ludwig_book::json::Error| e.to_string())?;
    let asked = asks.is_some();
    let of = match asks {
        Some(_) if role.is_some() => return Err("with `asks`, the role is said in it".into()),
        Some(asks) => asks.kept(cx.book),
        None => Question::from(role),
    };
    let sheet = paper(cx.book, cx.sheet)?;
    let was = sheet.head.lists.iter().find(|l| l.of == of).map(|l| l.at);
    let at = match (&at, was) {
        _ if remove => None,
        (Some(at), _) => {
            Some(crate::call::curves(cx).resolve(at, TOL).ok_or("`at` does not resolve on the sheet's curves")?)
        }
        (None, Some(was)) => Some(was),
        // The list itself keeps clear of the edges.
        (None, None) => sheet.head.rect.map(|r| Point2::new(r.min.x, r.max.y)),
    };
    if at == was {
        return Ok(Vec::new());
    }
    if at.is_some() {
        let rows = list::rows(cx.book, &of);
        if asked {
            cx.notes.push(format!("it is headed {}", list::heading(cx.book, &of)));
        }
        cx.notes.push(match rows.len() {
            0 => "it has no part yet".into(),
            2 => "it has one row".into(),
            n => format!("it has {} rows", n - 1),
        });
    }
    Ok(vec![Edit::ListParts { sheet: cx.sheet.clone(), of, at }])
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Lister { which: 0, count: 0, hover: None })
}

/// One pick puts the list on the page; Tab goes from all the parts to those of each role the book has.
struct Lister {
    which: usize,
    count: usize,
    hover: Option<Point2>,
}

impl Lister {
    fn choose(&mut self, at: Point2, keep: bool, cx: &mut Cx) -> Outcome {
        let kinds = list::kinds(cx.book);
        self.count = kinds.len();
        self.which = self.which.checked_rem(self.count).unwrap_or(0);
        let ready = paper(cx.book, cx.sheet)
            .and_then(|sheet| kinds.get(self.which).map(|of| (sheet, of.clone())).ok_or(NO_PART));
        let (sheet, of) = match ready {
            Ok(ready) => ready,
            Err(message) if keep => return Outcome::refusal(message),
            Err(_) => return Outcome::clear(),
        };
        let (curves, hit) = target(at, cx, None, &[]);
        let (at, _) = picked(at, &curves, hit.as_ref());
        if keep {
            return Outcome::commit(vec![Edit::ListParts { sheet: cx.sheet.clone(), of, at: Some(at) }]);
        }
        let mut there = Sheet { head: sheet.head.clone(), items: Vec::new() };
        there.head.lists = vec![List { of, at }];
        let shown = list::items(cx.book, &there);
        let mut parts: Vec<_> = shown.iter().flat_map(|i| Derived::on(cx.book, cx.print(), i).parts).collect();
        parts.extend(hit.map(|s| crate::mark::mark(&s, cx.units_per_px)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Tool for Lister {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => {
                self.hover = None;
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if !matches!(act, Act::Cycle) {
            return Outcome::default();
        }
        self.which += 1;
        self.count = list::kinds(cx.book).len();
        self.which = self.which.checked_rem(self.count).unwrap_or(0);
        self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.which, self.count]), ..Status::default() }
    }

    fn talk(&self, at: &Where) -> Talk {
        let kinds = list::kinds(at.book);
        let names = kinds.iter().map(|k| list::kind(k).to_owned()).collect();
        let talk = Talk::new("Pick where the list\u{2019}s top left corner goes · Tab for one kind of part");
        if kinds.len() > 1 { talk.of(&["role"], "Kind", self.which, names) } else { talk }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
