//! The look a page prints in, by call (PLAN P1): one is made or changed by its name, and the page shown in it. The drawing
//! keeps its colours whatever a look says.

use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Named, Value};
use ludwig_book::layer::{Kind, LayerId};
use ludwig_book::legend;
use ludwig_book::model::Book;
use ludwig_book::prints::{Base, How, Of, Print, PrintDef};
use ludwig_book::starts;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};

/// The command as it is offered.
pub(crate) const ENTRY: Entry = Entry::program(
    &ludwig::PRINT_LOOK,
    Call::new(call, r##"{"look":"Fire plan","rest":"black","but":[{"kind":"structure","colour":"#c02020"}]}"##),
);

/// What a program writes to call `print_look`.
pub(crate) const TAKES: Takes = Takes {
    id: "print_look",
    fields: &[
        (
            "look",
            r#"{"type":["string","null"],"description":"The name of the print look this page prints in; one not there yet is made. Omit it to change the one the page has. null prints the page as drawn."}"#,
        ),
        (
            "rest",
            r#"{"enum":["black","grey","drawn"],"description":"How all that but does not name prints. A new look's is black."}"#,
        ),
        (
            "but",
            r##"{"type":"array","minItems":1,"items":{"type":"object","properties":{"layer":{"type":"string","description":"A layer's name. It beats its kind."},"kind":{"enum":["wall","door","window","stair","structure","furniture","site","axis","dimension","text","hatch"]},"colour":{"type":["string","null"],"description":"As #rrggbb, drawn for the colour it is drawn in, or null to print as the rest."}},"required":["colour"],"additionalProperties":false},"description":"What prints otherwise, a layer or a kind of layer each. What the look said of others stays. The drawing keeps its colours."}"##,
        ),
        fields::NAME,
        (
            "legend",
            r#"{"type":"boolean","description":"Whether the page has a legend, in its bottom right corner over the title block: a sample and the name of each layer on it that its look prints otherwise."}"#,
        ),
        fields::REMOVE,
    ],
};

/// A line as a call gives it: what it is about, and how that prints.
struct Line {
    layer: Option<String>,
    kind: Option<Kind>,
    how: How,
}

/// `{"layer": "Fire", "colour": "#c02020"}`, `{"kind": "window", "colour": "drawn"}`, `{"kind": "wall", "colour": null}`.
impl FromJson for Line {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Line { layer: f.opt("layer")?, kind: f.opt("kind")?, how: f.req("colour")? })
    }
}

/// `{"look": "Fire plan", "rest": "black", "but": [lines], "name"}`: the page prints in the look of that name, which is
/// made if there is none, and which says what is given of it. Without `look` it is the page's own; `"look": null` prints
/// the page as drawn. `{"look", "remove": true}` removes one no page prints in. On a figure a look is changed alone. A look
/// of a name in [`starts::STARTS`] begins as that one, any other new one as the page's own is, or black. The sheet's
/// settings make the same call. `"legend": true` stands a legend on the page.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch prints as drawn".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        let look = if f.get("look")?.is_some() { Some(f.opt::<String>("look")?) } else { None };
        let (rest, but) = (f.opt::<Base>("rest")?, f.or("but", Vec::<Line>::new())?);
        Ok((look, rest, but, f.opt::<String>("name")?, f.or("remove", false)?))
    };
    let (look, rest, but, name, remove) = read().map_err(|e: Error| e.to_string())?;
    let sheet = cx.active().ok_or("no sheet")?.clone();
    let head = &sheet.head;
    let legend = Fields::of(args).and_then(|f| f.opt::<bool>("legend")).map_err(|e| e.to_string())?;
    let stand = legend.filter(|on| *on != head.legend).map(|legend| Edit::LegendSheet { sheet: sheet.id(), legend });
    let (page, of) = (head.anchor.paper_per_unit() == Some(1.0), head.print.clone());
    let plain = rest.is_none() && but.is_empty() && name.is_none();
    let print_in = |print| Edit::PrintIn { sheet: cx.sheet.clone(), print };
    if legend.is_some() && look.is_none() && plain && !remove {
        return Ok(stand.into_iter().collect());
    }
    let found = match look {
        Some(None) if plain && legend.is_none() && !remove => {
            return Ok(of.map(|_| print_in(None)).into_iter().collect());
        }
        Some(None) => return Err("`look`: null prints the page as drawn, and is given alone".into()),
        Some(Some(name)) => cx.book.print_named(&name, None).ok_or(name),
        None => Ok(cx.print().ok_or("`look`: the name of the look, as this page prints as drawn")?),
    };
    if remove {
        let print = found.map_err(|name| format!("no print look is called {name}"))?;
        return if plain && legend.is_none() {
            Ok(vec![Edit::DeletePrint { id: print.id() }])
        } else {
            Err("`remove` is given alone".into())
        };
    }
    let was = found.as_ref().ok().map(|p| p.def.clone());
    let mut missing = None;
    let mut def = match &found {
        Ok(print) => print.def.clone(),
        Err(name) => match starts::of(cx.book, name) {
            Some(start) => {
                if !start.missing.is_empty() {
                    missing = Some(format!("no layer is named for {}", start.missing.join(", ")));
                }
                start.def
            }
            None => {
                let own = cx.print().map(|p| p.def.clone());
                let own = own.unwrap_or(PrintDef { name: String::new(), base: Base::default(), but: Vec::new() });
                PrintDef { name: name.trim().to_owned(), ..own }
            }
        },
    };
    def.base = rest.unwrap_or(def.base);
    if let Some(name) = name {
        def.name = name.trim().to_owned();
    }
    for line in but {
        let of = match (line.layer, line.kind) {
            (Some(name), None) => {
                // By its id too: the settings know it so, and can take off the line of a layer that is gone.
                let layer = cx.book.layer_named(&name, None).or_else(|| cx.book.layer(&LayerId(name.clone())));
                Of::Layer(layer.ok_or(format!("no layer is called {name}"))?.id())
            }
            (None, Some(kind)) => Of::Kind(kind),
            _ => return Err("a line of `but` names a `layer` or a `kind`".into()),
        };
        def.say(of, line.how);
    }
    let id = found.as_ref().ok().map(|p| p.id());
    if cx.book.print_named(&def.name, id.as_ref()).is_some() {
        return Err("another print look has that name".into());
    }
    let changed = was.as_ref() != Some(&def);
    let print_it = page && (id.is_none() || of != id);
    cx.notes.extend(missing);
    if changed || print_it {
        cx.notes.push(told(cx.book, &def));
        let print = Print { meta: head.meta.clone(), def: def.clone() };
        cx.notes.extend(legend::alike(cx.book, &sheet, &print).filter(|_| page));
    }
    let mut edits = Vec::new();
    let id = match id {
        Some(id) if !changed => id,
        Some(id) => {
            edits.push(Edit::SetPrint { id: id.clone(), def });
            id
        }
        None => {
            let id = cx.ids.print(cx.book);
            edits.push(Edit::AddPrint { id: id.clone(), def });
            id
        }
    };
    if print_it {
        edits.push(print_in(Some(id)));
    }
    edits.extend(stand);
    Ok(edits)
}

/// `Fire plan prints in black, but Fire in #c02020, windows as drawn`.
fn told(book: &Book, def: &PrintDef) -> String {
    let base = match def.base {
        Base::Black => "in black",
        Base::Grey => "in grey",
        Base::Drawn => "as drawn",
    };
    let name = |id: &LayerId| book.layer(id).map_or("a layer that is gone".into(), |l| l.def.name.clone());
    let lines: Vec<String> = (def.but.iter())
        .map(|b| {
            let what = match &b.of {
                Of::Layer(id) => name(id),
                Of::Kind(kind) => format!("the kind {}", kind.name()),
            };
            what + &b.colour.map_or(" as drawn".into(), |c| format!(" in {c}"))
        })
        .collect();
    let but = if lines.is_empty() { String::new() } else { format!(", but {}", lines.join(", ")) };
    format!("{} prints {base}{but}", def.name)
}
