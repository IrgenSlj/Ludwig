//! A placed view on the screen (L1): the scene sends one figure at two scales, and sends the views again, and nothing
//! else of their page, when the figure changes.

use ludwig_book::cache::Cache;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, ItemId, Line, Path, Pen, Place, SheetId, SheetKind, View};
use ludwig_book::paint::Geom;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_sketchbook::scene::{Delta, Handle, Scene};

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn frame(width: f64) -> path::Path {
    let p = Point2::new;
    let to = [p(width, 0.0), p(width, 1450.0), p(0.0, 1450.0), p(0.0, 0.0)].map(|to| Span::Line { to });
    path::Path::new(p(0.0, 0.0), &to, Tol::RESOLUTION).unwrap()
}

/// The width on the page and the line's width of what was sent for an item.
fn sent(delta: &Delta, handle: Handle) -> Option<(f64, f64)> {
    let up = delta.upserts.iter().find(|u| u.handle == handle)?;
    let Geom::Path { path, place, width, .. } = &up.parts[0].geom else { panic!("a view sends its paths") };
    let xs: Vec<f64> = path.spans().map(|s| place.apply(s.to()).x).collect();
    Some((xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min), *width))
}

#[test]
fn the_scene_shows_a_figure_at_two_scales_and_follows_it() {
    let (mut book, mut history) = (Book::new("Frame"), History::default());
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) };
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let add = |on: &str, id: &str, body| Edit::Add {
        sheet: sid(on),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: None,
        body,
    };
    let view = |n: f64| {
        Body::View(View {
            of: sid("plan"),
            scale: n,
            without: vec![],
            within: None,
            copy: false,
            mirrored: false,
            fit: Default::default(),
        })
    };
    let ink = Line { vertices: vec![Point2::new(0.0, 0.0), Point2::new(9.0, 9.0)], closed: false, scale: 1.0 };
    let edits = vec![
        sheet("p", Anchor::PAGE),
        sheet("plan", plan),
        add("plan", "outline", Body::Path(Path::new(frame(1200.0), 7.0))),
        add("p", "ink", Body::Line(ink)),
        add("p", "far", view(50.0)),
        add("p", "near", view(10.0)),
        Edit::Place { sheet: sid("p"), id: ItemId("near".into()), place: Place::translate(Vec2::new(60.0, 100.0)) },
    ];
    commit(&mut book, &mut history, edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();

    let (mut scene, mut cache) = (Scene::new(), Cache::default());
    scene.sync(&book, &sid("p"), &mut cache);
    let handle = |scene: &Scene, on: &str, id: &str| scene.item(&sid(on), &ItemId(id.into())).unwrap();
    let (far, near) = (handle(&scene, "p", "far"), handle(&scene, "p", "near"));
    let first = scene.take();
    let (at_50, at_10) = (sent(&first, far).unwrap(), sent(&first, near).unwrap());
    assert!((at_50.0 - 24.0).abs() < 1e-9 && (at_10.0 - 120.0).abs() < 1e-9, "{at_50:?} {at_10:?}");
    assert_eq!(at_50.1, at_10.1, "the lines are equally wide");

    scene.sync(&book, &sid("p"), &mut cache);
    assert!(scene.take().is_empty(), "nothing changed, so nothing is sent");

    let wider = Edit::Reshape { sheet: sid("plan"), id: ItemId("outline".into()), path: frame(1300.0) };
    commit(&mut book, &mut history, vec![wider], Stamp { nonce: 2, at_ms: 1_797_000_000_001 }).unwrap();
    scene.sync(&book, &sid("p"), &mut cache);
    let next = scene.take();
    assert!((sent(&next, far).unwrap().0 - 26.0).abs() < 1e-9 && (sent(&next, near).unwrap().0 - 130.0).abs() < 1e-9);
    let mut handles: Vec<Handle> = next.upserts.iter().map(|u| u.handle).collect();
    sort_by(&mut handles, Ord::cmp);
    assert_eq!(handles, [far, near], "neither the ink beside the views nor the figure's own sheet, which is not shown");
    assert!(scene.item(&sid("plan"), &ItemId("outline".into())).is_none());
}
