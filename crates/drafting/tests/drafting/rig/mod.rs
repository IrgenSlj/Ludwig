//! The rig: a pad session over a sheet with a wall, a beam crossing it and a quarter arc, all exact paths.

pub mod framed;
pub mod line;

use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json;
use ludwig_book::model::{Body, Item, ItemId, Sheet};
use ludwig_drafting::refs::{CurveRef, Curves, Ref, TOL};
use ludwig_plane::path::{Path, Span};
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Button, Mods, Phase, PointerInput};
use ludwig_sketchbook::pad::{Command, Config, Effects, Pad};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Catalogue;

pub struct Rig {
    pub pad: Pad,
    pub t: f64,
    /// The keys held with the pointer.
    pub mods: Mods,
    pub button: Button,
    pub pointer: Pointer,
}

impl Rig {
    /// A pad with a catalogue, its sheet holding a wall and a beam crossing it, and a quarter arc.
    pub fn new(catalogue: Catalogue) -> Self {
        let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
        pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
        let mut book = pad.book().clone();
        let sheet = pad.active_sheet().clone();
        let s = |x: f64, y: f64| pad.viewport().to_sheet(Point2::new(400.0 + x, 300.0 - y));
        let item = |id: &str, start: Point2, span: Span| Edit::Add {
            sheet: sheet.clone(),
            id: ItemId(id.into()),
            pen: pad.style().pen,
            layer: None,
            body: Body::Path(ludwig_book::model::Path::new(Path::new(start, &[span], TOL).unwrap(), 1.0)),
        };
        let (c, r) = (s(100.0, 60.0), s(100.0, 60.0).distance(s(100.0, 0.0)));
        let edits = vec![
            item("wall", s(-200.0, 0.0), Span::Line { to: s(100.0, 0.0) }),
            item("beam", s(-50.0, -150.0), Span::Line { to: s(-50.0, 150.0) }),
            item("arc", s(100.0, 0.0), Span::Arc { center: c, to: Point2::new(c.x + r, c.y), ccw: true }),
        ];
        edit::commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
        pad.command(Command::Load { book: book.to_json() }).unwrap();
        // Each test picks its tool from Select, so a pick never lands on the tool in hand.
        pad.command(Command::Pick { tool: "select".into() }).unwrap();
        pad.take_scene();
        Self { pad, t: 1000.0, mods: Mods::default(), button: Button::Primary, pointer: Pointer::Mouse }
    }

    pub fn ev(&mut self, phase: Phase, at: Point2) -> Effects {
        self.finger(1, phase, at)
    }

    /// The same for one finger of several.
    pub fn finger(&mut self, id: u32, phase: Phase, at: Point2) -> Effects {
        self.t += 16.0;
        let clicks = 0;
        let e = PointerInput {
            phase,
            pointer: self.pointer,
            id,
            button: self.button,
            at,
            pressure: 0.5,
            tilt_deg: 0.0,
            toward_deg: 0.0,
            t_ms: self.t,
            mods: self.mods,
            clicks,
            resting: Default::default(),
        };
        self.pad.handle(&e)
    }

    /// The right button, held this long, ms.
    pub fn right(&mut self, hold_ms: f64) {
        self.right_at(Point2::new(500.0, 300.0), hold_ms);
    }

    pub fn right_at(&mut self, at: Point2, hold_ms: f64) {
        self.button = Button::Secondary;
        self.ev(Phase::Down, at);
        self.t += hold_ms;
        self.pad.tick(self.t);
        self.ev(Phase::Up, at);
        self.button = Button::Primary;
    }

    /// Two fingers tapped on glass, on both sides of this place.
    pub fn two_fingers(&mut self, at: Point2) {
        let was = std::mem::replace(&mut self.pointer, Pointer::Touch);
        let beside = |d: f64| at + ludwig_sketchbook::Vec2::new(d, 0.0);
        for (phase, id, d) in
            [(Phase::Down, 1, -30.0), (Phase::Down, 2, 30.0), (Phase::Up, 1, -30.0), (Phase::Up, 2, 30.0)]
        {
            self.finger(id, phase, beside(d));
        }
        self.pointer = was;
    }

    /// Taps 2 px off a sheet point and lets the series settle.
    pub fn pick(&mut self, p: Point2) {
        let at = self.pad.viewport().to_screen(p) + ludwig_sketchbook::Vec2::new(2.0, -1.5);
        self.ev(Phase::Move, at);
        self.ev(Phase::Down, at);
        self.ev(Phase::Up, at);
        self.t += 700.0;
        self.pad.tick(self.t);
    }

    pub fn cmd(&mut self, text: &str) {
        self.pad.command(json::from_str(text).unwrap()).unwrap();
    }

    /// The keys of 3D, over a view of it.
    pub fn in_3d(&mut self) {
        self.cmd(r#"{"do":"in_view","space":true}"#);
        self.cmd(r#"{"do":"mode","mode":"3d"}"#);
    }

    /// The keys of 2D, over the drawing.
    pub fn in_2d(&mut self) {
        self.cmd(r#"{"do":"in_view","space":false}"#);
        self.cmd(r#"{"do":"mode","mode":"design"}"#);
    }

    pub fn sheet(&self) -> &Sheet {
        self.pad.book().sheet(self.pad.active_sheet()).unwrap()
    }

    pub fn curves(&self) -> Curves {
        Curves::of(self.sheet(), TOL)
    }

    /// The items drawn since the rig was made.
    pub fn drawn(&self) -> Vec<Item> {
        self.sheet().live().filter(|i| !["wall", "beam", "arc"].contains(&i.meta.id.as_str())).cloned().collect()
    }
}

pub fn on(item: &str, span: usize) -> CurveRef {
    CurveRef { item: ItemId(item.into()), span }
}

/// What a program types: the wall's start, where the beam crosses it, the arc's centre, the beam's top end.
pub fn typed() -> Vec<Ref> {
    vec![
        Ref::On(On::End { curve: on("wall", 0), t: 0.0 }),
        Ref::On(On::Intersection { a: on("wall", 0), b: on("beam", 0), t1: 0.5, t2: 0.5 }),
        Ref::On(On::Centre { curve: on("arc", 0) }),
        Ref::On(On::End { curve: on("beam", 0), t: 1.0 }),
    ]
}

/// A path's every coordinate, as bits.
pub fn bits(p: &Path) -> Vec<u64> {
    let mut out = vec![p.start().x.to_bits(), p.start().y.to_bits()];
    for s in p.spans() {
        out.extend([s.to().x.to_bits(), s.to().y.to_bits()]);
        if let Span::Arc { center, .. } = s {
            out.extend([center.x.to_bits(), center.y.to_bits()]);
        }
    }
    out
}

pub fn path(item: &Item) -> &Path {
    let Body::Path(p) = &item.body else { panic!("an exact path, got {:?}", item.body) };
    &p.path
}

impl Rig {
    pub fn take_draft(&mut self) -> Option<Vec<ludwig_book::paint::Part>> {
        self.pad.take_scene().draft.map(|d| d.parts)
    }
}

impl Rig {
    /// Drags from one sheet point to another in eight moves, then lets the series settle.
    pub fn drag(&mut self, from: Point2, to: Point2) {
        let (a, b) = (self.pad.viewport().to_screen(from), self.pad.viewport().to_screen(to));
        self.ev(Phase::Move, a);
        self.ev(Phase::Down, a);
        for i in 1..=8 {
            self.ev(Phase::Move, a + (b - a) * (f64::from(i) / 8.0));
        }
        self.ev(Phase::Up, b);
        self.t += 700.0;
        self.pad.tick(self.t);
    }

    /// Taps right on a sheet point, lets the series settle, and says where the screen's pixels put it.
    pub fn tap(&mut self, p: Point2) -> Point2 {
        let at = self.pad.viewport().to_screen(p);
        self.ev(Phase::Move, at);
        self.ev(Phase::Down, at);
        self.ev(Phase::Up, at);
        self.t += 700.0;
        self.pad.tick(self.t);
        self.pad.viewport().to_sheet(at)
    }

    /// The pointer goes to a sheet point and presses nothing.
    pub fn hover(&mut self, p: Point2) {
        self.ev(Phase::Move, self.pad.viewport().to_screen(p));
    }

    /// A sheet point at screen pixels from the viewport's centre, y up.
    pub fn at(&self, x: f64, y: f64) -> Point2 {
        self.pad.viewport().to_sheet(Point2::new(400.0 + x, 300.0 - y))
    }
}

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}
