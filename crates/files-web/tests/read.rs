//! A DXF file read for the page (D2j): the drawing it gives as text is the one the reader makes, to the bit.

use ludwig_book::dxf::drawing::Drawing;
use ludwig_book::dxf::read::{Answers, asked, text};
use ludwig_book::json;
use ludwig_files_web::read;

/// A turned word, a dashed arc, something unread, something changed, far from the origin.
const SITE: &str = "0 SECTION 2 HEADER 9 $INSUNITS 70 6 0 ENDSEC 0 SECTION 2 TABLES 0 LTYPE 2 Hidden 49 6 49 -3 0 ENDSEC \
                    0 SECTION 2 ENTITIES 0 ARC 6 Hidden 10 476000.1 20 4204000.3 40 0.7 50 10 51 200 0 LEADER 0 HATCH 70 1 62 1 440 33554559 91 1 92 2 72 0 73 1 93 3 10 476000 20 4204000 10 476003 20 4204000 10 476000 20 4204003 75 1 \
                    0 TEXT 10 476001 20 4204000 40 0.2 50 30 1 Caf# 0 CIRCLE 10 476001 20 4204000 38 2 40 0.1 0 ENDSEC 0 EOF";

fn file() -> Vec<u8> {
    let lines: String = SITE.split_whitespace().map(|w| format!("{w}\n")).collect();
    lines.bytes().map(|b| if b == b'#' { 0xe9 } else { b }).collect()
}

fn asked_for(answers: &str) -> Result<String, String> {
    read(&[format!("{answers}\n").as_bytes(), &file()].concat())
}

#[test]
fn the_page_reads_the_drawing_the_command_line_reads() {
    let ft = r#"{"unit":"ft","weights":[{"colour":"medium","weight":50}]}"#;
    for (answers, unit, weight) in [("{}", 1000.0, 25), (ft, 304.8, 50)] {
        let given: Drawing = json::from_str(&asked_for(answers).unwrap()).unwrap();
        let read = asked(&text(&file()), &json::from_str::<Answers>(answers).unwrap()).unwrap();
        assert_eq!(given, read, "{answers}");
        assert_eq!(given.items[0].weight, weight);
        assert_eq!((given.items.len(), given.unread.len(), given.changed.len()), (4, 1, 1));
        assert!(given.moved.x != 0.0 && given.unit == unit);
    }
}

#[test]
fn a_file_that_cannot_be_read_says_why() {
    assert_eq!(asked_for(r#"{"unit":"yard"}"#).unwrap_err(), "the unit is mm, cm, m, in or ft");
    assert!(read(b"{}\n0\nLINE\n").unwrap_err().contains("cut short"));
    assert_eq!(read(b"0").unwrap_err(), "a request is a line of answers and a file");
}
