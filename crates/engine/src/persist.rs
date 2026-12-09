//! Versioned save and reopen. The file holds only the [`Document`]: exact
//! intent in millimetres. Everything derived is rebuilt on open.

use std::io;
use std::path::Path;

use crate::command::Command;
use crate::model::{CommandError, Document, Outer};

/// Parses and validates a saved document.
pub fn from_json(text: &str) -> Result<Document, CommandError> {
    let doc: Document = serde_json::from_str(text).map_err(|e| CommandError::new("bad_document", e.to_string()))?;
    doc.validate()?;
    Ok(doc)
}

pub fn to_json(doc: &Document) -> String {
    serde_json::to_string_pretty(doc).expect("a document always serialises") + "\n"
}

pub fn load(path: &Path) -> Result<Document, CommandError> {
    let text =
        std::fs::read_to_string(path).map_err(|e| CommandError::new("io", format!("{}: {e}", path.display())))?;
    from_json(&text)
}

/// Writes atomically: a crash leaves either the old file or the new one.
pub fn save(doc: &Document, path: &Path) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, to_json(doc))?;
    std::fs::rename(&tmp, path)
}

/// The arched frame detail from `fixtures/modeling/frame-detail.json`: one
/// 1200 × 1600 part, 90 deep, one opening, six instances.
pub fn frame_detail() -> Document {
    let mut doc = Document::empty();
    let outer = Outer::Arched { width_mm: 1200.0, spring_mm: 1450.0, rise_mm: 150.0 };
    let add = Command::AddPart { name: "Arched frame".into(), outer, depth_mm: 90.0 };
    doc = add.apply(&doc).expect("valid part");
    let part = doc.parts[0].id;
    for c in [
        Command::AddOpening { part, min: [110.0, 200.0], max: [1090.0, 1380.0] },
        Command::SetArray { part, columns: 3, rows: 2, pitch_mm: [1350.0, 1750.0] },
    ] {
        doc = c.apply(&doc).expect("valid edit");
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_exact() {
        let doc = frame_detail();
        doc.validate().unwrap();
        assert_eq!(from_json(&to_json(&doc)).unwrap(), doc);
    }

    #[test]
    fn unknown_schema_is_rejected() {
        let text = to_json(&frame_detail()).replace("ludwig.document/1", "ludwig.document/9");
        assert_eq!(from_json(&text).unwrap_err().code, "unsupported_schema");
    }
}
