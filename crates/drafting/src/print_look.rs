//! The look a page prints in, by call (PLAN P1): one is made or changed by its name, and the page shown in it. The drawing
//! keeps its colours whatever a look says.

use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Named, Value};
use ludwig_book::layer::{Kind, LayerId};
use ludwig_book::model::Book;
use ludwig_book::pen::Colour;
use ludwig_book::prints::{Base, But, Of, PrintDef};
use ludwig_sketchbook::tool::Cx;

/// A line as a call gives it: what it is about, and how that prints. `None` is as the rest does.
struct Line {
    layer: Option<String>,
    kind: Option<Kind>,
    colour: Option<Option<Colour>>,
}

/// `{"layer": "Fire", "colour": "#c02020"}`, `{"kind": "window", "colour": "drawn"}`, `{"kind": "wall", "colour": null}`.
impl FromJson for Line {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let colour = match f.req::<Option<String>>("colour")? {
            None => None,
            Some(drawn) if drawn == "drawn" => Some(None),
            Some(hex) => {
                Some(Some(Colour::parse(&hex).ok_or_else(|| Error::new("`colour`: #rrggbb, drawn, or null"))?))
            }
        };
        Ok(Line { layer: f.opt("layer")?, kind: f.opt("kind")?, colour })
    }
}

/// `{"look": "Fire plan", "rest": "black", "but": [lines], "name"}`: the page prints in the look of that name, which is
/// made if there is none, and which says what is given of it. Without `look` it is the page's own; `"look": null` prints
/// the page as drawn. `{"look", "remove": true}` removes one no page prints in. On a figure a look is changed alone.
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
    let head = &cx.active().ok_or("no sheet")?.head;
    let (page, of) = (head.anchor.paper_per_unit() == Some(1.0), head.print.clone());
    let plain = rest.is_none() && but.is_empty() && name.is_none();
    let print_in = |print| Edit::PrintIn { sheet: cx.sheet.clone(), print };
    let found = match look {
        Some(None) if plain && !remove => return Ok(of.map(|_| print_in(None)).into_iter().collect()),
        Some(None) => return Err("`look`: null prints the page as drawn, and is given alone".into()),
        Some(Some(name)) => cx.book.print_named(&name, None).ok_or(name),
        None => Ok(cx.print().ok_or("`look`: the name of the look, as this page prints as drawn")?),
    };
    if remove {
        let print = found.map_err(|name| format!("no print look is called {name}"))?;
        return if plain {
            Ok(vec![Edit::DeletePrint { id: print.id() }])
        } else {
            Err("`remove` is given alone".into())
        };
    }
    let was = found.as_ref().ok().map(|p| p.def.clone());
    let mut def = match &found {
        Ok(print) => print.def.clone(),
        Err(name) => PrintDef { name: name.trim().to_owned(), base: Base::default(), but: Vec::new() },
    };
    def.base = rest.unwrap_or(def.base);
    if let Some(name) = name {
        def.name = name.trim().to_owned();
    }
    for line in but {
        let of = match (line.layer, line.kind) {
            (Some(name), None) => {
                Of::Layer(cx.book.layer_named(&name, None).ok_or(format!("no layer is called {name}"))?.id())
            }
            (None, Some(kind)) => Of::Kind(kind),
            _ => return Err("a line of `but` names a `layer` or a `kind`".into()),
        };
        // It takes the place of the line that was there, so a list of them reads the same after.
        let at = def.but.iter().position(|b| b.of == of);
        match (line.colour, at) {
            (Some(colour), Some(at)) => def.but[at].colour = colour,
            (Some(colour), None) => def.but.push(But { of, colour }),
            (None, Some(at)) => drop(def.but.remove(at)),
            (None, None) => {}
        }
    }
    let id = found.as_ref().ok().map(|p| p.id());
    if cx.book.print_named(&def.name, id.as_ref()).is_some() {
        return Err("another print look has that name".into());
    }
    let changed = was.as_ref() != Some(&def);
    let print_it = page && (id.is_none() || of != id);
    if changed || print_it {
        cx.notes.push(told(cx.book, &def));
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
