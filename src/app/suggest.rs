//! Suggestions for variables and links while typing.

use std::ops::Range;

use eframe::egui::{self, Rect, text::CCursorRange};

use super::{App, cursor_at, edit, read_text, tab_with};
use crate::calc::{self, Wanted};

const MAX_ITEMS: usize = 8;
/// Images among notes.
const MAX_IMAGES: usize = 3;

pub struct Suggestions {
    /// The document they are for.
    pub doc: u64,
    /// The cursor in characters. When it moves without typing, the box closes.
    pub cursor: usize,
    /// What gets replaced.
    pub range: Range<usize>,
    pub items: Vec<Suggestion>,
    pub selected: usize,
    /// Where the box was drawn.
    pub area: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    /// The note or folder it comes from.
    pub detail: String,
    insert: String,
}

impl App {
    /// Finds what fits the text before the cursor, which is a place in bytes.
    pub(super) fn suggest(&mut self, index: usize, at: usize) {
        let was_open = self.suggestions.take().is_some();
        let doc = &self.docs[index];
        let Some(typing) = calc::typing_at(&doc.text, at) else {
            return;
        };
        let typed = &doc.text[typing.range.start..at];
        let mut items = match &typing.wanted {
            Wanted::Note => {
                let Some(path) = &doc.path else {
                    return; // Its links don't work yet.
                };
                // "![[" is for images. A plain link can lead to both.
                let embeds = doc.text[..typing.range.start].ends_with("![[");
                let mut find = |images, limit| {
                    let open = self.docs.iter().filter_map(|d| d.path.as_deref());
                    self.finder
                        .search(path, typed, images, open, !was_open, limit)
                };
                let images = match (typing.is_formula, embeds) {
                    (true, _) => Vec::new(),
                    (_, true) => find(true, MAX_ITEMS),
                    _ => find(true, MAX_IMAGES),
                };
                let mut found = if embeds && !typing.is_formula {
                    Vec::new()
                } else {
                    find(false, MAX_ITEMS - images.len())
                };
                found.extend(images);
                let items = found.into_iter().map(|(link, folder)| Suggestion {
                    insert: format!("{link}{}", typing.ending),
                    label: link,
                    detail: folder,
                });
                items.collect()
            }
            Wanted::Variable(link) => {
                let suggestion = |name: String, detail: &str, link: Option<&str>| Suggestion {
                    insert: match link {
                        Some(link) => format!("[[{link}]].{name}{}", typing.ending),
                        None => format!("{name}{}", typing.ending),
                    },
                    label: name,
                    detail: detail.to_owned(),
                };
                let mut items = Vec::new();
                if let Some(link) = link {
                    let Ok(path) = self.finder.find(doc.path.as_deref(), link) else {
                        return;
                    };
                    let text = match tab_with(&self.docs, &path) {
                        Some(tab) => self.docs[tab].text.clone(),
                        None => read_text(&path).unwrap_or_default(),
                    };
                    let names = calc::variable_names(&text).into_iter();
                    items.extend(names.map(|name| suggestion(name, "", None)));
                } else {
                    let names = calc::variable_names(&doc.text).into_iter();
                    let names = names.filter(|name| typing.defines.as_ref() != Some(name));
                    items.extend(names.map(|name| suggestion(name, "", None)));
                    for other in self.docs.iter().filter(|d| d.id != doc.id) {
                        let (Some(from), Some(path)) = (&doc.path, &other.path) else {
                            continue;
                        };
                        let names = calc::variable_names(&other.text);
                        if !names.is_empty()
                            && let Some(link) = self.finder.link_to(from, path)
                        {
                            let detail = other.name();
                            let names = names.into_iter();
                            items.extend(names.map(|n| suggestion(n, &detail, Some(&link))));
                        }
                    }
                }
                let typed = typed.to_lowercase();
                items.retain(|item| item.label.to_lowercase().contains(&typed));
                // Those that start with it come first.
                items.sort_by_key(|item| {
                    let label = item.label.to_lowercase();
                    (label != typed, !label.starts_with(&typed))
                });
                items
            }
        };
        items.truncate(MAX_ITEMS);
        let done = items.len() == 1 && items[0].insert == doc.text[typing.range.clone()];
        if !items.is_empty() && !done {
            self.suggestions = Some(Suggestions {
                doc: doc.id,
                cursor: cursor_at(&doc.text, at).index.0,
                range: typing.range,
                items,
                selected: 0,
                area: Rect::NOTHING,
            });
        }
    }

    /// Whether the selected suggestion would change anything. If not, Enter is a new line.
    pub(super) fn suggestion_is_new(&self) -> bool {
        self.suggestions.as_ref().is_some_and(|s| {
            let doc = self.docs.iter().find(|d| d.id == s.doc);
            let old = doc.and_then(|d| d.text.get(s.range.clone()));
            old != Some(s.items[s.selected].insert.as_str())
        })
    }

    /// Writes the selected suggestion into the text.
    pub(super) fn accept_suggestion(&mut self, ctx: &egui::Context) {
        let Some(suggestions) = self.suggestions.take() else {
            return;
        };
        let Some(index) = self.docs.iter().position(|d| d.id == suggestions.doc) else {
            return;
        };
        let range = suggestions.range;
        let insert = &suggestions.items[suggestions.selected].insert;
        let doc = &mut self.docs[index];
        if doc.text.get(range.clone()).is_none() {
            return;
        }
        let end = range.start + insert.len();
        edit(ctx, doc, |doc, _| {
            doc.text.replace_range(range, insert);
            CCursorRange::one(cursor_at(&doc.text, end))
        });
        self.focus_editor = true;
        if insert.ends_with("]].") {
            // Now for a variable in that note.
            self.suggest(index, end);
        }
    }
}
