//! A sheet of a book as a file for another program.

use ludwig_book::dxf::dxf;
use ludwig_book::keyed::Keyed;
use ludwig_book::model::{Book, SheetId};
use ludwig_book::page::{Page, pdf::pdf, svg::svg};

/// A file, and in words what of the sheet is not in it as it was drawn; empty when all is.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub told: String,
}

/// Answers `"KIND\nSHEET\nBOOK"`: the live sheet of that id as `svg`, `pdf` or `dxf`, from the book's own text.
pub fn write(request: &str) -> Result<Written, String> {
    let mut parts = request.splitn(3, '\n');
    let (Some(kind), Some(sheet), Some(book)) = (parts.next(), parts.next(), parts.next()) else {
        return Err("a request is a kind, a sheet and a book".into());
    };
    let book = Book::from_json(book).map_err(|e| e.to_string())?;
    let sheet = book.sheet(&SheetId(sheet.into())).filter(|s| !s.head.meta.deleted).ok_or("no sheet is open")?;
    if kind == "dxf" {
        let file = dxf(&book, sheet).map_err(|e| e.to_string())?;
        let mut lost: Keyed<&str, usize> = Keyed::new();
        for (_, what) in &file.lost {
            *lost.get_or_insert_with(*what, || (*what, 0)) += 1;
        }
        let lost: Vec<String> = lost.iter().map(|(what, n)| format!("{what} ({n})")).collect();
        let told = if lost.is_empty() { String::new() } else { format!("Lost: {}", lost.join(", ")) };
        return Ok(Written { bytes: file.bytes, told });
    }
    let page = Page::of(&book, sheet).map_err(|e| e.to_string())?;
    let told = match page.left_out.len() {
        0 => String::new(),
        n => format!("Left out: {n} of the sheet's items, as a page carries no picture and no text in the hand's font"),
    };
    let bytes = match kind {
        "svg" => svg(&page).into_bytes(),
        "pdf" => pdf(&page),
        _ => return Err(format!("no file of the kind {kind}")),
    };
    Ok(Written { bytes, told })
}
