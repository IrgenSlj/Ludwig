//! The titles of the views placed on a page (V160): the figure's name and the scale, under what the view shows. A view keeps
//! only whether it has one, so neither can be out of date.

use crate::beside::Made;
use crate::model::{Body, Book, Item, Note, Sheet};
use crate::pen::Size;
use crate::placed;
use crate::scale::ratio;
use crate::{Point2, Vec2};

/// How high the name and the scale are lettered, in mm.
const NAME: f64 = 3.5;
const SCALE: f64 = 2.5;
/// From the lowest line of the view to the top of its name, and from the name to the scale.
const UNDER: f64 = 5.0;
const APART: f64 = 4.0;
/// How far under what a view shows its title reaches.
const REACH: f64 = UNDER + NAME;

/// What the title of a view at 1:`scale` takes up under it, in mm on paper.
pub fn size(name: &str, scale: f64) -> Vec2 {
    let wide = |text: String, height| Note::standing(text, Point2::ORIGIN, height).extent.x;
    Vec2::new(wide(name.to_owned(), NAME) + APART + wide(ratio(scale), SCALE), REACH)
}

/// The titles of the views on `sheet` as items on it, in the order of the views.
pub(crate) fn items(book: &Book, sheet: &Sheet) -> Vec<Item> {
    if !placed::holds_views(&sheet.head.anchor) {
        return Vec::new();
    }
    let titled = sheet.live().filter_map(|item| {
        let Body::View(view) = &item.body else { return None };
        let figure = placed::figure(book, item).filter(|_| view.titled)?;
        let shown = placed::shown(book, figure, view, item.place)?;
        Some((&*figure.head.name, ratio(view.scale), shown.min - Vec2::new(0.0, REACH)))
    });
    let all: Vec<(&str, String, Point2)> = titled.collect();
    let at: Vec<f64> = all.iter().flat_map(|(.., at)| [at.x, at.y]).collect();
    let mut made = Made::new("titled", &at);
    for (name, scale, at) in all {
        let called = Note::standing(name.to_owned(), at, NAME);
        let after = at + Vec2::new(called.extent.x + APART, 0.0);
        made.add(Size::FINE, Body::Note(called), name);
        made.add(Size::FINE, Body::Note(Note::standing(scale.clone(), after, SCALE)), &scale);
    }
    made.out
}
