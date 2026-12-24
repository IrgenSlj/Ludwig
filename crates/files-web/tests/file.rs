//! Ludwig's own file as the page asks for it (PLAN O11).

use ludwig_files_web::file::{open, save};

#[test]
fn what_the_page_saves_it_opens() {
    let message = b"{\"book\":2,\"parts\":[{\"name\":\"a\",\"type\":\"b/c\",\"size\":3}]}\n{}\n\xff\n";
    let file = save(message).unwrap();
    assert_eq!(open(&file).unwrap(), message);
    assert_eq!(open(b"{}").unwrap(), b"{\"book\":2,\"parts\":[]}\n{}", "a book alone, as before");
    assert!(save(&message[..message.len() - 1]).is_err(), "a message cut short");
    assert!(save(b"{}").is_err(), "no message");
}
