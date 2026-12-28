//! A single open text document.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    ops::Range,
    path::{Path, PathBuf},
};

use crate::{calc, recovery::Unsaved, sys};

const BOM: &str = "\u{feff}";

pub struct Document {
    /// Unique for the lifetime of the app; keeps each tab's cursor and undo history separate.
    pub id: u64,
    pub path: Option<PathBuf>,
    pub text: String,
    untitled_name: String,
    /// Whether the user chose `untitled_name`.
    named: bool,
    saved_text: String,
    crlf: bool,
    bom: bool,
    words: usize,
    dirty: bool,
    /// Fingerprint of the file when we last read or wrote it.
    disk: Option<u64>,
    /// Goes up with every change, to see cheaply whether there was one.
    revision: u64,
}

impl Document {
    pub fn untitled(id: u64, number: usize) -> Self {
        Self {
            id,
            path: None,
            text: String::new(),
            untitled_name: format!("doc {number:02}.md"),
            named: false,
            saved_text: String::new(),
            crlf: cfg!(windows),
            bom: false,
            words: 0,
            dirty: false,
            disk: None,
            revision: 0,
        }
    }

    /// Fails on files that are not UTF-8 text, rather than risk damaging them on save.
    pub fn open(id: u64, path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        let disk = Some(fingerprint(&bytes));
        let Decoded { text, crlf, bom } = decode(bytes)?;
        Ok(Self {
            id,
            path: Some(path.to_owned()),
            words: count_part(&text, 0..text.len()),
            saved_text: text.clone(),
            text,
            untitled_name: String::new(),
            named: false,
            crlf,
            bom,
            dirty: false,
            disk,
            revision: 0,
        })
    }

    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        let mut out = if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        if self.bom {
            out.insert_str(0, BOM);
        }
        write_safely(path, out.as_bytes())?;
        self.disk = Some(fingerprint(out.as_bytes()));
        self.path = Some(path.to_owned());
        self.saved_text.clone_from(&self.text);
        self.dirty = false;
        Ok(())
    }

    /// Brings back text from a recovery copy.
    pub fn recovered(id: u64, number: usize, unsaved: Unsaved) -> Self {
        let mut doc = unsaved
            .path
            .and_then(|path| Self::open(id, &path).ok())
            .unwrap_or_else(|| Self::untitled(id, number));
        if doc.path.is_none()
            && let Some(name) = unsaved.name
        {
            doc.untitled_name = name;
            doc.named = true;
        }
        if doc.path.is_some() {
            // If the file has changed since the crash, saving will ask.
            doc.disk = unsaved.disk;
        }
        doc.text = unsaved.text;
        doc.text_changed();
        doc
    }

    pub fn to_unsaved(&self) -> Unsaved {
        Unsaved {
            path: self.path.clone(),
            name: self.named.then(|| self.untitled_name.clone()),
            text: self.text.clone(),
            disk: self.disk,
        }
    }

    /// Whether another program has changed the file since we last read or wrote it.
    pub fn changed_on_disk(&self) -> bool {
        match (&self.path, self.disk) {
            (Some(path), Some(disk)) => fs::read(path).is_ok_and(|now| fingerprint(&now) != disk),
            _ => false,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Call after `text` changes.
    pub fn text_changed(&mut self) {
        self.revision += 1;
        self.words = count_part(&self.text, 0..self.text.len());
        self.dirty = self.text != self.saved_text;
    }

    /// Adds a line at the end, leaving the end of the text on a new line.
    pub fn append_line(&mut self, line: &str) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(line);
        self.text.push('\n');
        self.text_changed();
    }

    /// Adds a tomato below the text, or next to the ones already there.
    pub fn append_tomato(&mut self) {
        const TOMATO: char = '🍅';
        let last = self.text.trim_end().lines().last().unwrap_or_default();
        let has_row = !last.is_empty() && last.chars().all(|c| c == TOMATO);
        if has_row {
            let end = self.text.trim_end().len();
            self.text.insert(end, TOMATO);
        } else {
            // On a line of its own, even if the text ends with an empty line, because
            // that is where someone may be about to write.
            self.text.push('\n');
            self.text.push(TOMATO);
        }
        self.text_changed();
    }

    pub fn name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || self.untitled_name.clone(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Changes the name, and that of the file if there is one. Keeps the ending if the new name
    /// has none. Unsaved changes stay unsaved.
    pub fn rename(&mut self, name: &str) -> io::Result<()> {
        let old = self.name();
        let name = checked_name(name, &old)?;
        if name == old {
            return Ok(());
        }
        if let Some(path) = &self.path {
            let new = path.with_file_name(&name);
            sys::rename_file(path, &new).map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => io::Error::new(
                    e.kind(),
                    format!("There is already a file called {name} in this folder."),
                ),
                _ => e,
            })?;
            self.path = Some(new);
        } else {
            self.untitled_name = name;
            self.named = true;
        }
        // The recovery copy has the name too.
        self.revision += 1;
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn words(&self) -> usize {
        self.words
    }

    /// Words in a part of the text, such as the selection.
    pub fn words_in(&self, part: Range<usize>) -> usize {
        count_part(&self.text, part)
    }

    /// A new tab nobody has typed in or named.
    pub fn is_pristine(&self) -> bool {
        self.path.is_none() && self.text.is_empty() && !self.named
    }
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

/// The text of a file, as it would be in a tab.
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
    let temp = target.with_file_name(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let Ok(mut file) = File::create(&temp) else {
        // Some folders allow changing files but not adding them.
        return fs::write(&target, bytes);
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        // For example, the disk is full. The old file is untouched.
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    let swapped = if target.exists() {
        sys::replace_file(&target, &temp)
    } else {
        fs::rename(&temp, &target)
    };
    if swapped.is_ok() {
        return Ok(());
    }
    // Another program may be holding the file in a way that only prevents swapping it.
    let mut file = match File::options().write(true).open(&target) {
        Ok(file) => file,
        Err(e) => {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
    };
    // If this fails halfway, the temporary file stays, as it has the whole text.
    file.set_len(0)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    let _ = fs::remove_file(&temp);
    Ok(())
}

/// Leaves out `table` blocks, and counts each `{name = value}` as one word.
fn count_part(text: &str, part: Range<usize>) -> usize {
    count_words(&calc::for_counting(text, part))
}

/// Words are separated by whitespace. Standalone punctuation such as `-` and logged times
/// such as `[00:12:34] +1m 30s` and `[9:41 PM]` are not words.
fn count_words(text: &str) -> usize {
    let mut count = 0;
    let mut words = text.split_whitespace().peekable();
    while let Some(word) = words.next() {
        if is_logged_time(word) {
            // The time since the last log.
            if words
                .next_if(|w| w.strip_prefix('+').is_some_and(is_gap_part))
                .is_some()
            {
                while words.next_if(|w| is_gap_part(w)).is_some() {}
            }
        } else if is_clock_start(word) && words.next_if(|w| ["AM]", "PM]"].contains(w)).is_some() {
            // The clock's time.
        } else if word.chars().any(char::is_alphanumeric) {
            count += 1;
        }
    }
    count
}

/// `30s` in `+1m 30s`.
fn is_gap_part(word: &str) -> bool {
    word.strip_suffix(['h', 'm', 's'])
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// `[9:41` in `[9:41 PM]`.
fn is_clock_start(word: &str) -> bool {
    word.strip_prefix('[')
        .is_some_and(|w| w.contains(':') && w.chars().all(|c| c.is_ascii_digit() || c == ':'))
}

fn is_logged_time(word: &str) -> bool {
    word.strip_prefix('[')
        .and_then(|w| w.strip_suffix(']'))
        .is_some_and(|w| w.contains(':') && w.chars().all(|c| c.is_ascii_digit() || c == ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("tempo-write-{}-{name}", std::process::id()));
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn counts_words() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("  \n\t "), 0);
        assert_eq!(count_words("Editing area"), 2);
        assert_eq!(count_words("one - two\nthree"), 3);
        assert_eq!(count_words("don't well-known 42"), 3);
        assert_eq!(count_words("one\n[00:12:34]\n[1] 10:30"), 3);
        assert_eq!(count_words("a\n[00:00:30] +30s\n[00:02:00] +1m 30s\nb"), 2);
        assert_eq!(count_words("a\n[9:41 PM]\nb [10:30 or +30s 5m"), 6);
    }

    #[test]
    fn tables_are_not_words_and_values_are_one() {
        let text =
            "one {x = 2.5} two\n```table\nx = 5 / 2\n==> 2.5\n```\n({[[my note]].y = 3}) {z}";
        let count = |part: &str| {
            let start = text.find(part).unwrap();
            count_part(text, start..start + part.len())
        };
        assert_eq!(count(text), 5);
        assert_eq!(count("one {x = 2.5}"), 2);
        assert_eq!(count("x = 5 / 2"), 0);
        assert_eq!(count("two\n```table\nx"), 1);
        assert_eq!(count("= 2.5} two"), 2);
    }

    #[test]
    fn renaming_moves_the_file_but_never_over_another() {
        let dir = std::env::temp_dir().join(format!("tempo-rename-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (old, taken) = (dir.join("old.txt"), dir.join("taken.txt"));
        fs::write(&old, "mine").unwrap();
        fs::write(&taken, "other").unwrap();
        let mut doc = Document::open(1, &old).unwrap();
        doc.text.push_str(" and more");
        doc.text_changed();

        assert!(doc.rename("taken").is_err());
        assert_eq!(fs::read_to_string(&taken).unwrap(), "other");
        assert_eq!(doc.path.as_ref(), Some(&old));

        doc.rename("new").unwrap();
        assert_eq!(doc.name(), "new.txt");
        assert!(!old.exists() && doc.is_dirty() && !doc.changed_on_disk());
        assert_eq!(fs::read_to_string(dir.join("new.txt")).unwrap(), "mine");
        doc.rename("New.md").unwrap();
        doc.rename("new.md").unwrap(); // Only the case.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
        assert!(doc.rename("gone").is_err());
        assert_eq!(doc.name(), "new.md");
    }

    #[test]
    fn a_new_document_can_be_named_before_saving() {
        let mut doc = Document::untitled(1, 1);
        for bad in ["", " . ", "a/b", "a:b", "what?", "nul", "COM1.txt"] {
            assert!(doc.rename(bad).is_err(), "{bad}");
        }
        assert!(doc.is_pristine());
        for (name, result) in [
            (" essay ", "essay.md"),
            ("draft v1.2", "draft v1.2.md"),
            ("notes.txt", "notes.txt"),
            ("Dr. No", "Dr. No.txt"),
        ] {
            doc.rename(name).unwrap();
            assert_eq!(doc.name(), result);
        }
        assert!(!doc.is_pristine() && !doc.is_dirty());
        doc.text.push('x');
        doc.text_changed();
        let back = Document::recovered(2, 7, doc.to_unsaved());
        assert_eq!(back.name(), "Dr. No.txt");
    }

    #[test]
    fn keeps_line_endings_and_bom() {
        for (name, bytes) in [
            ("crlf", "a\r\nb\r\n".as_bytes()),
            ("lf", "a\nb\n".as_bytes()),
            ("bom", "\u{feff}a\r\nb".as_bytes()),
        ] {
            let path = temp_file(name, bytes);
            let mut doc = Document::open(1, &path).unwrap();
            assert!(!doc.text.contains('\r') && !doc.text.contains('\u{feff}'));
            doc.save_to(&path).unwrap();
            assert_eq!(fs::read(&path).unwrap(), bytes, "{name}");
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn saving_leaves_no_other_files_and_notices_outside_changes() {
        let dir = std::env::temp_dir().join(format!("tempo-save-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.txt");
        let mut doc = Document::untitled(1, 1);
        doc.text.push_str("one");
        doc.save_to(&path).unwrap(); // new file
        doc.text.push_str(" two");
        doc.save_to(&path).unwrap(); // existing file
        assert_eq!(fs::read_to_string(&path).unwrap(), "one two");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert!(!doc.changed_on_disk());
        fs::write(&path, "someone else").unwrap();
        assert!(doc.changed_on_disk());
        assert!(same_file(&path, &dir.join("A.TXT")) == cfg!(windows));
        fs::remove_dir_all(&dir).unwrap();
        assert!(!doc.changed_on_disk());
    }

    #[test]
    fn read_only_file_is_not_changed() {
        let path = temp_file("readonly", b"old");
        let mut doc = Document::open(1, &path).unwrap();
        doc.text.push_str("new");
        let set = |on: bool| {
            let mut p = fs::metadata(&path).unwrap().permissions();
            p.set_readonly(on);
            fs::set_permissions(&path, p).unwrap();
        };
        set(true);
        assert!(doc.save_to(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        #[allow(clippy::permissions_set_readonly_false)]
        set(false);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn recovered_text_is_unsaved_and_remembers_its_file() {
        let path = temp_file("recover", b"old");
        let mut doc = Document::open(1, &path).unwrap();
        doc.text.push_str(" and new");
        doc.text_changed();
        let copy = doc.to_unsaved();
        let back = Document::recovered(2, 1, copy.clone());
        assert!(back.is_dirty() && !back.changed_on_disk());
        assert_eq!((back.text.as_str(), &back.path), ("old and new", &doc.path));
        // The file was changed after the crash.
        fs::write(&path, "other").unwrap();
        assert!(Document::recovered(2, 1, copy.clone()).changed_on_disk());
        // The file is gone: the text still comes back.
        fs::remove_file(&path).unwrap();
        let back = Document::recovered(2, 1, copy);
        assert!(back.is_dirty() && back.path.is_none());
        assert_eq!(back.text, "old and new");
    }

    #[test]
    fn tomatoes_line_up_below_the_text() {
        let mut doc = Document::untitled(1, 1);
        doc.text.push_str("some words");
        doc.append_tomato();
        assert_eq!(doc.text, "some words\n🍅");
        doc.append_tomato();
        assert_eq!(doc.text, "some words\n🍅🍅");
        assert_eq!(doc.words(), 2);
        doc.text.push_str("\nmore\n");
        doc.append_tomato();
        assert_eq!(doc.text, "some words\n🍅🍅\nmore\n\n🍅");
        doc.text.push('\n');
        doc.append_tomato();
        assert_eq!(doc.text, "some words\n🍅🍅\nmore\n\n🍅🍅\n");
    }

    #[test]
    fn refuses_non_utf8() {
        let path = temp_file("binary", &[0xff, 0xfe, 0x41, 0x00]);
        assert!(Document::open(1, &path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn dirty_clears_when_change_is_undone() {
        let mut doc = Document::untitled(1, 1);
        doc.text.push_str("hello");
        doc.text_changed();
        assert!(doc.is_dirty());
        doc.text.clear();
        doc.text_changed();
        assert!(!doc.is_dirty());
    }

    #[test]
    fn failed_save_stays_dirty() {
        let mut doc = Document::untitled(1, 1);
        doc.text.push_str("hello");
        doc.text_changed();
        assert!(doc.save_to(&std::env::temp_dir()).is_err());
        assert!(doc.is_dirty() && doc.path.is_none());
    }
}
