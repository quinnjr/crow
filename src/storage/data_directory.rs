/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use log::warn;
use tempfile::TempDir;

/// How the names of temporary data directories start.
const TEMPORARY_PREFIX: &str = "satellite-data-";
/// The file in a temporary data directory that is locked while it is in use.
const LOCK_FILE: &str = ".lock";

/// The directory where Servo should store data such as client storage,
/// web storage, caches, and cookies.
pub enum DataDirectory {
    /// A persistent directory.
    Persistent(PathBuf),
    /// A temporary directory only persisted during this execution.
    Temporary(TemporaryDirectory),
}

/// A temporary directory, removed when this is dropped. One that a process left
/// behind, because it crashed, is removed when the next one is made.
pub struct TemporaryDirectory {
    /// Held while the directory is in use. Released before the directory is
    /// removed, because Windows does not remove open files.
    _lock: File,
    directory: TempDir,
}

impl TemporaryDirectory {
    fn new_in(parent: &Path) -> io::Result<Self> {
        remove_unused(parent);
        loop {
            let directory = tempfile::Builder::new()
                .prefix(TEMPORARY_PREFIX)
                .tempdir_in(parent)?;
            let path = directory.path().join(LOCK_FILE);
            let lock = File::create(&path)?;
            match lock.try_lock() {
                Ok(()) => {
                    // Another process may have taken the directory for one left
                    // behind, and removed it, before it was locked.
                    if !path.exists() {
                        continue;
                    }
                },
                Err(fs::TryLockError::WouldBlock) => continue,
                // Without locks, no process removes the directory of another.
                Err(fs::TryLockError::Error(error)) => {
                    warn!("Could not lock temporary directory {path:?}: {error}");
                },
            }
            return Ok(Self {
                _lock: lock,
                directory,
            });
        }
    }
}

/// Remove the temporary data directories in `parent` that no process uses: those
/// whose lock can be taken. One without a lock file may be about to get it.
fn remove_unused(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with(TEMPORARY_PREFIX) ||
            // This does not follow links.
            !entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        let directory = entry.path();
        // Opened for writing, so this only finds those of the same user.
        let Ok(lock) = File::options().write(true).open(directory.join(LOCK_FILE)) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        // Windows does not remove open files.
        #[cfg(windows)]
        drop(lock);
        if let Err(error) = fs::remove_dir_all(&directory) {
            warn!("Could not remove unused temporary directory {directory:?}: {error}");
        }
    }
}

impl DataDirectory {
    /// Return a [`DataDirectory`] that corresponds to a temporary directory. If the system
    /// temporary directory is unwritable, this writes to the given fallback location (typically the
    /// supplied cache directory).
    pub fn temporary_with_fallback(fallback: Option<&Path>) -> Self {
        if let Ok(temp_dir) = TemporaryDirectory::new_in(&std::env::temp_dir()) {
            return Self::Temporary(temp_dir);
        };
        let Some(fallback) = fallback else {
            panic!("Cannot write temporary storage directory and no cache directory supplied");
        };

        let fallback = fallback.join("temporary");
        std::fs::create_dir_all(&fallback).expect("Could not write to cache directory");
        let Ok(temp_dir) = TemporaryDirectory::new_in(&fallback) else {
            panic!("Could not write to cache directory.");
        };
        Self::Temporary(temp_dir)
    }

    /// Create a [`DataDirectory`] from a [`PathBuf`].
    pub fn from_path(path: PathBuf) -> Self {
        std::fs::create_dir_all(&path).expect("Could not create storage directory");
        Self::Persistent(path)
    }

    /// Return a [`PathBuf`] to the root of this data directory.
    pub fn path(&self) -> PathBuf {
        match self {
            DataDirectory::Persistent(path) => path.clone(),
            DataDirectory::Temporary(temp_dir) => temp_dir.directory.path().to_owned(),
        }
    }

    /// Whether this directory outlives this session.
    pub fn is_persistent(&self) -> bool {
        matches!(self, DataDirectory::Persistent(_))
    }

    /// Return a [`PathBuf`] to a subdirectory of the root of this data directory.
    pub fn subdirectory(&self, name: &str) -> PathBuf {
        self.path().join(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directories(parent: &Path) -> Vec<PathBuf> {
        fs::read_dir(parent)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }

    #[test]
    fn a_temporary_directory_left_by_a_crash_is_removed() {
        let parent = tempfile::tempdir().unwrap();
        // A crash releases the lock, but leaves the directory.
        let TemporaryDirectory { _lock, directory } =
            TemporaryDirectory::new_in(parent.path()).unwrap();
        drop(_lock);
        let left = directory.keep();
        fs::write(left.join("data"), b"private").unwrap();
        // What is not ours stays.
        let other = parent.path().join("other");
        fs::create_dir(&other).unwrap();
        fs::write(other.join(LOCK_FILE), b"").unwrap();

        let current = TemporaryDirectory::new_in(parent.path()).unwrap();
        assert!(!left.exists());
        assert!(other.exists());
        assert!(current.directory.path().exists());
    }

    #[test]
    fn a_temporary_directory_in_use_is_kept() {
        let parent = tempfile::tempdir().unwrap();
        let first = TemporaryDirectory::new_in(parent.path()).unwrap();
        fs::write(first.directory.path().join("data"), b"private").unwrap();
        let second = TemporaryDirectory::new_in(parent.path()).unwrap();
        assert!(first.directory.path().join("data").exists());
        assert_eq!(directories(parent.path()).len(), 2);
        drop((first, second));
        assert!(directories(parent.path()).is_empty());
    }
}
