//! A program's step that leaves a part without a solid is refused with the engine's reason, and the book stays as it was.
//! Before 2026-12-25 it was drawn, and the part was silently missing from the files and the plans.

use super::draft::run;
use serde_json::{Value, json};
use std::path::PathBuf;

/// A book of one figure, in a folder of its own.
pub(super) struct Shop {
    book: PathBuf,
    pub(super) figure: String,
}

impl Drop for Shop {
    fn drop(&mut self) {
        let _ = self.book.parent().map(std::fs::remove_dir_all);
    }
}

impl Shop {
    pub(super) fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ludwig-no-solid-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut shop = Self { book: folder.join(format!("{name}.json")), figure: "sheet-1".into() };
        let _ = std::fs::remove_file(&shop.book);
        assert!(run(&["new", shop.path()], "").status.success());
        shop.figure = id(&shop.draw("new_figure", json!({"name": "Shop"}))["figures"][0]);
        shop
    }

    fn path(&self) -> &str {
        self.book.to_str().unwrap()
    }

    pub(super) fn call(&self, row: &str, args: &Value) -> Result<Value, String> {
        let out = run(&["call", self.path(), row, &args.to_string(), "--sheet", &self.figure], "");
        match out.status.success() {
            true => Ok(serde_json::from_slice(&out.stdout).unwrap()),
            false => Err(String::from_utf8(out.stderr).unwrap()),
        }
    }

    pub(super) fn draw(&self, row: &str, args: Value) -> Value {
        self.call(row, &args).unwrap_or_else(|why| panic!("{row}: {why}"))
    }

    pub(super) fn drawn(&self, row: &str, args: Value) -> String {
        id(&self.draw(row, args)["made"][0])
    }

    pub(super) fn solid(&self, row: &str, args: Value) -> String {
        id(self.draw(row, args)["parts"].as_array().unwrap().last().unwrap())
    }

    /// An upright post of radius 20 round the origin, 100 long.
    pub(super) fn post(&self, name: &str, x: f64) -> String {
        let outline = self.drawn("circle", json!({"center": [x, 0], "radius": 20}));
        self.solid("extrude", json!({"outline": outline, "depth": 100, "name": name, "holes": []}))
    }

    /// The same with checks: the answer, and the line for a person.
    pub(super) fn checked(&self, row: &str, args: Value, checks: Value) -> Result<(Value, String), String> {
        let (args, checks) = (args.to_string(), checks.to_string());
        let asked = ["call", self.path(), row, &args, "--sheet", &self.figure, "--checks", &checks];
        let out = run(&asked, "");
        let said = String::from_utf8(out.stderr).unwrap();
        if out.status.success() { Ok((serde_json::from_slice(&out.stdout).unwrap(), said)) } else { Err(said) }
    }

    /// A check is not met: the call says `why` and changes nothing.
    pub(super) fn fails(&self, row: &str, args: Value, checks: Value, why: &str) {
        let book = std::fs::read(&self.book).unwrap();
        let said = self.checked(row, args, checks).expect_err(row);
        assert!(said.contains("a check is not met") && said.contains(why), "{row}: {said}");
        assert!(std::fs::read(&self.book).unwrap() == book, "{row} changed the book");
    }

    /// The solids of its STEP file.
    fn solids(&self) -> usize {
        String::from_utf8(run(&["step", self.path()], "").stdout).unwrap().matches("MANIFOLD_SOLID_BREP(").count()
    }

    /// The call is refused, says why, and changes nothing.
    fn refuses(&self, row: &str, args: Value, why: &str) {
        let (book, solids) = (std::fs::read(&self.book).unwrap(), self.solids());
        let said = self.call(row, &args).expect_err(row);
        assert!(said.contains("no solid comes of it") && said.contains(why), "{row}: {said}");
        assert!(std::fs::read(&self.book).unwrap() == book && self.solids() == solids, "{row} changed the book");
    }
}

pub(super) fn id(of: &Value) -> String {
    of["id"].as_str().unwrap().to_owned()
}

/// A rail of radius 15 on this line goes through a post of radius 20 and touches its side from within: the two meet in an eight, which
/// no edge ends in.
const TOUCHES: [[i32; 3]; 2] = [[-50, 5, 50], [50, 5, 50]];

#[test]
fn joining_what_the_engine_cannot_join_is_refused() {
    let shop = Shop::new("cross");
    let post = shop.post("Post", 0.0);
    let rail = shop.solid("bar", json!({"lines": [TOUCHES], "radius": 15, "name": "Rail"}));
    assert_eq!(shop.solids(), 2);
    for row in ["union", "subtract", "intersect"] {
        shop.refuses(row, json!({"part": post, "with": [rail]}), "Post: ");
    }
    // Two that only touch.
    let beside = shop.post("Beside", 40.0);
    shop.refuses("union", json!({"part": post, "with": [beside]}), "Post: ");
}

/// A rail through a post is one solid with it, as wide as the post, thinner, or beside its middle.
#[test]
fn a_post_and_a_rail_are_joined() {
    for (radius, aside) in [(20, 0), (15, 0), (15, 12)] {
        let shop = Shop::new(&format!("joined-{radius}-{aside}"));
        let post = shop.post("Post", 0.0);
        let line = [[-50, aside, 50], [50, aside, 50]];
        let rail = shop.solid("bar", json!({"lines": [line], "radius": radius, "name": "Rail"}));
        shop.draw("union", json!({"part": post, "with": [rail]}));
        assert_eq!(shop.solids(), 1);
    }
}

#[test]
fn a_wall_too_thick_for_its_box_and_an_outline_that_makes_no_solid_are_refused() {
    let shop = Shop::new("shell");
    let outline = shop.drawn("rectangle", json!({"corners": [[0, 0], [100, 80]]}));
    let block = shop.solid("extrude", json!({"outline": outline, "depth": 60, "name": "Box"}));
    shop.refuses("shell", json!({"part": block, "thick": 45, "open": ["front"]}), "Box: ");
    let made = shop.draw("shell", json!({"part": block, "thick": 4, "open": ["front"]}));
    assert!(made.get("notes").is_none_or(|n| !n.to_string().contains("solid")), "{made}");
}

#[test]
fn a_book_that_holds_such_a_part_already_can_still_be_worked_on() {
    let shop = Shop::new("old");
    let post = shop.post("Post", 0.0);
    let rail = shop.solid("bar", json!({"lines": [TOUCHES], "radius": 15, "name": "Rail"}));
    let mut book: Value = serde_json::from_slice(&std::fs::read(&shop.book).unwrap()).unwrap();
    let parts = book["parts"].as_array_mut().unwrap();
    parts.iter_mut().find(|p| p["meta"]["id"] == post.as_str()).unwrap()["with"] =
        json!([{"by": "join", "part": rail}]);
    std::fs::write(&shop.book, book.to_string()).unwrap();
    let outline = shop.drawn("rectangle", json!({"corners": [[200, 0], [300, 80]]}));
    let made = shop.draw("extrude", json!({"outline": outline, "depth": 60, "name": "Box"}));
    assert!(made["notes"].to_string().contains("still without a solid, Post: "), "{made}");
    assert_eq!(shop.solids(), 1);
}
