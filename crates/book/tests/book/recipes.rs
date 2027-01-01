//! Recipes (3.3, V463): steps kept under a name, and values that say which of their numbers go along. What running one makes:
//! `drafting/tests/drafting/recipes.rs`.

use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, undo};
use ludwig_book::family::Values;
use ludwig_book::json::{self, Value};
use ludwig_book::model::Book;
use ludwig_book::recipe::{Input, RecipeDef, RecipeId};

/// A column of 300 by 300 on its middle and its post, in so many places: its width goes half to each side, its height is one number.
pub const COLUMN: &str = r#"{"name":"Column","text":"A square post on a grid.",
"varies":[
 {"name":"width","drawn":300,"least":200,"most":600,"goes":[
  {"step":0,"at":"corners.0.0","by":-0.5},{"step":0,"at":"corners.0.1","by":-0.5},
  {"step":0,"at":"corners.1.0","by":0.5},{"step":0,"at":"corners.1.1","by":0.5}]},
 {"name":"height","drawn":3000,"goes":[{"step":1,"at":"depth"}]},
 {"name":"foot","drawn":0,"goes":[{"step":1,"at":"depth","by":-1}]},
 {"name":"posts","drawn":4,"least":1,"goes":[{"step":2,"at":"columns"}]}],
"steps":[
 {"row":"rectangle","args":{"corners":[[-150,-150],[150,150]]}},
 {"row":"extrude","args":{"outline":"step:0","depth":3000,"name":"Post"},"layer":"Columns"},
 {"row":"array","args":{"part":"step:1","columns":4,"rows":1,"spacing":[4000.5,0]}}]}"#;

pub fn def(text: &str) -> RecipeDef {
    json::from_str(text).unwrap()
}

/// One that runs these others, and draws a circle where it runs none.
pub fn runs(name: &str, others: &[&str]) -> RecipeDef {
    let step = |other: &&str| format!(r#"{{"row":"recipe","args":{{"name":"{other}","at":[0,0]}}}}"#);
    let mut steps: Vec<String> = others.iter().map(step).collect();
    steps.push(r#"{"row":"circle","args":{"center":[0,0],"radius":50}}"#.into());
    def(&format!(r#"{{"name":"{name}","text":"","steps":[{}]}}"#, steps.join(",")))
}

pub fn id(name: &str) -> RecipeId {
    RecipeId(name.to_lowercase())
}

pub struct Kept {
    pub book: Book,
    pub history: History,
    pub at: u64,
}

impl Kept {
    pub fn new(defs: impl IntoIterator<Item = RecipeDef>) -> Self {
        let mut kept = Self { book: Book::new("Recipes"), history: History::default(), at: 0 };
        for def in defs {
            kept.edit(Edit::AddRecipe { id: id(&def.name), def }).unwrap();
        }
        kept
    }

    pub fn edit(&mut self, edit: Edit) -> Result<(), EditError> {
        self.at += 1;
        commit(&mut self.book, &mut self.history, vec![edit], Stamp { nonce: 1, at_ms: self.at }).map(|_| ())
    }

    pub fn why(&mut self, edit: Edit) -> String {
        self.edit(edit).unwrap_err().to_string()
    }

    fn names(&self) -> Vec<&str> {
        self.book.live_recipes().map(|r| &*r.def.name).collect()
    }
}

fn at(def: &RecipeDef, values: &[(&str, f64)]) -> Vec<String> {
    let values = Values(values.iter().map(|(name, v)| ((*name).to_owned(), *v)).collect());
    def.steps_at(&values).unwrap().iter().map(json::to_string).collect()
}

#[test]
fn a_recipe_is_kept_changed_deleted_and_each_is_undone() {
    let mut kept = Kept::new([def(COLUMN)]);
    assert_eq!(kept.names(), ["Column"]);
    let other = RecipeDef { name: "Post".into(), ..def(COLUMN) };
    kept.edit(Edit::SetRecipe { id: id("Column"), def: other }).unwrap();
    assert_eq!(kept.names(), ["Post"]);
    kept.edit(Edit::DeleteRecipe { id: id("Column") }).unwrap();
    assert_eq!(kept.names(), [""; 0]);
    for names in [&["Post"][..], &["Column"], &[]] {
        assert!(undo(&mut kept.book, &mut kept.history, Stamp { nonce: 1, at_ms: 99 }));
        assert_eq!(kept.names(), names);
    }
}

/// The steps lie in the file as they were sent, each number as it was written, and a file without recipes says nothing of them.
#[test]
fn the_file_holds_the_steps_as_they_are_and_an_older_one_is_written_back_unchanged() {
    let kept = Kept::new([def(COLUMN)]);
    let text = kept.book.to_json();
    assert!(text.contains(r#"{"part":"step:1","columns":4,"rows":1,"spacing":[4000.5,0]}"#), "{text}");
    let again = Book::from_json(&text).unwrap();
    assert_eq!((again.to_json(), &again.recipes), (text, &kept.book.recipes));
    let old = Book::new("Old").to_json();
    assert!(!old.contains("recipes"));
    assert_eq!(Book::from_json(&old).unwrap().to_json(), old);
}

/// At its drawn values it gives its own steps to the bit. Else each number goes by its share of the change, two values on one number add up,
/// and a whole number stays one.
#[test]
fn a_value_takes_its_numbers_along_by_their_shares() {
    let column = def(COLUMN);
    let own: Vec<String> = column.steps.iter().map(json::to_string).collect();
    assert_eq!(at(&column, &[]), own);
    assert_eq!(at(&column, &[("width", 300.0), ("height", 3000.0)]), own);
    let steps = at(&column, &[("width", 401.0), ("height", 2800.0), ("foot", 300.0), ("posts", 6.0)]);
    assert_eq!(steps[0], r#"{"row":"rectangle","args":{"corners":[[-200.5,-200.5],[200.5,200.5]]}}"#);
    assert_eq!(steps[1], own[1].replace("3000", "2500"));
    assert_eq!(steps[2], own[2].replace(r#""columns":4"#, r#""columns":6"#));
    assert_eq!(column.steps.iter().map(json::to_string).collect::<Vec<_>>(), own, "and the recipe stays as it is");
}

#[test]
fn a_value_that_cannot_be_is_refused_by_its_name_and_range() {
    let column = def(COLUMN);
    for (name, value, why) in [
        ("width", 199.0, "width 199 is not in its range, 200 to 600"),
        ("width", 601.5, "width 601.5 is not in its range, 200 to 600"),
        ("posts", 0.0, "posts 0 is not in its range, 1 to any"),
        ("depth", 1.0, "Column has no value `depth`: it has width, height, foot, posts"),
    ] {
        assert_eq!(column.steps_at(&Values(vec![(name.into(), value)])).unwrap_err(), why);
    }
    assert!(column.steps_at(&Values(vec![("height".into(), f64::NAN)])).is_err());
}

#[test]
fn a_recipe_that_cannot_run_is_not_kept() {
    let mut kept = Kept::new([def(COLUMN)]);
    for (from, to, why) in [
        (r#""name":"Column""#, r#""name":" ""#, "a recipe needs a name of its own, of at most 64 bytes: ` `"),
        (r#""name":"Column""#, r#""name":"cOLUMN""#, "another recipe has that name"),
        (r#""name":"height""#, r#""name":"width""#, "a value needs a name of its own, of at most 64 bytes: `width`"),
        (r#""least":200"#, r#""least":301"#, "the range of width holds the 300 it is drawn at"),
        (r#""at":"depth"}]"#, r#""at":"name"}]"#, "height goes to `name` of step 1, which is no number there"),
        (r#""at":"depth"}]"#, r#""at":"depth.1"}]"#, "height goes to `depth.1` of step 1, which is no number there"),
        (r#""step":2"#, r#""step":3"#, "posts goes to `columns` of step 3, which is no number there"),
        (r#""by":-1}"#, r#""by":0}"#, "foot goes to `depth` of step 1 by nothing"),
        (r#"[{"step":1,"at":"depth","by":-1}]"#, "[]", "foot takes no number along"),
        (r#""row":"array","#, "", "step 2 names no command"),
        (r#""row":"array""#, r#""row":"keep_recipe""#, "step 2 keeps a recipe, which none can do"),
        (
            r#""row":"array","args":{"#,
            r#""row":"recipe","args":{"use":"a-1","#,
            "step 2 changes what a recipe made: a step runs one by its name",
        ),
        (
            r#""row":"array","args":{"#,
            r#""row":"recipe","args":{"name":"Bay","#,
            "Other runs `Bay`, and no recipe has that name",
        ),
    ] {
        assert!(COLUMN.contains(from), "{from}");
        let bad = COLUMN.replacen(from, to, 1);
        let bad = if to.contains("OLUMN") || to.contains("\" \"") { bad } else { bad.replacen("Column", "Other", 1) };
        assert_eq!(kept.why(Edit::AddRecipe { id: id("other"), def: def(&bad) }), why, "{from} -> {to}");
    }
    let none = RecipeDef { steps: Vec::new(), varies: Vec::new(), ..def(&COLUMN.replace("Column", "Other")) };
    assert_eq!(kept.why(Edit::AddRecipe { id: id("other"), def: none }), "a recipe needs a step");
    let other = def(&COLUMN.replace("Column", "Other"));
    let many = (0..65).map(|n| Input { name: format!("v{n}"), ..other.varies[0].clone() }).collect();
    let many = RecipeDef { varies: many, ..other };
    assert_eq!(kept.why(Edit::AddRecipe { id: id("other"), def: many }), "a recipe has 64 values at most");
    assert_eq!(kept.names(), ["Column"]);
}

/// Recipes run others, never themselves, however far down; and one that another runs is neither deleted nor renamed under it.
#[test]
fn recipes_lie_in_one_another_without_a_loop() {
    let mut kept =
        Kept::new([runs("Louvre", &[]), runs("Bay", &["Louvre", "Louvre"]), runs("Facade", &["bay", "Louvre"])]);
    let set = |name: &str, def| Edit::SetRecipe { id: id(name), def };
    assert_eq!(kept.why(set("Louvre", runs("Louvre", &["Louvre"]))), "Louvre would run itself");
    assert_eq!(
        kept.why(set("Louvre", runs("Louvre", &["Facade"]))),
        "Louvre would run itself: Louvre, Facade, Bay, Louvre"
    );
    let why = "Bay runs Louvre: change or delete that one first";
    assert_eq!(kept.why(Edit::DeleteRecipe { id: id("Louvre") }), why);
    assert_eq!(kept.why(set("Louvre", runs("Blade", &[]))), why);
    // Another case is the same name, and what nobody runs goes.
    kept.edit(set("Louvre", runs("LOUVRE", &[]))).unwrap();
    kept.edit(Edit::DeleteRecipe { id: id("Facade") }).unwrap();
    assert_eq!(kept.names(), ["LOUVRE", "Bay"]);
}

/// Sixteen lie in one another and no more, and they run ten thousand steps in all and no more: a few that run one another often would never end.
#[test]
fn recipes_lie_sixteen_deep_and_run_ten_thousand_steps_at_most() {
    let add = |n: usize, times: usize| {
        let under = format!("R{}", n - 1);
        Edit::AddRecipe { id: id(&format!("R{n}")), def: runs(&format!("R{n}"), &vec![&*under; times]) }
    };
    let mut kept = Kept::new([runs("R1", &[])]);
    (2..=16).for_each(|n| kept.edit(add(n, 1)).unwrap());
    assert_eq!(kept.why(add(17, 1)), "recipes lie 16 deep in one another at most, and R17 would be deeper");
    let mut kept = Kept::new([runs("R1", &[])]);
    (2..=3).for_each(|n| kept.edit(add(n, 40)).unwrap());
    let why = "R4 would run 131281 steps with those of the recipes in it, and 10000 is the most";
    assert_eq!(kept.why(add(4, 40)), why);
}

/// A file may hold what no edit would have kept: it is not run.
#[test]
fn two_copies_that_make_a_loop_together_hold_recipes_that_do_not_run() {
    let mut a = Kept::new([runs("Bay", &[]), runs("Louvre", &[])]);
    let mut b = Kept { book: a.book.clone(), history: History::default(), at: 10 };
    a.edit(Edit::SetRecipe { id: id("Bay"), def: runs("Bay", &["Louvre"]) }).unwrap();
    b.edit(Edit::SetRecipe { id: id("Louvre"), def: runs("Louvre", &["Bay"]) }).unwrap();
    merge(&mut a.book, &b.book);
    let bay = a.book.recipe_named("Bay", None).unwrap();
    assert_eq!(bay.def.can_run(&a.book).unwrap_err(), "Bay would run itself: Bay, Louvre, Bay");
}

#[test]
fn two_copies_of_a_project_come_together_with_the_recipes_of_both() {
    let mut a = Kept::new([def(COLUMN)]);
    let mut b = Kept { book: a.book.clone(), history: History::default(), at: 10 };
    a.edit(Edit::AddRecipe { id: id("Bay"), def: runs("Bay", &["Column"]) }).unwrap();
    b.edit(Edit::SetRecipe { id: id("Column"), def: RecipeDef { text: "Ours.".into(), ..def(COLUMN) } }).unwrap();
    assert_eq!(merge(&mut a.book, &b.book), 1);
    assert_eq!(merge(&mut b.book, &a.book), 1);
    assert_eq!(a.book.to_json(), b.book.to_json());
    assert_eq!(a.book.recipe_named("column", None).unwrap().def.text, "Ours.");
}

/// A step is kept whole, whatever it says: only the command it names can judge it.
#[test]
fn a_step_is_kept_with_all_that_it_says() {
    let odd =
        r#"{"name":"Odd","text":"","steps":[{"row":"x","args":{"a":[null,true,-0.0,-7,1e+300],"b":{"c":"step:0"}}}]}"#;
    let kept = Kept::new([def(odd)]);
    let text = kept.book.to_json();
    let again = Book::from_json(&text).unwrap();
    assert_eq!(again.to_json(), text);
    let Value::Obj(step) = &again.recipes[0].def.steps[0] else { panic!("no step") };
    assert_eq!(json::to_string(&step[1].1), r#"{"a":[null,true,-0.0,-7,1e+300],"b":{"c":"step:0"}}"#);
}
