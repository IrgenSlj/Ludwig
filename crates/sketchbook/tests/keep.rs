//! A kept picture (N6c): the last frame of a share, kept on its own endless sheet directly under the sheet we draw
//! on, lies exactly where the screen showed it, and one undo takes it back.

mod rig;

use ludwig_sketchbook::Point2;
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Body, SheetId};
use ludwig_sketchbook::pad::Command;
use rig::Rig;

const HASH: &str = "4a1f0000000000000000000000000000000000000000000000000000000000ee";

fn keep(r: &mut Rig, hash: &str, w: u32, h: u32) -> bool {
    kept(r, hash, w, h, "Screen 1")
}

fn kept(r: &mut Rig, hash: &str, w: u32, h: u32, name: &str) -> bool {
    let json = format!(r#"{{"do":"keep","hash":"{hash}","w":{w},"h":{h},"at":[100,50],"across":640,"name":"{name}"}}"#);
    r.pad.command(json::from_str::<Command>(&json).unwrap()).is_ok()
}

fn near(a: Point2, b: Point2) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn a_kept_frame_lies_where_the_screen_showed_it_on_an_endless_sheet_under_the_drawing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pan_view","dx":37,"dy":-12}"#);
    r.cmd(r#"{"do":"zoom","k":1.7}"#);
    let drawing = r.pad.active_sheet().clone();
    assert!(keep(&mut r, HASH, 1280, 720));

    // The sheet we drew on stays active; the kept one is under it, endless, holding the picture alone.
    assert_eq!(r.pad.active_sheet(), &drawing);
    let c = r.pad.chrome();
    let bottom = &c.sheets[0];
    assert_eq!((bottom.name.as_str(), bottom.format), ("Screen 1", "endless"));
    let sheet = r.pad.book().sheet(&SheetId(bottom.id.clone())).unwrap();
    let items: Vec<_> = sheet.live().collect();
    assert_eq!(items.len(), 1);
    let Body::Image(image) = &items[0].body else { panic!("an image") };
    assert_eq!((image.hash.as_str(), image.w, image.h), (HASH, 1280, 720));

    // Its corners land on the screen rectangle it was shown in: top left (100, 50), 640 px across, 360 down.
    let view = r.pad.viewport();
    let shown: Vec<_> = image.corners().iter().map(|&p| view.to_screen(items[0].place.apply(p))).collect();
    let want = [(100.0, 50.0), (740.0, 50.0), (740.0, 410.0), (100.0, 410.0)];
    for (got, (x, y)) in shown.iter().zip(want) {
        assert!(near(*got, Point2::new(x, y)), "{got:?} is not ({x}, {y})");
    }

    // The page saves its bytes with the book; one undo takes the sheet and the picture back.
    assert_eq!(r.pad.chrome().pictures, [HASH]);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.chrome().sheets.iter().all(|s| s.name != "Screen 1"));
    assert!(r.pad.chrome().pictures.is_empty());
}

#[test]
fn the_latest_frame_lies_directly_under_the_sheet_we_draw_on() {
    let mut r = Rig::new();
    let drawing = r.pad.active_sheet().0.clone();
    assert!(kept(&mut r, HASH, 8, 8, "Screen 1"));
    assert!(kept(&mut r, HASH, 8, 8, "Ludwig 1"));
    let names = |r: &Rig| r.pad.chrome().sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    let top = names(&r).last().cloned().unwrap();
    assert_eq!(names(&r)[..2], ["Screen 1", "Ludwig 1"], "bottom first; {drawing} on top as {top}");
    // Moved down one, the sheet we draw on has Screen 1 under it: the next frame goes between them.
    r.cmd(&format!(r#"{{"do":"move_sheet","sheet":"{drawing}","by":-1}}"#));
    assert!(kept(&mut r, HASH, 8, 8, "Screen 2"));
    assert_eq!(names(&r), ["Screen 1", "Screen 2", top.as_str(), "Ludwig 1"]);
    assert_eq!(r.pad.chrome().pictures, [HASH], "named once");
}

#[test]
fn a_picture_without_a_name_or_a_size_is_refused() {
    let mut r = Rig::new();
    let before = r.pad.chrome().sheets.len();
    assert!(!keep(&mut r, "not-a-hash", 1280, 720));
    assert!(!keep(&mut r, &HASH.to_uppercase(), 1280, 720));
    assert!(!keep(&mut r, HASH, 0, 720));
    assert!(!keep(&mut r, HASH, 1280, 16385));
    let wide = json::from_str::<Command>(&format!(
        r#"{{"do":"keep","hash":"{HASH}","w":8,"h":8,"at":[0,0],"across":0,"name":"Screen 1"}}"#
    ));
    assert!(r.pad.command(wide.unwrap()).is_err());
    assert_eq!(r.pad.chrome().sheets.len(), before);
}
