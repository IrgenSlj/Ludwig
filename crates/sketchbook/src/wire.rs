//! The bridge to a client across a byte buffer: scene changes as packed little-endian records, commands and
//! chrome as JSON. It is safe Rust and tested natively; `crates/sketchbook-web` only exports it.
//!
//! # Scene records
//!
//! Every field is 4 bytes, so records stay 4-byte aligned. A record is `tag: u32, words: u32` and then `words`
//! words of payload, so a reader can skip a tag it does not know.
//!
//! | Tag | Record | Payload |
//! |---|---|---|
//! | 6 | reset | none: forget everything shown |
//! | 5 | layers | `n`, then per sheet bottom first `sheet, flags, tone, grain: f32, sheen: f32, opacity: f32, below: f32, relief, tooth, light: 3 f32, shift x: f64, shift y: f64, origin x: f64, origin y: f64, shape, over` |
//! | 2 | remove | `handle` |
//! | 1 | upsert | `handle, sheet, origin x: f64, origin y: f64, parts`, then 1 for a hatch, else 0 |
//! | 3 | order | `sheet, n, handles…` |
//! | 4 | draft | `sheet, origin x: f64, origin y: f64, parts, n hidden, handles…` |
//! | 10 | aside | `sheet, origin x: f64, origin y: f64, parts`: more of the draft before it, on another sheet |
//! | 7 | instrument | `code, coats`: a drafting instrument's body in its own mm, to keep until sent again |
//! | 8 | desk | `n`, then per instrument bottom first `code, at x: f64, at y: f64, axis x: f32, axis y: f32, k: f32` |
//! | 9 | over | `n`, then per figure `code, at x: f64, at y: f64, coats` |
//!
//! `parts` is `n`, then per part `kind, rgba, width: f32, runs`, then per run `n` and `n` points as `x: f32,
//! y: f32`. Kinds: 1 ink (one run, non-zero fill), 2 rings (one run per ring, even-odd fill together), 3 lines (one
//! run per segment, stroked at `width`), 4 dots (one run, radius `width`), 5 frame (one closed run, thin dashed
//! stroke), 6 text (a run of three points framing the text, see [`Geom::Text`], a run of its four corners, then
//! `bytes` and that many bytes of UTF-8, padded with zeros to a whole word), 7 lens (one run of its centre, a
//! point on its rim and the point where its thick edge begins inside the rim, `width` its power, the colour its
//! tint), 9 image (a run of its four corners clockwise from the top left, then its hash as `bytes`, like text: the
//! painter lays the stored picture of that hash on the corners, the colour's alpha its opacity), 10 the
//! stretches of one stroke (rings filled together by the non-zero rule, `width` 1 where only what lies on the
//! sheet's paper is shown, else 0), 11 a clip (one closed run: the parts after it show only inside, until one whose
//! run is empty).
//! Kind 15 is what a stick left: after `width`, the side of a cell (f64), 1 where only what lies on the sheet's paper is shown else 0
//! (u32), then `bytes` and the mark as the paint module reads it ([`ludwig_paint::ask`]), which the painter hands on as it is.
//! Kind 12 is a line without end: after `width`, 1 both ways or 0 from its point on (u32), then its point's offset from the
//! record origin and its direction as pairs of f64.
//! Kind 8 is a stroked analytic path. Its payload after `width` is a start point, a closed flag, a count and
//! dash lengths as multiples of width (f32), a span count, and spans. Each span has a kind (0 line, 1 arc,
//! 2 cubic) and its end. An arc adds its centre, radius and signed sweep, a cubic its two control points. Two
//! points bound the full stroke. Path points are pairs of f64 offsets from the record origin, and radius and
//! sweep are f64.
//!
//! A layer's `flags` are 1 trace, 2 dark paper, 4 casts a shadow, 8 covers lower marks, 16 is drawn on. `tone` is the paper as
//! `0xRRGGBBAA` (alpha: the stock's veil). `opacity` applies to paper and tape. `shift` moves the entire layer in
//! sheet units. `shape` is one run, the sheet's outline (empty: it covers the view); `over` carries the tape parts.
//!
//! `coats` is `n`, then per coat `look, parts`. Looks: 1 acrylic, 2 metal, 3 engraving, 4 a mark. A metal part
//! whose first run has four points is a bar, shaded across from its first point to its last; any other metal part
//! is lit as a round. Instrument codes: 1 rule, 2 45° square, 3 30/60° square, 4 drafting head, 5 protractor, 6 template, 7
//! the compass, 8 the quick rule. An instrument's points are its own mm about its origin; the desk places a body
//! at sheet point `at`, its x along unit `axis`, at `k` sheet units per mm. A figure over the desk is in sheet units
//! relative to its `at`. An empty desk or over record clears what was shown.
//!
//! Points are sent relative to the record's origin (an f64 pair, its first point), so sheet coordinates far from
//! zero (a plan in model mm) keep their precision in f32. The painter adds the origin in f64 to the view transform.

use crate::gesture::{Button, Mods, Phase, PointerInput, Resting};
use crate::instrument::Coat;
use crate::pad::{Command, Config, Effects, Pad, Pane, Play, Request, Takes};
use crate::scene::Delta;
use crate::taps::Pointer;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::dry::{Dry, Tool};
use ludwig_book::edit;
use ludwig_book::figures;
use ludwig_book::file::message;
use ludwig_book::format::Texts;
use ludwig_book::hit::Bounds;
use ludwig_book::json::{self, FromJson};
use ludwig_book::least::MadeFrom;
use ludwig_book::model::SheetId;
use ludwig_book::paint::{Geom, Part, Rgba};
use ludwig_book::section::Built;
use ludwig_book::within::Within;
use ludwig_paint::stick::Kind;
use ludwig_plane::curve::Curve;

pub const TAG_UPSERT: u32 = 1;
pub const TAG_REMOVE: u32 = 2;
pub const TAG_ORDER: u32 = 3;
pub const TAG_DRAFT: u32 = 4;
pub const TAG_LAYERS: u32 = 5;
pub const TAG_RESET: u32 = 6;
pub const TAG_INSTRUMENT: u32 = 7;
pub const TAG_DESK: u32 = 8;
pub const TAG_OVER: u32 = 9;
pub const TAG_ASIDE: u32 = 10;

/// Writes one record at a time into a byte buffer.
struct Writer<'a> {
    out: &'a mut Vec<u8>,
    start: usize,
}

impl<'a> Writer<'a> {
    fn record(out: &'a mut Vec<u8>, tag: u32) -> Self {
        out.extend_from_slice(&tag.to_le_bytes());
        let start = out.len();
        out.extend_from_slice(&0u32.to_le_bytes());
        Self { out, start }
    }
    fn u32(&mut self, v: u32) {
        self.out.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f64) {
        self.out.extend_from_slice(&(v as f32).to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.out.extend_from_slice(&v.to_le_bytes());
    }
    fn len(&mut self, n: usize) {
        self.u32(u32::try_from(n).expect("counts fit in u32"));
    }
    fn origin(&mut self, o: Point2) {
        self.f64(o.x);
        self.f64(o.y);
    }
    fn run(&mut self, o: Point2, pts: impl ExactSizeIterator<Item = Point2>) {
        self.len(pts.len());
        for p in pts {
            self.f32(p.x - o.x);
            self.f32(p.y - o.y);
        }
    }
    fn coats(&mut self, o: Point2, coats: &[Coat]) {
        self.len(coats.len());
        for c in coats {
            self.u32(c.look as u32);
            self.parts(o, &c.parts);
        }
    }
    fn pose(&mut self, code: u32, at: Point2, axis: Dir2) {
        self.u32(code);
        self.origin(at);
        self.f32(axis.x());
        self.f32(axis.y());
    }
    /// `bytes`, then the bytes, padded with zeros to a whole word.
    fn bytes(&mut self, b: &[u8]) {
        self.len(b.len());
        self.out.extend_from_slice(b);
        self.out.resize(self.out.len() + (4 - b.len() % 4) % 4, 0);
    }
    fn way<const N: usize>(&mut self, way: impl ExactSizeIterator<Item = [f32; N]>) {
        self.len(way.len());
        way.flatten().for_each(|v| self.u32(v.to_bits()));
    }

    fn dry(&mut self, dry: &Dry, colour: Rgba) {
        self.f64(dry.cell);
        self.u32(u32::from(dry.cut));
        self.u32(dry.on);
        let each = match dry.tool {
            Tool::Stick(Kind::Spray) => 6,
            Tool::Stick(_) => 3,
            Tool::Wet(_) => 4,
        };
        let words = 5 + dry.ways.iter().map(|way| 1 + each * way.len()).sum::<usize>();
        let words = words + 1 + dry.spares.iter().map(|ring| 1 + 2 * ring.len()).sum::<usize>();
        self.len(4 * words);
        let (wide, colour) = (dry.cells_wide().to_bits(), colour.0 >> 8);
        match dry.tool {
            Tool::Stick(kind) => {
                [kind as u32, wide, dry.worth.to_bits(), colour].into_iter().for_each(|v| self.u32(v));
                self.len(dry.ways.len());
                if kind == Kind::Spray {
                    dry.puffs().for_each(|way| self.way(way));
                } else {
                    dry.touches().for_each(|way| self.way(way));
                }
            }
            Tool::Wet(began) => {
                [wide, colour].into_iter().for_each(|v| self.u32(v));
                self.f64(began);
                self.len(dry.ways.len());
                dry.dabs().for_each(|way| self.way(way));
            }
        }
        self.len(dry.spares.len());
        for ring in dry.kept_off() {
            self.len(ring.len());
            ring.flatten().for_each(|v| self.u32(v.to_bits()));
        }
    }

    fn parts(&mut self, o: Point2, parts: &[Part]) {
        self.len(parts.len());
        for part in parts {
            let (kind, width) = kind(&part.geom);
            self.u32(kind);
            self.u32(part.colour.0);
            self.f32(width);
            match &part.geom {
                Geom::Ink(p) | Geom::Frame(p) | Geom::Clip(p) | Geom::Dots { at: p, .. } => {
                    self.u32(1);
                    self.run(o, p.iter().copied());
                }
                Geom::Press(_) | Geom::Lit(_) => self.u32(0),
                Geom::Dry(dry) => self.dry(dry, part.colour),
                Geom::Lens { c, r, edge, .. } => {
                    self.u32(1);
                    self.run(o, [*c, *c + Vec2::new(*r, 0.0), *c + Vec2::new(*r - *edge, 0.0)].into_iter());
                }
                Geom::Path { path, place, dash, .. } => {
                    let relative = |p: Point2| Point2::ORIGIN + (place.apply(p) - o);
                    self.origin(relative(path.start()));
                    self.u32(u32::from(path.closed()));
                    let length = path.curves().iter().map(|c| c.length()).sum::<f64>() * place.scale();
                    let pattern = ludwig_book::dash::stroked(*dash, width, length);
                    self.len(pattern.len());
                    for &step in &pattern {
                        self.f32(step);
                    }
                    let pieces = |c: &Curve| if let Curve::Free(f) = c { f.cubics().len() } else { 1 };
                    self.len(path.curves().iter().map(pieces).sum());
                    for curve in path.curves() {
                        match curve {
                            Curve::Seg(s) => {
                                self.u32(0);
                                self.origin(relative(s.b()));
                            }
                            Curve::Arc(a) => {
                                self.u32(1);
                                self.origin(relative(a.end()));
                                self.origin(relative(a.center()));
                                self.f64(a.radius() * place.scale());
                                self.f64(a.sweep());
                            }
                            Curve::Free(f) => {
                                for [a, b, to] in f.cubics() {
                                    self.u32(2);
                                    [to, a, b].into_iter().for_each(|p| self.origin(relative(p)));
                                }
                            }
                            Curve::Circle(_) => unreachable!("a path has a circle as two arcs"),
                        }
                    }
                    let b = ludwig_book::hit::Bounds::of(part.points()).expect("a path has points").grow(width * 0.5);
                    self.origin(Point2::ORIGIN + (b.min - o));
                    self.origin(Point2::ORIGIN + (b.max - o));
                }
                Geom::Endless { at, along, both } => {
                    self.u32(u32::from(*both));
                    self.origin(Point2::ORIGIN + (*at - o));
                    self.origin(Point2::ORIGIN + *along);
                }
                Geom::Rings(rings) | Geom::Stretches { rings, .. } => {
                    self.len(rings.len());
                    for r in rings {
                        self.run(o, r.iter().copied());
                    }
                }
                Geom::Lines { segs, .. } => {
                    self.len(segs.len());
                    for s in segs {
                        self.run(o, s.iter().copied());
                    }
                }
                Geom::Text { frame, corners, text } => {
                    self.u32(2);
                    self.run(o, frame.iter().copied());
                    self.run(o, corners.iter().copied());
                    self.bytes(text.as_bytes());
                }
                Geom::Image { corners, hash } => {
                    self.u32(1);
                    self.run(o, corners.iter().copied());
                    self.bytes(hash.as_bytes());
                }
            }
        }
    }
}

impl Drop for Writer<'_> {
    fn drop(&mut self) {
        let words = u32::try_from((self.out.len() - self.start - 4) / 4).expect("records fit in u32 words");
        self.out[self.start..self.start + 4].copy_from_slice(&words.to_le_bytes());
    }
}

fn origin_of(parts: &[Part]) -> Point2 {
    parts.iter().find_map(|p| p.points().next()).unwrap_or_default()
}

/// Appends a scene delta as records.
pub fn encode(delta: &Delta, out: &mut Vec<u8>) {
    if delta.reset {
        drop(Writer::record(out, TAG_RESET));
    }
    if let Some(layers) = &delta.layers {
        let mut w = Writer::record(out, TAG_LAYERS);
        w.len(layers.len());
        for l in layers {
            let g = &l.ground;
            w.u32(l.sheet);
            let flags = [l.trace, g.dark, g.shadow, l.covers, l.in_hand, l.thin];
            w.u32(flags.into_iter().rev().fold(0, |all, on| all << 1 | u32::from(on)));
            w.u32(g.tone.0);
            w.f32(g.grain);
            w.f32(g.sheen);
            w.f32(l.opacity);
            w.f32(l.below);
            w.u32(l.relief);
            w.u32(l.tooth);
            l.light.into_iter().for_each(|v| w.f32(f64::from(v)));
            w.f64(l.shift.x);
            w.f64(l.shift.y);
            let o = g.shape.first().copied().unwrap_or_default();
            w.origin(o);
            w.run(o, g.shape.iter().copied());
            w.parts(o, &g.over);
        }
    }
    for &h in &delta.removes {
        Writer::record(out, TAG_REMOVE).u32(h);
    }
    for up in &delta.upserts {
        let o = origin_of(&up.parts);
        let mut w = Writer::record(out, TAG_UPSERT);
        w.u32(up.handle);
        w.u32(up.sheet);
        w.origin(o);
        w.parts(o, &up.parts);
        w.u32(u32::from(up.hatch));
    }
    for (sheet, order) in &delta.orders {
        let mut w = Writer::record(out, TAG_ORDER);
        w.u32(*sheet);
        w.len(order.len());
        order.iter().for_each(|&h| w.u32(h));
    }
    if let Some(d) = &delta.draft {
        let o = origin_of(&d.parts);
        let mut w = Writer::record(out, TAG_DRAFT);
        w.u32(d.sheet);
        w.origin(o);
        w.parts(o, &d.parts);
        w.len(d.hidden.len());
        d.hidden.iter().for_each(|&h| w.u32(h));
    }
    for (sheet, parts) in &delta.aside {
        let o = origin_of(parts);
        let mut w = Writer::record(out, TAG_ASIDE);
        w.u32(*sheet);
        w.origin(o);
        w.parts(o, parts);
    }
    for (code, coats) in &delta.instruments {
        let mut w = Writer::record(out, TAG_INSTRUMENT);
        w.u32(*code);
        w.coats(Point2::default(), coats);
    }
    if let Some(desk) = &delta.desk {
        let mut w = Writer::record(out, TAG_DESK);
        w.len(desk.len());
        for p in desk {
            w.pose(p.code, p.at, p.axis);
            w.f32(p.k);
        }
    }
    if let Some(over) = &delta.over {
        let mut w = Writer::record(out, TAG_OVER);
        w.len(over.len());
        for s in over {
            w.u32(s.code);
            w.origin(s.at);
            w.coats(s.at, &s.coats);
        }
    }
}

/// Pointer input as plain numbers, the way a client passes it across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawInput {
    /// 0 down, 1 move, 2 up, 3 cancel.
    pub phase: u32,
    /// 0 mouse, 1 pen, 2 touch.
    pub pointer: u32,
    pub id: u32,
    /// 0 primary, 1 middle, 2 secondary, 3 eraser end.
    pub button: u32,
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub tilt_deg: f64,
    pub toward_deg: f64,
    pub t_ms: f64,
    /// 1 shift, 2 alt, 4 ctrl.
    pub mods: u32,
    /// For a press, the system's click count (0 when the client has none).
    pub clicks: u32,
    /// For a press, 0 clear of the resting keys, 1 near a resting group, 2 on a resting key.
    pub resting: u32,
}

impl RawInput {
    /// The input, or `None` for a code out of range or a non-finite number.
    pub fn decode(&self) -> Option<PointerInput> {
        let phase = [Phase::Down, Phase::Move, Phase::Up, Phase::Cancel].get(self.phase as usize).copied()?;
        let pointer = [Pointer::Mouse, Pointer::Pen, Pointer::Touch].get(self.pointer as usize).copied()?;
        let button =
            [Button::Primary, Button::Middle, Button::Secondary, Button::Eraser].get(self.button as usize).copied()?;
        let resting = [Resting::Clear, Resting::Near, Resting::On].get(self.resting as usize).copied()?;
        let nums = [self.x, self.y, self.pressure, self.tilt_deg, self.toward_deg, self.t_ms];
        if !nums.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(PointerInput {
            phase,
            pointer,
            id: self.id,
            button,
            at: Point2::new(self.x, self.y),
            pressure: self.pressure.within(0.0, 1.0),
            tilt_deg: self.tilt_deg,
            toward_deg: self.toward_deg,
            t_ms: self.t_ms,
            mods: Mods::from_bits(self.mods),
            clicks: self.clicks,
            resting,
        })
    }
}

/// A pad and its exchange buffer. Every output replaces the buffer's contents; a client reads the buffer's address
/// again after each call, since it may have moved.
pub struct Bridge {
    pad: Pad,
    /// The other 2D views in the window, by the number the page gives each (W3).
    panes: Vec<Pane>,
    /// What is being played, once a script is given.
    play: Option<Play>,
    /// The sheets as the last save wrote them.
    texts: Texts,
    io: Vec<u8>,
}

/// Four views at most share a window, and one of them is the pad's own; one more is only for pictures, out of sight.
const MOST_PANES: usize = 4;

/// The bit beside those of [`Mods`] that says a mouse's wheel made the scroll, notch by notch (`apps/pad/scroll.js`).
const NOTCHED: u32 = 8;

/// Returned by [`Bridge::command`] for a refused command; the reason is in the buffer.
pub const REFUSED: u32 = 1 << 31;

impl Bridge {
    pub fn new(config: Config) -> Self {
        Self { pad: Pad::new(config), panes: Vec::new(), play: None, texts: Texts::default(), io: vec![0; 64 * 1024] }
    }

    pub fn pad(&self) -> &Pad {
        &self.pad
    }

    /// The buffer, at least `n` bytes long, for the client to write a command or book into.
    pub fn reserve(&mut self, n: usize) -> &mut [u8] {
        if self.io.len() < n {
            self.io.resize(n, 0);
        }
        &mut self.io
    }

    pub fn buffer(&self) -> &[u8] {
        &self.io
    }

    /// The first `len` bytes of the buffer as text.
    fn text(&self, len: usize) -> Result<&str, String> {
        let bytes = self.io.get(..len).ok_or_else(|| "the input is longer than the buffer".to_owned())?;
        std::str::from_utf8(bytes).map_err(|_| "the input is not UTF-8".to_owned())
    }

    fn put(&mut self, bytes: &[u8]) -> u32 {
        self.io.clear();
        self.io.extend_from_slice(bytes);
        u32::try_from(bytes.len()).expect("outputs fit in u32")
    }

    /// One pointer event; returns [`Effects::bits`], or 0 for malformed input.
    pub fn input(&mut self, raw: RawInput) -> u32 {
        raw.decode().map_or(0, |e| self.pad.handle(&e).bits())
    }

    pub fn wheel(&mut self, x: f64, y: f64, dx: f64, dy: f64, mods: u32, t_ms: f64) -> u32 {
        if ![x, y, dx, dy, t_ms].iter().all(|v| v.is_finite()) {
            return 0;
        }
        let (at, delta, keys) = (Point2::new(x, y), Point2::new(dx, dy), Mods::from_bits(mods));
        let notch = mods & NOTCHED != 0;
        if notch { self.pad.notch(at, delta, keys, t_ms) } else { self.pad.wheel(at, delta, keys, t_ms) }.bits()
    }

    /// The time at which the next command or call comes, see [`Pad::now`].
    pub fn now(&mut self, t_ms: f64) -> u32 {
        if t_ms.is_finite() {
            self.pad.now(t_ms);
        }
        0
    }

    pub fn tick(&mut self, t_ms: f64) -> u32 {
        if !t_ms.is_finite() {
            return 0;
        }
        self.pad.tick(t_ms).bits()
    }

    /// Runs the JSON command in the first `len` bytes of the buffer. Returns its effects' bits, or [`REFUSED`]
    /// plus the length of the reason, written to the buffer.
    pub fn command(&mut self, len: usize) -> u32 {
        let parsed = self.text(len).and_then(|text| json::from_str::<Command>(text).map_err(|e| e.to_string()));
        match parsed.and_then(|c| self.pad.command(c).map_err(|e| e.to_string())) {
            Ok(fx) => fx.bits(),
            Err(why) => REFUSED | self.put(why.as_bytes()),
        }
    }

    /// Writes the scene changes since the last call; returns their length in bytes.
    pub fn scene(&mut self) -> u32 {
        let delta = self.pad.take_scene();
        self.io.clear();
        encode(&delta, &mut self.io);
        u32::try_from(self.io.len()).expect("outputs fit in u32")
    }

    /// Writes the chrome as JSON; returns its length.
    pub fn chrome(&mut self) -> u32 {
        let text = json::to_string(&self.pad.chrome());
        self.put(text.as_bytes())
    }

    /// Writes what stands beside the pointer; returns its length.
    pub fn values(&mut self) -> u32 {
        let text = self.pad.values();
        self.put(text.as_bytes())
    }

    /// Writes the book as `ludwig.sketch/1` JSON; returns its length.
    pub fn book(&mut self) -> u32 {
        let json = self.pad.book().to_json();
        self.put(json.as_bytes())
    }

    /// Writes the book as its file keeps it ([`Book::to_saved`]); returns its length. While a hand draws, only the sheets that changed are
    /// written anew; `whole` writes them all, for a file that a person saves.
    pub fn saved(&mut self, whole: bool) -> u32 {
        let book = self.pad.book();
        let json = if whole { book.to_saved() } else { book.saved_again(&mut self.texts) };
        self.put(json.as_bytes())
    }

    /// Writes the parts and the paths they are made from, where they are other than in the book whose sign is in the first `len` bytes
    /// ([`Book::travels`]); returns the length.
    pub fn parts_since(&mut self, len: usize) -> u32 {
        let had = MadeFrom::of_bytes(self.io.get(..len).unwrap_or_default());
        let message = self.pad.book().travels(&had, false);
        self.put(&message)
    }

    /// Writes the sign of that book ([`ludwig_book::least::MadeFrom`]): while it is the same, so are the solids; returns its length.
    pub fn made_from(&mut self) -> u32 {
        let sign = self.pad.book().made_from();
        self.put(sign.bytes())
    }

    /// Writes what is drawn on the views of the building, in the model ([`ludwig_book::figures::Painted::bytes`]), or of it only
    /// what makes no solid; returns the length.
    pub fn figures(&mut self, all: bool) -> u32 {
        if all {
            self.pad.all_come_in_sight();
        }
        let drawn = figures::painted(self.pad.book(), all);
        self.put(&drawn.bytes())
    }

    /// Writes the box of each thing among them ([`ludwig_book::figures::reach`]), its least corner and its greatest, six `f32`; returns the length.
    pub fn reach(&mut self, all: bool) -> u32 {
        if all {
            self.pad.all_come_in_sight();
        }
        let boxes = figures::reach(self.pad.book(), all);
        let numbers = boxes.iter().flatten().flat_map(|p| [p.x, p.y, p.z]);
        self.put(&numbers.flat_map(|n| (n as f32).to_le_bytes()).collect::<Vec<u8>>())
    }

    /// Writes where the section whose id is the buffer's first `n` bytes cuts the solids ([`ludwig_book::figures::section`]); returns the length, 0
    /// where that is no section.
    pub fn section(&mut self, n: usize) -> u32 {
        let id = SheetId(self.text(n).unwrap_or_default().into());
        self.pad.comes_in_sight(&id);
        let cut = figures::section(self.pad.book(), &id).unwrap_or_default();
        self.put(&cut)
    }

    /// Writes what the tool in hand shows in the model as JSON ([`crate::tool::InSpace`]); returns the length, 0 where it shows nothing.
    pub fn space(&mut self) -> u32 {
        let json = self.pad.space().map_or_else(String::new, |space| json::to_string(&space));
        self.put(json.as_bytes())
    }

    /// Whether a click in a 3D view would pick a line there (`Pad::meets`): the point is the buffer's first `n` bytes, JSON.
    pub fn meets(&mut self, n: usize) -> bool {
        let seen = self.text(n).ok().and_then(|text| json::from_str(text).ok());
        seen.is_some_and(|seen| self.pad.meets(&seen))
    }

    /// What a click at this point of the screen would select there (`Pad::takes_at`): 0 for nothing, 1 for things, and from 2 on
    /// a line of the grid, by its place among [`Self::grid_ends`]. Below 0 it would hold an instrument: -1 all of it, -2 to turn
    /// it, -3 to size it, -4 its centre mark.
    pub fn takes_at(&mut self, x: f64, y: f64) -> i32 {
        if !(x.is_finite() && y.is_finite()) {
            return 0;
        }
        match self.pad.takes_at(Point2::new(x, y)) {
            Takes::Nothing => 0,
            Takes::Things => 1,
            Takes::Line(i) => 2 + i as i32,
            Takes::Held(on) => -1 - on as i32,
        }
    }

    /// Writes what the chosen things have in common ([`Pad::chosen`]), or `null` where nothing is chosen; returns the length.
    /// `seen`: whether 3D is in sight; `alone`: of a solid in several places, the one picked.
    pub fn chosen(&mut self, seen: bool, alone: bool) -> u32 {
        let text = json::to_string(&self.pad.chosen(seen, alone));
        self.put(text.as_bytes())
    }

    /// Writes the grid as its window lists it ([`Pad::grid_table`]); returns the length.
    pub fn grid(&mut self, which: usize) -> u32 {
        let text = json::to_string(&self.pad.grid_table(which));
        self.put(text.as_bytes())
    }

    /// Writes the lines of the grid as the drawing in hand shows them, those on their way to another place where they are now, and how far that is ([`Shift`]), or pane `i` ([`ludwig_book::grid::shown::ends`]); returns the length.
    pub fn grid_ends(&mut self, i: Option<u32>) -> u32 {
        let pane = i.map(|i| self.pane(i));
        let sheet = pane.map_or_else(|| self.pad.active_sheet(), |i| self.panes[i].sheet());
        let book = self.pad.book();
        let now = self.pad.grid_now().map(|(now, _)| now);
        let ends = book.shown(sheet).flat_map(|s| ludwig_book::grid::shown::ends_with(book, s, now)).collect();
        self.put_ends(ends)
    }

    /// Writes the relief of a paper ([`crate::relief::tile`]) and returns its length, 0 for a number without one.
    pub fn relief(&mut self, code: u32) -> u32 {
        self.put(&crate::relief::tile(code).unwrap_or_default())
    }

    /// The same as they lie on the ground, for a view in 3D ([`ludwig_book::grid::shown::on_ground`]).
    pub fn ground_ends(&mut self) -> u32 {
        let now = self.pad.grid_now().map(|(now, _)| now);
        self.put_ends(ludwig_book::grid::shown::on_ground(self.pad.book(), now))
    }

    fn put_ends(&mut self, ends: Vec<ludwig_book::grid::shown::End>) -> u32 {
        let shift = self.pad.grid_now().map(|(_, shift)| shift);
        let mut out = json::Out::default();
        out.obj().field("ends", &ends).field("shift", &shift);
        self.put(out.into_string().as_bytes())
    }

    /// Writes how much lies on each layer ([`Pad::held_by_layers`]); returns the length.
    pub fn on_layers(&mut self) -> u32 {
        let text = json::to_string(&self.pad.held_by_layers());
        self.put(text.as_bytes())
    }

    /// Has the sections cut by `ask`: the least of the book in, what the engine says of it out (`Built::of_bytes`);
    /// `None` while nobody can answer. To no question it says the sign of the book it has, and is then sent only what changed
    /// ([`Book::travels`]). What else is asked ([`ludwig_book::section::Asked`]) follows the book on lines of its own. Only what the window shows is cut.
    pub fn cut_by(mut self, ask: fn(&[u8]) -> Option<Vec<u8>>) -> Self {
        self.pad.cuts_what_shows();
        self.pad.follow_with(edit::follower(move |book, asked| {
            // One that is not there yet gets the text, and reads in it whether it is wanted at all. A book whose views nobody asks for may be one that is
            // only tried.
            let tried = asked.is_some_and(|asked| asked.views.is_none());
            let say = |had: Option<Vec<u8>>| {
                let mut text = had.map_or_else(
                    || book.of_parts().to_json().into_bytes(),
                    |had| book.travels(&MadeFrom::of_bytes(&had), tried),
                );
                if let Some(asked) = asked {
                    text.push(b'\n');
                    text.extend_from_slice(asked.lines().as_bytes());
                }
                ask(&text)
            };
            let had = ask(&[]);
            let again = had.as_ref().is_some_and(|had| !had.is_empty());
            let answer = say(had).or_else(|| if again { say(Some(Vec::new())) } else { None })?;
            Built::of_bytes(&answer).ok()
        }));
        self
    }

    /// Takes the saved file in the first `len` bytes of the buffer apart ([`ludwig_book::file::message`]), so that the page needs no other module to
    /// open one. Returns the length of its message, or [`REFUSED`] plus the length of the reason. The open book stays.
    pub fn apart(&mut self, len: usize) -> u32 {
        let bytes = self.io.get(..len).ok_or_else(|| "the file is longer than the buffer".to_owned());
        match bytes.and_then(message::open) {
            Ok(message) => self.put(&message),
            Err(why) => REFUSED | self.put(why.as_bytes()),
        }
    }

    /// Brings up the next view that is behind, of those in sight or of all ([`Pad::follow`]); returns the effects' bits.
    pub fn follow(&mut self, all: bool) -> u32 {
        if all { self.pad.follow_all() } else { self.pad.follow() }.bits()
    }

    /// Runs the call `{"id", "args", "checks"}` in the first `len` bytes of the buffer, dry (`Pad::call`). Writes
    /// the proposal as JSON and returns its length, or [`REFUSED`] plus the length of the reason.
    pub fn call(&mut self, len: usize) -> u32 {
        let request = self.text(len).and_then(|text| json::from_str::<Request>(text).map_err(|e| e.to_string()));
        let answer = request
            .and_then(|r| self.pad.call(&r.id, &r.args, r.checks).map(json::to_string).map_err(|e| e.to_string()));
        match answer {
            Ok(text) => self.put(text.as_bytes()),
            Err(why) => REFUSED | self.put(why.as_bytes()),
        }
    }

    /// Commits the proposal named by `{"base","proposal"}` in the first `len` bytes of the buffer. Returns the effects' bits,
    /// or [`REFUSED`] plus the length of the reason.
    pub fn commit(&mut self, len: usize) -> u32 {
        let ticket = self.text(len).and_then(|text| json::parse(text).map_err(|e| e.to_string()));
        let done = ticket.and_then(|v| {
            let base = v.get("base").and_then(|b| u64::read(b).ok()).ok_or("commit needs a base revision")?;
            let id = v.get("proposal").and_then(|p| p.as_str()).ok_or("commit needs the proposal id")?;
            self.pad.commit_proposal(base, id).map_err(|e| e.to_string())
        });
        match done {
            Ok(fx) => fx.bits(),
            Err(why) => REFUSED | self.put(why.as_bytes()),
        }
    }

    /// Opens an empty drawing for the script in the first `len` bytes of the buffer, to be played on it from its first step
    /// ([`Pad::play`]). Returns the effects' bits, or [`REFUSED`] plus the length of the reason.
    pub fn script(&mut self, len: usize) -> u32 {
        let play = self.text(len).and_then(|text| Play::read(text).map_err(|e| e.to_string()));
        match play.and_then(|play| Ok((self.pad.stage(&play).map_err(|e| e.to_string())?, play))) {
            Ok((effects, play)) => {
                self.play = Some(play);
                effects.bits()
            }
            Err(why) => REFUSED | self.put(why.as_bytes()),
        }
    }

    /// Plays the next step: the effects' bits, then the step as JSON. Returns the length of both, 0 once all are played, or
    /// [`REFUSED`] plus the length of the reason.
    pub fn play(&mut self) -> u32 {
        let Some(play) = &mut self.play else { return 0 };
        match self.pad.play(play) {
            Ok(None) => 0,
            Ok(Some((effects, played))) => {
                self.put(&[&effects.bits().to_le_bytes(), json::to_string(&played).as_bytes()].concat())
            }
            Err(why) => REFUSED | self.put(why.to_string().as_bytes()),
        }
    }

    /// Answers the question in the first `len` bytes of the buffer ([`Pad::answer`]): the effects' bits, then the
    /// answer. Returns the length of both. A refusal is an answer too.
    pub fn answer(&mut self, len: usize) -> u32 {
        let question = self.text(len).map(str::to_owned).unwrap_or_default();
        let (text, effects) = self.pad.answer(&question);
        self.put(&[&effects.bits().to_le_bytes(), text.as_bytes()].concat())
    }

    /// Writes the view transform as six little-endian f64 (see [`ludwig_book::view::Viewport::matrix`]); returns 48.
    pub fn view(&mut self) -> u32 {
        self.put_matrix(self.pad.view())
    }

    fn put_matrix(&mut self, matrix: [f64; 6]) -> u32 {
        let bytes: Vec<u8> = matrix.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.put(&bytes)
    }

    /// The place of the pane of that number, which is made when it is first asked for.
    fn pane(&mut self, i: u32) -> usize {
        let i = (i as usize).min(MOST_PANES - 1);
        if self.panes.len() <= i {
            self.panes.resize_with(i + 1, Pane::default);
        }
        i
    }

    /// Has pane `i` show the sheet named in the first `len` bytes of the buffer, this large, or nothing for no name. Returns 1, or 0
    /// where the book has no such sheet.
    pub fn pane_show(&mut self, i: u32, len: usize, width: f64, height: f64) -> u32 {
        let Ok(sheet) = self.text(len).map(str::to_owned) else { return 0 };
        let i = self.pane(i);
        let id = SheetId(sheet.clone());
        // The one for pictures is out of sight again at once.
        self.pad.beside(i, Some(id.clone()).filter(|id| i + 1 < MOST_PANES && !id.0.is_empty()));
        if !id.0.is_empty() && !self.panes[i].shows(&id, self.pad.revision()) {
            self.pad.comes_in_sight(&id);
        }
        self.panes[i].resize(width, height);
        u32::from(self.panes[i].show(&self.pad, &sheet))
    }

    /// Has pane `i` show the part of its sheet between these points to its edges, or all that is on it where they are no box.
    pub fn pane_frame(&mut self, i: u32, x0: f64, y0: f64, x1: f64, y1: f64) {
        let i = self.pane(i);
        let part = Bounds { min: Point2::new(x0, y0), max: Point2::new(x1, y1) };
        let is_box = [x0, y0, x1, y1].iter().all(|v| v.is_finite()) && x0 < x1 && y0 < y1;
        self.panes[i].frame(&self.pad, is_box.then_some(part));
    }

    /// Writes pane `i`'s scene changes since the last call, as [`Bridge::scene`]; returns their length, 0 for none.
    pub fn pane_scene(&mut self, i: u32) -> u32 {
        let i = self.pane(i);
        let delta = self.panes[i].take_scene(&self.pad);
        self.io.clear();
        if !delta.is_empty() {
            encode(&delta, &mut self.io);
        }
        u32::try_from(self.io.len()).expect("outputs fit in u32")
    }

    /// Writes pane `i`'s view transform, as [`Bridge::view`].
    pub fn pane_view(&mut self, i: u32) -> u32 {
        let i = self.pane(i);
        let matrix = self.panes[i].view();
        self.put_matrix(matrix)
    }

    /// A scroll over pane `i`.
    pub fn pane_wheel(&mut self, i: u32, x: f64, y: f64, dx: f64, dy: f64, mods: u32) {
        if [x, y, dx, dy].iter().all(|v| v.is_finite()) {
            let i = self.pane(i);
            let (at, delta, keys) = (Point2::new(x, y), Point2::new(dx, dy), Mods::from_bits(mods));
            if mods & NOTCHED != 0 {
                self.panes[i].notch(at, delta, keys);
            } else {
                self.panes[i].wheel(at, delta, keys);
            }
        }
    }

    /// Goes the way of Zoom that is named in the first `len` bytes of the buffer in every 2D view (V437); returns the effects' bits.
    pub fn zoom_each(&mut self, len: usize) -> u32 {
        let Ok(id) = self.text(len).map(str::to_owned) else { return 0 };
        self.panes.iter_mut().for_each(|pane| pane.zoom(&self.pad, &id));
        self.pad.zoom_too(&id).bits()
    }

    /// Works on what pane `i` shows, and has it show what was worked on ([`Pad::work_in`]); returns the effects' bits.
    pub fn pane_work(&mut self, i: u32) -> u32 {
        let i = self.pane(i);
        self.pad.work_in(&mut self.panes[i]).bits()
    }

    /// Effects as bits, for a client that wants everything once (start, after a reload).
    pub fn all() -> u32 {
        Effects { scene: true, chrome: true, view: true, ..Effects::default() }.bits()
    }
}

/// A shape's number, and the one size that goes with it.
fn kind(geom: &Geom) -> (u32, f64) {
    match geom {
        Geom::Ink(_) => (1, 0.0),
        Geom::Stretches { cut, .. } => (10, f64::from(u8::from(*cut))),
        Geom::Rings(_) => (2, 0.0),
        Geom::Lines { width, .. } => (3, *width),
        Geom::Dots { r, .. } => (4, *r),
        Geom::Frame(_) => (5, 0.0),
        Geom::Text { .. } => (6, 0.0),
        Geom::Lens { power, .. } => (7, *power),
        Geom::Path { width, .. } => (8, *width),
        Geom::Image { .. } => (9, 0.0),
        Geom::Clip(_) => (11, 0.0),
        Geom::Endless { .. } => (12, 0.0),
        Geom::Press(on) => (13, f64::from(u8::from(*on))),
        Geom::Lit(on) => (14, f64::from(u8::from(*on))),
        Geom::Dry(dry) => (if let Tool::Wet(_) = dry.tool { 16 } else { 15 }, dry.width),
    }
}
