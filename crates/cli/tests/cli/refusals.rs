//! What the command line says when it does nothing (LC7): it ends with 1 where the drawing refuses, 2 for a wrong use and 3
//! for a file; a refused `draft call` is data on standard output, with its code and its step, and a line on standard error.

use super::draft::run;
use super::no_solid::id;
use serde_json::{Value, json};

const PAGE: &str = include_str!("../../../book/tests/golden/page-a4-book.json");

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

/// An empty drawing of its own, and its folder.
fn drawing(name: &str) -> (String, String) {
    let folder = std::env::temp_dir().join(format!("ludwig-refusals-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (book, folder) = (folder.join("book.json").display().to_string(), folder.display().to_string());
    let _ = std::fs::remove_file(&book);
    assert!(run(&["new", &book], "").status.success());
    (book, folder)
}

#[test]
fn a_refused_call_is_told_as_data_with_its_code_and_step() {
    let (book, folder) = drawing("call");
    let gone = format!("{folder}/gone.json");
    let line = r#"{"refs":[[0,0],[9,0]]}"#;
    let long = r#"[{"item":0,"length":10}]"#;
    // What is asked, how it ends, its code, its step, and a few of its words.
    type Row<'a> = (&'a [&'a str], i32, &'a str, Value, &'a str);
    let table: &[Row] = &[
        (&[&book, "line", r#"{"refs":[[0,0],[0,0]]}"#], 1, "refused", json!(null), "the same point"),
        (&[&book, "line", line, "--checks", long], 1, "check_failed", json!(null), "a check is not met"),
        (&[&book, "line", line, "--layer", "Roof"], 1, "no_layer", json!(null), "no layer `Roof`"),
        (&[&book, "line", line, "--sheet", "gone"], 1, "no_sheet", json!(null), "gone"),
        (
            &[&book, "line", line, "--then", r#"[{"row":"extrude","args":{"outline":"step:0","depth":5}}]"#],
            1,
            "refused",
            json!(1),
            "step 1, extrude: ",
        ),
        (
            &[&book, "line", line, "--then", r#"[{"row":"line","args":{"refs":[[0,0],[1,0]]},"layer":"Roof"}]"#],
            1,
            "refused",
            json!(1),
            "no layer `Roof`",
        ),
        (&[&book, "extrud", "{}"], 2, "unknown_row", json!(null), "near it: extrude"),
        (
            &[&book, "line", line, "--then", r#"[{"row":"extrud","args":{}}]"#],
            2,
            "unknown_row",
            json!(1),
            "ludwig draft help",
        ),
        (&[&book, "line", r#"{"refz":1}"#], 2, "bad_arguments", json!(null), "line takes refs"),
        (
            &[&book, "line", line, "--then", r#"[{"row":"line","args":{"refz":1}}]"#],
            2,
            "bad_arguments",
            json!(1),
            "then[0].args.refz",
        ),
        (&[&book, "line", "{"], 2, "wrong_use", json!(null), "ARGS is no JSON"),
        (&[&book, "line", "{}", "--shet", "a"], 2, "wrong_use", json!(null), "ludwig draft call BOOK ROW"),
        (&[&gone, "line", line], 3, "file", json!(null), "missing book"),
        (&[&folder, "line", line], 3, "file", json!(null), "reading"),
    ];
    let before = std::fs::read(&book).unwrap();
    for (asked, exit, code, step, words) in table {
        let out = run(&[&["call"], *asked].concat(), "");
        let (told, said) = (text(out.stdout), text(out.stderr));
        assert_eq!(out.status.code(), Some(*exit), "{asked:?}: {said}");
        let told: Value = serde_json::from_str(&told).unwrap_or_else(|e| panic!("{asked:?}: {e}: {told}"));
        let refused = &told["refused"];
        assert_eq!((&refused["code"], &refused["step"]), (&json!(code), step), "{asked:?}: {told}");
        let message = refused["message"].as_str().unwrap();
        assert!(message.contains(words) && said == format!("ludwig: {message}\n"), "{asked:?}: {told}\n{said}");
    }
    assert!(std::fs::read(&book).unwrap() == before, "a refusal changed the book");
}

#[test]
fn every_command_ends_with_1_refused_2_wrong_use_and_3_a_file() {
    let (book, folder) = drawing("ends");
    let (gone, text_file) = (format!("{folder}/gone.json"), format!("{folder}/notes.json"));
    std::fs::write(&text_file, "a shopping list").unwrap();
    for (asked, exit, words) in [
        (&["pdf", "-", "gone"][..], 1, "no live sheet"),
        (&["item", "-", "s", "gone"], 1, "no live item"),
        (&["step", &book], 1, "there is no solid to write"),
        (&["pdff", "-", "s"], 2, "near it: pdf"),
        (&["pdf", "-"], 2, "usage: ludwig draft pdf BOOK SHEET_ID"),
        (&["sheets", "-", "many"], 2, "invalid offset"),
        (&["new", "-"], 2, "a book file"),
        (&["mcp", &book, "--approve", "maybe"], 2, "--approve takes"),
        (&["pdf", &gone, "s"], 3, "reading"),
        (&["sheets", &text_file], 3, "notes.json"),
        (&["new", &book], 3, "is there already"),
        (&["import", &book, &gone], 3, "reading"),
        (&["mcp", &gone], 3, "missing book"),
        (&["mcp", &gone], 3, "ludwig draft new"),
        (&["open", &gone, "--page", &folder], 3, "has no index.html"),
    ] {
        let out = run(asked, PAGE);
        let said = text(out.stderr);
        assert!(out.status.code() == Some(exit) && said.contains(words), "{asked:?}: {:?} {said}", out.status);
        assert!(out.stdout.is_empty(), "{asked:?}");
    }
}

#[test]
fn help_shows_one_command_and_what_it_takes() {
    let help = |of: &[&str]| {
        let out = run(&[&["help"], of].concat(), "");
        assert!(out.status.success() && out.stderr.is_empty(), "{of:?}");
        text(out.stdout)
    };
    let all = help(&[]);
    assert!(all.contains("ludwig draft call BOOK ROW") && all.contains("ludwig draft help"), "{all}");
    let pdf = help(&["pdf"]);
    assert!(pdf.contains("ludwig draft pdf BOOK SHEET_ID") && pdf.lines().count() <= 3, "{pdf}");
    let shell = help(&["shell"]);
    assert!(shell.contains("Hollows a solid out") && shell.contains("ludwig draft call BOOK shell '{"), "{shell}");
    assert!(["part", "thick", "open"].iter().all(|f| shell.contains(&format!("\n  {f}: "))), "{shell}");
    let out = run(&["help", "shel"], "");
    assert!(out.status.code() == Some(2) && text(out.stderr).contains("near it: shell"));
}

#[test]
fn the_example_that_help_shows_runs_as_it_is_written() {
    let (book, _) = drawing("example");
    let out = run(&["help", "new_figure"], "");
    let shown = text(out.stdout);
    let args = shown.split_once('\'').and_then(|(_, rest)| rest.split_once('\'')).expect("an example").0;
    let made = run(&["call", &book, "new_figure", args], "");
    assert!(made.status.success(), "{}", text(made.stderr));
    assert!(!id(&serde_json::from_slice::<Value>(&made.stdout).unwrap()["figures"][0]).is_empty());
}
