//! The pane with the versions of the note, and what is different in them.

use std::{
    ops::Range,
    path::PathBuf,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Align, Align2, EventFilter, FontId, Frame, Id, Key, Label, Layout, Margin, Modifiers,
    Rect, RichText, Role, ScrollArea, Sense, Stroke, TextBuffer, TextEdit, Ui, UiBuilder,
    WidgetInfo, pos2,
    text::{CCursorRange, Galley, LayoutJob, TextFormat},
    text_edit::TextEditState,
    vec2,
};

use super::{
    App, Dialog, Direction, Split, byte_offset, cursor_at, edit, editor_id, prepare_editor,
    view::{EDGE, dialog_buttons, dialog_title, modal},
};
use crate::{
    diff::{Comparison, Diff},
    fonts,
    theme::Palette,
    versions::History,
    widgets::{UiButton, icon},
};

const ROW: f32 = 26.0;
const INDENT: f32 = 16.0;
/// Both texts have the same place at this part of their height.
const ANCHOR: f32 = 1.0 / 3.0;

/// The pane that is being scrolled. The other one follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Leader {
    Note,
    Version,
}

/// A place in a text: a byte, and how far below the top of its row, in rows.
type Place = (usize, f32);

pub(super) struct VersionsPane {
    /// Where it is if there is no split view. `other` has no meaning here.
    pub layout: Split,
    /// The note it belongs to.
    doc: u64,
    note: Option<PathBuf>,
    /// None if the note has no file yet.
    pub history: Option<Result<History, String>>,
    pub selected: Option<u32>,
    /// The selected version is compared with this one, and not with the note.
    pub base: Option<u32>,
    content: Content,
    pub leader: Leader,
    /// Where the leader is.
    place: Option<Place>,
    focus_tree: bool,
    scroll_to_selected: bool,
}

/// What is below the tree.
enum Content {
    Hint(String),
    /// The selected version, compared with the note.
    Note(Comparison),
    /// Two versions in one text.
    Two {
        text: String,
        marks: Vec<Mark>,
        diff: Diff,
        /// The change that was last gone to.
        at: Option<usize>,
        scroll: bool,
    },
}

struct Mark {
    range: Range<usize>,
    added: bool,
}

/// A name being typed for a new version, or for one that has a name.
pub(super) struct NamingVersion {
    id: Option<u32>,
    pub text: String,
    focus: bool,
    error: Option<String>,
}

impl VersionsPane {
    /// The comparison with the note, if that is what is shown.
    pub(super) fn comparison(&mut self) -> Option<&mut Comparison> {
        match &mut self.content {
            Content::Note(comparison) => Some(comparison),
            _ => None,
        }
    }

    fn history(&self) -> Option<&History> {
        self.history.as_ref()?.as_ref().ok()
    }

    /// Reads the text of the selected version again.
    fn load(&mut self, note_text: &str) {
        self.place = None;
        self.leader = Leader::Note;
        self.content = self
            .read(note_text)
            .unwrap_or_else(|hint| Content::Hint(hint.to_string()));
    }

    fn read(&self, note_text: &str) -> Result<Content, String> {
        let history = match &self.history {
            None => return Err("Save this note first to keep versions of it.".to_owned()),
            Some(Err(e)) => return Err(e.clone()),
            Some(Ok(history)) => history,
        };
        if history.is_empty() {
            let hint = "Save a version when you like how the note is. You can then change \
                        anything, compare, and come back.";
            return Err(hint.to_owned());
        }
        let Some(id) = self.selected else {
            return Err("Choose a version to compare it with the note.".to_owned());
        };
        let text = |id| {
            let error = |e| format!("Could not read this version: {e}");
            history.text(id).map_err(error)
        };
        let Some(base) = self.base else {
            return Ok(Content::Note(Comparison::new(text(id)?, note_text)));
        };
        if base == id {
            let name = history.get(id).map_or("", |v| &v.name);
            return Err(format!("Choose another version to compare it with {name}."));
        }
        let (old, new) = (text(base)?, text(id)?);
        let diff = Diff::new(&old, &new);
        let (merged, marks) = merge(&old, &new, &diff);
        Ok(Content::Two {
            text: merged,
            marks,
            diff,
            at: None,
            scroll: false,
        })
    }
}

/// Both texts in one, with what was removed in front of what was added.
fn merge(old: &str, new: &str, diff: &Diff) -> (String, Vec<Mark>) {
    let mut text = String::with_capacity(old.len() + new.len() / 4);
    let mut marks = Vec::new();
    let mut done = 0;
    for change in &diff.changes {
        text += &old[done..change.old.start];
        for (part, added) in [
            (&old[change.old.clone()], false),
            (&new[change.new.clone()], true),
        ] {
            if !part.is_empty() {
                let start = text.len();
                text += part;
                let range = start..text.len();
                marks.push(Mark { range, added });
            }
        }
        done = change.old.end;
    }
    text += &old[done..];
    (text, marks)
}

/// The place that is at this height in a text.
pub(super) fn place_at(galley: &Galley, text: &str, y: f32) -> Place {
    let cursor = galley.cursor_from_pos(vec2(0.0, y));
    let row = galley.pos_from_cursor(cursor);
    (
        byte_offset(text, cursor),
        (y - row.top()) / row.height().max(1.0),
    )
}

/// Scrolls so that a place is where the leader has it. `area` is what is visible of the text.
pub(super) fn scroll_to_place(
    ui: &Ui,
    area: Rect,
    galley: &Galley,
    text_rect: Rect,
    text: &str,
    (byte, part): Place,
) {
    let mut cursor = cursor_at(text, text.floor_char_boundary(byte));
    cursor.prefer_next_row = true;
    let row = galley.pos_from_cursor(cursor);
    let y = row.top() + part * row.height();
    let most = (text_rect.height() - area.height()).max(0.0);
    let offset = (y - area.height() * ANCHOR).clamp(0.0, most);
    let delta = area.top() - text_rect.top() - offset;
    if delta.abs() > 0.5 {
        let now = egui::style::ScrollAnimation::none();
        ui.scroll_with_delta_animation(vec2(0.0, delta), now);
        ui.ctx().request_repaint();
    }
}

/// Whether the text under the mouse is being moved.
pub(super) fn is_scrolled(ui: &Ui, rect: Rect) -> bool {
    ui.rect_contains_pointer(rect)
        && ui.input(|i| {
            let wheel = |e: &egui::Event| matches!(e, egui::Event::MouseWheel { .. });
            i.pointer.any_down() || i.smooth_scroll_delta.y != 0.0 || i.events.iter().any(wheel)
        })
}

impl App {
    /// An image or versions next to the text.
    pub(super) fn has_side_pane(&self) -> bool {
        self.image.is_some() || self.versions.is_some()
    }

    pub(super) fn close_side_pane(&mut self) {
        self.versions = None;
        self.close_image();
    }

    pub(super) fn toggle_versions(&mut self, now: Instant) {
        if self.zen {
            self.notice = Some(("Leave zen mode to see versions".into(), now));
            return;
        }
        if self.versions.is_some() {
            self.close_side_pane();
            return;
        }
        let layout = self.layout().unwrap_or(Split {
            direction: Direction::SideBySide,
            other: 0,
            second: false,
            ratio: 0.5,
        });
        self.close_image();
        self.other_glide.stop();
        self.versions = Some(self.read_versions(layout));
    }

    fn read_versions(&self, layout: Split) -> VersionsPane {
        let doc = &self.docs[self.active];
        let history = doc.path.as_deref().map(|note| {
            let error = |e| format!("Could not read the list of versions: {e}");
            History::open(note).map_err(error)
        });
        let mut pane = VersionsPane {
            layout,
            doc: doc.id,
            note: doc.path.clone(),
            history,
            selected: None,
            base: None,
            content: Content::Hint(String::new()),
            leader: Leader::Note,
            place: None,
            focus_tree: false,
            scroll_to_selected: true,
        };
        pane.selected = pane.history().and_then(History::current);
        pane.load(&doc.text);
        pane
    }

    /// Shows the versions of the active note, if it is another one now.
    pub(super) fn update_versions(&mut self, ctx: &egui::Context) {
        let Some(pane) = &mut self.versions else {
            return;
        };
        let doc = &self.docs[self.active];
        if pane.doc != doc.id || pane.note != doc.path {
            let layout = pane.layout;
            self.versions = Some(self.read_versions(layout));
        } else if let Some(comparison) = pane.comparison() {
            let now = ctx.input(|i| i.time);
            comparison.follow(&doc.text, now);
            if let Some(wait) = comparison.settle(now) {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            }
        }
    }

    fn select_version(&mut self, id: Option<u32>) {
        if let Some(pane) = &mut self.versions {
            pane.selected = id;
            pane.scroll_to_selected = true;
            pane.load(&self.docs[self.active].text);
        }
    }

    fn history_mut(&mut self) -> Option<&mut History> {
        self.versions.as_mut()?.history.as_mut()?.as_mut().ok()
    }

    /// Asks for the name of a new version, or for another name for one.
    fn ask_version_name(&mut self, id: Option<u32>) {
        let Some(history) = self.versions.as_ref().and_then(VersionsPane::history) else {
            return;
        };
        let name = id.and_then(|id| history.get(id)).map(|v| v.name.clone());
        self.naming_version = Some(NamingVersion {
            id,
            text: name.unwrap_or_else(|| history.next_name()),
            focus: true,
            error: None,
        });
        self.dialog = Some(Dialog::NameVersion);
    }

    /// The dialog for the name of a version.
    pub(super) fn name_version(&mut self, ctx: &egui::Context, p: &Palette, now: Instant) {
        let Some(naming) = &mut self.naming_version else {
            self.dialog = None;
            return;
        };
        let mut answer = None;
        let modal = modal(ctx).show(ctx, |ui| {
            let title = match naming.id {
                Some(_) => "Rename this version",
                None => "Save a version",
            };
            dialog_title(ui, title);
            ui.add_space(4.0);
            let id = Id::unique("version name");
            let output = TextEdit::singleline(&mut naming.text)
                .id(id)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 7))
                .show(ui);
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label("Version name"));
            let response = output.response.response;
            if std::mem::take(&mut naming.focus) {
                response.request_focus();
                let end = cursor_at(&naming.text, naming.text.len());
                let all = CCursorRange::two(egui::text::CCursor::new(0), end);
                let mut state = output.state;
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), id);
            } else if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(true);
            }
            if let Some(error) = &naming.error {
                ui.label(RichText::new(error).size(12.5).color(p.alert));
            }
            answer = dialog_buttons(ui, p, vec![("Save", true), ("Cancel", false)]).or(answer);
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        let result = match answer {
            None => return,
            Some(false) => Ok(()),
            Some(true) => {
                let (id, name) = (naming.id, naming.text.trim().to_owned());
                match id {
                    Some(_) if name.is_empty() => Ok(()),
                    Some(id) => match self.history_mut() {
                        Some(history) => history.rename(id, &name),
                        None => Ok(()),
                    },
                    None => self.save_version(&name, now),
                }
            }
        };
        if let Err(e) = result {
            if let Some(naming) = &mut self.naming_version {
                naming.error = Some(format!("Could not save it: {e}"));
                naming.focus = true;
            }
            ctx.request_repaint();
            return;
        }
        self.naming_version = None;
        self.dialog = None;
        self.focus_editor = true;
    }

    /// Keeps the note as it is now. Without a name, it gets a number.
    fn save_version(&mut self, name: &str, now: Instant) -> std::io::Result<()> {
        let doc = &self.docs[self.active];
        let (text, words) = (doc.text.clone(), doc.words());
        let Some(history) = self.history_mut() else {
            return Ok(());
        };
        let name = match name {
            "" => history.next_name(),
            name => name.to_owned(),
        };
        let id = history.add(&name, &text, words)?;
        self.notice = Some((format!("Saved as {name}").into(), now));
        if let Some(pane) = &mut self.versions {
            pane.base = None;
        }
        self.select_version(Some(id));
        Ok(())
    }

    /// Makes a version the text of the note. Asks first if the text now is in no version.
    fn ask_to_continue(&mut self, ctx: &egui::Context, id: u32) {
        let text = &self.docs[self.active].text;
        let history = self.versions.as_ref().and_then(VersionsPane::history);
        if text.trim().is_empty() || history.is_some_and(|h| h.has(text)) {
            self.continue_from(ctx, id);
        } else {
            self.dialog = Some(Dialog::ContinueFrom(id));
        }
    }

    /// `save_first` keeps the text of the note as a version before it is replaced.
    pub(super) fn answer_continue(&mut self, ctx: &egui::Context, id: u32, save_first: bool) {
        if save_first && let Err(e) = self.save_version("", Instant::now()) {
            let message = format!("Could not save a version, so nothing was changed:\n{e}");
            self.dialog = Some(Dialog::Error(message));
            return;
        }
        self.continue_from(ctx, id);
    }

    fn continue_from(&mut self, ctx: &egui::Context, id: u32) {
        let Some(history) = self.history_mut() else {
            return;
        };
        let name = history.get(id).map(|v| v.name.clone()).unwrap_or_default();
        let text = match history.text(id) {
            Ok(text) => text,
            Err(e) => {
                let message = format!("Could not read this version:\n{e}");
                self.dialog = Some(Dialog::Error(message));
                return;
            }
        };
        if let Err(e) = history.set_current(id) {
            let message = format!("Could not change the list of versions:\n{e}");
            self.dialog = Some(Dialog::Error(message));
            return;
        }
        let doc = &mut self.docs[self.active];
        if doc.text != text {
            prepare_editor(ctx, editor_id(doc));
            edit(ctx, doc, |doc, cursor| {
                let at = byte_offset(&doc.text, cursor.primary);
                let to = Diff::new(&text, &doc.text).map(at, true);
                doc.text = text;
                let to = doc.text.floor_char_boundary(to);
                CCursorRange::one(cursor_at(&doc.text, to))
            });
        }
        self.scroll_to_cursor = true;
        self.focus_editor = true;
        self.notice = Some((format!("Continuing from {name}").into(), Instant::now()));
        if let Some(pane) = &mut self.versions {
            pane.base = None;
        }
        self.select_version(Some(id));
    }

    pub(super) fn delete_version(&mut self, id: u32) {
        let Some(history) = self.history_mut() else {
            return;
        };
        let parent = history.get(id).and_then(|v| v.parent);
        let result = history.delete(id);
        let next = parent.or_else(|| history.current());
        if let Err(e) = result {
            let message = format!("Could not delete this version:\n{e}");
            self.dialog = Some(Dialog::Error(message));
        }
        if let Some(pane) = &mut self.versions
            && pane.base == Some(id)
        {
            pane.base = None;
        }
        self.select_version(next);
    }

    pub(super) fn version_name(&self, id: u32) -> String {
        let history = self.versions.as_ref().and_then(VersionsPane::history);
        let version = history.and_then(|h| h.get(id));
        version.map(|v| v.name.clone()).unwrap_or_default()
    }

    /// Goes to the next or previous change, and after the last one to the first.
    pub(super) fn go_to_change(&mut self, ctx: &egui::Context, forward: bool, now: Instant) {
        let doc = &self.docs[self.active];
        let id = editor_id(doc);
        let content = self.versions.as_mut().map(|pane| &mut pane.content);
        let found = match content {
            Some(Content::Note(comparison)) => {
                comparison.follow(&doc.text, ctx.input(|i| i.time));
                let state = TextEditState::load(ctx, id).unwrap_or_default();
                let cursor = state.cursor.char_range().map(|r| r.primary);
                let at = cursor.map_or(0, |cursor| byte_offset(&doc.text, cursor));
                let mut starts = comparison.diff.changes.iter().map(|c| c.new.start);
                let to = if forward {
                    starts.clone().find(|s| *s > at).or_else(|| starts.next())
                } else {
                    let before = starts.clone().rfind(|s| *s < at);
                    before.or_else(|| starts.next_back())
                };
                if let Some(to) = to {
                    let mut state = state;
                    let to = CCursorRange::one(cursor_at(&doc.text, to));
                    state.cursor.set_char_range(Some(to));
                    state.store(ctx, id);
                    self.scroll_to_change = true;
                    self.focus_editor = true;
                }
                to.is_some()
            }
            Some(Content::Two {
                diff, at, scroll, ..
            }) => {
                let count = diff.changes.len();
                if count > 0 {
                    *at = Some(match (*at, forward) {
                        (None, true) => 0,
                        (None, false) => count - 1,
                        (Some(at), true) => (at + 1) % count,
                        (Some(at), false) => (at + count - 1) % count,
                    });
                    *scroll = true;
                }
                count > 0
            }
            Some(Content::Hint(_)) => return,
            None => {
                let text = "Press F6 to compare this note with a version";
                self.notice = Some((text.into(), now));
                return;
            }
        };
        if let Some(pane) = &mut self.versions {
            pane.leader = Leader::Note;
        }
        if !found {
            self.notice = Some(("There are no changes".into(), now));
        }
    }

    /// The tree of versions, and the text of the selected one.
    pub(super) fn versions_pane(&mut self, ui: &mut Ui, p: &Palette) {
        let rect = ui.max_rect();
        let size = vec2(rect.width() - 2.0 * f32::from(EDGE), rect.height() - 8.0);
        let paper = Rect::from_center_size(rect.center(), size);
        if let Some(color) = p.paper {
            ui.painter().rect_filled(paper, 14.0, color);
            super::view::paper_outline(ui, paper, p);
        }
        let font = self.editor_font(ui.ctx());
        let mut clicked = None;
        let body = paper.shrink2(vec2(12.0, 6.0));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            self.versions_head(ui, p, &mut clicked);
            self.versions_tree(ui, p, body.height() * 0.4, &mut clicked);
            self.versions_tools(ui, p, &mut clicked);
            let area = ui.available_rect_before_wrap();
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                self.version_text(ui, p, &font);
            });
        });
        let ctx = ui.ctx();
        match clicked {
            None => {}
            Some(Clicked::Close) => self.close_side_pane(),
            Some(Clicked::Save) => self.ask_version_name(None),
            Some(Clicked::Select(id)) => self.select_version(Some(id)),
            Some(Clicked::Continue(id)) => self.ask_to_continue(ctx, id),
            Some(Clicked::Rename(id)) => self.ask_version_name(Some(id)),
            Some(Clicked::Delete(id)) => self.dialog = Some(Dialog::DeleteVersion(id)),
            Some(Clicked::Base(base)) => {
                if let Some(pane) = &mut self.versions {
                    pane.base = base;
                    pane.load(&self.docs[self.active].text);
                }
            }
            Some(Clicked::Change(forward)) => self.go_to_change(ctx, forward, Instant::now()),
        }
        if clicked.is_some() {
            ctx.request_repaint();
        }
    }

    fn versions_head(&self, ui: &mut Ui, p: &Palette, clicked: &mut Option<Clicked>) {
        let Some(pane) = &self.versions else {
            return;
        };
        ui.horizontal(|ui| {
            let font = fonts::semibold(ui.ctx(), 14.0);
            ui.label(RichText::new("Versions").font(font));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = UiButton::icon(icon::CLOSE, "Close versions").height(26.0);
                if close.show(ui, p).clicked() {
                    *clicked = Some(Clicked::Close);
                }
                if pane.history().is_some() {
                    let save = UiButton::text("Save version").height(26.0).accent();
                    if save.show(ui, p).clicked() {
                        *clicked = Some(Clicked::Save);
                    }
                }
            });
        });
    }

    /// Each version is below the one it was made from. The arrow keys work after a click.
    fn versions_tree(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        max_height: f32,
        clicked: &mut Option<Clicked>,
    ) {
        let Some(pane) = &mut self.versions else {
            return;
        };
        let Some(Ok(history)) = &pane.history else {
            return;
        };
        let rows = history.rows();
        if rows.is_empty() {
            return;
        }
        let id = Id::unique("version tree");
        let height = (rows.len() as f32 * ROW).min(max_height);
        let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        let back = ui.interact(place, id, Sense::click());
        back.widget_info(|| WidgetInfo::labeled(Role::Tree, true, "Version tree"));
        if std::mem::take(&mut pane.focus_tree) {
            back.request_focus();
        }
        if back.has_focus() && self.dialog.is_none() {
            let filter = EventFilter {
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let at = rows.iter().position(|r| Some(r.id) == pane.selected);
            let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            let up = pressed(Key::ArrowUp);
            let to = match (up, pressed(Key::ArrowDown), at) {
                (true, _, Some(at)) => at.checked_sub(1),
                (_, true, Some(at)) => Some(at + 1),
                (true, _, None) | (_, true, None) => Some(0),
                _ => None,
            };
            if let Some(row) = to.and_then(|to| rows.get(to)) {
                *clicked = Some(Clicked::Select(row.id));
            }
        }
        let scroll = std::mem::take(&mut pane.scroll_to_selected);
        ScrollArea::vertical()
            .id_salt("version tree")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let top = ui.cursor().min;
                let x_of = |depth: usize| top.x + 10.0 + depth as f32 * INDENT;
                let y_of = |row: usize| top.y + (row as f32 + 0.5) * ROW;
                // Lines first, so that the circles are on top.
                for (i, row) in rows.iter().enumerate() {
                    if let Some(parent) = row.parent {
                        let line = Stroke::new(1.5, p.muted.gamma_multiply(0.6));
                        let from = x_of(rows[parent].depth);
                        let painter = ui.painter();
                        painter.vline(from, y_of(parent)..=y_of(i), line);
                        painter.hline(from..=x_of(row.depth), y_of(i), line);
                    }
                }
                for (i, row) in rows.iter().enumerate() {
                    let Some(version) = history.get(row.id) else {
                        continue;
                    };
                    let size = vec2(ui.available_width(), ROW);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                    let name = &version.name;
                    let selected = pane.selected == Some(row.id);
                    response
                        .widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, name.as_str()));
                    // Lets screen readers select it.
                    ui.ctx()
                        .accesskit_node_builder(response.id, |node| node.set_selected(selected));
                    let x = x_of(row.depth);
                    let back = rect.with_min_x(x + 9.0);
                    let painter = ui.painter();
                    if selected || response.hovered() {
                        painter.rect_filled(back, 6.0, p.hover);
                    }
                    if selected {
                        let ring = Stroke::new(1.0, p.accent);
                        let inside = egui::StrokeKind::Inside;
                        painter.rect_stroke(back.shrink(0.5), 6.0, ring, inside);
                    }
                    let circle = pos2(x, y_of(i));
                    let is_current = history.current() == Some(row.id);
                    let fill = if is_current { p.accent } else { p.popup };
                    painter.circle(circle, 5.0, fill, Stroke::new(1.5, p.accent));
                    let small = FontId::proportional(12.0);
                    let mut about = format!("{} words, {}", version.words, version.time());
                    if pane.base == Some(row.id) {
                        about = "compared with".to_owned();
                    } else if is_current {
                        about = format!("now, {about}");
                    }
                    let right = pos2(rect.right() - 8.0, rect.center().y);
                    let about =
                        painter.text(right, Align2::RIGHT_CENTER, about, small.clone(), p.muted);
                    let left = pos2(back.left() + 8.0, rect.center().y);
                    let clip = back.with_max_x(about.left() - 8.0);
                    let font = FontId::proportional(13.5);
                    painter.with_clip_rect(clip.intersect(ui.clip_rect())).text(
                        left,
                        Align2::LEFT_CENTER,
                        name,
                        font,
                        p.text,
                    );
                    if selected && scroll {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        *clicked = Some(Clicked::Select(row.id));
                        pane.focus_tree = true;
                    }
                }
            });
    }

    /// What can be done with the selected version, and how much is different.
    fn versions_tools(&self, ui: &mut Ui, p: &Palette, clicked: &mut Option<Clicked>) {
        let Some(pane) = &self.versions else {
            return;
        };
        let Some(id) = pane.selected else {
            return;
        };
        ui.horizontal(|ui| {
            let text = |text| UiButton::text(text).height(26.0).outlined();
            if text("Continue from here").show(ui, p).clicked() {
                *clicked = Some(Clicked::Continue(id));
            }
            let compare = text("Compare with…").selected(pane.base.is_some());
            let compare = compare.show(ui, p);
            if compare.clicked() {
                *clicked = Some(Clicked::Base(pane.base.is_none().then_some(id)));
            }
            compare.on_hover_text("Compare this version with another one, not with the note");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (symbol, name, action) in [
                    (icon::DELETE, "Delete version", Clicked::Delete(id)),
                    (icon::RENAME, "Rename version", Clicked::Rename(id)),
                ] {
                    let button = UiButton::icon(symbol, name).height(26.0).outlined();
                    let button = button.show(ui, p);
                    if button.on_hover_text(name).clicked() {
                        *clicked = Some(action);
                    }
                }
            });
        });
        // The tree and its buttons end here, and the text starts.
        ui.add_space(4.0);
        let line = Stroke::new(1.0, p.muted.gamma_multiply(0.55));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.center().y, line);
        ui.add_space(2.0);
        let diff = match &pane.content {
            Content::Hint(_) => return,
            Content::Note(comparison) => &comparison.diff,
            Content::Two { diff, .. } => diff,
        };
        ui.horizontal(|ui| {
            let count = diff.changes.len();
            let summary = match count {
                0 => "No changes".to_owned(),
                _ => super::counted(count, "change"),
            };
            ui.label(RichText::new(summary).size(12.5).color(p.muted));
            if count > 0 {
                for (sign, words, color) in [
                    ("+", diff.added_words, p.added),
                    ("−", diff.removed_words, p.removed),
                ] {
                    let text = RichText::new(format!(" {sign}{words} "));
                    ui.label(text.size(12.5).color(p.text).background_color(color));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if count > 0 {
                    for (symbol, name, keys, forward) in [
                        (icon::DOWN, "Next change", "F8", true),
                        (icon::UP, "Previous change", "Shift+F8", false),
                    ] {
                        let button = UiButton::icon(symbol, name).height(24.0).outlined();
                        let button = button.show(ui, p);
                        if button.on_hover_text(format!("{name} ({keys})")).clicked() {
                            *clicked = Some(Clicked::Change(forward));
                        }
                    }
                }
                if let Some(base) = pane.base {
                    let names = format!("{} → {}", self.version_name(base), self.version_name(id));
                    let names = RichText::new(names).size(12.5).color(p.muted);
                    ui.add(Label::new(names).truncate());
                }
            });
        });
    }

    fn version_text(&mut self, ui: &mut Ui, p: &Palette, font: &FontId) {
        let area = ui.max_rect().shrink2(vec2(4.0, 4.0));
        let row_height = ui.fonts_mut(|f| f.row_height(font));
        if ui.rect_contains_pointer(area) {
            self.read_wheel(ui, row_height, false);
        }
        let scroll = self.other_glide.advance(ui.input(|i| i.time));
        if self.other_glide.is_active() {
            ui.ctx().request_repaint();
        }
        let is_scrolled = is_scrolled(ui, area) || scroll != 0.0;
        let has_dialog = self.dialog.is_some();
        let wrap = self.wrap;
        let Some(pane) = &mut self.versions else {
            return;
        };
        if is_scrolled && !has_dialog {
            pane.leader = Leader::Version;
        }
        let removed: Vec<Mark>;
        let (text, marks, go_to) = match &mut pane.content {
            Content::Hint(hint) => {
                ui.add_space(8.0);
                ui.label(RichText::new(hint.as_str()).color(p.muted));
                return;
            }
            Content::Note(comparison) => {
                let changes = comparison.diff.changes.iter();
                let changes = changes.filter(|c| !c.old.is_empty());
                let mark = |c: &crate::diff::Change| Mark {
                    range: c.old.clone(),
                    added: false,
                };
                removed = changes.map(mark).collect();
                (comparison.old(), &removed, None)
            }
            Content::Two {
                text,
                marks,
                diff,
                at,
                scroll,
            } => {
                let go_to = at.filter(|_| std::mem::take(scroll));
                // Unchanged text is the same in all three.
                let go_to = go_to.map(|at| {
                    let added: usize = diff.changes[..at].iter().map(|c| c.new.len()).sum();
                    diff.changes[at].old.start + added
                });
                (text.as_str(), &*marks, go_to)
            }
        };
        let (leader, place) = (pane.leader, pane.place);
        let selected = (pane.selected, pane.base);
        let builder = UiBuilder::new().max_rect(area);
        let output = ui.scope_builder(builder, |ui| {
            ScrollArea::new([!wrap, true])
                .id_salt(("version text", pane.doc, selected))
                .auto_shrink(false)
                // The library applies an animated movement later, and then it would be made twice.
                .animated(leader == Leader::Version || place.is_none())
                .show(ui, |ui| {
                    if scroll != 0.0 {
                        let now = egui::style::ScrollAnimation::none();
                        ui.scroll_with_delta_animation(vec2(0.0, scroll), now);
                    }
                    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
                        let mut job = marked(buffer.as_str(), marks, font, p);
                        job.wrap.max_width = if wrap { width } else { f32::INFINITY };
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    let id = Id::unique("version text");
                    let mut shown = text;
                    // It can be selected and copied, but not changed.
                    let output = TextEdit::multiline(&mut shown)
                        .id(id)
                        .font(font.clone())
                        .text_color(p.text)
                        .frame(Frame::NONE)
                        .margin(Margin::ZERO)
                        .desired_width(area.width() - 10.0)
                        .min_size(area.size() - vec2(10.0, 0.0))
                        .interactive(!has_dialog)
                        .layouter(&mut layouter)
                        .show(ui);
                    ui.ctx()
                        .accesskit_node_builder(id, |node| node.set_label("Version text"));
                    let galley = &output.galley;
                    if let Some(at) = go_to {
                        let start = galley.pos_from_cursor(cursor_at(text, at));
                        let start = start.translate(output.galley_pos.to_vec2());
                        ui.scroll_to_rect(start, Some(Align::Center));
                    }
                    let text_rect =
                        Rect::from_min_size(output.galley_pos, output.response.rect.size());
                    match leader {
                        Leader::Note => {
                            if let Some(place) = place {
                                scroll_to_place(ui, area, galley, text_rect, text, place);
                            }
                            None
                        }
                        Leader::Version => {
                            let y = area.top() + area.height() * ANCHOR - text_rect.top();
                            Some(place_at(galley, text, y))
                        }
                    }
                })
                .inner
        });
        if let Some((byte, part)) = output.inner {
            let new = match &pane.content {
                Content::Note(comparison) => Some((comparison.diff.map(byte, false), part)),
                _ => None,
            };
            if new != pane.place {
                pane.place = new;
                ui.ctx().request_repaint(); // The note is drawn before this pane.
            }
        }
    }
}

impl VersionsPane {
    /// Keeps the note and the version at the same place. Called while drawing the note.
    pub(super) fn sync(
        &mut self,
        ui: &Ui,
        area: Rect,
        galley: &Galley,
        text_rect: Rect,
        text: &str,
    ) {
        let (leader, place) = (self.leader, self.place);
        let Some(comparison) = self.comparison() else {
            return;
        };
        match leader {
            Leader::Note => {
                let y = area.top() + area.height() * ANCHOR - text_rect.top();
                let (byte, part) = place_at(galley, text, y);
                self.place = Some((comparison.diff.map(byte, true), part));
            }
            Leader::Version => {
                if let Some(place) = place {
                    scroll_to_place(ui, area, galley, text_rect, text, place);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Clicked {
    Close,
    Save,
    Select(u32),
    Continue(u32),
    Rename(u32),
    Delete(u32),
    /// Compares versions with this one.
    Base(Option<u32>),
    Change(bool),
}

/// Text with the changes in colour.
fn marked(text: &str, marks: &[Mark], font: &FontId, p: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let plain = TextFormat::simple(font.clone(), p.text);
    let mut done = 0;
    for mark in marks {
        job.append(&text[done..mark.range.start], 0.0, plain.clone());
        let mut format = plain.clone();
        format.background = if mark.added { p.added } else { p.removed };
        job.append(&text[mark.range.clone()], 0.0, format);
        done = mark.range.end;
    }
    if done < text.len() || text.is_empty() {
        job.append(&text[done..], 0.0, plain);
    }
    job
}

/// Shows where something was removed from the note. Only looks at what is visible.
pub(super) fn paint_removed(
    ui: &Ui,
    p: &Palette,
    galley: &Galley,
    at: egui::Pos2,
    text: &str,
    diff: &Diff,
) {
    let view = ui.clip_rect();
    let [first, last] = [view.left_top(), view.right_bottom()]
        .map(|corner| byte_offset(text, galley.cursor_from_pos(corner - at)));
    let start = diff.changes.partition_point(|c| c.new.start < first);
    let changes = diff.changes[start..].iter();
    for change in changes.take_while(|c| c.new.start <= last) {
        if change.new.is_empty() {
            let place = galley.pos_from_cursor(cursor_at(text, change.new.start));
            let place = place.translate(at.to_vec2());
            let line = Stroke::new(3.0, p.removed_line);
            ui.painter().vline(place.left(), place.y_range(), line);
        }
    }
}
