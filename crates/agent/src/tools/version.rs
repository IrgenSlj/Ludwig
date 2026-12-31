//! The version of the commands, worked out from their table (V312): how many have come, and a print of all that a program reads
//! of them, as `148-3fa9c21b`. A new command changes both, a new field or other words the print alone.

use super::Arguments;
use ludwig_ops::table::CAME;

/// The version of the commands that `arguments` describes.
pub fn version(arguments: &Arguments) -> String {
    let rows = arguments.rows.iter().flat_map(|row| {
        let fields = row.fields.iter().flat_map(|(name, schema)| [*name, *schema]);
        [row.id, row.does, if row.reads { "reads" } else { "draws" }].into_iter().chain(fields)
    });
    let texts = [arguments.references, arguments.parts].into_iter().chain(rows);
    // FNV-1a: the same on every computer and in every build. The byte between two texts is in neither.
    let print = texts
        .flat_map(|text| text.bytes().chain([0xff]))
        .fold(0x811c_9dc5_u32, |print, byte| (print ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    format!("{}-{print:08x}", came())
}

/// How many commands have come: a host tells it with its own version, so that a client sees a new one.
pub fn came() -> usize {
    CAME.len()
}

/// The commands that came after `version`, the first to come first; nothing where it is no version of ours.
pub(super) fn since(version: &str) -> Option<&'static [&'static str]> {
    let (count, print) = version.split_once('-')?;
    let told = print.len() == 8 && print.bytes().all(|b| b.is_ascii_hexdigit());
    told.then(|| CAME.get(count.parse::<usize>().ok()?..)).flatten()
}
