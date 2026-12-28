//! A note and the files it needs, in one zip file.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use chrono::{Datelike as _, Timelike as _};
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

use crate::{
    document::read_text,
    links::{self, Finder},
    versions,
};

/// Files that are only in here once.
#[derive(Debug, Default)]
pub struct Files {
    pub paths: Vec<PathBuf>,
    pub bytes: u64,
}

impl Files {
    fn add(&mut self, path: PathBuf) {
        if !self.paths.contains(&path) {
            self.bytes += fs::metadata(&path).map_or(0, |data| data.len());
            self.paths.push(path);
        }
    }
}

/// What to put in besides the note.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub images: bool,
    pub notes: bool,
    pub versions: bool,
}

#[derive(Debug)]
pub struct Bundle {
    note: PathBuf,
    /// Images in the note.
    images: Files,
    /// These, and those in the linked notes.
    all_images: Files,
    /// Notes that are linked to, or needed to calculate.
    pub notes: Files,
    pub versions: Files,
    /// Why files for links were not found.
    pub missing: Vec<String>,
    /// A link has a folder in it, which counts from the top of the vault.
    from_top: bool,
}

impl Bundle {
    /// Finds everything a note needs. `calc` are the notes with values for it.
    pub fn find(note: &Path, text: &str, calc: Vec<PathBuf>, finder: &mut Finder) -> Self {
        let mut bundle = Self {
            note: note.to_owned(),
            images: Files::default(),
            all_images: Files::default(),
            notes: Files::default(),
            versions: Files::default(),
            missing: Vec::new(),
            from_top: false,
        };
        for link in links::find_all(text).map(|range| &text[range]) {
            if links::image_name(link).is_some() {
                if let Some(path) = bundle.image(note, link, finder) {
                    bundle.images.add(path.clone());
                    bundle.all_images.add(path);
                }
            } else if !links::target(link).is_empty() {
                bundle.from_top |= links::target(link).contains(['/', '\\']);
                match finder.find(Some(note), link) {
                    Ok(path) => bundle.add_note(path),
                    Err(e) => bundle.miss(e.to_string()),
                }
            }
        }
        for path in calc {
            bundle.add_note(path);
        }
        // Their own links to notes are not followed, as that could be the whole vault.
        for path in bundle.notes.paths.clone() {
            let Ok(text) = read_text(&path) else {
                continue;
            };
            for link in links::find_all(&text).map(|range| &text[range]) {
                if links::image_name(link).is_none() {
                    bundle.from_top |= links::target(link).contains(['/', '\\']);
                } else if let Some(image) = bundle.image(&path, link, finder) {
                    bundle.all_images.add(image);
                }
            }
        }
        for path in versions::files(note) {
            bundle.versions.add(path);
        }
        bundle
    }

    fn image(&mut self, note: &Path, link: &str, finder: &mut Finder) -> Option<PathBuf> {
        if link.contains("[[") {
            self.from_top |= links::target(link).contains(['/', '\\']);
        }
        let found = finder.find_image(Some(note), link);
        found
            .map(|path| tidy(&path))
            .map_err(|e| self.miss(e.to_string()))
            .ok()
    }

    fn add_note(&mut self, path: PathBuf) {
        let path = tidy(&path);
        if path != tidy(&self.note) {
            self.notes.add(path);
        }
    }

    fn miss(&mut self, what: String) {
        if !self.missing.contains(&what) {
            self.missing.push(what);
        }
    }

    /// The images that belong to these parts.
    pub fn images(&self, parts: Parts) -> &Files {
        if parts.notes {
            &self.all_images
        } else {
            &self.images
        }
    }

    /// Writes the zip file next to the note, and returns where it is. Never replaces a file.
    pub fn write(&self, parts: Parts, time: &str) -> io::Result<PathBuf> {
        let note = tidy(&self.note);
        let mut files = vec![note.clone()];
        for (wanted, more) in [
            (parts.images, self.images(parts)),
            (parts.notes, &self.notes),
            (parts.versions, &self.versions),
        ] {
            if wanted {
                files.extend(more.paths.iter().cloned());
            }
        }
        let vault = note.parent().and_then(links::vault_of);
        let mut root = note.parent().unwrap_or(Path::new("")).to_owned();
        if let Some(vault) = vault.filter(|_| self.from_top) {
            vault.clone_into(&mut root);
        }
        while !files.iter().all(|file| file.starts_with(&root)) {
            if !root.pop() {
                let error = "The files are on different drives.";
                return Err(io::Error::other(error));
            }
        }

        let stem = note.file_stem().unwrap_or_default().to_string_lossy();
        let mut top = format!("{stem}-{time}");
        let mut number = 1;
        let (path, file) = loop {
            let path = note.with_file_name(format!("{top}.zip"));
            match File::create_new(&path) {
                Ok(file) => break (path, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    number += 1;
                    top = format!("{stem}-{time}-{number}");
                }
                Err(e) => return Err(e),
            }
        };
        let result = write_files(file, &top, &root, &files, vault.is_some());
        if result.is_err() {
            let _ = fs::remove_file(&path);
        }
        result.map(|()| path)
    }
}

/// Without ".." on the way.
fn tidy(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();
    for part in path.components() {
        if part == std::path::Component::ParentDir {
            tidy.pop();
        } else {
            tidy.push(part);
        }
    }
    tidy
}

fn write_files(
    file: File,
    top: &str,
    root: &Path,
    files: &[PathBuf],
    is_vault: bool,
) -> io::Result<()> {
    let mut zip = ZipWriter::new(io::BufWriter::new(file));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    if is_vault {
        // Marks the top folder, so that links are found from there.
        zip.add_directory(format!("{top}/.obsidian"), options)?;
    }
    for path in files {
        let failed = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", path.display()));
        let name = path.strip_prefix(root).map_err(io::Error::other)?;
        let name = name.to_string_lossy().replace('\\', "/");
        let mut from = File::open(path).map_err(failed)?;
        let data = from.metadata().map_err(failed)?;
        let mut options = options.large_file(data.len() > u64::from(u32::MAX) / 2);
        if let Some(time) = data.modified().ok().and_then(zip_time) {
            options = options.last_modified_time(time);
        }
        zip.start_file(format!("{top}/{name}"), options)?;
        io::copy(&mut from, &mut zip).map_err(failed)?;
    }
    io::Write::flush(&mut zip.finish()?)
}

fn zip_time(time: std::time::SystemTime) -> Option<DateTime> {
    let time = chrono::DateTime::<chrono::Local>::from(time);
    let [month, day, hour, minute, second] = [
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second(),
    ]
    .map(|n| u8::try_from(n).unwrap_or(0));
    let year = u16::try_from(time.year()).ok()?;
    DateTime::from_date_and_time(year, month, day, hour, minute, second).ok()
}

/// Such as "18 KB" or "2.1 MB".
pub fn format_size(bytes: u64) -> String {
    match bytes {
        0..1000 => format!("{bytes} bytes"),
        1000..1_000_000 => format!("{} KB", (bytes + 500) / 1000),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}
