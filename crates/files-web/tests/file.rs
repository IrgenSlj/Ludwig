//! Ludwig's own file as the page asks for it (O11).

use ludwig_files_web::file::{open, save};

#[test]
fn what_the_page_saves_it_opens() {
    let message = b"{\"book\":2,\"parts\":[{\"name\":\"a\",\"type\":\"b/c\",\"size\":3}]}\n{}\n\xff\n";
    let file = save(message).unwrap();
    assert_eq!(file.told, "");
    assert_eq!(open(&file.bytes).unwrap(), message);
    assert_eq!(open(b"{}").unwrap(), b"{\"book\":2,\"parts\":[]}\n{}", "a book alone, as before");
    assert!(save(&message[..message.len() - 1]).is_err(), "a message cut short");
    assert!(save(b"{}").is_err(), "no message");
}

#[test]
fn a_copy_to_hand_on_says_what_is_not_in_it() {
    let message =
        b"{\"book\":2,\"clean\":true,\"parts\":[{\"name\":\"talks.json\",\"type\":\"b/c\",\"size\":3}]}\n{}\n\xff\n";
    let file = save(message).unwrap();
    assert_eq!(
        (open(&file.bytes).unwrap(), file.told.as_str()),
        (b"{\"book\":2,\"parts\":[]}\n{}".to_vec(), "Left out: the talks")
    );
}
