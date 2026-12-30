//! Copies of unsaved text, so it survives a crash or power cut.
//!
//! Each running app has its own copy, next to a lock file that it keeps locked. A copy whose
//! lock is free was left behind by an app that did not close properly.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unsaved {
    pub path: Option<PathBuf>,
    /// The name of a document without a file, if it was given one.
    pub name: Option<String>,
    pub text: String,
    /// Fingerprint of the file when it was last read or written, to notice later changes.
    pub disk: Option<u64>,
}

pub struct Recovery {
    copy: PathBuf,
    lock_path: PathBuf,
    _lock: File,
}

/// Unsaved text from an app that did not close properly.
pub struct LeftBehind {
    pub unsaved: Vec<Unsaved>,
    copy: PathBuf,
    lock_path: PathBuf,
    lock: File,
}

impl Recovery {
    pub fn start(dir: &Path) -> io::Result<(Self, Vec<LeftBehind>)> {
        fs::create_dir_all(dir)?;
        let left_behind = find_left_behind(dir)?;
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |t| t.as_nanos());
        let name = format!("{}-{time}", std::process::id());
        let lock_path = dir.join(format!("{name}.lock"));
        let lock = File::create_new(&lock_path)?;
        lock.lock()?;
        let recovery = Self {
            copy: dir.join(format!("{name}.json")),
            lock_path,
            _lock: lock,
        };
        Ok((recovery, left_behind))
    }

    /// Replaces the copy. With nothing unsaved, there is no copy.
    pub fn write(&self, unsaved: &[Unsaved]) -> io::Result<()> {
        if unsaved.is_empty() {
            return match fs::remove_file(&self.copy) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        // Written beside the old copy first, so there is a complete one at any moment.
        let new = self.copy.with_extension("new");
        fs::write(&new, serde_json::to_vec(unsaved)?)?;
        fs::rename(new, &self.copy)
    }

    /// Call when the app closes normally. Not done on drop, so a crash keeps the copy.
    pub fn finish(self) {
        let _ = fs::remove_file(&self.copy);
        drop(self._lock);
        let _ = fs::remove_file(&self.lock_path);
    }
}

impl LeftBehind {
    /// Call once the text is safe elsewhere.
    pub fn remove(self) {
        let _ = fs::remove_file(&self.copy);
        drop(self.lock);
        let _ = fs::remove_file(&self.lock_path);
    }
}

fn find_left_behind(dir: &Path) -> io::Result<Vec<LeftBehind>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let lock_path = entry.path();
        if lock_path.extension().is_none_or(|e| e != "lock") {
            continue;
        }
        let Ok(lock) = File::options().read(true).write(true).open(&lock_path) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue; // That app is still running.
        }
        let copy = lock_path.with_extension("json");
        let unsaved = match fs::read(&copy) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(unsaved) => unsaved,
                Err(_) => continue, // Unreadable, but do not destroy it.
            },
            Err(_) => Vec::new(),
        };
        found.push(LeftBehind {
            unsaved,
            copy,
            lock_path,
            lock,
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsaved(text: &str) -> Vec<Unsaved> {
        vec![Unsaved {
            path: None,
            name: None,
            text: text.to_owned(),
            disk: None,
        }]
    }

    #[test]
    fn found_after_a_crash_but_not_while_running_or_after_closing() {
        let dir = std::env::temp_dir().join(format!("tempo-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let (first, left) = Recovery::start(&dir).unwrap();
        assert!(left.is_empty());
        first.write(&unsaved("lost?")).unwrap();
        first.write(&unsaved("not lost")).unwrap();

        // Still running: a second window must not take its text.
        let (second, left) = Recovery::start(&dir).unwrap();
        assert!(left.is_empty());
        second.finish();

        drop(first); // A crash: the lock goes, the copy stays.
        let (third, mut left) = Recovery::start(&dir).unwrap();
        assert_eq!(left.len(), 1);
        let left = left.pop().unwrap();
        assert_eq!(left.unsaved, unsaved("not lost"));
        left.remove();
        third.write(&unsaved("x")).unwrap();
        third.write(&[]).unwrap();
        third.finish();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(&dir).unwrap();
    }
}
