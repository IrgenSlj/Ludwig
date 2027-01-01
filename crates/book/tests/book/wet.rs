//! What sticks drew on a page that is saved (7.1): a picture of the same cells of paint as on the screen, in the PDF and in the SVG.

use crate::common::p;
use ludwig_book::dry::Tool;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::model::{Anchor, Body, Book, Edge, ItemId, Line, Rect, SheetId, SheetKind};
use ludwig_book::page::pack::{letters, packed, png};
use ludwig_book::page::pdf::pdf;
use ludwig_book::page::svg::{num, svg};
use ludwig_book::page::{Ink, Page, Picture};
use ludwig_book::paint::{self, Geom};
use ludwig_book::pen::{Medium, Opacity, Pen};
use ludwig_book::{Vec2, cache::Derived};
use ludwig_paint::run::Run;
use ludwig_paint::surface::SIDE;

/// Undoes what the packer does: a block of fixed codes (RFC 1951), with its head and sum (RFC 1950).
fn unpacked(bytes: &[u8]) -> Vec<u8> {
    let (head, rest) = bytes.split_at(2);
    assert!(head[0] == 0x78 && (u32::from(head[0]) * 256 + u32::from(head[1])).is_multiple_of(31));
    let (body, sum) = rest.split_at(rest.len() - 4);
    let mut at = 0;
    let mut bit = || {
        at += 1;
        u32::from(body[(at - 1) / 8] >> ((at - 1) % 8) & 1)
    };
    let low = |bit: &mut dyn FnMut() -> u32, n: u32| (0..n).fold(0, |v, k| v | bit() << k);
    let high = |bit: &mut dyn FnMut() -> u32, from: u32, n: u32| (0..n).fold(from, |v, _| v << 1 | bit());
    assert_eq!((low(&mut bit, 1), low(&mut bit, 2)), (1, 1), "one block, of fixed codes");
    let mut out: Vec<u8> = Vec::new();
    loop {
        let seven = high(&mut bit, 0, 7);
        let letter = if seven < 24 {
            256 + seven
        } else {
            match high(&mut bit, seven, 1) {
                v @ 0x30..=0xbf => v - 0x30,
                v @ 0xc0..=0xc7 => v - 0xc0 + 280,
                v => high(&mut bit, v, 1) - 0x190 + 144,
            }
        };
        match letter {
            0..=255 => out.push(letter as u8),
            256 => break,
            _ => {
                let long = match letter - 257 {
                    28 => 258,
                    c @ 0..=7 => c + 3,
                    c => ((4 + c % 4) << (c / 4 - 1)) + 3 + low(&mut bit, c / 4 - 1),
                };
                let far = match high(&mut bit, 0, 5) {
                    c @ 0..=3 => c + 1,
                    c => ((2 + c % 2) << (c / 2 - 1)) + 1 + low(&mut bit, c / 2 - 1),
                };
                for _ in 0..long {
                    out.push(out[out.len() - far as usize]);
                }
            }
        }
    }
    let (a, b) = out.iter().fold((1, 0), |(a, b), &v| ((a + u32::from(v)) % 65_521, (a + u32::from(v) + b) % 65_521));
    assert_eq!(sum, (b << 16 | a).to_be_bytes());
    out
}

#[test]
fn packed_bytes_come_back_as_they_were() {
    let mut seed = 7u32;
    let mut any = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 16) % below) as u8
    };
    let noise: Vec<u8> = (0..70_000).map(|_| any(256)).collect();
    let few: Vec<u8> = (0..70_000).map(|_| any(3)).collect();
    // Every length and every distance a code has: a piece, as much else between, and the piece again.
    let mut apart = Vec::new();
    for (long, far) in (3..=260).map(|l| (l, 300)).chain([1, 2, 5, 24, 193, 1024, 4097, 24_577, 32_768].map(|f| (9, f)))
    {
        let from = apart.len();
        apart.extend(noise[from % 30_000..].iter().take(far.max(long)));
        apart.extend_from_within(from..from + long);
    }
    for bytes in [&[][..], &[5], &[5, 5], &[5; 3], &[0; 100_000], &noise, &few, &apart] {
        assert!(unpacked(&packed(bytes)) == bytes, "{} bytes", bytes.len());
    }
    assert!(packed(&[0; 100_000]).len() < 1_000);
    assert_eq!(["", "L", "Lu", "Lud", "Ludw"].map(|s| letters(s.as_bytes())), ["", "TA==", "THU=", "THVk", "THVkdw=="]);
}

fn pen(medium: Medium) -> Pen {
    Pen { medium, ..Pen::default() }
}

fn line(y: f64, scale: f64) -> Body {
    Body::Line(Line { vertices: vec![p(10.0, y), p(60.0, y + 5.0)], closed: false, scale })
}

/// A small sheet of A6 whose lower left corner is not the sheet's zero, with these lines on it from the bottom up.
fn sheet(lines: Vec<(Pen, Body)>) -> Book {
    let mut book = Book::new("Paint");
    let id = SheetId("s".into());
    let rect = Some(Rect { min: p(-5.0, 2.0), max: p(100.0, 150.0) });
    let mut edits = vec![
        Edit::AddSheet { id: id.clone(), name: "Sketch".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet { sheet: id.clone(), paper: None, veil: 0.0, edge: Edge::Cut, rect },
    ];
    for (i, (pen, body)) in lines.into_iter().enumerate() {
        edits.push(Edit::Add { sheet: id.clone(), id: ItemId(format!("i{i}")), pen, layer: None, body });
    }
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    book
}

fn page(book: &Book) -> Page {
    Page::of(book, book.sheet(&SheetId("s".into())).unwrap()).unwrap()
}

fn pictures(page: &Page) -> Vec<&Picture> {
    page.marks.iter().filter_map(|m| if let Ink::Picture(p) = &m.ink { Some(p) } else { None }).collect()
}

const TRUE: f64 = 1.0 / 4.5;

/// The screen gets the strokes' numbers and paints them in a run; so does this test, and it looks each cell up on the page.
#[test]
fn a_page_has_the_cells_that_the_screen_shows() {
    let book = sheet(vec![
        (pen(Medium::Chalk), line(20.0, TRUE)),
        (pen(Medium::Charcoal), line(22.0, TRUE)),
        (pen(Medium::Spray), line(24.0, TRUE)),
        (pen(Medium::Oil), line(26.0, TRUE)),
        (pen(Medium::Knife), line(28.0, TRUE)),
        (pen(Medium::Hair), line(30.0, TRUE)),
        (pen(Medium::Bristle), line(32.0, TRUE)),
    ]);
    let sheet = book.sheet(&SheetId("s".into())).unwrap();
    let dry = |item| match &Derived::on(&book, None, item).parts[..] {
        [paint::Part { geom: Geom::Dry(d), colour }] => match d.tool {
            Tool::Stick(kind) => d.mark(kind, *colour),
            Tool::Wet(_) => panic!("no wash here"),
        },
        parts => panic!("{parts:?}"),
    };
    let mut run = Run::new(sheet.head.stock().relief());
    run.show(0, &sheet.live().map(dry).collect::<Vec<_>>());
    let page = page(&book);
    let [picture] = pictures(&page)[..] else {
        panic!("sticks, a can, brushes and a knife on each other are one picture")
    };
    assert_eq!((page.marks.len(), page.left_out.len()), (1, 0));
    assert_eq!(picture.size.x, picture.wide as f64 * 0.125);
    // The page's top left is (-5, 150) on the sheet.
    let (left, top) = ((picture.at.x - 5.0) / 0.125, (150.0 - picture.at.y) / 0.125);
    let (mut some, side) = (0, SIDE as i32);
    for at in run.surface().places() {
        for (i, cell) in run.surface().picture(at).chunks(4).enumerate() {
            let (x, y) = (at.0 * side + i as i32 % side, at.1 * side + i as i32 / side);
            let (across, down) = ((f64::from(x) - left) as usize, (top - 1.0 - f64::from(y)) as usize);
            let there = &picture.cells[(down * picture.wide + across) * 4..][..4];
            // Where there is no paint its colour says nothing.
            assert!(there[3] == cell[3] && (cell[3] == 0 || there == cell), "{x} {y}: {there:?} {cell:?}");
            some += usize::from(cell[3] > 0);
        }
    }
    assert_eq!(some, picture.cells.chunks(4).filter(|c| c[3] > 0).count());
    assert!(some > 10_000, "{some}");
}

/// What lies between two strokes of chalk is over the first and under the second; cells of another size are another picture.
#[test]
fn ink_between_two_sticks_and_another_zoom_part_the_pictures() {
    let chalk = |y, scale| (pen(Medium::Chalk), line(y, scale));
    let kinds = |lines| {
        let page = page(&sheet(lines));
        page.marks.iter().map(|m| if matches!(m.ink, Ink::Picture(_)) { 'p' } else { 'i' }).collect::<String>()
    };
    assert_eq!(kinds(vec![chalk(20.0, TRUE), (pen(Medium::Marker), line(21.0, TRUE)), chalk(22.0, TRUE)]), "pip");
    assert_eq!(kinds(vec![chalk(20.0, TRUE), chalk(22.0, TRUE / 4.0), chalk(23.0, TRUE / 4.0)]), "pp");
}

/// The PDF's picture and the SVG's, unpacked, are the page's cells; each lies where the page says.
#[test]
fn both_files_hold_the_page_s_picture() {
    let see_through = Pen { opacity: Opacity::new(0.5).unwrap(), ..pen(Medium::Pastel) };
    let page = page(&sheet(vec![(see_through, line(20.0, TRUE))]));
    let [picture] = pictures(&page)[..] else { panic!("{}", page.marks.len()) };
    let (wide, high) = (picture.wide, picture.cells.len() / 4 / picture.wide);

    let file = pdf(&page);
    let find = |from: usize, what: &str| {
        from + file[from..].windows(what.len()).position(|w| w == what.as_bytes()).unwrap_or_else(|| panic!("{what}"))
    };
    let stream = |object: &str| {
        let at = find(0, object);
        let (long, start) = (find(at, "/Length ") + 8, find(at, "stream\n") + 7);
        let head = std::str::from_utf8(&file[at..start]).unwrap();
        assert!(head.contains(&format!("/Width {wide} /Height {high} ")), "{head}");
        let long: usize = std::str::from_utf8(&file[long..find(long, " ")]).unwrap().parse().unwrap();
        assert_eq!(&file[start + long..][..10], b"\nendstream");
        unpacked(&file[start..start + long])
    };
    let colours: Vec<u8> = picture.cells.chunks(4).flat_map(|c| c[..3].to_vec()).collect();
    let covers: Vec<u8> = picture.cells.chunks(4).map(|c| c[3]).collect();
    assert!(stream("\n5 0 obj\n") == colours && stream("\n6 0 obj\n") == covers);
    let Vec2 { x: w, y: h } = picture.size;
    let low = num(picture.at.y + h);
    let placed = format!("{} 0 0 {} {} {low} cm /p0 Do Q\n", num(w), num(-h), num(picture.at.x));
    find(0, &placed);
    find(0, "/XObject << /p0 5 0 R >>");
    find(0, "/a128 gs ");
    // The table says where each object starts.
    let table = find(0, "xref\n0 7\n") + 9;
    for n in 1..=6 {
        let at: usize = std::str::from_utf8(&file[table + 20 * n..][..10]).unwrap().parse().unwrap();
        assert!(file[at..].starts_with(format!("{n} 0 obj\n").as_bytes()), "object {n}");
    }

    let text = svg(&page);
    let place = format!(
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
        num(picture.at.x),
        num(picture.at.y),
        num(w),
        num(h)
    );
    assert!(text.contains(&place) && text.contains(" opacity=\"0.502\" "), "{}", &text[..400]);
    assert!(text.contains(&format!("base64,{}\"/>\n", letters(&png(wide, &picture.cells)))));
}

#[test]
fn a_png_is_its_head_its_rows_and_its_end() {
    let cells: Vec<u8> = (0..24).collect();
    let file = png(3, &cells);
    assert_eq!(&file[..29], b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x03\0\0\0\x02\x08\x06\0\0\0");
    let long = u32::from_be_bytes(file[33..37].try_into().unwrap()) as usize;
    assert_eq!(&file[37..41], b"IDAT");
    let rows = unpacked(&file[41..41 + long]);
    assert_eq!(rows, [&[0][..], &cells[..12], &[0], &cells[12..]].concat());
    assert!(file.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"), "the end, whose sum is known");
}

/// A page is printed in the light of its sun: the same paint on the same cells, lighter and darker elsewhere.
#[test]
fn a_page_is_lit_from_where_its_sun_stands() {
    let lit = |sun: Option<[f64; 2]>| {
        let mut book = sheet(vec![(pen(Medium::Oil), line(26.0, TRUE))]);
        let edits = sun.map(|sun| Edit::Sun { sheet: SheetId("s".into()), sun }).into_iter().collect();
        commit(&mut book, &mut History::default(), edits, Stamp { nonce: 2, at_ms: 1_797_000_000_000 }).unwrap();
        pictures(&page(&book))[0].clone()
    };
    let [usual, same, below] = [None, Some([135.0, 45.0]), Some([315.0, 45.0])].map(lit);
    assert!(usual == same);
    assert!(usual != below && (usual.wide, usual.size) == (below.wide, below.size));
}
