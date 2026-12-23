//! One writer at a time replaces a file, and a loser's bytes are its own to keep.

use ludwig_local::saved_file::{OpenedFile, SaveError};
use std::sync::Barrier;

#[test]
fn of_two_first_saves_at_once_one_wins_and_the_other_is_told() {
    let dir = std::env::temp_dir().join(format!("ludwig-first-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.json");
    for round in 0..20 {
        let _ = std::fs::remove_file(&path);
        let start = Barrier::new(2);
        let attempt = |bytes: &'static [u8]| {
            let mut file = OpenedFile::open(&path).unwrap();
            start.wait();
            let saved = file.save(bytes.to_vec());
            // The winner's file is its own from then on; the loser stays refused.
            let again = file.save(bytes.to_vec());
            assert_eq!(saved.is_ok(), again.is_ok(), "round {round}");
            saved
        };
        let (a, b) = std::thread::scope(|scope| {
            let other = scope.spawn(|| attempt(b"second"));
            (attempt(b"first"), other.join().unwrap())
        });
        let kept: &[u8] = match (&a, &b) {
            (Ok(()), Err(SaveError::Changed)) => b"first",
            (Err(SaveError::Changed), Ok(())) => b"second",
            _ => panic!("round {round}: one save wins and one is refused, not {} and {}", a.is_ok(), b.is_ok()),
        };
        assert_eq!(std::fs::read(&path).unwrap(), kept, "round {round}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_new_file_is_its_owners_alone_and_a_replaced_one_keeps_its_rights() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("ludwig-rights-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.json");
    let rights = || fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert!(OpenedFile::open(&path).unwrap().save(b"one".to_vec()).is_ok());
    assert_eq!(rights(), 0o600);
    for kept in [0o644, 0o640, 0o600] {
        fs::set_permissions(&path, Permissions::from_mode(kept)).unwrap();
        assert!(OpenedFile::open(&path).unwrap().save(format!("{kept}").into_bytes()).is_ok());
        assert_eq!(rights(), kept);
    }
    fs::remove_dir_all(&dir).unwrap();
}
