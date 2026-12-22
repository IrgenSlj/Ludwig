//! Another program's file as a drawing to import.

use ludwig_book::{dxf, json};

/// Answers a line with what the person says of the file ([`dxf::read::Answers`], `{}` for nothing) and a DXF file's bytes:
/// the drawing it holds, as text.
pub fn read(request: &[u8]) -> Result<String, String> {
    let cut = request.iter().position(|&b| b == b'\n').ok_or("a request is a line of answers and a file")?;
    let (answers, file) = (dxf::read::text(&request[..cut]), dxf::read::text(&request[cut + 1..]));
    let answers = json::from_str(&answers).map_err(|e| e.to_string())?;
    Ok(json::to_string(&dxf::read::asked(&file, &answers)?))
}
