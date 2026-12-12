//! The wire form of a command: one flat record, `{"do": verb, ...fields}`, read in one pass and then checked
//! into a typed [`Command`]. One record shape for every verb keeps the parser to a single path instead of one per
//! verb, which is most of what the module would otherwise weigh.

use serde::Deserialize;

use super::command::{Command, Tint};
use super::{Prefs, Restyle};
use crate::fill::Pattern;
use crate::model::{Edge, SheetKind, Sticky};
use crate::paper::Stock;
use crate::pen::{Dash, Medium, Size};
use crate::record::{Missing, need};
use crate::taps::LiftOn;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Verb {
    Pick,
    Undo,
    Redo,
    Style,
    Cycle,
    Delete,
    Text,
    Finish,
    Cancel,
    Resize,
    Zoom,
    Home,
    Lift,
    Load,
    NewSheet,
    Select,
    RenameSheet,
    SheetState,
    Look,
    Scale,
    Step,
    Calibrate,
    Prefs,
    MoveSheet,
    DeleteSheet,
}

/// Every field any verb takes; a verb reads the ones it needs and ignores the rest.
#[derive(Deserialize)]
pub(super) struct Envelope {
    #[serde(rename = "do")]
    verb: Verb,
    tool: Option<String>,
    medium: Option<Medium>,
    size: Option<Size>,
    dash: Option<Dash>,
    colour: Option<Tint>,
    pattern: Option<Pattern>,
    sticky: Option<Sticky>,
    text: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    k: Option<f64>,
    on: Option<LiftOn>,
    book: Option<String>,
    kind: Option<SheetKind>,
    name: Option<String>,
    sheet: Option<String>,
    hidden: Option<bool>,
    locked: Option<bool>,
    veil: Option<f64>,
    by: Option<i32>,
    paper: Option<Stock>,
    edge: Option<Edge>,
    format: Option<String>,
    landscape: Option<bool>,
    n: Option<f64>,
    px_per_mm: Option<f64>,
    prefs: Option<Box<Prefs>>,
}

impl TryFrom<Envelope> for Command {
    type Error = Missing;

    fn try_from(e: Envelope) -> Result<Command, Missing> {
        let sheet = || need(e.sheet.clone(), "sheet");
        Ok(match e.verb {
            Verb::Pick => Command::Pick { tool: need(e.tool, "tool")? },
            Verb::Undo => Command::Undo,
            Verb::Redo => Command::Redo,
            Verb::Style => Command::Style {
                medium: e.medium,
                size: e.size,
                dash: e.dash,
                colour: e.colour,
                pattern: e.pattern,
                sticky: e.sticky,
            },
            Verb::Cycle => Command::Cycle,
            Verb::Delete => Command::Delete,
            Verb::Text => Command::Text { text: need(e.text, "text")?, width: e.width },
            Verb::Finish => Command::Finish,
            Verb::Cancel => Command::Cancel,
            Verb::Resize => Command::Resize { width: need(e.width, "width")?, height: need(e.height, "height")? },
            Verb::Zoom => Command::Zoom { k: need(e.k, "k")? },
            Verb::Home => Command::Home,
            Verb::Lift => Command::Lift { on: need(e.on, "on")? },
            Verb::Load => Command::Load { book: need(e.book, "book")? },
            Verb::NewSheet => Command::NewSheet { kind: need(e.kind, "kind")?, name: need(e.name, "name")? },
            Verb::Select => Command::Select { sheet: sheet()? },
            Verb::RenameSheet => Command::RenameSheet { sheet: sheet()?, name: need(e.name, "name")? },
            Verb::SheetState => Command::SheetState { sheet: sheet()?, hidden: e.hidden, locked: e.locked },
            Verb::Look => Command::Look {
                sheet: sheet()?,
                restyle: Restyle {
                    paper: e.paper,
                    veil: e.veil,
                    edge: e.edge,
                    format: e.format,
                    landscape: e.landscape,
                },
            },
            Verb::Scale => Command::Scale { sheet: sheet()?, n: e.n },
            Verb::Step => Command::Step { by: need(e.by, "by")? },
            Verb::Calibrate => Command::Calibrate { px_per_mm: need(e.px_per_mm, "px_per_mm")? },
            Verb::Prefs => Command::Prefs { prefs: need(e.prefs, "prefs")? },
            Verb::MoveSheet => Command::MoveSheet { sheet: sheet()?, by: need(e.by, "by")? },
            Verb::DeleteSheet => Command::DeleteSheet { sheet: sheet()? },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Result<Command, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    #[test]
    fn every_verb_reads_from_one_record() {
        assert_eq!(read(r#"{"do":"pick","tool":"eraser"}"#), Ok(Command::Pick { tool: "eraser".into() }));
        assert_eq!(read(r#"{"do":"undo"}"#), Ok(Command::Undo));
        assert_eq!(read(r#"{"do":"text","text":"a"}"#), Ok(Command::Text { text: "a".into(), width: None }));
        assert_eq!(
            read(r#"{"do":"move_sheet","sheet":"s1","by":-1}"#),
            Ok(Command::MoveSheet { sheet: "s1".into(), by: -1 })
        );
        assert_eq!(
            read(r#"{"do":"style","colour":"medium"}"#),
            Ok(Command::Style {
                medium: None,
                size: None,
                dash: None,
                colour: Some(Tint::Medium),
                pattern: None,
                sticky: None
            })
        );
    }

    #[test]
    fn a_verb_without_its_field_or_an_unknown_verb_is_refused() {
        assert!(read(r#"{"do":"pick"}"#).unwrap_err().contains("`tool`"));
        assert!(read(r#"{"do":"calibrate"}"#).unwrap_err().contains("`px_per_mm`"));
        assert!(read(r#"{"do":"fly"}"#).is_err());
        assert!(read(r#"{"tool":"pen"}"#).is_err());
    }
}
