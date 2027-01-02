//! Local-file [`Storage`] for the vault (TASK-0006). The only crate that touches the
//! filesystem for vault data; `mfa-core` stays I/O-free (ADR-0005).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use mfa_core::vault::{Storage, StorageError};

/// A vault file larger than this is refused before it is read. The core refuses it as well
/// (`MAX_FILE_LENGTH`); checking first means a wrong or hostile file is never loaded into memory.
const MAX_VAULT_BYTES: u64 = 64 * 1024 * 1024;

/// Makes the folder that holds the vault, and its parents. On Unix only the owner may enter it;
/// on Windows it inherits the access of the user's profile folder.
///
/// # Errors
/// If the folder cannot be made.
pub fn create_private_directory(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

/// A vault stored in one file. Writes go to `<name>.tmp` next to it, are synced to disk and
/// then renamed over the vault, so a crash leaves either the old or the new file intact.
pub struct FileStorage {
    path: PathBuf,
}

/// Numbers the writes, so that two writers, in this process or another, never share a temporary
/// file.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// A temporary file this old was left by a crash; no write takes as long.
const LEFTOVER_AGE: Duration = Duration::from_secs(60);

impl FileStorage {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The folder and the start of the names of the copies of this vault.
    fn copy_pattern(&self) -> Result<(PathBuf, String), StorageError> {
        let name = self
            .path
            .file_name()
            .ok_or_else(|| StorageError::new("the vault path has no file name"))?;
        let directory = self
            .path
            .parent()
            .map_or_else(PathBuf::new, Path::to_path_buf);
        Ok((directory, format!("{}.", name.to_string_lossy())))
    }

    fn temp_path(&self) -> Result<PathBuf, StorageError> {
        let mut name = self
            .path
            .file_name()
            .ok_or_else(|| StorageError::new("the vault path has no file name"))?
            .to_os_string();
        let write = WRITES.fetch_add(1, Ordering::Relaxed);
        name.push(format!(".{}-{write}.tmp", std::process::id()));
        Ok(self.path.with_file_name(name))
    }
}

impl FileStorage {
    /// Removes temporary files that crashed writes left behind. The write has succeeded by
    /// then, so a file that cannot be removed is left for the next one.
    fn remove_leftovers(&self) {
        let Ok((directory, prefix)) = self.copy_pattern() else {
            return;
        };
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_temporary = Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("tmp"));
            if !name.starts_with(&prefix) || !is_temporary {
                continue;
            }
            // Versions before this one wrote `<name>.tmp`, which no writer uses any more.
            let old_name = name == format!("{prefix}tmp");
            let stale = entry
                .metadata()
                .and_then(|found| found.modified())
                .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LEFTOVER_AGE));
            if old_name || stale {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

impl Storage for FileStorage {
    fn read(&self) -> Result<Option<Vec<u8>>, StorageError> {
        match fs::metadata(&self.path) {
            Ok(found) if found.len() > MAX_VAULT_BYTES => {
                return Err(StorageError::new(
                    "the vault file is far larger than a vault can be",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failure(&error)),
        }
        match fs::read(&self.path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        let temp = self.temp_path()?;
        let replaced = write_synced(&temp, bytes)
            .and_then(|()| fs::rename(&temp, &self.path))
            .and_then(|()| sync_parent_directory(&self.path));
        if let Err(error) = replaced {
            let _ = fs::remove_file(&temp);
            return Err(failure(&error));
        }
        self.remove_leftovers();
        Ok(())
    }

    /// Copies the vault to `<name>.<label>.bak` beside it, once: an existing copy is the older
    /// one and stays.
    fn keep_copy(&mut self, label: &str) -> Result<(), StorageError> {
        let mut name = self
            .path
            .file_name()
            .ok_or_else(|| StorageError::new("the vault path has no file name"))?
            .to_os_string();
        name.push(format!(".{label}.bak"));
        let copy = self.path.with_file_name(name);
        if copy.exists() {
            return Ok(());
        }
        match fs::copy(&self.path, &copy) {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }

    /// The copies and temporary files go first: if one cannot be removed, the vault stays.
    fn erase(&mut self) -> Result<(), StorageError> {
        self.discard_copies()?;
        let (directory, prefix) = self.copy_pattern()?;
        let found = match fs::read_dir(&directory) {
            Ok(found) => found,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(failure(&error)),
        };
        for entry in found {
            let entry = entry.map_err(|error| failure(&error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_temporary = Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("tmp"));
            if name.starts_with(&prefix) && is_temporary {
                fs::remove_file(entry.path()).map_err(|error| failure(&error))?;
            }
        }
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(failure(&error)),
            _ => Ok(()),
        }
    }

    fn discard_copies(&mut self) -> Result<(), StorageError> {
        let (directory, prefix) = self.copy_pattern()?;
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(failure(&error)),
        };
        for entry in entries {
            let entry = entry.map_err(|error| failure(&error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_copy = Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bak"));
            if name.starts_with(&prefix) && is_copy {
                fs::remove_file(entry.path()).map_err(|error| failure(&error))?;
            }
        }
        Ok(())
    }
}

fn failure(error: &io::Error) -> StorageError {
    StorageError::new(error.to_string())
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Makes the rename itself durable. Windows cannot open a directory for syncing; there the
/// rename is already written through by the filesystem, so this does nothing.
#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps))]
fn sync_parent_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let parent = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        fs::File::open(parent)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage_in(directory: &Path) -> FileStorage {
        FileStorage::new(directory.join("vault.mfa"))
    }

    fn file_names(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_kept_copy_is_the_vault_as_it_was_beside_it() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"old format").unwrap();

        storage.keep_copy("v1").unwrap();
        storage.write(b"new format").unwrap();

        assert_eq!(
            fs::read(directory.path().join("vault.mfa.v1.bak")).unwrap(),
            b"old format"
        );
        assert_eq!(storage.read().unwrap(), Some(b"new format".to_vec()));
    }

    #[test]
    fn discarding_removes_every_copy_and_nothing_else() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"vault").unwrap();
        storage.keep_copy("v1").unwrap();
        storage.keep_copy("v2").unwrap();
        fs::write(directory.path().join("notes.v1.bak"), b"not ours").unwrap();
        fs::write(directory.path().join("vault.mfa.keep"), b"not a copy").unwrap();

        storage.discard_copies().unwrap();

        assert_eq!(
            file_names(directory.path()),
            ["notes.v1.bak", "vault.mfa", "vault.mfa.keep"]
        );
        assert_eq!(storage.read().unwrap(), Some(b"vault".to_vec()));
    }

    #[test]
    fn discarding_when_there_are_no_copies_is_not_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"vault").unwrap();
        storage.discard_copies().unwrap();
        assert_eq!(file_names(directory.path()), ["vault.mfa"]);
    }

    #[test]
    fn the_oldest_copy_with_a_label_is_never_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"first").unwrap();
        storage.keep_copy("v1").unwrap();
        storage.write(b"second").unwrap();

        storage.keep_copy("v1").unwrap();

        assert_eq!(
            fs::read(directory.path().join("vault.mfa.v1.bak")).unwrap(),
            b"first"
        );
    }

    #[test]
    fn keeping_a_copy_of_nothing_is_not_an_error_and_makes_no_file() {
        let directory = tempfile::tempdir().unwrap();
        storage_in(directory.path()).keep_copy("v1").unwrap();
        assert_eq!(file_names(directory.path()), Vec::<String>::new());
    }

    #[test]
    fn a_file_larger_than_any_vault_is_refused_without_being_read() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("vault.mfa");
        let huge = fs::File::create(&path).unwrap();
        huge.set_len(MAX_VAULT_BYTES + 1).unwrap();

        let result = storage_in(directory.path()).read();

        assert!(result.is_err());
    }

    #[test]
    fn a_file_of_the_largest_size_is_still_read() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("vault.mfa");
        fs::File::create(&path)
            .unwrap()
            .set_len(MAX_VAULT_BYTES)
            .unwrap();

        let bytes = storage_in(directory.path()).read().unwrap().unwrap();

        assert_eq!(bytes.len() as u64, MAX_VAULT_BYTES);
    }

    #[test]
    fn the_private_directory_is_made_with_its_parents_and_may_exist() {
        let directory = tempfile::tempdir().unwrap();
        let inner = directory.path().join("a").join("b");

        create_private_directory(&inner).unwrap();
        create_private_directory(&inner).unwrap();

        assert!(inner.is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn on_unix_only_the_owner_may_enter_the_private_directory() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let inner = directory.path().join("data");

        create_private_directory(&inner).unwrap();

        assert_eq!(
            fs::metadata(&inner).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn a_missing_file_reads_as_no_vault() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(storage_in(directory.path()).read().unwrap(), None);
    }

    #[test]
    fn written_bytes_read_back() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"first").unwrap();
        assert_eq!(storage.read().unwrap(), Some(b"first".to_vec()));
    }

    #[test]
    fn overwriting_replaces_the_content_and_leaves_no_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"first").unwrap();
        storage.write(b"second, and longer").unwrap();
        storage.write(b"third").unwrap();
        assert_eq!(storage.read().unwrap(), Some(b"third".to_vec()));
        assert_eq!(file_names(directory.path()), ["vault.mfa"]);
    }

    #[test]
    fn large_files_survive_intact() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        let bytes: Vec<u8> = (0..1_048_576_u32).map(|n| (n % 251) as u8).collect();
        storage.write(&bytes).unwrap();
        assert_eq!(storage.read().unwrap(), Some(bytes));
    }

    #[test]
    fn a_leftover_temporary_file_from_a_crash_does_not_get_in_the_way() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("vault.mfa.tmp"),
            b"half-written junk that is longer",
        )
        .unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"good").unwrap();
        assert_eq!(storage.read().unwrap(), Some(b"good".to_vec()));
        assert_eq!(file_names(directory.path()), ["vault.mfa"]);
    }

    #[test]
    fn a_write_removes_stale_temporary_files_and_leaves_a_fresh_one() {
        let directory = tempfile::tempdir().unwrap();
        let stale = directory.path().join("vault.mfa.1-0.tmp");
        fs::write(&stale, b"left by a crash").unwrap();
        fs::File::options()
            .write(true)
            .open(&stale)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - LEFTOVER_AGE * 2)
            .unwrap();
        fs::write(directory.path().join("vault.mfa.2-0.tmp"), b"being written").unwrap();

        storage_in(directory.path()).write(b"good").unwrap();

        let mut names = file_names(directory.path());
        names.sort();
        assert_eq!(names, ["vault.mfa", "vault.mfa.2-0.tmp"]);
    }

    #[test]
    fn writing_into_a_missing_directory_fails_without_creating_anything() {
        let directory = tempfile::tempdir().unwrap();
        let mut storage = FileStorage::new(directory.path().join("missing").join("vault.mfa"));
        assert!(storage.write(b"x").is_err());
        assert_eq!(file_names(directory.path()).len(), 0);
    }

    #[test]
    fn a_failed_replace_cleans_up_its_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir(directory.path().join("vault.mfa")).unwrap();
        let mut storage = storage_in(directory.path());
        assert!(storage.write(b"x").is_err());
        assert_eq!(file_names(directory.path()), ["vault.mfa"]);
    }

    #[test]
    fn a_path_without_a_file_name_is_refused() {
        let mut storage = FileStorage::new("/");
        assert!(storage.write(b"x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_vault_file_is_private_to_the_owner() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let mut storage = storage_in(directory.path());
        storage.write(b"secret").unwrap();
        let mode = fs::metadata(directory.path().join("vault.mfa"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
