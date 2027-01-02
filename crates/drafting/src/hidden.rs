//! Hide and lock by call: the ten commands of the hand in one (V555).

use crate::Command;
use crate::{fields, solids};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::ItemId;
use ludwig_book::off::{Act, Chosen, Others};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Hides or locks single things, and back.",
    Entry::program(&ludwig::HIDDEN, Call::new(call, r#"{"act":"hide","parts":["part"]}"#)),
    &[
        (
            "act",
            r#"{"enum":["hide","lock","show","unlock","hide_others","lock_others","back","swap_hidden","swap_locked"],"description":"`hide_others` and `lock_others` leave what is named alone; `back` undoes the last of those. `show` and `unlock` without names mean all."}"#,
        ),
        fields::ITEMS,
        fields::PARTS,
        fields::PLACE,
    ],
);

/// `{"act", "items": ids, "parts": ids or names, "place": number}`: on a view of the model they are so in all of its views and in 3D, on a
/// drawing of one's own there alone.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.req::<String>("act")?, f.or("items", Vec::<String>::new())?, f.or("parts", Vec::<String>::new())?))
    };
    let (word, items, parts) = read().map_err(|e: json::Error| e.to_string())?;
    let act = match &*word {
        "hide" => Act::Hide,
        "lock" => Act::Lock,
        "show" => Act::Show,
        "unlock" => Act::Unlock,
        "hide_others" => Act::Alone(Others::Hidden),
        "lock_others" => Act::Alone(Others::Locked),
        "back" => Act::Back,
        "swap_hidden" => Act::SwapHidden,
        "swap_locked" => Act::SwapLocked,
        _ => return Err(format!("`act`: {word} is none of them")),
    };
    let named = !items.is_empty() || !parts.is_empty();
    let all = matches!(act, Act::Back | Act::SwapHidden | Act::SwapLocked);
    match (named, act) {
        (true, _) if all => return Err(format!("`{word}` is of all there is: it takes no names")),
        (false, Act::Hide | Act::Lock | Act::Alone(_)) => return Err("name them in `items` or `parts`".into()),
        _ => {}
    }
    let chosen = if named { chosen(args, items, parts, cx)? } else { cx.book.all_things(Some(cx.sheet)) };
    let edits = cx.book.mend_things(Some(cx.sheet), act, &chosen);
    if edits.is_empty() {
        cx.notes.push("all is so already".into());
    }
    Ok(edits)
}

fn chosen(args: &Value, items: Vec<String>, parts: Vec<String>, cx: &Cx) -> Result<Chosen, String> {
    let mut all = Chosen::default();
    for id in items.into_iter().map(ItemId) {
        if !cx.active().is_some_and(|s| s.live().any(|i| i.meta.id == id.0)) {
            return Err(format!("`{}` is not on this sheet", id.0));
        }
        all.items.push((cx.sheet.clone(), id));
    }
    if parts.is_empty() {
        return Ok(all);
    }
    let parts = solids::named(cx, &parts)?;
    let place = solids::placed(&Fields::of(args).map_err(|e| e.to_string())?, &parts)?;
    for part in parts {
        let places = part.def.places.iter().map(|p| p.id).filter(|id| place.is_none_or(|one| one == *id));
        all.solids.extend(places.map(|id| (part.id(), id)));
    }
    Ok(all)
}
