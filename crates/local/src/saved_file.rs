//! Native file transactions for a saved book.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// A local save path. Resolve aliases before opening the stable sibling lock.
#[derive(Debug)]
pub struct SavedFile(PathBuf);

/// A native editor's disk base, read before decoding and opening its session.
pub struct OpenedFile {
    file: SavedFile,
    base: Option<Vec<u8>>,
}

pub enum SaveError {
    Changed,
    Io(io::Error),
    Uncertain(io::Error),
}

impl OpenedFile {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = SavedFile::new(path)?;
        let base = file.read()?;
        Ok(Self { file, base })
    }

    pub fn path(&self) -> &Path {
        self.file.path()
    }

    pub fn bytes(&self) -> Option<&[u8]> {
        self.base.as_deref()
    }

    pub fn save(&mut self, candidate: Vec<u8>) -> Result<(), SaveError> {
        let lock = self.file.lock().map_err(SaveError::Io)?;
        if self.file.read().map_err(SaveError::Io)? != self.base {
            return Err(SaveError::Changed);
        }
        if self.bytes() == Some(candidate.as_slice()) {
            return lock.sync_directory().map_err(SaveError::Uncertain);
        }
        let synced = match lock.replace(&candidate) {
            Ok(()) => Ok(()),
            Err(ReplaceError::After(e)) => Err(SaveError::Uncertain(e)),
            Err(ReplaceError::Before(e)) => return Err(SaveError::Io(e)),
        };
        self.base = Some(candidate);
        synced
    }
}

impl SavedFile {
    pub fn new(path: &Path) -> io::Result<Self> {
        let target = match path.canonicalize() {
            Ok(path) => path,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // A dangling symlink is an error. Replacing it would replace the link itself.
                match path.symlink_metadata() {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                    Ok(_) => return Err(e),
                }
                let name = path.file_name().ok_or(e)?;
                let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                parent.canonicalize()?.join(name)
            }
            Err(e) => return Err(e),
        };
        if target.file_name().is_none() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "expected a document file name"));
        }
        Ok(Self(target))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn read(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(&self.0) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Hold through the base check, replacement and directory sync. The lock file stays in place
    /// across replaces and process exits so waiters always lock the same file.
    pub fn lock(&self) -> io::Result<SaveLock> {
        let mut name = self.0.file_name().expect("checked at open").to_owned();
        name.push(".ludwig-lock");
        let lock = OpenOptions::new().create(true).truncate(false).write(true).open(self.0.with_file_name(name))?;
        lock.lock()?;
        Ok(SaveLock { path: self.0.clone(), _lock: lock })
    }
}

pub struct SaveLock {
    path: PathBuf,
    _lock: File,
}

pub enum ReplaceError {
    Before(io::Error),
    After(io::Error),
}

impl SaveLock {
    pub fn replace(&self, bytes: &[u8]) -> Result<(), ReplaceError> {
        let staged = TempFile::stage(&self.path, bytes).map_err(ReplaceError::Before)?;
        fs::rename(&staged.0, &self.path).map_err(ReplaceError::Before)?;
        self.sync_directory().map_err(ReplaceError::After)
    }

    pub fn sync_directory(&self) -> io::Result<()> {
        #[cfg(unix)]
        File::open(self.path.parent().expect("absolute file path"))?.sync_all()?;
        Ok(())
    }
}

struct TempFile(PathBuf);

impl TempFile {
    /// A drawing is private: a new file is its owner's alone, and one that is replaced keeps the rights it had. Until its
    /// bytes are whole nobody else reads them.
    fn stage(path: &Path, bytes: &[u8]) -> io::Result<Self> {
        let rights = match fs::metadata(path) {
            Ok(there) => Some(there.permissions()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        loop {
            let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let name = format!(".ludwig-save-{}-{sequence}", std::process::id());
            let path = path.with_file_name(name);
            let mut file = match options.open(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                other => other?,
            };
            let staged = Self(path);
            let written = file.write_all(bytes).and_then(|()| {
                rights.map_or(Ok(()), |rights| file.set_permissions(rights))?;
                file.sync_all()
            });
            drop(file);
            written?;
            return Ok(staged);
        }
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_before_replacement_keeps_the_old_bytes_and_allows_a_retry() {
        let dir = std::env::temp_dir().join(format!("ludwig-staged-save-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("book.json");
        fs::write(&path, b"old book").unwrap();
        let file = SavedFile::new(&path).unwrap();

        let lock = file.lock().unwrap();
        let abandoned = TempFile::stage(file.path(), b"interrupted candidate").unwrap();
        drop(lock);
        assert_eq!(file.read().unwrap().unwrap(), b"old book");

        let lock = file.lock().unwrap();
        assert!(lock.replace(b"retried book").is_ok());
        drop(lock);
        assert_eq!(file.read().unwrap().unwrap(), b"retried book");
        assert_eq!(fs::read(&abandoned.0).unwrap(), b"interrupted candidate");
        drop(abandoned);
        fs::remove_dir_all(dir).unwrap();
    }
}
