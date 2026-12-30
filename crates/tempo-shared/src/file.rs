//! Reading, saving and naming text files, without ever leaving one half written.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use crate::sys;

const BOM: &str = "\u{feff}";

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
}
