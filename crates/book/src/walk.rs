//! Walks (4.5, CAM4): a kept view that goes along instead of standing still. It names what it goes along, a drawn line or other
//! kept views, and nothing of where that lies: change the line and the walk follows. Its [`crate::eye::Stand`] says how it looks:
//! the lens, how far up or down along a line, the picture. The engine works out where the eye is at each moment.

use crate::Point3;
use crate::eye::EyeId;
use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Anchor, Body, Book, Item, ItemId, Sheet, SheetId};
use crate::placed;
use crate::refused::EditError;
use ludwig_math::vec::Point2;

/// How high the eye is above a line, mm, as of a standing person, and how fast it goes, m a second.
pub const EYE: f64 = 1600.0;
pub const PACE: f64 = 1.4;
const PACES: [f64; 2] = [0.05, 100.0];
/// Higher over a line is a view from the air, and no walk's height was meant so.
const HIGHEST: f64 = 1e6;
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Walk {
    pub by: Rail,
    /// Metres a second.
    pub pace: f64,
}

/// What a walk goes along.
#[derive(Clone, Debug, PartialEq)]
pub enum Rail {
    /// A line drawn on a plan or another plane of the model, from its start, or `back` from its end, the eye so many mm above it.
    Line { on: SheetId, line: ItemId, eye: f64, back: bool },
    /// From where one kept view stands to the next.
    Through(Vec<EyeId>),
}

impl Walk {
    /// At a walk's pace, at the height of a person's eye.
    pub fn along(on: SheetId, line: ItemId) -> Self {
        Self { by: Rail::Line { on, line, eye: EYE, back: false }, pace: PACE }
    }

    pub fn through(eyes: Vec<EyeId>) -> Self {
        Self { by: Rail::Through(eyes), pace: PACE }
    }

    /// Whether `book` can take it as the walk of the view `own`, which was `was`: what it goes along is there, or it was
    /// before and is gone since.
    pub(crate) fn check(&self, book: &Book, own: Option<&EyeId>, was: Option<&Self>) -> Result<(), EditError> {
        let bad = |why| Err(EditError::Invalid(why));
        if !(PACES[0]..=PACES[1]).contains(&self.pace) {
            return bad("a walk goes from 0.05 to 100 m a second");
        }
        match &self.by {
            Rail::Line { eye, .. } if !(0.0..=HIGHEST).contains(eye) => bad("a walk's eye is 0 or more above its line"),
            Rail::Line { on, line, .. } => {
                let had = |w: &Self| matches!(&w.by, Rail::Line { on: o, line: l, .. } if (o, l) == (on, line));
                if was.is_some_and(had) {
                    return Ok(());
                }
                let sheet = book.sheet(on).filter(|s| !s.head.meta.deleted);
                let sheet = sheet.ok_or_else(|| EditError::NoSheet(on.clone()))?;
                let item = sheet.live().find(|i| i.meta.id == line.0).ok_or_else(|| EditError::NoItem(line.clone()))?;
                if !matches!(item.body, Body::Path(_)) {
                    return bad("a walk goes along a line, an arc or a curve");
                }
                if plane(sheet).is_none() {
                    return bad("a walk's line is drawn on a plan or another plane of the model");
                }
                Ok(())
            }
            Rail::Through(eyes) => {
                if !(2..=MOST).contains(&eyes.len()) {
                    return bad("a walk goes through 2 to 200 kept views");
                }
                let had = |id: &EyeId| was.is_some_and(|w| matches!(&w.by, Rail::Through(was) if was.contains(id)));
                for id in eyes.iter().filter(|id| !had(id)) {
                    let eye = book.live_eyes().find(|e| e.id() == *id).ok_or_else(|| EditError::NoEye(id.clone()))?;
                    if own == Some(id) || eye.def.walk.is_some() || !eye.def.stand.perspective {
                        return bad("a walk goes through views in perspective that stand still, not through a walk");
                    }
                }
                Ok(())
            }
        }
    }
}

/// Where a sheet lies in the model; `None` for paper, a block and a sketch over a view.
fn plane(sheet: &Sheet) -> Option<&Frame> {
    match &sheet.head.anchor {
        Anchor::View { frame: frame @ Frame::Plane { .. }, .. } if placed::stands(sheet) => Some(frame),
        _ => None,
    }
}

impl Rail {
    /// The sheet and the line, where it goes along one.
    pub fn line(&self) -> Option<(&SheetId, &ItemId)> {
        match self {
            Self::Line { on, line, .. } => Some((on, line)),
            Self::Through(_) => None,
        }
    }
}

impl Book {
    /// The line a walk goes along, and what puts a point of it in the model; `None` where either is gone.
    pub fn walked(
        &self,
        on: &SheetId,
        line: &ItemId,
    ) -> Option<(&ludwig_plane::path::Path, impl Fn(Point2) -> Point3 + use<>)> {
        let sheet = self.sheet(on).filter(|s| !s.head.meta.deleted)?;
        let item: &Item = sheet.live().find(|i| i.meta.id == line.0)?;
        let Body::Path(drawn) = &item.body else { return None };
        let &Frame::Plane { origin, u, v } = plane(sheet)? else { return None };
        let place = item.place;
        let at = move |p: Point2| {
            let p = place.apply(p);
            origin + u * p.x + v * p.y
        };
        Some((&drawn.path, at))
    }
}

impl ToJson for Walk {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match &self.by {
            Rail::Line { on, line, eye, back } => {
                o.field("on", &on.0).field("line", &line.0);
                o.field_if(*eye != EYE, "eye", eye).field_if(*back, "back", &true);
            }
            Rail::Through(eyes) => {
                let ids: Vec<&String> = eyes.iter().map(|e| &e.0).collect();
                o.field("through", &ids);
            }
        }
        o.field_if(self.pace != PACE, "pace", &self.pace);
    }
}

impl FromJson for Walk {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let by = match f.opt::<Vec<String>>("through")? {
            Some(eyes) => Rail::Through(eyes.into_iter().map(EyeId).collect()),
            None => Rail::Line {
                on: SheetId(f.req("on")?),
                line: ItemId(f.req("line")?),
                eye: f.or("eye", EYE)?,
                back: f.or("back", false)?,
            },
        };
        Ok(Self { by, pace: f.or("pace", PACE)? })
    }
}
