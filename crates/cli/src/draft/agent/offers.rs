//! Answers to press under a local model's last line (V529), as a connected program gives them with `talk`. A small model that also
//! has to draw forgets them, so it is asked for them alone afterwards, in one short question with Ludwig's facts and no tools.
//! What is open Ludwig words itself: it knows that exactly.

use ludwig_llm::{Input, Part, Request};
use serde_json::Value;

/// Fewer are no choice, more are too many.
const FEWEST: usize = 2;
const MOST: usize = 4;
/// How many of them may be about what is open: the others are about what was talked of.
const OPEN: usize = 2;
/// The longest one, in characters, as for a connected program. Cut, a sentence would say something else.
const LENGTH: usize = 90;
/// How many solids and sheets the model is told of.
const NAMED: usize = 12;
/// How much of what was said it reads, in characters.
const SAID: usize = 1500;
const MAX_TOKENS: u32 = 200;

const TASK: &str = "You write the keys under a chat in a drawing program. A person draws with an assistant, who just answered. \
Write 3 short lines that the person could say to the assistant next. Each is one piece of work on the drawing, done at once \
without asking back: it changes, adds or shows something, and the three are different in kind. What the facts list is already \
drawn: never ask to draw it again, and write no key that is there already. Call things by their names in the facts, and give a \
size in mm where one is needed. If something is picked, every line is about that; else what was just made comes first. If the \
assistant asked for a size, the lines are three different sizes. One line each, at most 12 words, nothing else.";

/// Two talks and their keys: a small model follows these more surely than the rules.
const SHOWN: [(&str, &str); 2] = [
    (
        "Already drawn:\n- solids: Wall, 2400 high; Gate, 2000 high\n- sheets: Garden\n- picked: Gate\n\n\
         The person said: This is too narrow.\nThe assistant answered: The gate is 1000 mm wide. How wide should it be?",
        "Make Gate 1200 wide\nMake Gate 1500 wide\nMake Gate 1100 wide",
    ),
    (
        "Already drawn:\n- solids: Wall, 2400 high; Gate, 2000 high\n- sheets: Garden\n\n\
         The person said: Is the wall straight?\nThe assistant answered: Yes, it runs straight for 6000 mm.",
        "Put a dimension on the length of Wall\nMake Wall 300 thick\nAdd a second Gate at the end of Wall",
    ),
];

/// The question for the model named `model`, after it answered `answer` to `text`. `look` is the record of all the sheets.
pub(super) fn question(model: &str, look: &Value, text: &str, answer: &str) -> Request {
    let said = |text: &str| text.chars().take(SAID).collect::<String>().replace('\n', " ");
    let now = format!(
        "Already drawn:\n{}\n\nThe person said: {}\nThe assistant answered: {}",
        facts(look),
        said(text),
        said(answer)
    );
    let shown = SHOWN
        .into_iter()
        .flat_map(|(asked, keys)| [Input::User(asked.into()), Input::Assistant(vec![Part::Text(keys.into())])]);
    Request {
        model: model.into(),
        system: Some(TASK.into()),
        messages: shown.chain([Input::User(now)]).collect(),
        tools: Vec::new(),
        max_tokens: Some(MAX_TOKENS),
        effort: Some("none"),
    }
}

/// The names in the rows of `of`, each with what `more` adds.
fn names(of: &Value, more: impl Fn(&Value) -> String) -> Vec<String> {
    let rows = of.as_array().into_iter().flatten();
    rows.filter_map(|row| Some(format!("{}{}", row["name"].as_str()?, more(row)))).collect()
}

fn facts(look: &Value) -> String {
    let high = |solid: &Value| {
        let alike = solid["count"].as_u64().filter(|n| *n > 1).map(|n| format!(", {n} alike"));
        let height = solid["height"].as_array().and_then(|h| Some(h.get(1)?.as_f64()? - h.first()?.as_f64()?));
        alike.unwrap_or_default() + &height.map(|h| format!(", {h:.0} high")).unwrap_or_default()
    };
    let person = &look["person"];
    let picked: Vec<String> = person["solid"]["name"].as_str().map(str::to_owned).into_iter().collect();
    let all = [
        ("solids", names(&look["solids"], high)),
        ("sheets", names(&look["rows"], |_| String::new())),
        ("picked", picked),
        ("keys there already", open(look)),
    ];
    let line = |(what, mut names): (&str, Vec<String>)| {
        names.truncate(NAMED);
        (!names.is_empty()).then(|| format!("- {what}: {}", names.join("; ")))
    };
    let lines: Vec<String> = all.into_iter().filter_map(line).collect();
    if lines.is_empty() { "- nothing yet".into() } else { lines.join("\n") }
}

/// What is open, one of each kind, as the person would ask for it.
fn open(look: &Value) -> Vec<String> {
    let first = |what: &str| names(&look["open"][what], |_| String::new()).into_iter().next();
    let all = [
        first("solids_that_did_not_pass").map(|name| format!("Put {name} right")),
        first("sketches_newer_than_the_solids").map(|name| format!("Make {name} a solid")),
        first("views_over_one_another").map(|name| format!("Move the views on {name} apart")),
    ];
    all.into_iter().flatten().take(OPEN).collect()
}

/// A line of the model without the mark of a list.
fn bare(line: &str) -> String {
    let line = line.trim();
    let after = line.trim_start_matches(|c: char| c.is_ascii_digit());
    after.strip_prefix(['.', ')']).unwrap_or(line).trim_matches(['-', '*', '•', '"', '.', ' ']).to_owned()
}

/// The answers to press: what is open first, then `reply`, a line each.
pub(super) fn offers(look: &Value, text: &str, reply: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for one in open(look).into_iter().chain(reply.lines().map(bare)) {
        let known = |other: &str| other.trim().eq_ignore_ascii_case(&one);
        if !one.is_empty() && one.chars().count() <= LENGTH && !known(text) && !all.iter().any(|o| known(o)) {
            all.push(one);
        }
    }
    all.truncate(MOST);
    if all.len() < FEWEST {
        all.clear();
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn look() -> Value {
        json!({
            "rows": [{"name": "Frame", "id": "a"}, {"name": "Sketch 1", "id": "b"}],
            "solids": [{"name": "Post", "count": 4, "height": [0, 2500]}, {"name": "Table", "count": 1, "height": [100, 850]}],
            "person": {"solid": {"id": "c", "name": "Table"}},
            "open": {
                "solids_that_did_not_pass": [{"id": "c", "name": "Table", "why": "."}, {"id": "d", "name": "Post", "why": "."}],
                "sketches_newer_than_the_solids": [{"sheet": "b", "name": "Sketch 1"}],
                "views_over_one_another": [{"sheet": "e", "name": "Plan A3"}],
            },
        })
    }

    #[test]
    fn the_question_has_the_facts_and_no_tools() {
        let request = question("small", &look(), "What now?\n", "You have a table.");
        assert!(request.tools.is_empty() && request.effort == Some("none"));
        let Some(Input::User(asked)) = request.messages.last() else { panic!("the question is last") };
        assert_eq!(
            asked,
            "Already drawn:\n- solids: Post, 4 alike, 2500 high; Table, 750 high\n- sheets: Frame; Sketch 1\n- picked: Table\n- keys there already: \
             Put Table right; Make Sketch 1 a solid\n\nThe person said: What now? \nThe assistant answered: You have a table."
        );
        let Some(Input::User(asked)) = question("small", &json!({}), "A shed", "Yes.").messages.pop() else { panic!() };
        assert!(asked.starts_with("Already drawn:\n- nothing yet\n"), "{asked}");
    }

    #[test]
    fn what_is_open_comes_first_and_the_models_lines_after_it() {
        let reply = "1. Make Table 800 high.\n- \"Add a bench\"\n\n3 posts more\n4) Show Frame from above";
        let of = |look: &Value, text: &str, reply: &str| offers(look, text, reply).join("|");
        assert_eq!(of(&look(), "And?", reply), "Put Table right|Make Sketch 1 a solid|Make Table 800 high|Add a bench");
        let nothing = json!({});
        assert_eq!(of(&nothing, "And?", reply), "Make Table 800 high|Add a bench|3 posts more|Show Frame from above");
        // What the person has just said, what is there twice and what is too long for a key are none; one alone is no choice.
        let long = "x".repeat(LENGTH + 1);
        assert_eq!(of(&nothing, "add a bench", &format!("Add a bench\nA\na\nB\n{long}")), "A|B");
        assert_eq!(of(&nothing, "add a bench", "Add a bench\nA"), "");
        assert_eq!(of(&look(), "And?", ""), "Put Table right|Make Sketch 1 a solid");
    }
}
