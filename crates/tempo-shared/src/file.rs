//! Reading, saving and naming text files, without ever leaving one half written.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

use crate::sys;

const BOM: &str = "\u{feff}";

/// How long to wait for another window that is saving.
const WAIT: Duration = Duration::from_secs(3);

/// What became of a file since we last read or wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    Same,
    Changed,
    /// Moved or deleted.
    Gone,
}

/// What has to be remembered about a text file to save it as it was, and to notice when
/// another program changes it.
#[derive(Clone, Debug, PartialEq)]
pub struct FileState {
    crlf: bool,
    bom: bool,
    /// Fingerprint of the file when we last read or wrote it. The recovery copy keeps it too.
    pub seen: Option<u64>,
}

/// For a file that does not exist yet.
impl Default for FileState {
    fn default() -> Self {
        Self {
            crlf: cfg!(windows),
            bom: false,
            seen: None,
        }
    }
}

impl FileState {
    /// Fails on files that are not UTF-8 text, rather than risk damaging them on save.
    pub fn read(path: &Path) -> io::Result<(Self, String)> {
        let bytes = fs::read(path)?;
        let seen = Some(fingerprint(&bytes));
        let Decoded { text, crlf, bom } = decode(bytes)?;
        Ok((Self { crlf, bom, seen }, text))
    }

    /// Saves `text`, with the line endings the file had. If that fails, nothing changes here.
    pub fn write(&mut self, path: &Path, text: &str) -> io::Result<()> {
        let _turn = take_turn()?;
        self.put(path, text)
    }

    /// Like `write`, but only if the file is still as it was. No other window of our apps can
    /// save between the look and the writing.
    pub fn write_if_same(&mut self, path: &Path, text: &str) -> io::Result<Now> {
        let _turn = take_turn()?;
        let now = self.now(path)?;
        if now == Now::Same {
            self.put(path, text)?;
        }
        Ok(now)
    }

    /// Saves to a file that is not there, and never over one that is. False if there is one.
    pub fn write_new(&mut self, path: &Path, text: &str) -> io::Result<bool> {
        let _turn = take_turn()?;
        let free = !path.try_exists()?;
        if free {
            self.put(path, text)?;
        }
        Ok(free)
    }

    /// Fails if the file is there but can't be read.
    fn now(&self, path: &Path) -> io::Result<Now> {
        match fs::read(path) {
            Ok(bytes) if self.seen.is_none_or(|seen| seen == fingerprint(&bytes)) => Ok(Now::Same),
            Ok(_) => Ok(Now::Changed),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Now::Gone),
            Err(e) => Err(e),
        }
    }

    fn put(&mut self, path: &Path, text: &str) -> io::Result<()> {
        let mut out = if self.crlf {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        if self.bom {
            out.insert_str(0, BOM);
        }
        write_safely(path, out.as_bytes())?;
        self.seen = Some(fingerprint(out.as_bytes()));
        Ok(())
    }

    /// Whether another program has changed the file since we last read or wrote it.
    pub fn changed(&self, path: &Path) -> bool {
        self.seen
            .is_some_and(|seen| fs::read(path).is_ok_and(|now| fingerprint(&now) != seen))
    }
}

/// Gives a file another name in its folder, but never that of another file. Returns the new path.
pub fn rename(path: &Path, name: &str) -> io::Result<PathBuf> {
    let new = path.with_file_name(name);
    sys::rename_file(path, &new).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => io::Error::new(
            e.kind(),
            format!("There is already a file called {name} in this folder."),
        ),
        _ => e,
    })?;
    Ok(new)
}

struct Decoded {
    /// With `\n` at the end of each line.
    text: String,
    crlf: bool,
    bom: bool,
}

fn decode(bytes: Vec<u8>) -> io::Result<Decoded> {
    let raw = String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "this is not a UTF-8 text file"))?;
    let (bom, body) = match raw.strip_prefix(BOM) {
        Some(rest) => (true, rest),
        None => (false, raw.as_str()),
    };
    Ok(Decoded {
        text: body.replace("\r\n", "\n"),
        crlf: body.contains("\r\n") || (cfg!(windows) && !body.contains('\n')),
        bom,
    })
}

/// The text of a file, with `\n` at the end of each line.
pub fn read_text(path: &Path) -> io::Result<String> {
    Ok(decode(fs::read(path)?)?.text)
}

/// A name that Windows accepts, with the ending of the old one if it has none.
pub fn checked_name(name: &str, old: &str) -> io::Result<String> {
    let invalid = |message: &str| Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return invalid("The name is empty.");
    }
    if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || name.contains(char::is_control)
    {
        return invalid("A file name can't contain any of these: \\ / : * ? \" < > |");
    }
    let device = name.split('.').next().unwrap_or_default().trim_end();
    let device = device.to_ascii_uppercase();
    let numbered = |prefix| {
        device
            .strip_prefix(prefix)
            .is_some_and(|n: &str| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    if ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str()) || numbered("COM") || numbered("LPT")
    {
        return invalid("Windows doesn't allow this name.");
    }
    // The 2 in "draft v1.2" is not a file type.
    let extension = |name: &str| {
        let extension = Path::new(name).extension()?.to_str()?;
        let real = extension.starts_with(|c: char| c.is_ascii_alphabetic())
            && extension.chars().all(|c| c.is_ascii_alphanumeric());
        real.then(|| extension.to_owned())
    };
    Ok(match (extension(name), extension(old)) {
        (None, Some(old)) => format!("{name}.{old}"),
        _ => name.to_owned(),
    })
}

/// Whether two paths lead to the same file.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (fs::canonicalize(a), fs::canonicalize(b)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// FNV-1a. Stays the same between versions of the app, which recovery needs.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Keeps other windows from saving until it is dropped, also if this one crashes. Without a
/// place for the lock there is none.
fn take_turn() -> io::Result<Option<File>> {
    let path = std::env::temp_dir().join("blood-saving.lock");
    let Ok(lock) = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
    else {
        return Ok(None);
    };
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => {
                note_paths().for_each(|note| finish(&note));
                return Ok(Some(lock));
            }
            Err(fs::TryLockError::Error(_)) => return Ok(None),
            Err(fs::TryLockError::WouldBlock) if start.elapsed() > WAIT => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Another window is still saving. Try again in a moment.",
                ));
            }
            Err(fs::TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

const SWAP: &str = "swap";
const PLACE: &str = "place";

/// Windows swaps files in several steps, and a crash in between leaves none under the name. So
/// what is being done is written down, and whoever saves or starts next finishes it.
struct Doing<'a> {
    notes: PathBuf,
    temp: &'a Path,
    target: &'a Path,
}

/// Where that is written. More than one is only needed while an older one can't be finished, for
/// example because its drive is not there.
fn note_paths() -> impl Iterator<Item = PathBuf> {
    let dir = std::env::temp_dir();
    (0..10).map(move |number| dir.join(format!("blood-saving-{number}.txt")))
}

impl<'a> Doing<'a> {
    fn new(temp: &'a Path, target: &'a Path) -> Self {
        let free = note_paths().find(|path| !path.exists());
        Self {
            notes: free.unwrap_or_default(),
            temp,
            target,
        }
    }

    fn note(&self, how: &str) {
        if let (Some(temp), Some(target)) = (self.temp.to_str(), self.target.to_str()) {
            // Without this, saving is only as safe as Windows makes it.
            let _ = File::create(&self.notes).and_then(|mut file| {
                file.write_all(format!("{how}\n{temp}\n{target}\nend").as_bytes())?;
                file.sync_all()
            });
        }
    }
}

impl Drop for Doing<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.notes);
    }
}

/// Finishes what a crash cut off while a file was being saved. Call it at the start.
pub fn finish_saving() {
    let _ = take_turn();
}

/// Only for whoever has the turn.
fn finish(note: &Path) {
    let Ok(text) = fs::read_to_string(note) else {
        return;
    };
    let time = |path: &Path| fs::metadata(path).and_then(|data| data.modified()).ok();
    // Without the last line, the crash came before anything was done.
    if let [how, temp, target, "end"] = text.lines().collect::<Vec<_>>()[..] {
        let (temp, target) = (Path::new(temp), Path::new(target));
        let late = time(note).map(|time| time + Duration::from_secs(2));
        let whole = if !temp.exists() {
            target.exists()
        } else if !target.exists() {
            fs::rename(temp, target).is_ok()
        } else if how == SWAP {
            true
        } else if time(target) > late {
            // Somebody has written it since, so both stay.
            let _ = fs::remove_file(note);
            return;
        } else {
            fs::read(temp).is_ok_and(|new| write_in_place(target, &new).is_ok())
        };
        if !whole {
            return; // Perhaps the drive is there again the next time.
        }
        let _ = fs::remove_file(temp);
    }
    let _ = fs::remove_file(note);
}

/// What writing in place needs of a file.
trait Place: io::Write + io::Seek {
    fn resize(&mut self, len: u64) -> io::Result<()>;
    fn flush_all(&mut self) -> io::Result<()>;
}

impl Place for File {
    fn resize(&mut self, len: u64) -> io::Result<()> {
        self.set_len(len)
    }
    fn flush_all(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

/// Puts `new` in the place of `old` in a file. Nothing is cut off before all of it is written,
/// and if something fails, the old text is put back.
fn overwrite(file: &mut impl Place, old: &[u8], new: &[u8]) -> Result<(), Failed> {
    let mut write = |bytes: &[u8]| {
        file.rewind()?;
        file.write_all(bytes)?;
        file.resize(bytes.len() as u64)?;
        file.flush_all()
    };
    let Err(error) = write(new) else {
        return Ok(());
    };
    let whole = write(old).is_ok();
    Err(Failed { error, whole })
}

struct Failed {
    error: io::Error,
    /// Whether the old text is there again.
    whole: bool,
}

fn write_in_place(target: &Path, bytes: &[u8]) -> Result<(), Failed> {
    let untouched = |error| Failed { error, whole: true };
    let old = fs::read(target).map_err(untouched)?;
    let file = File::options().write(true).open(target);
    let mut file = file.map_err(untouched)?;
    // Takes the room first, so that a full disk is noticed before anything is changed.
    if bytes.len() > old.len()
        && let Err(error) = file.set_len(bytes.len() as u64)
    {
        return Err(Failed {
            error,
            whole: file.set_len(old.len() as u64).is_ok(),
        });
    }
    overwrite(&mut file, &old, bytes)
}

/// Writes a new file and then swaps it in, so a crash leaves either the old or the new text.
fn write_safely(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Follows links, so that they keep pointing to the file.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let (Some(name), false) = (target.file_name(), target.is_dir()) else {
        return Err(io::Error::new(
            io::ErrorKind::IsADirectory,
            "this is a folder, not a file",
        ));
    };
    // Never one that is there already: it may have the only whole text after a failure.
    let time = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_nanos());
    let temp = target.with_file_name(format!(
        ".{}.{}-{time}.tmp",
        name.to_string_lossy(),
        std::process::id(),
    ));
    let Ok(mut file) = File::create_new(&temp) else {
        // Some folders allow changing files but not adding them.
        if !target.exists() {
            return fs::write(&target, bytes);
        }
        return write_in_place(&target, bytes).map_err(|failed| failed.error);
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        // For example, the disk is full. The old file is untouched.
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    if !target.exists() {
        return fs::rename(&temp, &target).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        });
    }
    let doing = Doing::new(&temp, &target);
    doing.note(SWAP);
    if sys::replace_file(&target, &temp).is_ok() {
        return Ok(());
    }
    if !target.exists() {
        // It stopped halfway, with the old file under another name.
        return fs::rename(&temp, &target);
    }
    doing.note(PLACE);
    // Another program may be holding the file in a way that only prevents swapping it.
    match write_in_place(&target, bytes) {
        Err(Failed {
            error,
            whole: false,
        }) => Err(io::Error::new(
            error.kind(),
            format!("{error}\nAll of it is in {}", temp.display()),
        )),
        done => {
            let _ = fs::remove_file(&temp);
            done.map_err(|failed| failed.error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_stays_the_same_between_versions() {
        // Recovery copies of older versions have these.
        assert_eq!(fingerprint(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fingerprint(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn a_file_is_written_as_it_was_and_changes_are_noticed() {
        let dir = std::env::temp_dir().join(format!("tempo-file-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.bsheet");
        fs::write(&path, "\u{feff}a\t1\r\nb\t2\r\n").unwrap();
        let (mut file, text) = FileState::read(&path).unwrap();
        assert_eq!(text, "a\t1\nb\t2\n");
        file.write(&path, "a\t3\n").unwrap();
        assert_eq!(fs::read(&path).unwrap(), "\u{feff}a\t3\r\n".as_bytes());
        assert!(!file.changed(&path));

        let before = file.clone();
        assert!(file.write(&dir, "x").is_err());
        assert_eq!(file, before);

        fs::write(&path, "other").unwrap();
        assert!(file.changed(&path));
        fs::remove_dir_all(&dir).unwrap();
        assert!(!file.changed(&path));
    }

    /// A file on a disk with room for only some bytes.
    struct Full {
        file: io::Cursor<Vec<u8>>,
        room: usize,
        /// How many writes fail from then on.
        failures: usize,
    }

    impl io::Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let room = self.room.saturating_sub(self.file.position() as usize);
            if room == 0 && self.failures > 0 {
                self.failures -= 1;
                return Err(io::ErrorKind::StorageFull.into());
            }
            let some = if self.failures > 0 { room } else { bytes.len() };
            self.file.write(&bytes[..bytes.len().min(some)])
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl io::Seek for Full {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.file.seek(to)
        }
    }

    impl Place for Full {
        fn resize(&mut self, len: u64) -> io::Result<()> {
            self.file.get_mut().resize(len as usize, 0);
            Ok(())
        }
        fn flush_all(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_old_text_is_put_back_if_writing_in_place_fails_halfway() {
        let old = b"the old text";
        for (failures, whole) in [(0, true), (1, true), (9, false)] {
            let mut full = Full {
                file: io::Cursor::new(old.to_vec()),
                room: 5,
                failures,
            };
            let done = overwrite(&mut full, old, b"a new and longer text");
            let now = full.file.into_inner();
            match done {
                Ok(()) => assert_eq!(
                    (failures, now.as_slice()),
                    (0, &b"a new and longer text"[..])
                ),
                Err(failed) => {
                    assert_eq!(failed.whole, whole);
                    assert!(now.len() >= old.len(), "nothing is cut off");
                    assert!(now == old || !whole);
                }
            }
        }
    }

    #[test]
    fn a_file_that_cannot_be_swapped_is_written_in_place() {
        let dir = std::env::temp_dir().join(format!("tempo-place-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.bsheet");
        for (old, new) in [("short", "now longer"), ("now longer", "short")] {
            fs::write(&path, old).unwrap();
            assert!(write_in_place(&path, new.as_bytes()).is_ok());
            assert_eq!(fs::read_to_string(&path).unwrap(), new);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            // Others may read and write it, but not put another in its place.
            let held = File::options().read(true).share_mode(3).open(&path);
            let (mut file, _) = FileState::read(&path).unwrap();
            file.write(&path, "held open\n").unwrap();
            drop(held);
            assert_eq!(fs::read_to_string(&path).unwrap(), "held open\r\n");
            assert_eq!(
                fs::read_dir(&dir).unwrap().count(),
                1,
                "no other file stays"
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_save_that_was_cut_off_is_finished() {
        let dir = std::env::temp_dir().join(format!("tempo-cut-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (note, temp, target) = (dir.join("note"), dir.join("t.tmp"), dir.join("a.md"));
        // What was being done, what the file has then, and what it should have.
        for (how, there, wanted) in [
            (SWAP, None, "new and whole"),
            (SWAP, Some("old"), "old"),
            (PLACE, Some("new and"), "new and whole"),
        ] {
            let _ = fs::remove_file(&target);
            fs::write(&temp, "new and whole").unwrap();
            if let Some(text) = there {
                fs::write(&target, text).unwrap();
            }
            let text = format!("{how}\n{}\n{}\nend", temp.display(), target.display());
            fs::write(&note, text).unwrap();
            finish(&note);
            assert_eq!(fs::read_to_string(&target).unwrap(), wanted);
            assert_eq!(
                fs::read_dir(&dir).unwrap().count(),
                1,
                "nothing is left over"
            );
        }
        // A note that was cut off itself may name another file.
        fs::write(&temp, "new").unwrap();
        let text = format!("{PLACE}\n{}\n{}", temp.display(), target.display());
        fs::write(&note, text).unwrap();
        finish(&note);
        assert_eq!(fs::read_to_string(&target).unwrap(), "new and whole");
        assert!(temp.exists() && !note.exists());
        // While the drive is away, the note stays.
        let away = dir.join("away");
        let text = format!("{SWAP}\n{0}\\t\n{0}\\a\nend", away.display());
        fs::write(&note, text).unwrap();
        finish(&note);
        assert!(note.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn windows_that_save_at_once_never_go_over_each_other() {
        let dir = std::env::temp_dir().join(format!("tempo-turns-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.bsheet");
        fs::write(&path, "start\n").unwrap();
        let add = |who: usize| {
            let mut saved = 0;
            while saved < 10 {
                let Ok((mut file, text)) = FileState::read(&path) else {
                    continue;
                };
                let text = format!("{text}{who}.{saved}\n");
                if file.write_if_same(&path, &text).unwrap() == Now::Same {
                    saved += 1;
                }
            }
        };
        thread::scope(|scope| {
            for who in 0..3 {
                let add = &add;
                scope.spawn(move || add(who));
            }
        });
        let text = read_text(&path).unwrap();
        assert_eq!(text.lines().count(), 31, "{text}");
        fs::remove_file(&path).unwrap();
        let mut file = FileState {
            seen: Some(1),
            ..FileState::default()
        };
        assert_eq!(file.write_if_same(&path, "x").unwrap(), Now::Gone);
        assert!(!path.exists());
        assert!(file.write_new(&path, "x").unwrap());
        assert!(
            !file.write_new(&path, "y").unwrap(),
            "another window was first"
        );
        assert_eq!(read_text(&path).unwrap(), "x");
        fs::remove_dir_all(&dir).unwrap();
    }
}
