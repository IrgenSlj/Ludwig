//! A pad driven by recorded input, shared by the pad and tool tests.

use ludwig_book::json;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Button, Mods, Phase, PointerInput, Resting};
use ludwig_sketchbook::pad::{Command, Config, Effects, Pad};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// A pad on an 800×600 canvas with a clock that only moves forward.
pub struct Rig {
    pub pad: Pad,
    pub t: f64,
    pub pointer: Pointer,
    pub mods: Mods,
    /// The system's click count the next press carries (0: none), then cleared.
    pub clicks: u32,
    /// The button the presses are made with.
    pub button: Button,
    /// Where the next press lands among the resting keys, then cleared.
    pub resting: Resting,
    /// How far over the pen is held and which way, as the screen shows it, degrees.
    pub askew: [f64; 2],
}

impl Rig {
    pub fn new() -> Self {
        Self::with(Catalogue::pad())
    }

    /// A rig whose session offers `catalogue`.
    pub fn with(catalogue: Catalogue) -> Self {
        let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
        pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
        pad.take_scene();
        Self {
            pad,
            t: 1000.0,
            pointer: Pointer::Mouse,
            mods: Mods::default(),
            clicks: 0,
            button: Button::Primary,
            resting: Resting::Clear,
            askew: [0.0; 2],
        }
    }

    pub fn ev(&mut self, phase: Phase, id: u32, x: f64, y: f64) -> Effects {
        self.t += 16.0;
        let e = PointerInput {
            phase,
            pointer: self.pointer,
            id,
            button: self.button,
            at: Point2::new(x, y),
            pressure: 0.5,
            tilt_deg: self.askew[0],
            toward_deg: self.askew[1],
            t_ms: self.t,
            mods: self.mods,
            clicks: if phase == Phase::Down { std::mem::take(&mut self.clicks) } else { 0 },
            resting: if phase == Phase::Down { std::mem::take(&mut self.resting) } else { Resting::Clear },
        };
        self.pad.handle(&e)
    }
    pub fn down(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Down, 1, x, y)
    }
    pub fn mv(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Move, 1, x, y)
    }
    pub fn up(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Up, 1, x, y)
    }
    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.down(from.0, from.1);
        for i in 1..=10 {
            let k = f64::from(i) / 10.0;
            self.mv(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
        }
        self.up(to.0, to.1);
    }
    pub fn click(&mut self, x: f64, y: f64) {
        self.down(x, y);
        self.up(x, y);
    }
    /// A secondary click: a two-finger click on a trackpad, or the right button.
    pub fn secondary(&mut self, x: f64, y: f64) {
        self.button = Button::Secondary;
        self.click(x, y);
        self.button = Button::Primary;
    }
    /// The right button, or two fingers on a trackpad, held in place until it brings the value keys.
    pub fn held(&mut self, x: f64, y: f64) {
        self.button = Button::Secondary;
        self.down(x, y);
        self.wait(600.0);
        self.up(x, y);
        self.button = Button::Primary;
    }
    /// A wheel scroll that pans the sheet up by `dy` px.
    pub fn wheel_pan(&mut self, dy: f64) -> Effects {
        self.t += 16.0;
        self.pad.wheel(Point2::new(400.0, 300.0), Point2::new(0.0, dy), Mods::default(), self.t)
    }
    pub fn wait(&mut self, ms: f64) -> Effects {
        self.t += ms;
        self.pad.tick(self.t)
    }
    /// Waits until any tap series has settled: past the gap and the tick's grace.
    pub fn settle(&mut self) -> Effects {
        self.wait(700.0)
    }
    pub fn cmd(&mut self, json: &str) -> Effects {
        self.pad.command(json::from_str(json).unwrap()).unwrap()
    }
    pub fn items(&self) -> usize {
        self.pad.book().sheet(self.pad.active_sheet()).unwrap().live().count()
    }
}
