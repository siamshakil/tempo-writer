//! Named versions of a note, and how they follow from each other. They are kept as plain text
//! files in `.versions/<note>/` next to the note, with a list of them in `versions.json`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const FOLDER: &str = ".versions";
const LIST: &str = "versions.json";
/// How the time is written in the list.
const TIME: &str = "%Y-%m-%d %H:%M";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: u32,
    pub name: String,
    /// The version it was made from.
    pub parent: Option<u32>,
    pub saved: String,
    pub words: usize,
    file: String,
}

impl Version {
    /// When it was saved, such as `28 Dec 17:40`.
    pub fn time(&self) -> String {
        use chrono::Datelike as _;
        let Ok(time) = chrono::NaiveDateTime::parse_from_str(&self.saved, TIME) else {
            return self.saved.clone();
        };
        let this_year = time.year() == chrono::Local::now().year();
        let format = if this_year {
            "%-d %b %H:%M"
        } else {
            "%-d %b %Y"
        };
        time.format(format).to_string()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct List {
    /// The version that the note's text follows from.
    current: Option<u32>,
    versions: Vec<Version>,
}

/// A line of the tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub id: u32,
    /// How far it is moved to the right. Only branches are, so that a long row of versions
    /// doesn't need more space.
    pub depth: usize,
    /// The line of its parent.
    pub parent: Option<usize>,
}

#[derive(Debug)]
pub struct History {
    folder: PathBuf,
    list: List,
}

impl History {
    /// The versions of a note. Nothing is created before there is one.
    pub fn open(note: &Path) -> io::Result<Self> {
        let folder = folder_of(note);
        let list = match fs::read(folder.join(LIST)) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => List::default(),
            Err(e) => return Err(e),
        };
        Ok(Self { folder, list })
    }

    pub fn is_empty(&self) -> bool {
        self.list.versions.is_empty()
    }

    pub fn current(&self) -> Option<u32> {
        self.list.current
    }

    pub fn get(&self, id: u32) -> Option<&Version> {
        self.list.versions.iter().find(|v| v.id == id)
    }

    pub fn text(&self, id: u32) -> io::Result<String> {
        let version = self.get(id).ok_or(io::ErrorKind::NotFound)?;
        fs::read_to_string(self.folder.join(&version.file))
    }

    /// Whether one of the versions has this text.
    pub fn has(&self, text: &str) -> bool {
        let mut versions = self.list.versions.iter();
        versions.any(|v| self.text(v.id).is_ok_and(|saved| saved == text))
    }

    /// The name for the next version if it is given none.
    pub fn next_name(&self) -> String {
        format!("Version {}", self.next_id())
    }

    fn next_id(&self) -> u32 {
        self.list.versions.iter().map(|v| v.id).max().unwrap_or(0) + 1
    }

    /// Saves a text as a new version, following from the current one.
    pub fn add(&mut self, name: &str, text: &str, words: usize) -> io::Result<u32> {
        fs::create_dir_all(&self.folder)?;
        let id = self.next_id();
        let file = file_name(id, name);
        let path = self.folder.join(&file);
        io::Write::write_all(&mut fs::File::create_new(&path)?, text.as_bytes())?;
        let mut list = self.list.clone();
        list.versions.push(Version {
            id,
            name: name.to_owned(),
            parent: list.current,
            saved: chrono::Local::now().format(TIME).to_string(),
            words,
            file,
        });
        list.current = Some(id);
        self.store(list).inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })?;
        Ok(id)
    }

    /// The note's text now follows from this version.
    pub fn set_current(&mut self, id: u32) -> io::Result<()> {
        let mut list = self.list.clone();
        list.current = Some(id);
        self.store(list)
    }

    pub fn rename(&mut self, id: u32, name: &str) -> io::Result<()> {
        let mut list = self.list.clone();
        if let Some(version) = list.versions.iter_mut().find(|v| v.id == id) {
            name.clone_into(&mut version.name);
        }
        self.store(list)
    }

    /// Deletes a version. Those made from it then follow from its parent.
    pub fn delete(&mut self, id: u32) -> io::Result<()> {
        let Some(version) = self.get(id).cloned() else {
            return Ok(());
        };
        let mut list = self.list.clone();
        list.versions.retain(|v| v.id != id);
        for child in list.versions.iter_mut().filter(|v| v.parent == Some(id)) {
            child.parent = version.parent;
        }
        if list.current == Some(id) {
            list.current = version.parent;
        }
        self.store(list)?;
        fs::remove_file(self.folder.join(version.file))
    }

    /// Replaces the list in one step, so there is a complete one at any moment.
    fn store(&mut self, list: List) -> io::Result<()> {
        let new = self.folder.join("versions.new");
        fs::write(&new, serde_json::to_vec_pretty(&list)?)?;
        fs::rename(new, self.folder.join(LIST))?;
        self.list = list;
        Ok(())
    }

    /// The versions as a tree, each one below the one it was made from.
    pub fn rows(&self) -> Vec<Row> {
        let versions = &self.list.versions;
        let mut rows = Vec::with_capacity(versions.len());
        let is_root = |v: &&Version| v.parent.is_none_or(|parent| self.get(parent).is_none());
        let roots = versions.iter().filter(is_root);
        let mut next: Vec<_> = roots.map(|v| (v.id, 0, None)).collect();
        next.reverse();
        while let Some((id, depth, parent)) = next.pop() {
            let row = rows.len();
            rows.push(Row { id, depth, parent });
            let children = versions.iter().filter(|v| v.parent == Some(id));
            let children: Vec<_> = children.map(|v| v.id).collect();
            let depth = depth + usize::from(children.len() > 1);
            next.extend(
                children
                    .iter()
                    .rev()
                    .map(|child| (*child, depth, Some(row))),
            );
        }
        rows
    }
}

fn folder_of(note: &Path) -> PathBuf {
    let name = note.file_name().unwrap_or_default();
    note.with_file_name(FOLDER).join(name)
}

/// Everything that is kept for a note.
pub fn files(note: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder_of(note))
        .into_iter()
        .flatten()
        .flatten();
    let mut files: Vec<_> = entries.map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort();
    files
}

/// Keeps the versions with a note that got another name in the same folder.
pub fn note_renamed(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (folder_of(from), folder_of(to));
    if from == to || !from.is_dir() {
        return Ok(());
    }
    fs::rename(from, to)
}

/// A name that Windows accepts. The number in front makes it the only one.
fn file_name(id: u32, name: &str) -> String {
    let is_bad = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    let name: String = name.chars().take(60).collect();
    let name = name.replace(is_bad, "_");
    format!("{id} {}.md", name.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tempo-versions-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("essay.md")
    }

    #[test]
    fn versions_branch_and_come_back() {
        let note = note("branch");
        let mut history = History::open(&note).unwrap();
        assert!(history.is_empty() && !note.with_file_name(FOLDER).exists());
        assert_eq!(history.next_name(), "Version 1");
        let base = history.add("Base", "base\n", 1).unwrap();
        let a = history.add("Flow A: what?", "flow a", 2).unwrap();
        let shorter = history.add("shorter", "a", 1).unwrap();
        history.set_current(base).unwrap();
        let b = history.add("Flow B", "flow b", 2).unwrap();
        assert!(history.has("flow a") && !history.has("flow c"));

        let history = History::open(&note).unwrap();
        assert_eq!(history.current(), Some(b));
        assert_eq!(history.text(a).unwrap(), "flow a");
        assert_eq!(history.get(a).unwrap().name, "Flow A: what?");
        assert!(
            note.with_file_name(".versions/essay.md/2 Flow A_ what_.md")
                .is_file()
        );
        let row = |id, depth, parent| Row { id, depth, parent };
        let rows = [
            row(base, 0, None),
            row(a, 1, Some(0)),
            row(shorter, 1, Some(1)),
            row(b, 1, Some(0)),
        ];
        assert_eq!(history.rows(), rows);
        fs::remove_dir_all(note.parent().unwrap()).unwrap();
    }

    #[test]
    fn deleting_keeps_what_followed() {
        let note = note("delete");
        let mut history = History::open(&note).unwrap();
        let ids = ["one", "two", "three"].map(|name| history.add(name, name, 1).unwrap());
        history.delete(ids[1]).unwrap();
        assert_eq!(history.get(ids[2]).unwrap().parent, Some(ids[0]));
        assert!(history.text(ids[1]).is_err());
        history.delete(ids[2]).unwrap();
        assert_eq!(history.current(), Some(ids[0]));
        history.rename(ids[0], "first").unwrap();
        assert_eq!(
            History::open(&note).unwrap().get(ids[0]).unwrap().name,
            "first"
        );
        history.delete(ids[0]).unwrap();
        assert_eq!((history.current(), history.rows().len()), (None, 0));
        fs::remove_dir_all(note.parent().unwrap()).unwrap();
    }

    #[test]
    fn versions_follow_a_renamed_note_and_a_damaged_list_is_kept() {
        let note = note("rename");
        let new = note.with_file_name("story.md");
        note_renamed(&note, &new).unwrap(); // There are none yet.
        History::open(&note)
            .unwrap()
            .add("Base", "text", 1)
            .unwrap();
        note_renamed(&note, &new).unwrap();
        assert!(History::open(&note).unwrap().is_empty());
        assert_eq!(History::open(&new).unwrap().text(1).unwrap(), "text");
        let list = folder_of(&new).join(LIST);
        fs::write(&list, "{ damaged").unwrap();
        assert!(History::open(&new).is_err());
        assert_eq!(fs::read_to_string(list).unwrap(), "{ damaged");
        fs::remove_dir_all(note.parent().unwrap()).unwrap();
    }
}
