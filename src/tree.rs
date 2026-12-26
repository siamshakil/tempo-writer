//! The folders and notes in the file tree. Drawing it is in `app::view`.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use crate::links;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    /// Whether its contents are shown, or `None` for a file.
    pub open: Option<bool>,
}

#[derive(Default)]
pub struct Tree {
    root: Option<PathBuf>,
    /// The note the tree last went to.
    shown: Option<PathBuf>,
    open: HashSet<PathBuf>,
    /// What is in the folders that were opened: name, and whether it is a folder.
    folders: HashMap<PathBuf, Vec<(String, bool)>>,
    rows: Vec<Row>,
    /// Whether `rows` has to be made again.
    stale: bool,
    pub selected: Option<PathBuf>,
}

impl Tree {
    /// The name of the top folder.
    pub fn root_name(&self) -> Option<String> {
        let root = self.root.as_deref()?;
        let name = root.file_name().unwrap_or(root.as_os_str());
        Some(name.to_string_lossy().into_owned())
    }

    /// Goes to a note, if it isn't the one from the last time. Returns whether it moved.
    /// The top folder is the note's vault, or else its folder.
    pub fn go_to(&mut self, note: Option<&Path>) -> bool {
        // A note without a file leaves the tree as it is.
        let Some(note) = note.filter(|note| self.shown.as_deref() != Some(note)) else {
            return false;
        };
        let Some(folder) = note.parent() else {
            return false;
        };
        self.shown = Some(note.to_owned());
        self.selected = Some(note.to_owned());
        let inside = self.root.as_ref().is_some_and(|r| folder.starts_with(r));
        if !inside {
            self.root = Some(links::vault_of(folder).unwrap_or(folder).to_owned());
        }
        let root = self.root.clone().unwrap_or_default();
        let between = folder.ancestors().take_while(|f| *f != root);
        self.open.extend(between.map(Path::to_owned));
        self.stale = true;
        true
    }

    /// Goes to the note again, even if it was shown before.
    pub fn forget(&mut self) {
        self.shown = None;
        self.refresh();
    }

    /// Reads the folders again when they are next needed.
    pub fn refresh(&mut self) {
        self.folders.clear();
        self.stale = true;
    }

    pub fn set_open(&mut self, folder: &Path, open: bool) {
        if open {
            self.folders.remove(folder);
            self.open.insert(folder.to_owned());
        } else {
            self.open.remove(folder);
        }
        self.stale = true;
    }

    /// Everything that is visible, from top to bottom.
    pub fn rows(&mut self) -> &[Row] {
        if std::mem::take(&mut self.stale) {
            self.rows.clear();
            if let Some(root) = self.root.clone() {
                self.add_rows(&root, 0);
            }
        }
        &self.rows
    }

    fn add_rows(&mut self, folder: &Path, depth: usize) {
        let entries = self.folders.entry(folder.to_owned());
        let entries = entries.or_insert_with(|| read(folder)).clone();
        for (name, is_folder) in entries {
            let path = folder.join(&name);
            let open = is_folder.then(|| self.open.contains(&path));
            self.rows.push(Row {
                path: path.clone(),
                name,
                depth,
                open,
            });
            if open == Some(true) {
                self.add_rows(&path, depth + 1);
            }
        }
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_deref()?;
        self.rows.iter().position(|row| row.path == selected)
    }

    /// The selected row, if it is visible.
    pub fn selected_row(&self) -> Option<(usize, &Row)> {
        let index = self.selected_index()?;
        Some((index, &self.rows[index]))
    }

    pub fn select_next(&mut self, down: bool) {
        let last = self.rows.len().saturating_sub(1);
        let index = match self.selected_index() {
            Some(index) if down => (index + 1).min(last),
            Some(index) => index.saturating_sub(1),
            None => 0,
        };
        self.selected = self.rows.get(index).map(|row| row.path.clone());
    }

    /// Opens the selected folder.
    pub fn expand(&mut self) {
        if let Some((_, row)) = self.selected_row()
            && row.open == Some(false)
        {
            let path = row.path.clone();
            self.set_open(&path, true);
        }
    }

    /// Closes the selected folder, or goes to the one around it.
    pub fn collapse(&mut self) {
        let Some((index, row)) = self.selected_row() else {
            return;
        };
        if row.open == Some(true) {
            let path = row.path.clone();
            self.set_open(&path, false);
        } else if let Some(parent) = self.rows[..index].iter().rfind(|r| r.depth < row.depth) {
            self.selected = Some(parent.path.clone());
        }
    }
}

/// Folders first, and then notes. Leaves out hidden folders and other files.
fn read(folder: &Path) -> Vec<(String, bool)> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Links to folders are left out, as they could lead in circles.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let lower = name.to_lowercase();
        let is_note = !is_folder && (lower.ends_with(".md") || lower.ends_with(".txt"));
        if !name.starts_with('.') && (is_folder || is_note) {
            entries.push((lower, name, is_folder));
        }
    }
    entries.sort_by(|a, b| (!a.2, &a.0).cmp(&(!b.2, &b.0)));
    entries.into_iter().map(|(_, n, f)| (n, f)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_vault_and_opens_the_way_to_the_note() {
        let dir = std::env::temp_dir().join(format!("tempo-tree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for file in [
            ".obsidian/app.json",
            "b/deep/note.md",
            "b/other.txt",
            "a/x.md",
            "Zebra.md",
            "apple.md",
            "picture.png",
        ] {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let mut tree = Tree::default();
        assert!(!tree.go_to(None) && tree.rows().is_empty());
        let note = dir.join("b").join("deep").join("note.md");
        assert!(tree.go_to(Some(&note)) && !tree.go_to(Some(&note)));
        let names = |tree: &mut Tree| -> Vec<String> {
            let rows = tree.rows().iter();
            rows.map(|r| format!("{}{}", " ".repeat(r.depth), r.name))
                .collect()
        };
        let all = [
            "a",
            "b",
            " deep",
            "  note.md",
            " other.txt",
            "apple.md",
            "Zebra.md",
        ];
        assert_eq!(names(&mut tree), all);
        assert_eq!(tree.selected_row().unwrap().0, 3);

        // To the folder around it, close it, and go up.
        tree.collapse();
        assert_eq!(tree.selected_row().unwrap().1.name, "deep");
        tree.collapse();
        assert_eq!(names(&mut tree).len(), 6);
        tree.select_next(false);
        tree.select_next(false);
        tree.select_next(false);
        assert_eq!(tree.selected_row().unwrap().1.name, "a");
        // New files are there when a folder is opened, or after a refresh.
        fs::write(dir.join("a/new.md"), "").unwrap();
        tree.expand();
        assert_eq!(names(&mut tree)[..3], ["a", " new.md", " x.md"]);
        fs::write(dir.join("a/newer.md"), "").unwrap();
        assert_eq!(names(&mut tree)[2], " x.md");
        tree.refresh();
        assert_eq!(names(&mut tree)[2], " newer.md");
        fs::remove_dir_all(&dir).unwrap();
    }
}
