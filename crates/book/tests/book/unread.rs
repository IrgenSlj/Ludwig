//! A book that holds something Ludwig cannot read is refused by the place of it (O11): read without it, the next save would
//! lose it.

use ludwig_book::file::read;
use ludwig_book::model::Book;

const GOLDEN: &str = include_str!("../golden/book.json");
const VILLA: &[u8] = include_bytes!("../../../../apps/pad/villa-vergon.mies");

#[test]
fn an_unknown_field_is_refused_by_its_place() {
    for (from, to, place) in [
        ("{\"format\"", "{\"glass\":[1],\"format\"", "glass"),
        ("\"sheets\":[{", "\"sheets\":[{\"glass\":null,", "sheets[0].glass"),
        ("\"sheets\":[{\"head\":{", "\"sheets\":[{\"head\":{\"glass\":{},", "sheets[0].head.glass"),
    ] {
        let text = GOLDEN.replacen(from, to, 1);
        assert_ne!(text, GOLDEN, "{from}");
        let e = Book::from_json(&text).unwrap_err().to_string();
        assert!(e.contains(&format!(" {place}: ")), "{e}");
    }
}

#[test]
fn a_programs_receipts_are_no_part_of_the_book() {
    let kept = GOLDEN.trim_end().strip_suffix('}').unwrap().to_owned()
        + ",\"ludwig_saved_commits\":[{\"proposal\":\"p1\",\"revision\":4}]}";
    assert_eq!(Book::from_json(&kept).unwrap(), Book::from_json(GOLDEN).unwrap());
}

/// The places right after the `{` of each object of `text`.
fn objects(text: &str) -> Vec<usize> {
    let (mut quoted, mut escaped) = (false, false);
    let mut out = Vec::new();
    for (i, b) in text.bytes().enumerate() {
        match b {
            _ if escaped => escaped = false,
            b'\\' => escaped = quoted,
            b'"' => quoted = !quoted,
            b'{' if !quoted => out.push(i + 1),
            _ => {}
        }
    }
    out
}

/// An unknown field is put into one object after another: every object of the small book, some sixty of the villa.
#[test]
fn no_record_drops_an_unknown_field_without_a_word() {
    let villa = read(VILLA).expect("a file").book;
    for (text, most) in [(GOLDEN, 400), (&*villa, 60)] {
        let all = objects(text);
        let mut refused = 0;
        for &at in all.iter().step_by((all.len() / most).max(1)) {
            let (before, after) = text.split_at(at);
            let comma = if after.trim_start().starts_with('}') { "" } else { "," };
            match Book::from_json(&format!("{before}\"glass\":1{comma}{after}")) {
                Err(_) => refused += 1,
                // Properties and a family's values may have any name.
                Ok(book) => {
                    assert!(book.to_json().contains("\"glass\":1"), "lost at byte {at}: {before:.0}{after:.80}")
                }
            }
        }
        assert!(refused * 2 > all.len().min(most), "{refused} of {} objects", all.len());
    }
}
