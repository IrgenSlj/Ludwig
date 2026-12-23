//! The address a drawing keeps from one run to the next (V105): its port and token, in the person's own settings on this
//! computer, never in the book. Whoever holds the token can change the open drawing, so only the person may read the file:
//! one that others can read is not trusted, and a new token takes its place.

use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where one drawing's address is kept. A drawing is known by where its file lies.
pub struct Kept {
    book: String,
    file: PathBuf,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    pub port: u16,
    pub token: String,
}

/// The person's settings folder for Ludwig on this computer, if it can be told.
pub fn settings() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(target_os = "macos") {
        Some(folder("HOME")?.join("Library/Application Support/Ludwig"))
    } else if cfg!(unix) {
        Some(folder("XDG_CONFIG_HOME").or_else(|| Some(folder("HOME")?.join(".config")))?.join("ludwig"))
    } else {
        None // No way here yet to keep others from reading it.
    }
}

impl Kept {
    /// The place for the drawing in the file `book`, which must be there.
    pub fn of(settings: &Path, book: &Path) -> io::Result<Self> {
        let book = book.canonicalize()?.to_string_lossy().into_owned();
        let file = settings.join("open").join(format!("{:016x}.json", name(book.as_bytes())));
        Ok(Self { book, file })
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The address kept for it. `Ok(None)` when none is; an error says why the one there is not used, never what it holds.
    pub fn read(&self) -> Result<Option<Address>, String> {
        match fs::symlink_metadata(&self.file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
            Ok(meta) if !meta.is_file() => return Err("it is no plain file".into()),
            Ok(meta) if !own(&meta) => return Err("others on this computer can read it".into()),
            Ok(_) => {}
        }
        let bytes = fs::read(&self.file).map_err(|e| e.to_string())?;
        let kept: Value = serde_json::from_slice(&bytes).map_err(|_| "it does not read as an address")?;
        if kept["book"] != self.book.as_str() {
            return Ok(None);
        }
        let port = kept["port"].as_u64().and_then(|n| u16::try_from(n).ok()).filter(|n| *n > 0);
        let hex = |t: &&str| t.len() == 32 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        match (port, kept["token"].as_str().filter(hex)) {
            (Some(port), Some(token)) => Ok(Some(Address { port, token: token.to_owned() })),
            _ => Err("it does not read as an address".into()),
        }
    }

    /// Keeps the address, readable by the person alone from the moment the file is there.
    pub fn write(&self, address: &Address) -> io::Result<()> {
        let folder = self.file.parent().expect("a file in the settings folder");
        make_folder(folder)?;
        let text = json!({"book": self.book, "port": address.port, "token": address.token}).to_string();
        let staged = self.file.with_extension(format!("{}.new", std::process::id()));
        let _ = fs::remove_file(&staged);
        let done = write_own(&staged, text.as_bytes()).and_then(|()| fs::rename(&staged, &self.file));
        if done.is_err() {
            let _ = fs::remove_file(&staged);
        }
        done
    }
}

/// FNV-1a: the same in every build, which the standard hasher does not promise. The file says which drawing it is for.
fn name(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(unix)]
fn own(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o077 == 0
}

#[cfg(unix)]
fn make_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

#[cfg(unix)]
fn write_own(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(not(unix))]
fn own(_: &fs::Metadata) -> bool {
    false
}

#[cfg(not(unix))]
fn make_folder(_: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(not(unix))]
fn write_own(_: &Path, _: &[u8]) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
