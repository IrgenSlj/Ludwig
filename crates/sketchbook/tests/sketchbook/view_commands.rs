use crate::rig::Rig;
use ludwig_sketchbook::Point2;

#[test]
fn zoom_fit_uses_the_selection_or_home_and_horizontal_pan_leaves_the_zoom() {
    let mut r = Rig::new();
    let home = *r.pad.viewport();
    r.drag((520.0, 390.0), (600.0, 390.0));
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(550.0, 390.0);
    r.settle();
    assert_eq!(r.pad.chrome().status.selected, 1);
    let book = r.pad.book().to_json();
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    let fitted = *r.pad.viewport();
    let centre = fitted.to_screen(home.to_sheet(Point2::new(560.0, 390.0)));
    assert!(centre.distance(home.at) < 12.0, "selection centred within its ink bounds");
    assert!(fitted.px_per_unit > home.px_per_unit);
    r.cmd(r#"{"do":"pan_view","dx":30,"dy":0}"#);
    assert_eq!(r.pad.viewport().px_per_unit, fitted.px_per_unit);
    assert!((r.pad.viewport().to_screen(fitted.centre).x - fitted.at.x - 30.0).abs() < 1e-8);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert_eq!(*r.pad.viewport(), fitted);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert_eq!(*r.pad.viewport(), home);
    assert_eq!(r.pad.book().to_json(), book);
}

/// With nothing selected the same key shows everything on the sheet, however far apart, and a page with its paper.
#[test]
fn with_nothing_selected_all_of_the_sheet_is_shown() {
    let mut r = Rig::new();
    r.drag((20.0, 30.0), (60.0, 30.0));
    r.cmd(r#"{"do":"pan_view","dx":-3000,"dy":-2000}"#);
    r.drag((700.0, 500.0), (740.0, 500.0));
    r.settle();
    let book = r.pad.book().to_json();
    let ends = [r.pad.viewport().to_sheet(Point2::new(740.0, 500.0)), {
        let v = *r.pad.viewport();
        v.to_sheet(Point2::new(20.0 - 3000.0, 30.0 - 2000.0))
    }];
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    let v = *r.pad.viewport();
    let [a, b] = ends.map(|p| v.to_screen(p));
    let seen = |p: Point2| (0.0..=2.0 * v.at.x).contains(&p.x) && (0.0..=2.0 * v.at.y).contains(&p.y);
    assert!(seen(a) && seen(b), "{a:?} {b:?}");
    // It fills most of the window one way.
    assert!((a.x - b.x).abs() > 1.5 * v.at.x || (a.y - b.y).abs() > 1.5 * v.at.y, "{a:?} {b:?}");
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    assert_eq!(*r.pad.viewport(), v, "again changes nothing");
    // One of the two selected is shown alone, far closer.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(a.x, a.y);
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    assert!(r.pad.viewport().px_per_unit > 4.0 * v.px_per_unit);
    assert_eq!(r.pad.book().to_json(), book);
}

#[test]
fn a_page_is_shown_with_its_paper_and_an_empty_sheet_stays() {
    let mut r = Rig::new();
    let run = r#"{"do":"run","id":"zoom_selection"}"#;
    let still = *r.pad.viewport();
    r.cmd(run);
    let paper = r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.rect;
    assert_eq!((paper.is_none(), *r.pad.viewport() == still), (true, true), "nothing there, nothing moves");
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A1"}"#);
    let rect = r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.rect.expect("a paper");
    r.cmd(run);
    let v = *r.pad.viewport();
    assert!(v.centre.distance(rect.min.lerp(rect.max, 0.5)) < 1e-9);
    let (a, b) = (v.to_screen(rect.min), v.to_screen(rect.max));
    let share = ((a.x - b.x).abs() / v.at.x).max((a.y - b.y).abs() / v.at.y);
    assert!((share - 1.6).abs() < 1e-9, "four fifths of the window: {share}");
}
