//! The wire form of a command: one flat record, `{"do": verb, ...fields}`. The verb says which fields to read; a
//! field a verb does not take is ignored, a field it needs must be there, and an optional one may be absent or
//! null.

use super::assist::Reassist;
use super::command::{Command, Tint};
use super::display::Stored;
use super::fitting::Clicked;
use super::folders::Together;
use super::gather::By;
use super::points::PointsTo;
use super::sight::Sighted;
use super::turn::Turned;
use super::{Relayer, Restyle};
use ludwig_book::grid::GridId;
use ludwig_book::json::{Error, Fields, FromJson, Value, names};
use ludwig_book::pen::Colour;

#[derive(Clone, Copy, PartialEq)]
enum Verb {
    Run,
    Pick,
    Mode,
    InView,
    OwnModes,
    Program,
    Undo,
    Redo,
    Style,
    Turn,
    Cycle,
    Part,
    Parts,
    Aside,
    OwnKey,
    Once,
    Again,
    Sift,
    Preview,
    LightOn,
    LightOf,
    OnName,
    Arrow,
    Sight,
    TurnNumber,
    Delete,
    Text,
    Finish,
    Typed,
    Typing,
    Line,
    Cancel,
    Shift,
    Resize,
    Zoom,
    PanView,
    Home,
    Lift,
    TapGap,
    InstrumentEdge,
    Assist,
    Points,
    Stabilization,
    InstrumentSize,
    Display,
    Load,
    Open,
    NewSheet,
    NewFigure,
    SketchView,
    Keep,
    KeepBehind,
    Select,
    RenameSheet,
    SheetState,
    Together,
    Look,
    Title,
    Scale,
    Step,
    Calibrate,
    Prefs,
    MoveSheet,
    DeleteSheet,
    CopySketch,
    Hang,
    Unhang,
    BesideSolids,
    Outline,
    NewLayer,
    SetLayer,
    DeleteLayer,
    ChooseOn,
    PickLayer,
    LeaveOut,
    LayerAlone,
    Row,
    Ai,
    Tell,
    Plan,
    Answer,
    TouchPrint,
    Kind,
    Like,
}

names!(Verb {
    Run: "run",
    Pick: "pick",
    Mode: "mode",
    InView: "in_view",
    OwnModes: "own_modes",
    Program: "program",
    Undo: "undo",
    Redo: "redo",
    Style: "style",
    Turn: "turn",
    Cycle: "cycle",
    Part: "part",
    Parts: "parts",
    Aside: "aside",
    OwnKey: "own_key",
    Once: "once",
    Again: "again",
    Sift: "sift",
    Preview: "preview",
    LightOn: "light_on",
    LightOf: "light_of",
    OnName: "on_name",
    Arrow: "arrow",
    Sight: "sight",
    TurnNumber: "turn_number",
    Delete: "delete",
    Text: "text",
    Finish: "finish",
    Typed: "typed",
    Typing: "typing",
    Line: "line",
    Cancel: "cancel",
    Shift: "shift",
    Resize: "resize",
    Zoom: "zoom",
    PanView: "pan_view",
    Home: "home",
    Lift: "lift",
    TapGap: "tap_gap",
    InstrumentEdge: "instrument_edge",
    Assist: "assist",
    Points: "points",
    Stabilization: "stabilization",
    InstrumentSize: "instrument_size",
    Display: "display",
    Load: "load",
    Open: "open",
    NewSheet: "new_sheet",
    NewFigure: "new_figure",
    SketchView: "sketch_view",
    Keep: "keep",
    KeepBehind: "keep_behind",
    Select: "select",
    RenameSheet: "rename_sheet",
    SheetState: "sheet_state",
    Together: "together",
    Look: "look",
    Title: "title",
    Scale: "scale",
    Step: "step",
    Calibrate: "calibrate",
    Prefs: "prefs",
    MoveSheet: "move_sheet",
    DeleteSheet: "delete_sheet",
    CopySketch: "copy_sketch",
    Hang: "hang",
    Unhang: "unhang",
    BesideSolids: "beside_solids",
    Outline: "outline",
    NewLayer: "new_layer",
    SetLayer: "set_layer",
    DeleteLayer: "delete_layer",
    ChooseOn: "choose_on",
    PickLayer: "pick_layer",
    LeaveOut: "leave_out",
    LayerAlone: "layer_alone",
    Row: "row",
    Ai: "ai",
    Tell: "tell",
    Plan: "plan",
    Answer: "answer",
    TouchPrint: "touch_print",
    Kind: "kind",
    Like: "like",
});

impl FromJson for Command {
    #[expect(clippy::too_many_lines, reason = "one table: each verb with its fields")]
    fn read(v: &Value) -> Result<Command, Error> {
        let f = Fields::of(v)?;
        Ok(match f.req("do")? {
            Verb::Run => Command::Run { id: f.req("id")?, key: f.opt("key")? },
            Verb::Pick => match f.opt("of")? {
                Some(of) => Command::PickOf { tool: f.req("tool")?, of },
                None => Command::Pick { tool: f.req("tool")? },
            },
            Verb::Mode => Command::Mode { mode: f.req("mode")? },
            Verb::InView => Command::InView { space: f.req("space")? },
            Verb::OwnModes => Command::OwnModes { modes: f.opt("modes")?, offer: f.opt("offer")? },
            Verb::Program => Command::Program { program: f.req("program")? },
            Verb::Undo => Command::Undo,
            Verb::Redo => Command::Redo,
            Verb::Style => style(&f)?,
            Verb::Turn => Command::Turn { to: f.req("to")?, fine: f.or("fine", false)? },
            Verb::Cycle => Command::Cycle,
            Verb::Part => {
                Command::Part { part: f.opt("part")?, place: f.opt("place")?, by: By::read(v)?, seen: f.opt("seen")? }
            }
            Verb::Parts => Command::Parts { parts: f.req("parts")?, by: By::read(v)?, framed: f.opt("window")? },
            Verb::Again => Command::Again,
            Verb::Aside => Command::Aside { at: f.opt("at")?, on: f.opt("on")?, by: Clicked::read(v)? },
            Verb::OwnKey => Command::OwnKey { id: f.opt("id")?, on: f.or("on", true)? },
            Verb::Once => Command::Once { kind: f.opt("kind")? },
            Verb::Sift => Command::Sift(f.req("steps")?),
            Verb::Preview => Command::Preview(f.opt("steps")?),
            Verb::LightOn => Command::LightOn { layers: f.or("layers", Vec::new())? },
            Verb::LightOf => Command::LightOf { material: f.opt("material")? },
            Verb::OnName => Command::OnName(f.opt("grid")?.map(|id| Ok((GridId(id), f.req("key")?))).transpose()?),
            Verb::Arrow => Command::Arrow(f.req("way")?),
            Verb::Sight => Command::Sight(Sighted::read(v)?),
            Verb::TurnNumber => Command::TurnNumber(Turned::read(v)?),
            Verb::Delete => Command::Delete,
            Verb::Text => Command::Text { text: f.req("text")?, width: f.opt("width")? },
            Verb::Typed => Command::Typed { text: f.req("text")? },
            Verb::Typing => Command::Typing { text: f.req("text")? },
            Verb::Line => Command::Line { open: f.req("open")?, lent: f.or("lent", false)? },
            Verb::Finish => Command::Finish,
            Verb::Cancel => Command::Cancel,
            Verb::Shift => Command::Shift { on: f.req("on")? },
            Verb::Resize => Command::Resize { width: f.req("width")?, height: f.req("height")?, from: f.opt("from")? },
            Verb::Zoom => Command::Zoom { k: f.req("k")? },
            Verb::PanView => Command::PanView { dx: f.req("dx")?, dy: f.req("dy")? },
            Verb::Home => Command::Home,
            Verb::Lift => Command::Lift { on: f.req("on")? },
            Verb::TapGap => Command::TapGap { ms: f.req("ms")? },
            Verb::InstrumentEdge => Command::InstrumentEdge { alignment: f.req("alignment")? },
            Verb::Assist => Command::Assist(Reassist::read(v)?),
            Verb::Points => Command::Points(PointsTo::read(v)?),
            Verb::Stabilization => Command::Stabilization { percent: f.opt("percent")? },
            Verb::InstrumentSize => Command::InstrumentSize { kind: f.req("kind")?, percent: f.req("percent")? },
            Verb::Display => Command::Display { display: f.req::<Stored<_>>("display")?.0 },
            Verb::Load => Command::Load { book: f.req("book")? },
            Verb::Open => Command::Open { book: f.req("book")? },
            Verb::NewSheet => Command::NewSheet { kind: f.req("kind")?, name: f.or("name", String::new())? },
            Verb::NewFigure => Command::NewFigure { name: f.or("name", String::new())? },
            Verb::SketchView => {
                Command::SketchView { frame: f.req("frame")?, half: f.req("half")?, anew: f.or("anew", false)? }
            }
            Verb::Keep => Command::Keep {
                hash: f.req("hash")?,
                w: f.req("w")?,
                h: f.req("h")?,
                at: f.req("at")?,
                across: f.req("across")?,
                name: f.req("name")?,
            },
            Verb::KeepBehind => Command::KeepBehind {
                sheet: f.req("sheet")?,
                hash: f.req("hash")?,
                w: f.req("w")?,
                h: f.req("h")?,
                place: f.req("place")?,
            },
            Verb::Select => Command::Select { sheet: f.req("sheet")? },
            Verb::RenameSheet => Command::RenameSheet { sheet: f.req("sheet")?, name: f.req("name")? },
            Verb::SheetState => {
                let (hidden, locked, opacity) = (f.opt("hidden")?, f.opt("locked")?, f.opt("opacity")?);
                Command::SheetState {
                    sheet: f.req("sheet")?,
                    hidden,
                    locked,
                    opacity,
                    below: f.opt("below")?,
                    sun: f.opt("sun")?,
                }
            }
            Verb::Together => Command::Together(Together::read(v)?),
            Verb::Look => Command::Look { sheet: f.req("sheet")?, restyle: restyle(&f)? },
            Verb::Title => Command::Title { sheet: f.req("sheet")?, title: f.opt("title")? },
            Verb::Scale => Command::Scale { sheet: f.req("sheet")?, n: f.opt("n")? },
            Verb::Step => Command::Step { by: f.req("by")? },
            Verb::Calibrate => Command::Calibrate { px_per_mm: f.req("px_per_mm")? },
            Verb::Prefs => Command::Prefs { prefs: f.req("prefs")? },
            Verb::MoveSheet => Command::MoveSheet { sheet: f.req("sheet")?, by: f.req("by")? },
            Verb::DeleteSheet => Command::DeleteSheet { sheet: f.req("sheet")? },
            Verb::Hang => Command::Hang { sheet: f.req("sheet")?, thing: f.req("thing")? },
            Verb::Unhang => Command::Unhang { sheet: f.req("sheet")?, at: f.req::<u32>("at")? as usize },
            Verb::CopySketch => Command::CopySketch { sheet: f.req("sheet")? },
            Verb::BesideSolids => Command::BesideSolids,
            Verb::Outline => Command::Outline { part: f.req("part")? },
            Verb::NewLayer => Command::NewLayer { name: f.req("name")?, system: f.opt("system")? },
            Verb::SetLayer => Command::SetLayer { layers: layers(&f)?, change: Relayer::read(&f)? },
            Verb::DeleteLayer => Command::DeleteLayer { layers: layers(&f)? },
            Verb::ChooseOn => Command::ChooseOn { layers: layers(&f)? },
            Verb::LeaveOut => Command::LeaveOut { layers: layers(&f)?, out: f.req("out")? },
            Verb::LayerAlone => Command::LayerAlone { layer: f.req("layer")? },
            Verb::PickLayer => Command::PickLayer { layer: f.opt("layer")? },
            Verb::Row => {
                let args = f.get("args")?.cloned().ok_or_else(|| Error::new("the row's arguments").in_field("args"))?;
                Command::Row { id: f.req("id")?, sheet: f.req("sheet")?, args }
            }
            Verb::Ai => Command::Ai {
                open: f.opt("open")?,
                tab: f.opt("tab")?,
                model: f.opt("model")?,
                ask: f.opt("ask")?,
                pace: f.opt("pace")?,
                follow: f.opt("follow")?,
            },
            Verb::Tell => Command::Tell { words: f.req("words")? },
            Verb::Plan => Command::Plan {
                step: f.opt("step")?,
                to: f.opt("to")?,
                does: f.opt("does")?,
                start: f.or("start", false)?,
            },
            Verb::Answer => Command::Answer {
                proposal: f.req("proposal")?,
                yes: f.req("yes")?,
                words: f.or("words", String::new())?,
            },
            Verb::TouchPrint => Command::TouchPrint { x: f.req("x")?, y: f.req("y")? },
            Verb::Like => Command::Like { on: f.req("on")?, of: f.opt("of")? },
            Verb::Kind => Command::Kind { kind: f.opt("kind")? },
        })
    }
}

/// One `layer`, or several `layers` in one step.
fn layers(f: &Fields) -> Result<Vec<String>, Error> {
    f.opt("layers")?.map_or_else(|| Ok(vec![f.req("layer")?]), Ok)
}

impl FromJson for Clicked {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match (f.or("wheel", false)?, f.or("fingers", false)?) {
            (true, _) => Clicked::Wheel,
            (_, true) => Clicked::Fingers,
            _ => Clicked::Right,
        })
    }
}

fn style(f: &Fields) -> Result<Command, Error> {
    Ok(Command::Style {
        medium: f.opt("medium")?,
        size: f.opt("size")?,
        dash: f.opt("dash")?,
        colour: f.opt("colour")?,
        opacity: f.opt("opacity")?,
        outline: f.opt("outline")?,
        pattern: f.opt("pattern")?,
        material: f.opt("material")?,
        sticky: f.opt("sticky")?,
        craft: f.opt("craft")?,
        glow: f.opt("glow")?,
        radius: f.opt("radius")?,
    })
}

fn restyle(f: &Fields) -> Result<Restyle, Error> {
    Ok(Restyle {
        kind: f.opt("kind")?,
        paper: f.opt("paper")?,
        veil: f.opt("veil")?,
        edge: f.opt("edge")?,
        format: f.opt("format")?,
        landscape: f.opt("landscape")?,
    })
}

impl FromJson for Tint {
    fn read(v: &Value) -> Result<Self, Error> {
        match String::read(v)?.as_str() {
            "none" => Ok(Tint::None),
            "medium" => Ok(Tint::Medium),
            s => Colour::parse(s).map(Tint::Colour).ok_or_else(|| Error::new("a colour is \"#rrggbb\"")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Result<Command, String> {
        ludwig_book::json::from_str(json).map_err(|e| e.to_string())
    }

    #[test]
    fn every_verb_reads_from_one_record() {
        assert_eq!(read(r#"{"do":"pick","tool":"eraser"}"#), Ok(Command::Pick { tool: "eraser".into() }));
        assert_eq!(read(r#"{"do":"undo"}"#), Ok(Command::Undo));
        assert_eq!(read(r#"{"do":"run","id":"zoom_in"}"#), Ok(Command::Run { id: "zoom_in".into(), key: None }));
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
                opacity: None,
                outline: None,
                pattern: None,
                material: None,
                sticky: None,
                craft: None,
                glow: None,
                radius: None
            })
        );
    }

    #[test]
    fn a_verb_without_its_field_or_an_unknown_verb_is_refused() {
        assert!(read(r#"{"do":"pick"}"#).unwrap_err().contains("`tool`"));
        assert!(read(r#"{"do":"calibrate"}"#).unwrap_err().contains("`px_per_mm`"));
        assert!(read(r#"{"do":"fly"}"#).is_err());
        assert!(read(r#"{"tool":"pen"}"#).is_err());
        assert_eq!(read(r#"{"do":"zoom","k":"2"}"#).unwrap_err(), "k: expected a number, found a string");
        assert_eq!(read(r#"{"do":"style","colour":"blue"}"#).unwrap_err(), r##"colour: a colour is "#rrggbb""##);
    }
}
