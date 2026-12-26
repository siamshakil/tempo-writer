//! `[[wikilinks]]`: where they are in a text, and which files they lead to.

use std::{
    collections::{HashMap, HashSet},
    fmt, fs,
    ops::Range,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

/// All links in a text, with their brackets. Goes through the text once, as this happens at
/// every redraw.
pub fn find(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let start = at + text[at..].find("[[")?;
            let inner = start + 2;
            let end = inner + text[inner..].find(['[', ']', '\n'])?;
            if end > inner && text[end..].starts_with("]]") {
                at = end + 2;
                return Some(start..at);
            }
            // In "[[[a]]", the link starts one further.
            at = if end == inner { start + 1 } else { end };
        }
    })
}

/// The note's name in `[[name]]`, `[[name|label]]` and `[[name#heading]]`, without the brackets.
/// Empty for a heading in the same note.
pub fn target(link: &str) -> &str {
    let link = link.strip_prefix("[[").unwrap_or(link);
    let link = link.strip_suffix("]]").unwrap_or(link);
    // In Markdown tables, Obsidian writes "\|" instead of "|".
    let name = link
        .split_once('|')
        .map_or(link, |(name, _)| name.strip_suffix('\\').unwrap_or(name));
    name.split('#').next().unwrap_or_default().trim()
}

#[derive(Clone, Debug, PartialEq)]
pub enum LinkError {
    /// The note with the link has no folder yet.
    Unsaved,
    NotFound(String),
    /// The name, and the notes that have it.
    Several(String, Vec<String>),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsaved => write!(f, "Save this note first"),
            Self::NotFound(name) => write!(f, "note \"{name}\" not found"),
            Self::Several(name, notes) => {
                let notes = notes.join(", ");
                write!(f, "several notes are called \"{name}\": {notes}")
            }
        }
    }
}

/// The nearest folder with an `.obsidian` folder in it: this one, or one around it.
pub fn vault_of(folder: &Path) -> Option<&Path> {
    folder
        .ancestors()
        .find(|folder| folder.join(".obsidian").is_dir())
}

/// The notes of a vault by their file name in small letters.
type Listing = HashMap<String, Vec<PathBuf>>;

/// How old a list may be when suggestions first use it.
const KEEP_LIST: Duration = Duration::from_secs(60);

/// Finds notes, and remembers what is in each vault.
#[derive(Default)]
pub struct Finder {
    vaults: HashMap<PathBuf, Listing>,
    listed_at: HashMap<PathBuf, Instant>,
    /// Vaults that were listed since the last `begin`.
    fresh: HashSet<PathBuf>,
}

impl Finder {
    /// Call this before each command. During one, a vault is listed once at most.
    pub fn begin(&mut self) {
        self.fresh.clear();
    }

    /// The file a link leads to. `from` is the file with the link, if it has been saved.
    pub fn find(&mut self, from: Option<&Path>, link: &str) -> Result<PathBuf, LinkError> {
        let folder = from.and_then(Path::parent).ok_or(LinkError::Unsaved)?;
        let name = target(link);
        let not_found = || LinkError::NotFound(name.to_owned());
        let file = if name.to_lowercase().ends_with(".md") {
            name.to_owned()
        } else {
            format!("{name}.md")
        };
        // Links stay in the vault: no "C:", ".." or "/" at the start.
        let mut parts: Vec<_> = file.split(['/', '\\']).collect();
        // "./" is the folder of the note with the link.
        let is_near = parts.len() > 1 && parts[0] == ".";
        if is_near {
            parts.remove(0);
        }
        let is_plain = |part: &&str| {
            let mut components = Path::new(part).components();
            matches!(
                (components.next(), components.next()),
                (Some(Component::Normal(_)), None)
            ) && !part.contains(':')
        };
        if name.is_empty() || !parts.iter().all(is_plain) {
            return Err(not_found());
        }
        let vault = vault_of(folder);
        if is_near || parts.len() > 1 {
            let root = vault.filter(|_| !is_near).unwrap_or(folder);
            let mut path = root.to_owned();
            path.extend(parts);
            return if path.is_file() {
                Ok(path)
            } else {
                Err(not_found())
            };
        }

        let near = folder.join(&file);
        if near.is_file() {
            return Ok(near);
        }
        let vault = vault.ok_or_else(not_found)?;
        let file = file.to_lowercase();
        let mut found = self.listed(vault, &file);
        if found.is_empty() || !found.iter().all(|path| path.is_file()) {
            self.list(vault);
            found = self.listed(vault, &file);
        }
        match found.as_slice() {
            [] => Err(not_found()),
            [path] => Ok(path.clone()),
            several => {
                let names = several.iter().map(|path| {
                    let path = path.strip_prefix(vault).unwrap_or(path);
                    path.display().to_string()
                });
                Err(LinkError::Several(name.to_owned(), names.collect()))
            }
        }
    }

    fn listed(&self, vault: &Path, file: &str) -> Vec<PathBuf> {
        let listing = self.vaults.get(vault);
        listing
            .and_then(|l| l.get(file))
            .cloned()
            .unwrap_or_default()
    }

    fn list(&mut self, vault: &Path) {
        if self.fresh.insert(vault.to_owned()) {
            self.list_now(vault);
        }
    }

    fn list_now(&mut self, vault: &Path) {
        self.vaults.insert(vault.to_owned(), list(vault));
        self.listed_at.insert(vault.to_owned(), Instant::now());
    }

    /// The text for a link from one note to another, if it is possible.
    pub fn link_to(&mut self, from: &Path, to: &Path) -> Option<String> {
        let folder = from.parent()?;
        let file = to.file_name()?.to_str()?;
        let is_note = file.to_lowercase().ends_with(".md");
        let name = &file[..file.len().checked_sub(3).filter(|_| is_note)?];
        let is_plain = |name: &str| !name.contains(['[', ']', '#', '|']);
        if to.parent() == Some(folder) {
            return is_plain(name).then(|| name.to_owned());
        }
        let vault = vault_of(folder)?;
        if !self.vaults.contains_key(vault) {
            self.list_now(vault);
        }
        let namesakes = self.listed(vault, &file.to_lowercase());
        let is_only = namesakes.iter().all(|path| path == to) && !folder.join(file).is_file();
        let link = if is_only {
            name.to_owned()
        } else {
            // With its folders. At the top of the vault, there are none to tell it apart.
            let path = to.strip_prefix(vault).ok()?.to_str()?.replace('\\', "/");
            let link = path[..path.len() - 3].to_owned();
            link.contains('/').then_some(link)?
        };
        (to.starts_with(vault) && is_plain(&link)).then_some(link)
    }

    /// Notes whose name contains a text, with their folder. `open` are those that come first.
    /// `renew` allows listing the vault again if the list is old.
    pub fn search<'a>(
        &mut self,
        from: &Path,
        typed: &str,
        open: impl Iterator<Item = &'a Path>,
        renew: bool,
        limit: usize,
    ) -> Vec<(String, String)> {
        let Some(folder) = from.parent() else {
            return Vec::new();
        };
        let typed = typed.trim_start().to_lowercase();
        // The file name in small letters. With a "/", folders count too.
        let rank = |path: &Path, root: &Path| {
            let path = if typed.contains('/') {
                path.strip_prefix(root).unwrap_or(path)
            } else {
                Path::new(path.file_name()?)
            };
            let name = path.to_str()?.to_lowercase().replace('\\', "/");
            let name = name.strip_suffix(".md")?;
            name.contains(&typed)
                .then(|| (!name.starts_with(&typed), name.len(), name.to_owned()))
        };
        let vault = vault_of(folder);
        let root = vault.unwrap_or(folder);
        let mut found: Vec<PathBuf> = open
            .filter(|path| rank(path, root).is_some())
            .map(Path::to_owned)
            .collect();
        let mut others: Vec<_> = if let Some(vault) = vault {
            let age = self.listed_at.get(vault).map(Instant::elapsed);
            if age.is_none_or(|age| renew && age > KEEP_LIST) {
                self.list_now(vault);
            }
            let all = self.vaults.get(vault).into_iter().flat_map(HashMap::values);
            all.flatten()
                .filter_map(|path| Some((rank(path, root)?, path.clone())))
                .collect()
        } else {
            let entries = fs::read_dir(folder).into_iter().flatten().flatten();
            entries
                .filter_map(|entry| Some((rank(&entry.path(), root)?, entry.path())))
                .collect()
        };
        others.sort();
        // Some may not be possible to link to.
        found.extend(others.into_iter().map(|(_, path)| path).take(4 * limit));
        let mut links: Vec<(String, String)> = Vec::new();
        for path in found.iter().filter(|path| *path != from) {
            if links.len() < limit
                && let Some(link) = self.link_to(from, path)
                && !links.iter().any(|(known, _)| *known == link)
            {
                let folder = path.parent().and_then(|f| f.strip_prefix(root).ok());
                let folder = folder.map(|f| f.display().to_string());
                links.push((link, folder.unwrap_or_default()));
            }
        }
        links
    }
}

/// All notes in a folder and those below it, except in hidden folders such as `.git`.
fn list(vault: &Path) -> Listing {
    let mut listing = Listing::new();
    let mut folders = vec![vault.to_owned()];
    while let Some(folder) = folders.pop() {
        // Folders that can't be read are left out.
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Known from listing the folder, so the file itself isn't touched.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if !name.starts_with('.') {
                    folders.push(entry.path());
                }
            } else if name.ends_with(".md") {
                listing.entry(name).or_default().push(entry.path());
            }
        }
    }
    for paths in listing.values_mut() {
        paths.sort();
    }
    listing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links_in_text() {
        for (text, expected) in [
            (
                "a [[b]] c [[d|e]][[f#g]]",
                vec!["[[b]]", "[[d|e]]", "[[f#g]]"],
            ),
            (
                "[[[a]] [[b [[c]] [[]] [d] [[e\n]] [[f] ]]",
                vec!["[[a]]", "[[c]]"],
            ),
            ("বাংলা [[নোট]] [[", vec!["[[নোট]]"]),
            ("", vec![]),
        ] {
            let found: Vec<_> = find(text).map(|range| &text[range]).collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn labels_and_headings_are_not_part_of_the_name() {
        for (link, expected) in [
            ("[[a b]]", "a b"),
            ("[[a|label]]", "a"),
            ("[[a#heading|label]]", "a"),
            (r"[[a\|label]]", "a"),
            ("[[#heading]]", ""),
            ("x/y", "x/y"),
        ] {
            assert_eq!(target(link), expected);
        }
    }

    /// Creates empty files, and returns their folder.
    fn vault(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tempo-links-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for file in files {
            add(&dir, file);
        }
        dir
    }

    fn add(dir: &Path, file: &str) {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    #[test]
    fn t11_finds_notes_in_the_vault() {
        let files = [
            ".obsidian/app.json",
            "main.md",
            "one/from.md",
            "one/near.md",
            "one/shared/near.md",
            "shared/near.md",
            "two/near.md",
            "two/Far v1.2.md",
            "two/twice.md",
            "three/twice.md",
            ".trash/hidden.md",
            "two/text.txt",
        ];
        let dir = vault("find", &files);
        let from = dir.join("one").join("from.md");
        let mut finder = Finder::default();
        let mut find = |link: &str| {
            finder.begin();
            finder.find(Some(&from), link)
        };
        let path = |parts: [&str; 2]| Ok(dir.join(parts[0]).join(parts[1]));
        assert_eq!(find("near"), path(["one", "near.md"]));
        assert_eq!(find("[[far V1.2|label]]"), path(["two", "Far v1.2.md"]));
        assert_eq!(find("two/near#x"), path(["two", "near.md"]));
        // From the vault folder, and from the note's own folder.
        assert_eq!(find("shared/near"), path(["shared", "near.md"]));
        assert_eq!(find("./shared/near"), path(["one/shared", "near.md"]));
        assert_eq!(find("./near"), path(["one", "near.md"]));
        assert_eq!(find("main.md"), Ok(dir.join("main.md")));
        for missing in [
            "hidden",
            "text",
            "one/main",
            "../main",
            "two/../main",
            "/main",
            "./main",
            "./../main",
            "C:main",
            "",
        ] {
            let error = LinkError::NotFound(missing.to_owned());
            assert_eq!(find(missing), Err(error));
        }
        let Err(LinkError::Several(_, notes)) = find("twice") else {
            panic!("two notes have this name");
        };
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            notes,
            [format!("three{sep}twice.md"), format!("two{sep}twice.md")]
        );
        assert_eq!(finder.find(None, "near"), Err(LinkError::Unsaved));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_list_is_refreshed_when_needed_but_once_per_command() {
        let dir = vault("refresh", &[".obsidian/x", "a/from.md", "b/old.md"]);
        let from = dir.join("a/from.md");
        let mut finder = Finder::default();
        assert!(finder.find(Some(&from), "old").is_ok());
        add(&dir, "b/new.md");
        assert!(finder.find(Some(&from), "new").is_err());
        finder.begin();
        assert!(finder.find(Some(&from), "new").is_ok());
        fs::rename(dir.join("b/old.md"), dir.join("old.md")).unwrap();
        finder.begin();
        assert_eq!(finder.find(Some(&from), "old"), Ok(dir.join("old.md")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn suggests_links_that_lead_to_the_note() {
        let files = [
            ".obsidian/x",
            "a/from.md",
            "a/plate.md",
            "b/plate.md",
            "b/old plate.md",
            "b/motor.md",
            "b/bad[1].md",
            "top.md",
        ];
        let dir = vault("suggest", &files);
        let from = dir.join("a").join("from.md");
        let open = dir.join("b").join("old plate.md");
        let mut finder = Finder::default();
        let mut search = |typed: &str| -> Vec<String> {
            let open = [open.as_path()].into_iter();
            let found = finder.search(&from, typed, open, true, 8);
            // Each leads to one note.
            for (link, _) in &found {
                assert!(finder.find(Some(&from), link).is_ok(), "{link}");
            }
            found.into_iter().map(|(link, _)| link).collect()
        };
        // The open one first, and then those that start with it.
        assert_eq!(search("PLA"), ["old plate", "plate", "b/plate"]);
        assert_eq!(search("b/m"), ["motor"]);
        assert_eq!(
            search(""),
            ["old plate", "top", "motor", "plate", "b/plate"]
        );
        assert!(search("nothing").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn without_a_vault_only_the_own_folder_counts() {
        let dir = vault("none", &["from.md", "near.md", "sub/far.md"]);
        let from = dir.join("from.md");
        let mut finder = Finder::default();
        assert_eq!(finder.find(Some(&from), "near"), Ok(dir.join("near.md")));
        assert!(finder.find(Some(&from), "far").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
