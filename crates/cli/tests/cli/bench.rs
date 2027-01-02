//! A pad with our own engine, worked by hand and by call: what the tests of a whole job share.

use ludwig_book::edit::{Stamp, Views};
use ludwig_book::json;
use ludwig_book::model::{Book, Part};
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Phase, PointerInput};
use ludwig_sketchbook::pad::{Command, Config, Pad, Request};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Catalogue;

pub fn pad(engine: bool) -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: String::new(), seed: 7, epoch_ms: 1.7e12, catalogue });
    if engine {
        pad.follow_with(ludwig_engine::cut::follower(Box::new(SolidKernel::default())));
    }
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    call(&mut pad, "new_figure", r#"{"name":"Shop"}"#);
    let figure = pad.book().sheets.last().unwrap().id().0;
    pad.command(Command::Select { sheet: figure }).unwrap();
    pad
}

/// The book as it is once its file was opened and its views were cut.
pub fn opened(text: &str) -> Book {
    let mut book = Book::from_json(text).unwrap();
    let mut follower = ludwig_engine::cut::follower(Box::new(SolidKernel::default()));
    follower.follow(&mut book, None, Views::All, Stamp { nonce: 5, at_ms: 5 });
    book
}

pub fn call(pad: &mut Pad, row: &str, args: &str) {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    pad.propose(ask).unwrap();
    let id = pad.proposal().unwrap().id.clone();
    pad.commit_proposal(pad.revision(), &id).unwrap();
}

pub fn part(pad: &Pad) -> &Part {
    pad.book().parts.iter().rfind(|p| !p.meta.deleted).unwrap()
}

/// A wall of 4000 by 200 by 2700 mm.
pub fn wall(pad: &mut Pad) -> String {
    call(pad, "rectangle", r#"{"corners":[[0,0],[4000,200]]}"#);
    let outline = pad.book().sheets.last().unwrap().live().last().unwrap().meta.id.clone();
    call(pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":2700,"holes":[],"name":"Wall"}}"#));
    part(pad).meta.id.clone()
}

pub fn act(pad: &mut Pad, command: &str) {
    pad.command(json::from_str(command).unwrap()).unwrap();
}

pub fn click(pad: &mut Pad, at: Point2) {
    drag(pad, at, at);
}

/// Presses at one place of the drawing and lets go at the other: from left to right, a window round what is chosen.
pub fn drag(pad: &mut Pad, from: Point2, to: Point2) {
    let steps = [(16.0, Phase::Move, from), (32.0, Phase::Down, from), (48.0, Phase::Move, to), (64.0, Phase::Up, to)];
    steps.into_iter().for_each(|(t_ms, phase, at)| pointer(pad, t_ms, phase, at));
    pad.tick(1000.0);
}

/// The pointer goes over a place of the drawing and presses nothing.
pub fn hover(pad: &mut Pad, at: Point2) {
    pointer(pad, 16.0, Phase::Move, at);
}

fn pointer(pad: &mut Pad, t_ms: f64, phase: Phase, at: Point2) {
    let at = pad.viewport().to_screen(at);
    pad.handle(&PointerInput {
        phase,
        pointer: Pointer::Mouse,
        id: 1,
        button: Default::default(),
        at,
        pressure: 0.5,
        tilt_deg: 0.0,
        toward_deg: 0.0,
        t_ms,
        mods: Default::default(),
        clicks: 0,
        resting: Default::default(),
    });
}
