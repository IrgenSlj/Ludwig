//! The bridge's byte formats, read back the way a client reads them.

use ludwig_book::ground::Ground;
use ludwig_book::json;
use ludwig_book::paint::{Geom, Part, Rgba};
use ludwig_sketchbook::instrument::{Coat, Look, Posed, Shown};
use ludwig_sketchbook::pad::Config;
use ludwig_sketchbook::scene::{Delta, DraftView, Layer, Upsert};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::wire::{self, Bridge, REFUSED, RawInput};
use ludwig_sketchbook::{Dir2, Point2, Vec2};

/// Reads records as a client does: tag, word count, payload.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.b[self.at..self.at + 4].try_into().unwrap());
        self.at += 4;
        v
    }
    fn f32(&mut self) -> f32 {
        f32::from_bits(self.u32())
    }
    fn f64(&mut self) -> f64 {
        let v = f64::from_le_bytes(self.b[self.at..self.at + 8].try_into().unwrap());
        self.at += 8;
        v
    }
    /// Parts back as absolute points per run, and the text of a text part or the hash of an image.
    fn parts(&mut self, o: Point2) -> Vec<Read> {
        (0..self.u32())
            .map(|_| {
                let (kind, rgba, _width) = (self.u32(), self.u32(), self.f32());
                let runs = (0..self.u32())
                    .map(|_| {
                        (0..self.u32())
                            .map(|_| {
                                let (x, y) = (self.f32(), self.f32());
                                Point2::new(o.x + f64::from(x), o.y + f64::from(y))
                            })
                            .collect()
                    })
                    .collect();
                let text = (kind == 6 || kind == 9).then(|| {
                    let n = self.u32() as usize;
                    let t = String::from_utf8(self.b[self.at..self.at + n].to_vec()).unwrap();
                    self.at += n.div_ceil(4) * 4;
                    t
                });
                (kind, rgba, runs, text)
            })
            .collect()
    }
}

/// A part as read back: kind, colour, runs of points, and its text if it has one.
type Read = (u32, u32, Vec<Vec<Point2>>, Option<String>);

fn records(b: &[u8]) -> Vec<(u32, usize, usize)> {
    let mut r = Reader { b, at: 0 };
    let mut out = Vec::new();
    while r.at < b.len() {
        let tag = r.u32();
        let words = r.u32() as usize;
        out.push((tag, r.at, words));
        r.at += words * 4;
    }
    assert_eq!(r.at, b.len(), "records tile the buffer");
    out
}

/// The stretches of a stroke are sent ring by ring, with whether the paper's edge cuts them.
#[test]
fn the_stretches_of_a_stroke_are_sent_with_their_cut() {
    let ring = |x: f64| vec![Point2::new(x, 0.0), Point2::new(x + 1.0, 0.0), Point2::new(x, 1.0)];
    for cut in [true, false] {
        let rings = vec![ring(0.0), ring(5.0)];
        let part = Part { geom: Geom::Stretches { rings: rings.clone(), cut }, colour: Rgba(0x1122_33ff) };
        let up = Upsert { handle: 2, sheet: 1, parts: vec![part], hatch: false };
        let mut b = Vec::new();
        wire::encode(&Delta { upserts: vec![up], ..Delta::default() }, &mut b);
        let mut r = Reader { b: &b, at: records(&b)[0].1 };
        assert_eq!((r.u32(), r.u32()), (2, 1));
        let o = Point2::new(r.f64(), r.f64());
        let parts = r.at;
        assert_eq!(r.parts(o), [(10, 0x1122_33ff, rings, None)]);
        r.at = parts + 12;
        assert_eq!(r.f32(), if cut { 1.0 } else { 0.0 });
    }
}

/// A clip is sent as its ring, and its end as one ring of no points, so what a view shows of a part is cut on screen.
#[test]
fn a_clip_is_sent_as_its_ring_and_ends_with_an_empty_one() {
    let ring = vec![Point2::new(1.0, 1.0), Point2::new(5.0, 1.0), Point2::new(5.0, 4.0)];
    let clip = |ring: &[Point2]| Part { geom: Geom::Clip(ring.to_vec()), colour: Rgba(0xff) };
    let up = Upsert { handle: 2, sheet: 1, parts: vec![clip(&ring), clip(&[])], hatch: false };
    let mut b = Vec::new();
    wire::encode(&Delta { upserts: vec![up], ..Delta::default() }, &mut b);
    let mut r = Reader { b: &b, at: records(&b)[0].1 };
    assert_eq!((r.u32(), r.u32()), (2, 1));
    let o = Point2::new(r.f64(), r.f64());
    assert_eq!(r.parts(o), [(11, 0xff, vec![ring], None), (11, 0xff, vec![vec![]], None)]);
}

/// The draft's parts on another sheet follow the draft, each with its own origin.
#[test]
fn a_draft_over_two_sheets_is_two_records() {
    let far = Point2::new(4.0e6, 7.0);
    let dot = |at| Part { geom: Geom::Dots { at: vec![at], r: 1.0 }, colour: Rgba(0x1122_33ff) };
    let delta = Delta {
        draft: Some(DraftView { sheet: 1, parts: vec![dot(Point2::default())], hidden: Vec::new() }),
        aside: vec![(4, vec![dot(far)])],
        ..Delta::default()
    };
    let mut b = Vec::new();
    wire::encode(&delta, &mut b);
    let recs = records(&b);
    assert_eq!(recs.iter().map(|r| r.0).collect::<Vec<_>>(), [wire::TAG_DRAFT, wire::TAG_ASIDE]);
    let mut r = Reader { b: &b, at: recs[1].1 };
    assert_eq!(r.u32(), 4);
    let o = Point2::new(r.f64(), r.f64());
    assert_eq!((o, r.parts(o)[0].2[0][0]), (far, far));
}

#[test]
fn every_record_kind_round_trips() {
    let far = Point2::new(1.0e6, -2.5e5); // a plan in model mm, far from the origin
    let ink = Part {
        geom: Geom::Ink(vec![far, far + Vec2::new(0.125, 0.0), far + Vec2::new(0.0, 0.25)]),
        colour: Rgba(0x1122_33ff),
    };
    let rings = Part {
        geom: Geom::Rings(vec![vec![far, far + Vec2::new(1.0, 0.0)], vec![far + Vec2::new(0.5, 0.5)]]),
        colour: Rgba(1),
    };
    let lines =
        Part { geom: Geom::Lines { segs: vec![[far, far + Vec2::new(3.0, 0.0)]], width: 0.25 }, colour: Rgba(2) };
    let frame = [far, far + Vec2::new(2.0, 0.0), far + Vec2::new(0.0, -2.0)];
    let corners = [far, far, far, far];
    let text = Part { geom: Geom::Text { frame, corners, text: "Süd 1:50".into() }, colour: Rgba(3) };
    let pic = [far, far + Vec2::new(4.0, 0.0), far + Vec2::new(4.0, -3.0), far + Vec2::new(0.0, -3.0)];
    let image = Part { geom: Geom::Image { corners: pic, hash: "ab".repeat(32) }, colour: Rgba(0xff) };
    let tape = Part { geom: Geom::Rings(vec![vec![far, far + Vec2::new(1.0, 1.0)]]), colour: Rgba(0xf1e8_cfb8) };
    let ground = |tone, shape, over| Ground {
        tone: Rgba(tone),
        grain: 0.5,
        sheen: 0.25,
        dark: false,
        shadow: true,
        shape,
        over,
    };
    let delta = Delta {
        reset: true,
        layers: Some(vec![
            Layer {
                sheet: 1,
                trace: false,
                in_hand: false,
                thin: true,
                covers: true,
                opacity: 1.0,
                below: 1.0,
                relief: 0,
                tooth: 0,
                light: [0.0, 0.0, 1.0],
                shift: Vec2::ZERO,
                ground: ground(0xfbfc_feff, Vec::new(), Vec::new()),
            },
            Layer {
                sheet: 4,
                trace: true,
                in_hand: true,
                thin: false,
                covers: false,
                opacity: 0.5,
                below: 0.25,
                relief: 5,
                tooth: 2,
                light: [0.25, -0.5, 0.75],
                shift: Vec2::new(12.5, -3.0),
                ground: ground(0xf2f5_f873, vec![far, far + Vec2::new(4.0, 0.0)], vec![tape]),
            },
        ]),
        upserts: vec![Upsert { handle: 2, sheet: 1, parts: vec![ink, rings, lines, text, image], hatch: false }],
        removes: vec![9],
        orders: vec![(1, vec![2, 3])],
        draft: Some(DraftView { sheet: 1, parts: Vec::new(), hidden: vec![3] }),
        ..Delta::default()
    };
    let mut b = Vec::new();
    wire::encode(&delta, &mut b);
    let recs = records(&b);
    let tags: Vec<u32> = recs.iter().map(|r| r.0).collect();
    assert_eq!(
        tags,
        [wire::TAG_RESET, wire::TAG_LAYERS, wire::TAG_REMOVE, wire::TAG_UPSERT, wire::TAG_ORDER, wire::TAG_DRAFT]
    );

    let (_, at, _) = recs[3];
    let mut r = Reader { b: &b, at };
    assert_eq!((r.u32(), r.u32()), (2, 1));
    let o = Point2::new(r.f64(), r.f64());
    assert_eq!(o, far, "the origin is the first point, exact");
    let parts = r.parts(o);
    assert_eq!(parts.len(), 5);
    assert_eq!((parts[0].0, parts[0].1), (1, 0x1122_33ff));
    assert_eq!(parts[0].2[0][1], far + Vec2::new(0.125, 0.0), "sub-mm detail survives far from zero");
    assert_eq!(parts[1].2.len(), 2, "one run per ring");
    assert_eq!(parts[2].2[0].len(), 2, "one run per segment");
    assert_eq!((parts[3].0, parts[3].2.len(), parts[3].3.as_deref()), (6, 2, Some("Süd 1:50")), "frame, corners, text");
    assert_eq!(parts[3].2[0][2], far + Vec2::new(0.0, -2.0));
    let hash = "ab".repeat(32);
    assert_eq!((parts[4].0, parts[4].2.len(), parts[4].3.as_deref()), (9, 1, Some(hash.as_str())), "corners, hash");
    assert_eq!(parts[4].2[0], pic, "clockwise from the top left");

    let (_, at, _) = recs[1];
    let mut r = Reader { b: &b, at };
    assert_eq!(r.u32(), 2);
    // sheet, flags (1 trace, 2 dark, 4 shadow, 8 covers lower marks, 16 in hand, 32 thin lines), tone, grain, sheen, opacity, below, relief, tooth, light, shift, origin, outline,
    // parts over the items.
    assert_eq!((r.u32(), r.u32(), r.u32(), r.f32(), r.f32(), r.f32()), (1, 44, 0xfbfc_feff, 0.5, 0.25, 1.0));
    assert_eq!((r.f32(), r.u32(), r.u32()), (1.0, 0, 0), "paper leaves what is below it as it is");
    assert_eq!([r.f32(), r.f32(), r.f32()], [0.0, 0.0, 1.0]);
    assert_eq!(Vec2::new(r.f64(), r.f64()), Vec2::ZERO);
    let o = Point2::new(r.f64(), r.f64());
    assert_eq!((o, r.u32(), r.parts(o).len()), (Point2::default(), 0, 0), "an endless sheet has no outline");
    assert_eq!((r.u32(), r.u32(), r.u32()), (4, 21, 0xf2f5_f873));
    r.f32();
    r.f32();
    assert_eq!((r.f32(), r.f32()), (0.5, 0.25), "the sheet's opacity, and how strong what is below shows");
    assert_eq!(r.u32(), 5, "its paper's relief");
    assert_eq!(r.u32(), 2, "what a stick finds on it");
    assert_eq!([r.f32(), r.f32(), r.f32()], [0.25, -0.5, 0.75], "the way to its light");
    assert_eq!(Vec2::new(r.f64(), r.f64()), Vec2::new(12.5, -3.0), "the paper as a drag moves it");
    let o = Point2::new(r.f64(), r.f64());
    assert_eq!(o, far);
    let outline: Vec<Point2> =
        (0..r.u32()).map(|_| Point2::new(o.x + f64::from(r.f32()), o.y + f64::from(r.f32()))).collect();
    assert_eq!(outline, [far, far + Vec2::new(4.0, 0.0)]);
    let over = r.parts(o);
    assert_eq!((over.len(), over[0].1), (1, 0xf1e8_cfb8), "tape is drawn over the items");
}

#[test]
fn instruments_are_sent_as_bodies_poses_and_marks() {
    let far = Point2::new(1.0e6, -2.5e5);
    let edge = Part {
        geom: Geom::Rings(vec![vec![Point2::default(), Point2::new(300.0, 0.0), Point2::new(0.0, 40.0)]]),
        colour: Rgba(7),
    };
    let mark = Part { geom: Geom::Lines { segs: vec![[far, far + Vec2::new(0.5, 0.0)]], width: 0.1 }, colour: Rgba(8) };
    let delta = Delta {
        instruments: vec![(1, vec![Coat { look: Look::Acrylic, parts: vec![edge] }])],
        desk: Some(vec![Posed { code: 1, at: far, axis: Dir2::Y, k: 0.5 }]),
        over: Some(vec![Shown { code: 1, at: far, coats: vec![Coat { look: Look::Mark, parts: vec![mark] }] }]),
        ..Delta::default()
    };
    let mut b = Vec::new();
    wire::encode(&delta, &mut b);
    let recs = records(&b);
    assert_eq!(recs.iter().map(|r| r.0).collect::<Vec<_>>(), [wire::TAG_INSTRUMENT, wire::TAG_DESK, wire::TAG_OVER]);

    let mut r = Reader { b: &b, at: recs[0].1 };
    assert_eq!((r.u32(), r.u32(), r.u32()), (1, 1, 1), "code, one coat, acrylic");
    let body = r.parts(Point2::default());
    assert_eq!(body[0].2[0][1], Point2::new(300.0, 0.0), "a body is in its own mm");

    let mut r = Reader { b: &b, at: recs[1].1 };
    assert_eq!((r.u32(), r.u32()), (1, 1));
    assert_eq!((Point2::new(r.f64(), r.f64()), r.f32(), r.f32(), r.f32()), (far, 0.0, 1.0, 0.5));

    let mut r = Reader { b: &b, at: recs[2].1 };
    assert_eq!((r.u32(), r.u32()), (1, 1));
    let at = Point2::new(r.f64(), r.f64());
    assert_eq!((at, r.u32(), r.u32()), (far, 1, 4), "origin, one coat, a mark");
    assert_eq!(r.parts(at)[0].2[0][1], far + Vec2::new(0.5, 0.0), "a mark is relative to its figure");

    let mut b = Vec::new();
    wire::encode(&Delta { desk: Some(Vec::new()), ..Delta::default() }, &mut b);
    assert_eq!(b, [8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], "an empty desk clears it");
}

fn raw(phase: u32, x: f64, y: f64, t_ms: f64) -> RawInput {
    RawInput {
        phase,
        pointer: 0,
        id: 1,
        button: 0,
        x,
        y,
        pressure: 0.5,
        tilt_deg: 0.0,
        toward_deg: 0.0,
        t_ms,
        mods: 0,
        clicks: 0,
        resting: 0,
    }
}

fn command(b: &mut Bridge, json: &str) -> u32 {
    b.reserve(json.len())[..json.len()].copy_from_slice(json.as_bytes());
    b.command(json.len())
}

#[test]
fn the_bridge_runs_a_session_through_its_buffer() {
    let mut b = Bridge::new(Config { project: "p".into(), seed: 3, epoch_ms: 0.0, catalogue: Catalogue::pad() });
    assert_eq!(command(&mut b, r#"{"do":"resize","width":640,"height":480}"#) & 4, 4, "the view changed");
    b.input(raw(0, 100.0, 100.0, 10.0));
    for i in 1..=8 {
        b.input(raw(1, 100.0 + f64::from(i) * 20.0, 100.0, 10.0 + f64::from(i) * 16.0));
    }
    let fx = b.input(raw(2, 260.0, 100.0, 200.0));
    assert_eq!(fx & 1, 1, "scene changed");
    let len = b.scene() as usize;
    let tags: Vec<u32> = records(&b.buffer()[..len]).iter().map(|r| r.0).collect();
    assert!(tags.contains(&wire::TAG_UPSERT) && tags.contains(&wire::TAG_ORDER));

    let len = b.chrome() as usize;
    let chrome = json::parse(std::str::from_utf8(&b.buffer()[..len]).unwrap()).unwrap();
    assert_eq!(chrome.get("tool").and_then(json::Value::as_str), Some("pencil"));
    assert_eq!(chrome.get("can_undo"), Some(&json::Value::Bool(true)));

    let len = b.book() as usize;
    let book = String::from_utf8(b.buffer()[..len].to_vec()).unwrap();
    assert!(book.contains("ludwig.sketch/1"));

    assert_eq!(b.view(), 48);
    let e = f64::from_le_bytes(b.buffer()[32..40].try_into().unwrap());
    assert_eq!(e, 320.0, "the sheet origin sits at the canvas centre");

    let out = command(&mut b, r#"{"do":"pick","tool":"laser"}"#);
    assert_ne!(out & REFUSED, 0);
    let why = String::from_utf8(b.buffer()[..(out & !REFUSED) as usize].to_vec()).unwrap();
    assert!(why.contains("laser"));
    assert_ne!(command(&mut b, "not json") & REFUSED, 0);
    assert_eq!(b.input(RawInput { phase: 9, ..raw(0, 0.0, 0.0, 300.0) }), 0, "malformed input is dropped");
    assert_eq!(b.input(raw(1, f64::NAN, 0.0, 300.0)), 0);
    assert_eq!(b.input(RawInput { resting: 3, ..raw(0, 0.0, 0.0, 300.0) }), 0, "a place out of range is dropped");
    assert_eq!(
        b.input(RawInput { resting: 2, ..raw(0, 300.0, 300.0, 310.0) }) & 32,
        32,
        "a press on a resting key wakes it"
    );
}

/// What a program changes while the hand rests has the time it was made at, not that of the hand's last move.
#[test]
fn a_change_has_the_time_that_the_page_tells() {
    let mut b = Bridge::new(Config { project: "p".into(), seed: 3, epoch_ms: 1.0e12, catalogue: Catalogue::pad() });
    b.input(raw(1, 100.0, 100.0, 10.0));
    b.now(5_000.0);
    b.now(f64::NAN);
    b.now(4_000.0);
    command(&mut b, r#"{"do":"new_sheet","kind":"paper","name":"Late"}"#);
    let len = b.book() as usize;
    let book = json::parse(std::str::from_utf8(&b.buffer()[..len]).unwrap()).unwrap();
    let sheets = book.get("sheets").and_then(json::Value::as_array).unwrap();
    let meta = sheets.last().unwrap().get("head").and_then(|h| h.get("meta")).unwrap();
    assert_eq!(meta.get("at_ms").and_then(json::Value::as_f64), Some(1_000_000_005_000.0));
}

#[test]
fn the_bridge_takes_a_saved_file_apart_and_leaves_the_open_book() {
    let mut b = Bridge::new(Config { project: "p".into(), seed: 3, epoch_ms: 0.0, catalogue: Catalogue::pad() });
    let apart = |b: &mut Bridge, file: &[u8]| {
        b.reserve(file.len())[..file.len()].copy_from_slice(file);
        let out = b.apart(file.len());
        (out & REFUSED == 0, b.buffer()[..(out & !REFUSED) as usize].to_vec())
    };
    let len = b.book() as usize;
    let book = b.buffer()[..len].to_vec();
    let message = b"{\"book\":2,\"parts\":[{\"name\":\"a\",\"type\":\"b/c\",\"size\":3}]}\n{}\n\xff\n";
    let (file, _) = ludwig_book::file::message::save(message).unwrap();
    assert_eq!(apart(&mut b, &file), (true, message.to_vec()));

    let mut hurt = file;
    let middle = hurt.len() / 2;
    hurt[middle] ^= 1;
    let (came, why) = apart(&mut b, &hurt);
    assert!(!came && !why.is_empty(), "a damaged one says why");
    let len = b.book() as usize;
    assert_eq!(b.buffer()[..len], book, "the open book stays");
}
