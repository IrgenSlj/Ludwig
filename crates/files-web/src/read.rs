//! Another program's file as a drawing to import.

use ludwig_book::{dxf, json};

/// Answers `"UNIT\n"` and a DXF file's bytes: the drawing it holds, as text. The unit is a name, or nothing where the file
/// states its own.
pub fn read(request: &[u8]) -> Result<String, String> {
    let cut = request.iter().position(|&b| b == b'\n').ok_or("a request is a unit and a file")?;
    let (unit, file) = (dxf::read::text(&request[..cut]), dxf::read::text(&request[cut + 1..]));
    let drawing = dxf::read::asked(&file, Some(unit.as_str()).filter(|u| !u.is_empty()))?;
    Ok(json::to_string(&drawing))
}
