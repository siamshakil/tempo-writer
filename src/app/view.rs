//! Everything on screen.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Checkbox, Color32, DragValue, FontId, Frame, Id, Key,
    KeyboardShortcut, Label, Layout, Margin, Modifiers, Panel, Popup, PopupCloseBehavior, Rect,
    RichText, Role, ScrollArea, Sense, Slider, Stroke, StrokeKind, TextBuffer, TextEdit, Ui,
    WidgetInfo,
    emath::Rangef,
    epaint::text::{Glyph, PlacedRow},
    style::StyleModifier,
    text::{CCursor, CCursorRange, Galley, LayoutJob, TextFormat},
    vec2,
};

use super::{
    Answer, App, Command, Dialog, Direction, FONT_SIZES, MAX_GOAL, Rename, SHORTCUTS, Split,
    TEXT_WIDTHS, byte_offset, clock, cursor_at, editor_id,
    history::{self, Leader},
    image::{self, Hovered},
    prepare_editor, tab_label,
};
use crate::{
    calc, cursor,
    diff::Change,
    fonts::{self, SystemFonts},
    links,
    motion::Motion,
    search::{self, Search},
    theme::{Palette, Theme, paint_gradient},
    timer::{MAX_TARGET, Mode, format_length, parse_length},
    title_bar,
    widgets::{UiButton, card, choice, icon, menu_item, sub_menu, tomato_button},
};

/// Space around the floating bars.
pub(super) const EDGE: i8 = 12;
/// Space between the text and the edge of its sheet.
const PAPER_PADDING: f32 = 32.0;
/// Space between line numbers and the text.
const GUTTER_GAP: f32 = 18.0;

impl App {
    pub(super) fn show(&mut self, ui: &mut Ui, now: Instant, frame: Option<&eframe::Frame>) {
        let p = &self.theme.palette();
        let mut commands = Vec::new();
        if self.dialog.is_none() {
            ui.ctx().input_mut(|i| {
                for (modifiers, key, command) in SHORTCUTS {
                    if modifiers.alt {
                        drop_typed_letter(&mut i.events, modifiers, key);
                    }
                    if i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)) {
                        commands.push(command);
                    }
                }
                if i.consume_key(Modifiers::COMMAND, Key::W) {
                    commands.push(Command::CloseTab(self.docs[self.active].id));
                }
            });
            // The text box only knows how to paste text.
            let editor = editor_id(&self.docs[self.active]);
            if ui.memory(|m| m.has_focus(editor)) {
                let pasted = ui.input(|i| {
                    i.events.iter().find_map(|event| match event {
                        egui::Event::PasteImage(picture) => Some(picture.clone()),
                        _ => None,
                    })
                });
                if let Some(picture) = pasted {
                    self.suggestions = None;
                    self.paste_image(picture, now);
                }
            }
            // Esc first closes the suggestions, an open menu, or stops renaming.
            if self.suggestions.is_some()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.suggestions = None;
                self.focus_editor = true;
            }
            if self.preview.as_ref().is_some_and(|p| p.found.is_some())
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.preview = None;
                self.preview_waits = true;
                self.focus_editor = true; // Esc takes the keyboard away from it.
            }
            if self.rename.is_none()
                && (self.search_open || self.zen)
                && !Popup::is_any_open(ui.ctx())
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                commands.push(if self.search_open {
                    Command::CloseSearch
                } else {
                    Command::ToggleZen
                });
            }
            let in_tree = ui.memory(|m| m.has_focus(Id::unique("file tree")));
            if self.has_side_pane()
                && self.rename.is_none()
                && !(self.zen || self.search_open || in_tree)
                && !Popup::is_any_open(ui.ctx())
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.close_side_pane();
            }
        }

        self.theme.paint_background(ui, ui.max_rect());
        let has_title = !title_bar::is_fullscreen(ui);
        if has_title && !self.zen {
            Panel::top("title")
                .frame(Frame::NONE)
                .exact_size(title_bar::HEIGHT)
                .show_separator_line(false)
                .show(ui, |ui| self.title_bar(ui, &mut commands));
        }
        if self.search_open {
            Panel::top("search")
                .frame(card(p).outer_margin(Margin {
                    left: EDGE,
                    right: EDGE,
                    top: 0,
                    bottom: 4,
                }))
                .show_separator_line(false)
                .show(ui, |ui| self.search_bar(ui, p, &mut commands));
        }
        if !self.zen {
            Panel::bottom("bottom")
                .frame(bottom_frame(p))
                .show_separator_line(false)
                .show(ui, |ui| self.bottom_bar(ui, p, now, &mut commands));
        }
        if self.tree_open && !self.zen {
            Panel::left("tree")
                .frame(card(p).outer_margin(Margin {
                    left: EDGE,
                    right: 0,
                    top: 4,
                    bottom: 4,
                }))
                .default_size(230.0)
                .size_range(160.0..=420.0)
                .show_separator_line(false)
                .show(ui, |ui| self.file_tree(ui, p));
        }
        self.update_versions(ui.ctx());
        CentralPanel::no_frame().show(ui, |ui| self.panes(ui, p));
        self.image_preview(ui, p, now);
        if self.zen {
            self.zen_bars(ui, p, now, has_title, &mut commands);
        }
        self.show_notice(ui, p, now);
        title_bar::resize_edges(ui);

        self.appearance_window(ui.ctx(), p);
        self.motion_window(ui.ctx(), p);
        if !commands.is_empty() {
            self.suggestions = None;
            self.finish_rename();
        }
        for command in commands {
            self.run(command, ui.ctx(), now, frame);
        }
        if let Some((id, link)) = self.clicked_link.take() {
            self.follow(id, &link, now);
        }
        if !self.uncalculated.is_empty() {
            ui.ctx().request_repaint(); // They are calculated before the next one.
        }
        if self.dialog == Some(Dialog::Zip) {
            self.zip_dialog(ui.ctx(), p, now, frame);
        } else if self.dialog == Some(Dialog::NameVersion) {
            self.name_version(ui.ctx(), p, now);
        } else if self.dialog == Some(Dialog::NameImage) {
            self.name_image(ui.ctx(), p, now);
        } else if let Some(dialog) = self.dialog.clone()
            && let Some(answer) = self.show_dialog(ui.ctx(), p, &dialog)
        {
            self.answer(dialog, answer, ui.ctx(), frame);
        }
    }

    fn title_bar(&mut self, ui: &mut Ui, commands: &mut Vec<Command>) {
        let layout = self.layout();
        match title_bar::show(
            ui,
            &self.title,
            self.theme.name(),
            layout.is_some(),
            self.unpinned.is_some(),
        ) {
            Some(title_bar::Clicked::Theme) => self.theme = self.theme.next(),
            Some(title_bar::Clicked::Calc) => commands.push(Command::Calc),
            Some(title_bar::Clicked::Pin) => commands.push(Command::TogglePin),
            Some(title_bar::Clicked::Split) => {
                // The same direction again closes it.
                let direction = layout.map_or(Direction::SideBySide, |s| s.direction);
                commands.push(Command::ToggleSplit(direction));
            }
            None => {}
        }
    }

    /// The folders and notes around the active one. The arrow keys, Enter and Esc work too.
    fn file_tree(&mut self, ui: &mut Ui, p: &Palette) {
        const ROW: f32 = 26.0;
        const INDENT: f32 = 14.0;
        let active = self.docs[self.active].path.clone();
        let moved = self.tree.go_to(active.as_deref());
        if ui.input(|i| i.events.contains(&egui::Event::WindowFocused(true))) {
            self.tree.refresh(); // Another program may have changed something.
        }

        let id = Id::unique("file tree");
        let back = ui.interact(ui.max_rect(), id, Sense::click());
        back.widget_info(|| WidgetInfo::labeled(Role::Tree, true, "File tree"));
        if std::mem::take(&mut self.focus_tree) {
            back.request_focus();
        }
        let mut scroll = moved;
        let mut chosen = None;
        let had_focus = Id::unique("file tree had focus");
        if back.has_focus() {
            let filter = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            self.tree.rows();
            for (key, down) in [(Key::ArrowUp, false), (Key::ArrowDown, true)] {
                if pressed(key) {
                    self.tree.select_next(down);
                    scroll = true;
                }
            }
            if pressed(Key::ArrowRight) {
                self.tree.expand();
            }
            if pressed(Key::ArrowLeft) {
                self.tree.collapse();
                scroll = true;
            }
            if pressed(Key::Enter) {
                chosen = self.tree.selected.clone();
            }
            if pressed(Key::Escape) {
                self.focus_editor = true;
            }
        } else if ui.data(|d| d.get_temp(had_focus).unwrap_or(false))
            && ui.input(|i| i.key_pressed(Key::Escape))
        {
            // In the first moment, the library itself reacts to Esc.
            self.focus_editor = true;
        }
        let has_focus = back.has_focus();
        ui.data_mut(|d| d.insert_temp(had_focus, has_focus));

        ui.spacing_mut().item_spacing.y = 0.0;
        let Some(name) = self.tree.root_name() else {
            let hint = "Open or save a note to see the files around it.";
            ui.label(RichText::new(hint).color(p.muted));
            return;
        };
        let font = fonts::semibold(ui.ctx(), 13.0);
        ui.add(Label::new(RichText::new(name).font(font).color(p.muted)).truncate());
        ui.add_space(4.0);
        let count = self.tree.rows().len();
        let mut area = ScrollArea::vertical().auto_shrink(false);
        if scroll && let Some((index, _)) = self.tree.selected_row() {
            // Only as far as needed, unless it is another note.
            let top = index as f32 * ROW;
            let height = ui.available_height();
            let offset_id = Id::unique("file tree offset");
            let offset: f32 = ui.data(|d| d.get_temp(offset_id).unwrap_or(0.0));
            let offset = if moved && !(offset..offset + height - ROW).contains(&top) {
                (top - height / 2.0).max(0.0)
            } else {
                offset.min(top).max(top + ROW - height).max(0.0)
            };
            area = area.vertical_scroll_offset(offset);
        }
        let selected = self.tree.selected.clone();
        let output = area.show_rows(ui, ROW, count, |ui, range| {
            for row in &self.tree.rows()[range] {
                let size = vec2(ui.available_width(), ROW);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, &row.name));
                let is_active = active.as_ref() == Some(&row.path);
                let is_selected = selected.as_ref() == Some(&row.path) && back.has_focus();
                if is_selected || response.hovered() {
                    ui.painter().rect_filled(rect, 6.0, p.hover);
                }
                if is_selected {
                    let ring = Stroke::new(1.0, p.accent);
                    ui.painter()
                        .rect_stroke(rect.shrink(0.5), 6.0, ring, StrokeKind::Inside);
                }
                let left = rect.left() + 6.0 + row.depth as f32 * INDENT;
                let painter = ui.painter().with_clip_rect(rect.shrink2(vec2(4.0, 0.0)));
                if let Some(open) = row.open {
                    let symbol = if open { icon::DOWN } else { icon::RIGHT };
                    if let Some(font) = fonts::icons(ui.ctx(), 9.0) {
                        let at = egui::pos2(left + 5.0, rect.center().y);
                        painter.text(at, Align2::CENTER_CENTER, symbol, font, p.muted);
                    }
                }
                let color = if is_active { p.accent } else { p.text };
                let at = egui::pos2(left + 16.0, rect.center().y);
                let font = FontId::proportional(13.5);
                painter.text(at, Align2::LEFT_CENTER, &row.name, font, color);
                if response.clicked() {
                    chosen = Some(row.path.clone());
                }
            }
        });
        let offset = output.state.clamped_offset().y;
        ui.data_mut(|d| d.insert_temp(Id::unique("file tree offset"), offset));

        if let Some(path) = chosen {
            self.tree.selected = Some(path.clone());
            let open = self.tree.selected_row().and_then(|(_, row)| row.open);
            match open {
                Some(open) => {
                    self.tree.set_open(&path, !open);
                    self.focus_tree = true;
                }
                None => self.open_path(&path),
            }
        }
    }

    fn bottom_bar(&mut self, ui: &mut Ui, p: &Palette, now: Instant, commands: &mut Vec<Command>) {
        self.status_bar(ui, p, now, commands);
        self.tab_bar(ui, p, commands);
    }

    /// In zen mode, the bars slide over the text while the mouse is at their edge.
    fn zen_bars(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        now: Instant,
        has_title: bool,
        commands: &mut Vec<Command>,
    ) {
        const BOTTOM_HEIGHT: f32 = 100.0;
        /// The mouse has to come this close.
        const NEAR: f32 = 12.0;
        let window = ui.max_rect();
        let mouse = ui.input(|i| i.pointer.hover_pos());
        let menu_open = Popup::is_any_open(ui.ctx()) || self.rename.is_some();
        // How much of a bar is visible, from 0 to 1. Once open, it stays until the mouse
        // leaves the whole bar, or while its menus are open.
        let visible = |ui: &Ui, name: &str, height: f32, distance: Option<f32>| {
            let id = Id::unique(("zen", name));
            let was_open = ui.data(|d| d.get_temp(id).unwrap_or(false));
            let reach = if was_open { height } else { NEAR };
            let open = distance.is_some_and(|d| d <= reach) || (was_open && menu_open);
            ui.data_mut(|d| d.insert_temp(id, open));
            ui.ctx().animate_bool_with_time(id, open, 0.15)
        };

        let distance = mouse.map(|m| m.y - window.top());
        let part = visible(ui, "top", title_bar::HEIGHT, distance);
        if has_title && part > 0.0 {
            let mut bar = window;
            bar.set_height(title_bar::HEIGHT);
            let bar = bar.translate(vec2(0.0, (part - 1.0) * title_bar::HEIGHT));
            ui.painter().rect_filled(bar, 0.0, p.popup);
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                self.title_bar(ui, commands);
            });
        }

        let distance = mouse.map(|m| window.bottom() - m.y);
        let part = visible(ui, "bottom", BOTTOM_HEIGHT, distance);
        if part > 0.0 {
            let mut bar = window;
            bar.set_top(window.bottom() - BOTTOM_HEIGHT);
            let bar = bar.translate(vec2(0.0, (1.0 - part) * BOTTOM_HEIGHT));
            // Keeps clicks between the buttons away from the text below.
            ui.interact(bar, Id::unique("zen bottom"), Sense::click_and_drag());
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                bottom_frame(p)
                    .fill(p.popup)
                    .show(ui, |ui| self.bottom_bar(ui, p, now, commands));
            });
        }
    }

    fn show_notice(&mut self, ui: &Ui, p: &Palette, now: Instant) {
        const SHOW_FOR: f32 = 3.5;
        const FADE: f32 = 0.5;
        let Some((text, since)) = &self.notice else {
            return;
        };
        let left = SHOW_FOR - now.saturating_duration_since(*since).as_secs_f32();
        if left <= 0.0 {
            self.notice = None;
            return;
        }
        let strength = (left / FADE).min(1.0);
        let font = fonts::semibold(ui.ctx(), 15.0);
        let text = ui.painter().layout_no_wrap(text.to_string(), font, p.text);
        let center = ui.max_rect().center_top() + vec2(0.0, 72.0);
        let back = Rect::from_center_size(center, text.size() + vec2(36.0, 20.0));
        let painter = ui.painter();
        painter.rect_filled(back, 12.0, p.popup.gamma_multiply(strength));
        let at = center - text.size() / 2.0;
        painter.galley_with_override_text_color(at, text, p.text.gamma_multiply(strength));
        if left > FADE {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f32(left - FADE));
        } else {
            ui.ctx().request_repaint();
        }
    }

    /// One document, or two if the view is split, or one and a side pane. Zen mode only shows the
    /// active one.
    fn panes(&mut self, ui: &mut Ui, p: &Palette) {
        let other = self.other_index();
        let Some(split) = self
            .layout()
            .filter(|_| !self.zen && (self.has_side_pane() || other.is_some()))
        else {
            self.editor(ui, p, self.active);
            return;
        };
        let rect = ui.max_rect();
        let (first, second) = split.areas(rect);
        let (active_area, other_area) = if split.second {
            (second, first)
        } else {
            (first, second)
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(active_area), |ui| {
            self.editor(ui, p, self.active);
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(other_area), |ui| {
            if self.image.is_some() {
                self.image_pane(ui, p);
            } else if self.versions.is_some() {
                self.versions_pane(ui, p);
            } else if let Some(other) = other {
                self.editor(ui, p, other);
            }
        });
        self.divider(ui, p, rect, split);

        // Clicking anywhere in the other pane, or moving to it with a screen reader.
        let Some(other) = other.filter(|_| !self.has_side_pane()) else {
            return;
        };
        let id = editor_id(&self.docs[other]);
        let pressed = ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(other_area);
        if self.dialog.is_none() && (pressed || ui.memory(|m| m.has_focus(id))) {
            self.select(other);
            ui.ctx().request_repaint();
        }
    }

    /// The line between two panes. Drag it to resize them, or double-click to make them equal.
    fn divider(&mut self, ui: &Ui, p: &Palette, rect: Rect, split: Split) {
        let (first, second) = split.areas(rect);
        let gap = Rect::from_min_max(first.min, second.max).intersect(match split.direction {
            Direction::SideBySide => Rect::everything_right_of(first.right()),
            Direction::Stacked => Rect::everything_below(first.bottom()),
        });
        let (gap, cursor) = match split.direction {
            Direction::SideBySide => (
                gap.with_max_x(second.left()),
                egui::CursorIcon::ResizeHorizontal,
            ),
            Direction::Stacked => (
                gap.with_max_y(second.top()),
                egui::CursorIcon::ResizeVertical,
            ),
        };
        let id = Id::unique("divider");
        let response = ui
            .interact(gap, id, Sense::click_and_drag())
            .on_hover_and_drag_cursor(cursor);
        response.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, "Resize panes"));
        if let Some(split) = self.layout_mut() {
            if response.double_clicked() {
                split.ratio = 0.5;
            } else if response.dragged()
                && let Some(mouse) = response.interact_pointer_pos()
            {
                split.ratio = match split.direction {
                    Direction::SideBySide => (mouse.x - rect.left()) / rect.width(),
                    Direction::Stacked => (mouse.y - rect.top()) / rect.height(),
                };
            }
        }
        let stroke = if response.hovered() || response.dragged() {
            Stroke::new(3.0, p.accent)
        } else {
            Stroke::new(1.0, p.border)
        };
        let edge = f32::from(EDGE);
        match split.direction {
            Direction::SideBySide => {
                let line = gap.y_range().shrink(edge);
                ui.painter().vline(gap.center().x, line, stroke);
            }
            Direction::Stacked => {
                let line = gap.x_range().shrink(edge);
                ui.painter().hline(line, gap.center().y, stroke);
            }
        }
    }

    /// Starts a soft movement for each step of the mouse wheel.
    pub(super) fn read_wheel(&mut self, ui: &Ui, row_height: f32, active: bool) {
        let step = self.motion.lines * row_height;
        let glide = if active {
            &mut self.glide
        } else {
            &mut self.other_glide
        };
        ui.input_mut(|i| {
            for event in &i.raw.events {
                let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                // Touchpads send many small parts of a step, and are smooth already.
                self.wheel_steps = *unit == egui::MouseWheelUnit::Line && delta.y.abs() >= 1.0;
                // With Ctrl or Shift, the wheel does something else.
                if self.wheel_steps && !modifiers.command && !modifiers.shift {
                    glide.add(delta.y * step, i.time, self.motion);
                }
            }
            if self.wheel_steps {
                // Instead of the library's own movement.
                i.smooth_scroll_delta.y = 0.0;
            }
        });
    }

    /// Width of the text column in points.
    fn column_width(&self, ui: &Ui, font: &FontId, available: f32) -> f32 {
        if self.full_width || !self.wrap {
            return available;
        }
        /// Typical text, for the average width of a character.
        const SAMPLE: &str = "The quick brown fox jumps over the lazy dog, and then sleeps.";
        let sample = ui
            .painter()
            .layout_no_wrap(SAMPLE.to_owned(), font.clone(), Color32::BLACK);
        let character = sample.size().x / SAMPLE.len() as f32;
        (character * self.text_width as f32).min(available)
    }

    /// The text of one document. Only the active one reacts to commands and is searched.
    fn editor(&mut self, ui: &mut Ui, p: &Palette, index: usize) {
        let rect = ui.max_rect();
        let active = index == self.active;
        let split = self.layout().filter(|_| !self.zen);
        if ui.rect_contains_pointer(rect) {
            // Ctrl+scroll. Softened, so one notch is a small step.
            let zoom = ui.input(|i| i.zoom_delta()).powf(0.4);
            self.font_size = (self.font_size * zoom).clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        }

        let has_dialog = self.dialog.is_some();
        if active {
            self.suggestion_keys(ui, index);
        }
        let typed = ui.input(|i| {
            let mut events = i.events.iter();
            events.any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Ime(_)))
        });
        let font = self.editor_font(ui.ctx());
        let row_height = ui.fonts_mut(|f| f.row_height(&font));
        let number_font = FontId::new(font.size * 0.75, font.family.clone());
        let gutter = if self.line_numbers {
            let lines = self.docs[index].text.matches('\n').count() + 1;
            // At least three digits, so the text doesn't move all the time.
            let widest = "0".repeat(lines.to_string().len().max(3));
            let size = ui
                .painter()
                .layout_no_wrap(widest, number_font.clone(), p.muted);
            size.size().x + GUTTER_GAP
        } else {
            0.0
        };
        let margin = f32::from(EDGE) + PAPER_PADDING;
        let width = self.column_width(ui, &font, rect.width() - 2.0 * margin - gutter);
        let side = (rect.width() - width - gutter) / 2.0;
        let text_left = rect.left() + side + gutter;

        let over_editor = ui.rect_contains_pointer(rect);
        if over_editor {
            self.read_wheel(ui, row_height, active);
        }
        // Finishes even if the mouse has left.
        let glide = if active {
            &mut self.glide
        } else {
            &mut self.other_glide
        };
        let mut scroll = glide.advance(ui.input(|i| i.time));
        if glide.is_active() {
            ui.ctx().request_repaint();
        }

        let time = ui.input(|i| i.time);
        // The versions next to it, if they are compared with this text.
        let mut versions = self.versions.as_mut().filter(|_| active && !self.zen);
        if let Some(pane) = &mut versions
            && !has_dialog
        {
            let is_key = |e: &egui::Event| matches!(e, egui::Event::Key { .. });
            let keys = typed || ui.input(|i| i.events.iter().any(is_key));
            if keys || scroll != 0.0 || history::is_scrolled(ui, rect) {
                pane.leader = Leader::Note;
            }
        }

        let follows = versions
            .as_ref()
            .is_some_and(|pane| pane.leader == Leader::Version);

        // In zen mode, the sheet fills the window, so there is no edge to look at.
        let (paper, radius) = if self.zen {
            (rect, 0.0)
        } else {
            let paper_width = if split.is_some_and(|s| s.direction == Direction::SideBySide) {
                // The whole pane, so there is the same space on both sides of the divider.
                rect.width() - 2.0 * f32::from(EDGE)
            } else {
                gutter + width + 2.0 * PAPER_PADDING
            };
            let size = vec2(paper_width, rect.height() - 8.0);
            (Rect::from_center_size(rect.center(), size), 14.0)
        };
        if let Some(color) = p.paper {
            ui.painter().rect_filled(paper, radius, color);
            if !self.zen {
                paper_outline(ui, paper, p);
            }
        }

        let doc = &mut self.docs[index];
        if split.is_some() {
            // Which document this is, with a dot if it is the active one.
            let color = if active { p.text } else { p.muted };
            let at = egui::pos2(rect.left() + side, paper.top() + 16.0);
            let painter = ui.painter().with_clip_rect(paper);
            let font = FontId::proportional(12.5);
            painter.text(at, Align2::LEFT_CENTER, tab_label(doc), font, color);
            if active {
                painter.circle_filled(at - vec2(11.0, 0.0), 3.0, p.accent);
            }
        }
        let id = editor_id(doc);
        prepare_editor(ui.ctx(), id);
        // The text box doesn't know these keys.
        let page = if !active || has_dialog || !ui.memory(|m| m.has_focus(id)) {
            None
        } else {
            ui.input_mut(|i| {
                let mut key = |modifiers, key| i.consume_key(modifiers, key);
                let shift = Modifiers::SHIFT;
                // Direction, and whether to select.
                [
                    (shift, Key::PageUp, -1.0),
                    (shift, Key::PageDown, 1.0),
                    (Modifiers::NONE, Key::PageUp, -1.0),
                    (Modifiers::NONE, Key::PageDown, 1.0),
                ]
                .into_iter()
                .find(|(modifiers, k, _)| key(*modifiers, *k))
                .map(|(modifiers, _, direction)| (direction, modifiers == shift))
            })
        };
        let search_open = self.search_open && active;
        let wrap = self.wrap;
        // Space above and below the text. In zen mode it scrolls along, so that lines leave
        // at the window's edge instead of being cut off before it.
        let (whole, padding) = if self.zen {
            (rect, 40.0)
        } else {
            let mut whole = rect.shrink2(vec2(0.0, 24.0));
            if split.is_some() {
                whole.min.y += 12.0; // Room for the name.
            }
            (whole, 0.0)
        };
        let mut area = whole;
        let mut side = side + gutter;
        if !wrap {
            // The text moves sideways, so it must stay clear of the line numbers.
            area.set_left(text_left);
            // Leaves some space between the text and the scroll bars.
            area.set_right(text_left + width + PAPER_PADDING - 8.0);
            area.set_bottom((whole.bottom() + 14.0).min(rect.bottom()));
            side = 0.0;
        }
        if over_editor && !ui.rect_contains_pointer(area) {
            // A touchpad next to the text. Inside, the scroll area does this itself.
            scroll += ui.input(|i| i.smooth_scroll_delta.y);
        }
        // The same name in every pane, so the text stays where it is scrolled to when it moves
        // to another one.
        let pane = egui::UiBuilder::new()
            .max_rect(area)
            .scope_id(Id::unique(("pane", doc.id)));
        let output = ui.scope_builder(pane, |ui| {
            ScrollArea::new([!wrap, true])
                .id_salt(id)
                .auto_shrink(false)
                .animated(!follows)
                .show(ui, |ui| {
                    if scroll != 0.0 {
                        let now = egui::style::ScrollAnimation::none();
                        ui.scroll_with_delta_animation(vec2(0.0, scroll), now);
                    }
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    ui.add_space(padding);
                    let output = ui.horizontal_top(|ui| {
                        ui.add_space(side);
                        let search = &mut self.search;
                        let layout_font = font.clone();
                        // Also called right after each edit, so it has to search the text it
                        // is given.
                        let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, wrap_width: f32| {
                            let text = buffer.as_str();
                            if search_open {
                                search.refresh(text);
                            }
                            let search = search_open.then_some(&*search);
                            let results = result_gaps(ui.ctx(), text, &layout_font, wrap_width);
                            let changes = versions.as_mut().and_then(|pane| {
                                let comparison = pane.comparison()?;
                                comparison.follow(text, time);
                                Some(comparison.diff.changes.as_slice())
                            });
                            let changes = changes.unwrap_or_default();
                            let mut job =
                                highlight(text, search, &results, changes, &layout_font, p);
                            job.wrap.max_width = if wrap { wrap_width } else { f32::INFINITY };
                            ui.fonts_mut(|f| f.layout_job(job))
                        };
                        if active && !has_dialog {
                            keys_at_result(ui, id, &doc.text);
                        }
                        // We draw our own cursor.
                        ui.visuals_mut().text_cursor.stroke.color = Color32::TRANSPARENT;
                        let mut output = TextEdit::multiline(&mut doc.text)
                            .id(id)
                            .font(font)
                            .text_color(p.text)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .desired_width(width)
                            .min_size(vec2(width, area.height() - 2.0 * padding))
                            .lock_focus(true)
                            .interactive(!has_dialog)
                            .layouter(&mut layouter)
                            .show(ui);
                        ui.ctx()
                            .accesskit_node_builder(id, |node| node.set_label("Text editor"));
                        if output.response.changed() {
                            let before = doc.words() as i64;
                            doc.text_changed();
                            if self.timer.is_running() {
                                self.written += doc.words() as i64 - before;
                            }
                        }
                        // The cursor stays out of results, as they are not for typing.
                        if let Some(mut range) = output.cursor_range.filter(|r| r.is_empty())
                            && let Some(to) = before_result(&doc.text, range.primary)
                        {
                            range.primary = to;
                            range.secondary = to;
                            output.state.cursor.set_char_range(Some(range));
                            output.state.clone().store(ui.ctx(), id);
                            output.cursor_range = Some(range);
                        }
                        let to_screen = output.galley_pos.to_vec2();
                        if let Some(pane) = &mut versions {
                            if let Some(comparison) = pane.comparison() {
                                comparison.follow(&doc.text, time);
                                let (galley, at) = (&output.galley, output.galley_pos);
                                let diff = &comparison.diff;
                                history::paint_removed(ui, p, galley, at, &doc.text, diff);
                            }
                            let size = output.response.rect.size();
                            let text_rect = Rect::from_min_size(output.galley_pos, size);
                            pane.sync(ui, area, &output.galley, text_rect, &doc.text);
                        }
                        // With Ctrl, a click on a link opens the note or image. Without, images
                        // get a preview.
                        if !has_dialog
                            && (output.response.hovered() || output.response.clicked())
                            && let Some(mouse) = output
                                .response
                                .interact_pointer_pos()
                                .or_else(|| output.response.hover_pos())
                            && let Some(link) =
                                link_at(&doc.text, &output.galley, (mouse - to_screen).to_vec2())
                        {
                            let start = cursor_at(&doc.text, link.start);
                            let link = &doc.text[link];
                            if ui.input(|i| i.modifiers.command) {
                                ui.set_cursor_icon(egui::CursorIcon::PointingHand);
                                if output.response.clicked() {
                                    self.clicked_link = Some((doc.id, link.to_owned()));
                                }
                            }
                            if image::is_image(link) {
                                let start = output.galley.pos_from_cursor(start);
                                let y = mouse.y - to_screen.y;
                                // The link may have started in the row above.
                                let row = output.galley.rows.iter().find(|r| y < r.max_y());
                                let row = row.map_or(start, |row| {
                                    let same = start.y_range().contains(row.rect().center().y);
                                    let left = if same {
                                        start.left()
                                    } else {
                                        row.rect().left()
                                    };
                                    row.rect().with_min_x(left)
                                });
                                self.hovered = Some(Hovered {
                                    doc: doc.id,
                                    link: link.to_owned(),
                                    row: row.translate(to_screen),
                                });
                            }
                        }
                        if active
                            && std::mem::take(&mut self.scroll_to_match)
                            && search_open
                            && let Some(found) = self.search.current_match()
                        {
                            let start = cursor_at(&doc.text, found.start);
                            let rect = output.galley.pos_from_cursor(start);
                            ui.scroll_to_rect(rect.translate(to_screen), Some(Align::Center));
                        }
                        if active
                            && std::mem::take(&mut self.scroll_to_change)
                            && let Some(range) = output.cursor_range
                        {
                            let rect = output.galley.pos_from_cursor(range.primary);
                            ui.scroll_to_rect(rect.translate(to_screen), Some(Align::Center));
                        }
                        if active && std::mem::take(&mut self.scroll_to_end) {
                            let end = output.galley.pos_from_cursor(output.galley.end());
                            ui.scroll_to_rect(end.translate(to_screen), None);
                        }
                        if let Some((direction, select)) = page
                            && let Some(range) = output.cursor_range
                        {
                            let galley = &output.galley;
                            let cursor = galley.pos_from_cursor(range.primary);
                            let view = ui.clip_rect();
                            // One line stays in view, to find the place again.
                            let rows = (view.height() / row_height).floor() - 1.0;
                            let distance = direction * rows.max(1.0) * row_height;
                            let x = range.h_pos.unwrap_or(cursor.center().x);
                            let to = galley.cursor_from_pos(vec2(x, cursor.center().y + distance));
                            let mut range = CCursorRange::one(to);
                            if select {
                                range.secondary = output.cursor_range.map_or(to, |r| r.secondary);
                            }
                            // Keeps the column on the way through shorter lines.
                            range.h_pos = Some(x);
                            output.state.cursor.set_char_range(Some(range));
                            output.state.clone().store(ui.ctx(), id);
                            output.cursor_range = Some(range);
                            if view.intersects(cursor.translate(to_screen)) {
                                let now = ui.input(|i| i.time);
                                self.glide.add(-distance, now, self.motion);
                            } else {
                                self.scroll_to_cursor = true;
                            }
                            ui.ctx().request_repaint();
                        }
                        if output.response.has_focus()
                            && ui.input(|i| i.focused)
                            && let Some(range) = output.cursor_range
                        {
                            let rect = output.galley.pos_from_cursor(range.primary);
                            let rect = cursor::shape_at(rect, row_height);
                            let (now, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.05)));
                            let duration = self.motion.cursor_ms / 1000.0;
                            // Relative to the text, so scrolling doesn't bend it.
                            let moving = self.cursor.update(doc.id, rect, duration, now, dt);
                            let (visible, rest) = self.cursor.blink(now);
                            if visible {
                                let mut outline = self.cursor.outline();
                                outline.iter_mut().for_each(|p| *p += to_screen);
                                let shape =
                                    egui::Shape::convex_polygon(outline, p.accent, Stroke::NONE);
                                ui.painter().add(shape);
                            }
                            if moving {
                                ui.ctx().request_repaint();
                            } else {
                                let rest = Duration::from_secs_f64(rest);
                                ui.ctx().request_repaint_after(rest);
                            }
                        }
                        if active
                            && page.is_none()
                            && std::mem::take(&mut self.scroll_to_cursor)
                            && let Some(range) = output.cursor_range
                        {
                            let cursor = output.galley.pos_from_cursor(range.primary);
                            ui.scroll_to_rect(cursor.translate(to_screen), None);
                        }
                        if active && self.focus_editor && !has_dialog && self.rename.is_none() {
                            output.response.request_focus();
                            self.focus_editor = false;
                        }
                        output
                    });
                    ui.add_space(padding);
                    output.inner
                })
                .inner
        });
        let output = output.inner;
        if active {
            self.show_suggestions(ui, p, index, &output, typed);
        }
        if self.line_numbers {
            let cursor = output.cursor_range.map(|range| {
                let row = output.galley.pos_from_cursor(range.primary);
                row.center().y + output.galley_pos.y
            });
            let painter = ui.painter().with_clip_rect(whole);
            let lines = numbered_rows(&output.galley.rows, output.galley_pos.y);
            for (number, line) in lines {
                if line.max < whole.top() {
                    continue;
                }
                if line.min > whole.bottom() {
                    break;
                }
                let current = cursor.is_some_and(|y| line.contains(y));
                let color = if current { p.text } else { p.muted };
                let first_row = line.min + row_height / 2.0;
                let at = egui::pos2(text_left - GUTTER_GAP, first_row);
                let font = number_font.clone();
                painter.text(at, Align2::RIGHT_CENTER, number, font, color);
            }
        }
    }

    /// Keys for the suggestions, before the text box sees them.
    fn suggestion_keys(&mut self, ui: &Ui, index: usize) {
        let has_dialog = self.dialog.is_some();
        let doc = self.docs[index].id;
        let Some(suggestions) = self
            .suggestions
            .as_mut()
            .filter(|s| s.doc == doc && !has_dialog)
        else {
            self.suggestions = None;
            return;
        };
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let count = suggestions.items.len();
        if pressed(Key::ArrowDown) {
            suggestions.selected = (suggestions.selected + 1) % count;
        }
        if pressed(Key::ArrowUp) {
            suggestions.selected = (suggestions.selected + count - 1) % count;
        }
        if pressed(Key::Tab) || (self.suggestion_is_new() && pressed(Key::Enter)) {
            self.accept_suggestion(ui.ctx());
        }
    }

    /// The box with suggestions, below what is being typed.
    fn show_suggestions(
        &mut self,
        ui: &Ui,
        p: &Palette,
        index: usize,
        output: &egui::text_edit::TextEditOutput,
        typed: bool,
    ) {
        const ROW: f32 = 27.0;
        const WIDTH: f32 = 300.0;
        // There is none while the mouse is pressed on the box.
        let range = output.cursor_range;
        if output.response.changed()
            && (typed || self.suggestions.is_some())
            && let Some(range) = range
        {
            if range.is_empty() {
                let at = byte_offset(&self.docs[index].text, range.primary);
                self.suggest(index, at);
            } else {
                self.suggestions = None;
            }
        }
        let mouse = ui.input(|i| i.pointer.hover_pos());
        let focused = output.response.has_focus() || self.focus_editor;
        let Some(suggestions) = self.suggestions.as_mut().filter(|s| {
            let on_box = mouse.is_some_and(|mouse| s.area.contains(mouse));
            let same = range.is_none_or(|r| r.is_empty() && r.primary.index.0 == s.cursor);
            same && (focused || on_box)
        }) else {
            self.suggestions = None;
            return;
        };

        let start = cursor_at(&self.docs[index].text, suggestions.range.start);
        let word = output.galley.pos_from_cursor(start);
        let word = word.translate(output.galley_pos.to_vec2());
        let window = ui.ctx().content_rect();
        let size = vec2(WIDTH, suggestions.items.len() as f32 * ROW + 10.0);
        let left = (word.left() - 14.0).min(window.right() - WIDTH - 8.0);
        let below = word.bottom() + 5.0;
        let top = if below + size.y < window.bottom() {
            below
        } else {
            word.top() - 5.0 - size.y
        };
        suggestions.area = Rect::from_min_size(egui::pos2(left.max(8.0), top), size);
        let mut clicked = false;
        egui::Area::new(Id::unique("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(suggestions.area.min)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::click());
                let stroke = Stroke::new(1.0, p.border);
                ui.painter()
                    .rect(rect, 10.0, p.popup, stroke, StrokeKind::Inside);
                for (i, item) in suggestions.items.iter().enumerate() {
                    let top = rect.top() + 5.0 + i as f32 * ROW;
                    let row = egui::pos2(rect.left() + 5.0, top);
                    let row = Rect::from_min_size(row, vec2(WIDTH - 10.0, ROW));
                    let id = Id::unique(("suggestion", i));
                    let response = ui.interact(row, id, Sense::click());
                    let name = format!("{} {}", item.label, item.detail);
                    let name = name.trim_end();
                    response.widget_info(|| WidgetInfo::labeled(Role::ListBoxOption, true, name));
                    if i == suggestions.selected {
                        let color = p.accent.gamma_multiply(0.3);
                        ui.painter().rect_filled(row, 6.0, color);
                    } else if response.hovered() {
                        ui.painter().rect_filled(row, 6.0, p.hover);
                    }
                    let painter = ui.painter().with_clip_rect(row.shrink2(vec2(6.0, 0.0)));
                    let font = FontId::proportional(13.5);
                    let at = row.left_center() + vec2(9.0, 0.0);
                    let label = painter.text(at, Align2::LEFT_CENTER, &item.label, font, p.text);
                    // Only as much of the detail as there is space for.
                    let rest = row.with_min_x(label.right() + 12.0);
                    let painter = painter.with_clip_rect(rest.intersect(painter.clip_rect()));
                    let at = row.right_center() - vec2(9.0, 0.0);
                    let font = FontId::proportional(12.0);
                    painter.text(at, Align2::RIGHT_CENTER, &item.detail, font, p.muted);
                    if response.clicked() {
                        suggestions.selected = i;
                        clicked = true;
                    }
                }
            });
        if clicked {
            self.accept_suggestion(ui.ctx());
        }
    }

    fn search_bar(&mut self, ui: &mut Ui, p: &Palette, commands: &mut Vec<Command>) {
        let query_id = Id::unique("search query");
        let replacement_id = Id::unique("search replacement");
        let name = |ui: &Ui, id, name: &str| {
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label(name));
        };

        // Taken before the inputs see it, because Enter would make them lose focus.
        if self.dialog.is_none() {
            let focused = ui.memory(|m| m.focused());
            ui.input_mut(|i| {
                if focused == Some(query_id) {
                    if i.consume_key(Modifiers::SHIFT, Key::Enter) {
                        commands.push(Command::FindPrevious);
                    } else if i.consume_key(Modifiers::NONE, Key::Enter) {
                        commands.push(Command::FindNext);
                    }
                } else if focused == Some(replacement_id)
                    && i.consume_key(Modifiers::NONE, Key::Enter)
                {
                    commands.push(Command::Replace);
                }
            });
        }

        let mut changed = false;
        ui.horizontal(|ui| {
            let output = search_input(&mut self.search.query, query_id)
                .hint_text("Find")
                .show(ui);
            name(ui, query_id, "Find");
            changed |= output.response.response.changed();
            if std::mem::take(&mut self.focus_search) {
                output.response.response.request_focus();
                // Select everything, so typing starts a new search.
                let mut state = output.state;
                let all = CCursorRange::two(
                    CCursor::new(0),
                    cursor_at(&self.search.query, self.search.query.len()),
                );
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), query_id);
            }

            self.search.refresh(&self.docs[self.active].text);
            let any = !self.search.matches().is_empty();
            ui.add_enabled_ui(any, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let up = UiButton::icon(icon::UP, "Previous match").show(ui, p);
                if up.on_hover_text("Previous (Shift+F3)").clicked() {
                    commands.push(Command::FindPrevious);
                }
                let down = UiButton::icon(icon::DOWN, "Next match").show(ui, p);
                if down.on_hover_text("Next (F3 or Enter)").clicked() {
                    commands.push(Command::FindNext);
                }
                const CONFIRM_FOR: Duration = Duration::from_secs(2);
                let copied = self.copied_at.is_some_and(|t| t.elapsed() < CONFIRM_FOR);
                if copied {
                    ui.ctx().request_repaint_after(CONFIRM_FOR);
                }
                let copy = UiButton::text(if copied { "Copied" } else { "Copy matches" })
                    .with_icon(icon::COPY)
                    .min_width(128.0)
                    .show(ui, p)
                    .on_hover_text("Copy all matched text, one match per line");
                if copy.clicked() {
                    commands.push(Command::CopyMatches);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = UiButton::icon(icon::CLOSE, "Close search").show(ui, p);
                if close.on_hover_text("Close (Esc)").clicked() {
                    commands.push(Command::CloseSearch);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let count = self.search.matches().len();
                    let note = if let Some(error) = self.search.error() {
                        RichText::new(error).color(p.alert)
                    } else if count > 0 {
                        let current = self.search.current() + 1;
                        RichText::new(format!("{current} of {count}")).color(p.muted)
                    } else if self.search.query.is_empty() {
                        return;
                    } else {
                        RichText::new("No matches").color(p.muted)
                    };
                    ui.add(Label::new(note).truncate());
                });
            });
        });
        ui.horizontal(|ui| {
            search_input(&mut self.search.replacement, replacement_id)
                .hint_text("Replace with")
                .show(ui);
            name(ui, replacement_id, "Replace with");
            let any = !self.search.matches().is_empty();
            ui.add_enabled_ui(any, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let one = UiButton::text("Replace").show(ui, p);
                if one.on_hover_text("Replace this match (Enter)").clicked() {
                    commands.push(Command::Replace);
                }
                if UiButton::text("Replace all").show(ui, p).clicked() {
                    commands.push(Command::ReplaceAll);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                changed |= ui
                    .add(Checkbox::new(&mut self.search.match_case, "Match case"))
                    .changed();
                let modes = [
                    (search::Mode::Plain, "Plain", "Find exactly this text"),
                    (
                        search::Mode::Wildcard,
                        "Wildcard",
                        "? is any character, * is any number of characters",
                    ),
                    (
                        search::Mode::Regex,
                        "Regex",
                        "Regular expression. Use $1 in the replacement for group 1",
                    ),
                ];
                changed |= choice(ui, p, &mut self.search.mode, &modes);
            });
        });
        if changed {
            self.scroll_to_match = true;
        }
    }

    fn status_bar(&mut self, ui: &mut Ui, p: &Palette, now: Instant, commands: &mut Vec<Command>) {
        // Only a pinned window can be this narrow.
        let small = ui.available_width() < 700.0;
        ui.horizontal(|ui| {
            let menu = UiButton::icon(icon::MENU, "Menu").show(ui, p);
            Popup::menu(&menu)
                .width(250.0)
                .show(|ui| self.menu(ui, p, commands));
            self.words(ui, p, now);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if !small {
                    ui.label(RichText::new(clock()).color(p.muted));
                    ui.add_space(4.0);
                }
                let busy = self.timer.is_running() || self.timer.is_paused();
                let tomato = ui.add_enabled_ui(!busy, |ui| tomato_button(ui, p)).inner;
                let tomato = tomato
                    .on_hover_text("Start a pomodoro: 25 minutes, then a tomato below the text")
                    .on_disabled_hover_text("Reset the timer to start a pomodoro");
                if tomato.clicked() {
                    commands.push(Command::StartPomodoro);
                }
                let log = if small {
                    UiButton::icon(icon::FLAG, "Log time")
                } else {
                    UiButton::text("Log time").with_icon(icon::FLAG)
                };
                let log = log.show(ui, p);
                if log
                    .on_hover_text("Add the timer's time at the end of the text, or the clock's time if no timer \
                         is in use (Ctrl+P)",
                    )
                    .clicked()
                {
                    commands.push(Command::LogTime);
                }
                self.timer_options(ui, p, small);
                let reset = UiButton::icon(icon::RESET, "Reset").show(ui, p);
                if reset.on_hover_text("Reset the timer (Shift+F5)").clicked() {
                    commands.push(Command::ResetTimer);
                }
                let (label, symbol) = if self.timer.is_running() {
                    ("Pause", icon::PAUSE)
                } else if self.timer.is_paused() {
                    ("Resume", icon::PLAY)
                } else {
                    ("Start", icon::PLAY)
                };
                // Fixed width, so the buttons don't move when the label changes.
                let toggle = UiButton::text(label)
                    .with_icon(symbol)
                    .accent()
                    .min_width(96.0)
                    .show(ui, p);
                if toggle.on_hover_text("F5").clicked() {
                    commands.push(Command::ToggleTimer);
                }
                let (text, size, color) = if self.timer.is_finished() {
                    ("Time's up!".to_owned(), 16.0, p.alert)
                } else if self.timer.is_running() {
                    (self.timer.display(now), 19.0, p.text)
                } else {
                    (self.timer.display(now), 19.0, p.muted)
                };
                let font = fonts::semibold(ui.ctx(), size);
                ui.label(RichText::new(text).font(font).color(color));
            });
        });
    }

    /// Word count, which opens the goal and details.
    fn words(&mut self, ui: &mut Ui, p: &Palette, now: Instant) {
        let words = self.docs[self.active].words();
        let selected = self.selected_words(ui.ctx());
        let text = if selected > 0 {
            format!("{selected} of {words} words")
        } else if self.goal > 0 {
            format!("{words} / {} words", self.goal)
        } else if words == 1 {
            "1 word".to_owned()
        } else {
            format!("{words} words")
        };
        let button = UiButton::text(&text)
            .name(&format!("Words: {words}"))
            .show(ui, p);
        if self.goal > 0 {
            // Progress, as a thin line below the text.
            let line = button.rect.shrink2(vec2(10.0, 0.0));
            let line = Rect::from_min_max(
                egui::pos2(line.left(), line.bottom() - 4.0),
                egui::pos2(line.right(), line.bottom() - 1.0),
            );
            let mut done = line;
            let part = (words as f32 / self.goal as f32).min(1.0);
            done.set_width(line.width() * part);
            ui.painter().rect_filled(line, 1.5, p.border);
            ui.painter().rect_filled(done, 1.5, p.accent);
        }
        let speed = self.speed(now);
        // The rest of the bar needs this much. The details always show the speed.
        const TIMER_WIDTH: f32 = 580.0;
        if let Some(speed) = speed
            && ui.available_width() > TIMER_WIDTH
        {
            ui.label(RichText::new(format!("{speed} wpm")).color(p.muted))
                .on_hover_text("Words per minute while the timer runs");
        }

        let button = button.on_hover_text("Word goal and details");
        Popup::menu(&button)
            .width(250.0)
            .style(StyleModifier::default()) // Menus hide the boxes of input fields.
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.label(RichText::new("Word goal").strong());
                ui.horizontal(|ui| {
                    let goal = DragValue::new(&mut self.goal)
                        .range(0..=MAX_GOAL)
                        .custom_formatter(|n, _| {
                            if n == 0.0 {
                                "Off".to_owned()
                            } else {
                                n.to_string()
                            }
                        });
                    ui.add(goal).on_hover_text("Drag, or click to type");
                    for preset in [0, 150, 250, 500] {
                        let name = if preset == 0 {
                            "Off".to_owned()
                        } else {
                            preset.to_string()
                        };
                        let button = UiButton::text(&name).height(28.0).show(ui, p);
                        if button.clicked() {
                            self.goal = preset;
                        }
                    }
                });
                ui.separator();
                let characters = self.docs[self.active].text.chars().count();
                let mut row = |name: &str, value: String| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).color(p.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(value);
                        });
                    });
                };
                row("Words", words.to_string());
                row("Selected words", selected.to_string());
                row("Characters", characters.to_string());
                row(
                    "Speed",
                    match speed {
                        Some(speed) => format!("{speed} words/min"),
                        None if self.timer.is_running() => "Measuring…".to_owned(),
                        None => "Start the timer".to_owned(),
                    },
                );
            });
    }

    fn timer_options(&mut self, ui: &mut Ui, p: &Palette, small: bool) {
        let label = match self.timer.mode() {
            _ if self.timer.is_pomodoro() => "Pomodoro",
            Mode::CountUp => "Count up",
            Mode::CountDown => "Countdown",
        };
        let button = if small {
            UiButton::icon(icon::DOWN, label)
        } else {
            UiButton::text(label)
                .with_icon(icon::DOWN)
                .icon_after()
                .min_width(112.0)
        };
        let button = button.show(ui, p);
        let button = match self.timer.limit_seconds() {
            limit if limit > 0 && self.timer.mode() == Mode::CountUp => {
                button.on_hover_text(format!("Ends at {}", format_length(limit)))
            }
            _ => button,
        };
        Popup::menu(&button)
            .width(300.0)
            .style(StyleModifier::default()) // Menus hide the boxes of input fields.
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                // Changing these resets the timer, so don't allow it mid-session.
                let busy = self.timer.is_running() || self.timer.is_paused();
                if busy {
                    ui.label(RichText::new("Reset the timer to change it.").color(p.muted));
                }
                ui.add_enabled_ui(!busy, |ui| {
                    let mut mode = self.timer.mode();
                    let modes = [
                        (Mode::CountUp, "Count up", ""),
                        (Mode::CountDown, "Count down", ""),
                    ];
                    if choice(ui, p, &mut mode, &modes) {
                        self.timer.set_mode(mode);
                    }
                    ui.horizontal(|ui| {
                        // Counting up can go on without an end, which is 0 here.
                        let up = mode == Mode::CountUp;
                        let (before, least) = if up {
                            (self.timer.limit_seconds(), 0)
                        } else {
                            (self.timer.target_seconds(), 1)
                        };
                        let mut seconds = before;
                        let drag = DragValue::new(&mut seconds)
                            .range(least..=MAX_TARGET)
                            .speed(20.0)
                            .custom_formatter(|n, _| match n as u64 {
                                0 => "No end".to_owned(),
                                n => format_length(n),
                            })
                            .custom_parser(move |text| {
                                if up && text.trim() == "0" {
                                    return Some(0.0);
                                }
                                parse_length(text).map(|s| s as f64)
                            });
                        let drag = ui
                            .add(drag)
                            .on_hover_text("Click to type, such as 27s, 5m or 1:30");
                        if drag.dragged() {
                            // Whole minutes are enough for the mouse.
                            seconds = (seconds.div_ceil(60) * 60).max(least * 60);
                        }
                        for preset in [20, 40, 60] {
                            let name = preset.to_string();
                            if UiButton::text(&name).height(28.0).show(ui, p).clicked() {
                                seconds = preset * 60;
                            }
                        }
                        if up
                            && before > 0
                            && UiButton::text("No end").height(28.0).show(ui, p).clicked()
                        {
                            seconds = 0;
                        }
                        if seconds != before {
                            if up {
                                self.timer.set_limit_seconds(seconds);
                            } else {
                                self.timer.set_target_seconds(seconds);
                            }
                        }
                    });
                });
                ui.separator();
                ui.checkbox(&mut self.sound, "Play a sound at the end");
            });
    }

    /// What is used most is here. The rest is in two menus of its own.
    fn menu(&mut self, ui: &mut Ui, p: &Palette, commands: &mut Vec<Command>) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut items = |ui: &mut Ui, items: &[(char, &str, &str, Command)]| {
            for (symbol, label, shortcut, command) in items {
                if menu_item(ui, p, *symbol, label, shortcut).clicked() {
                    commands.push(*command);
                }
            }
        };
        items(
            ui,
            &[
                (icon::NEW, "New", "Ctrl+N", Command::New),
                (icon::OPEN, "Open…", "Ctrl+O", Command::Open),
                (icon::SAVE, "Save", "Ctrl+S", Command::Save),
                (icon::SAVE_AS, "Save as…", "Ctrl+Shift+S", Command::SaveAs),
                (icon::RENAME, "Rename…", "", Command::Rename),
                (icon::ZIP, "Zip it…", "", Command::Zip),
            ],
        );
        ui.separator();
        items(
            ui,
            &[
                (
                    icon::SEARCH,
                    "Find and replace",
                    "Ctrl+F",
                    Command::OpenSearch,
                ),
                (icon::HISTORY, "Versions", "F6", Command::ToggleVersions),
                (icon::CALC, "Calculate", "F9", Command::Calc),
                (icon::CLEAR, "Clear results", "", Command::ClearResults),
            ],
        );
        ui.separator();
        let split_label = |direction, label| {
            let on = self.split.is_some_and(|s| s.direction == direction);
            if on { "Close split view" } else { label }
        };
        let (beside, below) = (Direction::SideBySide, Direction::Stacked);
        let (pin_icon, pin_label) = if self.unpinned.is_some() {
            (icon::UNPIN, "Unpin")
        } else {
            (icon::PIN, "Pin on top")
        };
        let views = [
            (icon::FOLDER, "File tree", "Ctrl+E", Command::ToggleTree),
            (
                icon::SIDE_BY_SIDE,
                split_label(beside, "Side by side"),
                "Alt+V",
                Command::ToggleSplit(beside),
            ),
            (
                icon::STACKED,
                split_label(below, "Stacked"),
                "Alt+H",
                Command::ToggleSplit(below),
            ),
            (pin_icon, pin_label, "Alt+P", Command::TogglePin),
            (
                icon::FULL_SCREEN,
                "Full screen",
                "F11",
                Command::ToggleFullscreen,
            ),
            (icon::ZEN, "Zen mode", "F12", Command::ToggleZen),
        ];
        sub_menu(ui, p, icon::VIEW, "View", |ui| items(ui, &views));
        sub_menu(ui, p, icon::SETTINGS, "Settings", |ui| {
            if menu_item(ui, p, icon::APPEARANCE, "Appearance…", "").clicked() {
                self.appearance_open = true;
            }
            if menu_item(ui, p, icon::MOTION, "Motion…", "").clicked() {
                self.motion_open = true;
            }
        });
    }

    fn tab_bar(&mut self, ui: &mut Ui, p: &Palette, commands: &mut Vec<Command>) {
        let mut selected = None;
        let has_dialog = self.dialog.is_some();
        let mut renamed = None;
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, doc) in self.docs.iter().enumerate() {
                    if let Some(rename) = &mut self.rename
                        && rename.id == doc.id
                    {
                        renamed = rename_input(ui, rename, has_dialog);
                        continue;
                    }
                    let tab = tab(
                        ui,
                        p,
                        doc.id,
                        &doc.name(),
                        &tab_label(doc),
                        i == self.active,
                    );
                    let mut response = tab.tab;
                    if let Some(path) = &doc.path {
                        response = response.on_hover_text(path.display().to_string());
                    }
                    if tab.close.clicked() || response.middle_clicked() {
                        commands.push(Command::CloseTab(doc.id));
                    } else if response.clicked() {
                        selected = Some(i);
                        // Right after a click somewhere else, a double-click counts as triple.
                        if response.double_clicked() || response.triple_clicked() {
                            commands.push(Command::Rename);
                        }
                    }
                }
                let add = UiButton::icon(icon::ADD, "New tab")
                    .height(28.0)
                    .show(ui, p);
                if add.on_hover_text("New (Ctrl+N)").clicked() {
                    commands.push(Command::New);
                }
            });
        });
        if let Some(i) = selected {
            self.select(i);
        }
        match renamed {
            Some(Renamed::Enter) => {
                self.finish_rename();
                self.focus_editor = true;
            }
            Some(Renamed::Escape) => {
                self.rename = None;
                self.focus_editor = true;
            }
            Some(Renamed::ClickedElsewhere) => self.finish_rename(),
            None => {}
        }
    }

    fn appearance_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.appearance_open {
            return;
        }
        let fonts = self.system_fonts.get_or_insert_with(SystemFonts::load);
        let mut open = true;
        egui::Window::new("Appearance")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(362.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for theme in Theme::ALL {
                        if theme_preview(ui, p, theme, theme == self.theme).clicked() {
                            self.theme = theme;
                        }
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("sizes").num_columns(2).show(ui, |ui| {
                    let label = ui.label("Text size");
                    ui.add(
                        Slider::new(&mut self.font_size, FONT_SIZES)
                            .step_by(1.0)
                            .fixed_decimals(0),
                    )
                    .labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label("Line length");
                    ui.add_enabled(
                        self.wrap && !self.full_width,
                        Slider::new(&mut self.text_width, TEXT_WIDTHS).suffix(" letters"),
                    )
                    .labelled_by(label.id);
                    ui.end_row();
                    ui.label("");
                    ui.add_enabled(
                        self.wrap,
                        Checkbox::new(&mut self.full_width, "Use the full window width"),
                    );
                    ui.end_row();
                    ui.label("");
                    ui.horizontal(|ui| {
                        let wrap = ui.checkbox(&mut self.wrap, "Wrap lines");
                        self.scroll_to_cursor |= wrap.on_hover_text("Alt+Z").changed();
                        ui.checkbox(&mut self.line_numbers, "Line numbers")
                            .on_hover_text("Ctrl+L");
                    });
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let filter = TextEdit::singleline(&mut self.font_filter)
                        .hint_text("Search fonts")
                        .margin(Margin::symmetric(10, 7))
                        .desired_width(200.0)
                        .show(ui);
                    let id = filter.response.response.id;
                    ui.ctx()
                        .accesskit_node_builder(id, |node| node.set_label("Search fonts"));
                    if UiButton::text("Default font").show(ui, p).clicked() {
                        self.font.clear();
                    }
                });
                let filter = self.font_filter.trim().to_lowercase();
                let names: Vec<&String> = fonts
                    .names()
                    .iter()
                    .filter(|name| name.to_lowercase().contains(&filter))
                    .collect();
                if names.is_empty() {
                    ui.label(RichText::new("No matching fonts").color(p.muted));
                }
                let row = ui.spacing().interact_size.y;
                // The rest of the window needs about 390 points.
                let height = (ui.ctx().content_rect().height() - 410.0).clamp(90.0, 200.0);
                ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, true])
                    .show_rows(ui, row, names.len(), |ui, rows| {
                        for name in &names[rows] {
                            if ui.selectable_label(self.font == **name, *name).clicked() {
                                self.font.clone_from(name);
                                self.font_file = None;
                            }
                        }
                    });
            });
        if !open {
            self.appearance_open = false;
            self.focus_editor = true;
        }
    }

    /// Settings for scrolling and the cursor. The text can be scrolled while it is open.
    fn motion_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.motion_open {
            return;
        }
        let motion = &mut self.motion;
        let mut open = true;
        egui::Window::new("Motion")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.label(RichText::new("Scrolling").strong());
                speed_curve(ui, p, motion);
                egui::Grid::new("motion").num_columns(2).show(ui, |ui| {
                    let mut row = |name: &str, help: &str, slider: Slider| {
                        let label = ui.label(name);
                        let slider = ui.add(slider.fixed_decimals(0));
                        slider.labelled_by(label.id).on_hover_text(help);
                        ui.end_row();
                    };
                    row(
                        "Distance",
                        "How far one step of the mouse wheel moves the text",
                        Slider::new(&mut motion.lines, Motion::LINES)
                            .step_by(1.0)
                            .suffix(" lines"),
                    );
                    row(
                        "Duration",
                        "Shorter is quicker, longer is calmer",
                        Slider::new(&mut motion.scroll_ms, Motion::SCROLL_MS)
                            .step_by(10.0)
                            .suffix(" ms"),
                    );
                    row(
                        "Soft start",
                        "Part of the time spent speeding up",
                        Slider::new(&mut motion.start, Motion::PERCENT)
                            .step_by(5.0)
                            .suffix(" %"),
                    );
                    row(
                        "Soft stop",
                        "Part of the time spent slowing down",
                        Slider::new(&mut motion.stop, Motion::PERCENT)
                            .step_by(5.0)
                            .suffix(" %"),
                    );
                    row(
                        "Cursor glide",
                        "How long the cursor takes to a new place. 0 turns it off",
                        Slider::new(&mut motion.cursor_ms, Motion::CURSOR_MS)
                            .step_by(10.0)
                            .suffix(" ms"),
                    );
                });
                ui.add_space(4.0);
                if UiButton::text("Default motion").show(ui, p).clicked() {
                    *motion = Motion::default();
                }
            });
        if !open {
            self.motion_open = false;
            self.focus_editor = true;
        }
    }

    fn show_dialog(&self, ctx: &egui::Context, p: &Palette, dialog: &Dialog) -> Option<Answer> {
        let name = |id: u64| {
            let doc = self.docs.iter().find(|d| d.id == id);
            doc.map(|d| d.name()).unwrap_or_default()
        };
        let save_buttons = [
            ("Save", Answer::Save),
            ("Don't save", Answer::Discard),
            ("Cancel", Answer::Cancel),
        ];
        // The first button is the main one.
        let (title, message, buttons) = match dialog {
            // They have their own.
            Dialog::NameImage | Dialog::NameVersion | Dialog::Zip => return None,
            Dialog::DeleteVersion(id) => (
                "Delete this version?",
                format!(
                    "{} is deleted for good. The note and other versions stay as they are.",
                    self.version_name(*id)
                ),
                vec![("Delete", Answer::Discard), ("Cancel", Answer::Cancel)],
            ),
            Dialog::ContinueFrom(id) => (
                "Keep the text you have now?",
                format!(
                    "{} replaces the text of the note, which is not saved as a version yet.",
                    self.version_name(*id)
                ),
                vec![
                    ("Save version first", Answer::Save),
                    ("Replace", Answer::Discard),
                    ("Cancel", Answer::Cancel),
                ],
            ),
            Dialog::Error(message) => (
                "Something went wrong",
                message.clone(),
                vec![("OK", Answer::Cancel)],
            ),
            Dialog::Recovered(count) => (
                "Your text is back",
                format!(
                    "Tempo Write did not close properly last time. {} restored, but not saved \
                     yet.",
                    if *count == 1 {
                        "One document was".to_owned()
                    } else {
                        format!("{count} documents were")
                    }
                ),
                vec![("OK", Answer::Cancel)],
            ),
            Dialog::CloseTab(id) => (
                "Save your changes?",
                format!("{} has changes that are not saved.", name(*id)),
                save_buttons.to_vec(),
            ),
            Dialog::Quit => {
                let names: Vec<_> = self
                    .docs
                    .iter()
                    .filter(|d| d.is_dirty())
                    .map(|d| d.name())
                    .collect();
                let message = format!("Not saved yet:\n{}", names.join("\n"));
                ("Save before closing?", message, save_buttons.to_vec())
            }
            Dialog::Changed { id, .. } => (
                "The file has changed",
                format!(
                    "Another program changed {} after you opened it. Overwriting it loses those \
                     changes.",
                    name(*id)
                ),
                vec![
                    ("Save as…", Answer::SaveAs),
                    ("Overwrite", Answer::Save),
                    ("Cancel", Answer::Cancel),
                ],
            ),
        };
        let mut answer = None;
        let modal = modal(ctx).show(ctx, |ui| {
            dialog_title(ui, title);
            // Calc can have many errors, and the buttons have to stay on screen.
            ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.label(RichText::new(message).color(p.muted));
            });
            answer = dialog_buttons(ui, p, buttons);
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(Answer::Cancel);
        }
        answer
    }
}

pub(super) fn modal(ctx: &egui::Context) -> egui::Modal {
    let frame = Frame::window(&ctx.global_style()).inner_margin(Margin::same(20));
    egui::Modal::new(Id::unique("dialog")).frame(frame)
}

pub(super) fn dialog_title(ui: &mut Ui, title: &str) {
    ui.set_width(380.0);
    let font = fonts::semibold(ui.ctx(), 18.0);
    ui.label(RichText::new(title).font(font));
}

/// The buttons of a dialog, from right to left. The first one is the main one.
pub(super) fn dialog_buttons<T>(ui: &mut Ui, p: &Palette, buttons: Vec<(&str, T)>) -> Option<T> {
    let mut answer = None;
    ui.add_space(10.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        for (i, (text, value)) in buttons.into_iter().enumerate() {
            let mut button = UiButton::text(text).min_width(84.0);
            if i == 0 {
                button = button.accent();
            }
            if button.show(ui, p).clicked() {
                answer = Some(value);
            }
        }
    });
    answer
}

/// Windows also types the letter of a shortcut with Alt. This removes it, so that it doesn't
/// end up in the text.
fn drop_typed_letter(events: &mut Vec<egui::Event>, shortcut: Modifiers, shortcut_key: Key) {
    let mut after_shortcut = false;
    events.retain(|event| {
        let typed = after_shortcut && matches!(event, egui::Event::Text(_));
        after_shortcut = matches!(
            event,
            egui::Event::Key { key, pressed: true, modifiers, .. }
                if *key == shortcut_key && modifiers.matches_exact(shortcut)
        );
        !typed
    });
}

impl Split {
    /// The space of both panes, without the gap between them.
    fn areas(&self, rect: Rect) -> (Rect, Rect) {
        const GAP: f32 = 8.0;
        let cut = |range: Rangef, least: f32| {
            let least = least.min(range.span() / 2.0);
            range.min + (range.span() * self.ratio).clamp(least, range.span() - least)
        };
        match self.direction {
            Direction::SideBySide => {
                let x = cut(rect.x_range(), 240.0);
                (
                    rect.with_max_x(x - GAP / 2.0),
                    rect.with_min_x(x + GAP / 2.0),
                )
            }
            Direction::Stacked => {
                let y = cut(rect.y_range(), 120.0);
                (
                    rect.with_max_y(y - GAP / 2.0),
                    rect.with_min_y(y + GAP / 2.0),
                )
            }
        }
    }
}

fn bottom_frame(p: &Palette) -> Frame {
    card(p).outer_margin(Margin {
        left: EDGE,
        right: EDGE,
        top: 4,
        bottom: EDGE,
    })
}

/// Line numbers with the vertical space of each line. A wrapped line has several rows.
pub(super) fn numbered_rows(
    rows: &[PlacedRow],
    top: f32,
) -> impl Iterator<Item = (usize, Rangef)> + '_ {
    rows.split_inclusive(|row| row.ends_with_newline)
        .enumerate()
        .map(move |(i, line)| {
            let (first, last) = (line[0].rect(), line[line.len() - 1].rect());
            (i + 1, Rangef::new(top + first.top(), top + last.bottom()))
        })
}

fn search_input(text: &mut String, id: Id) -> TextEdit<'_> {
    TextEdit::singleline(text)
        .id(id)
        .desired_width(230.0)
        .margin(Margin::symmetric(10, 7))
}

/// How editing a tab's name ended.
enum Renamed {
    Enter,
    Escape,
    ClickedElsewhere,
}

/// The text box in the place of a tab while its name is edited.
fn rename_input(ui: &mut Ui, rename: &mut Rename, has_dialog: bool) -> Option<Renamed> {
    let id = Id::unique(("rename", rename.id));
    let output = TextEdit::singleline(&mut rename.text)
        .id(id)
        .desired_width(180.0)
        .margin(Margin::symmetric(10, 5))
        .show(ui);
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_label("New name"));
    let response = output.response.response;
    if rename.focus && !has_dialog {
        rename.focus = false;
        response.request_focus();
        response.scroll_to_me(None);
        // Select the name without its ending, so typing replaces only that.
        let end = match rename.text.rfind('.') {
            Some(dot) if dot > 0 => dot,
            _ => rename.text.len(),
        };
        let mut state = output.state;
        let stem = CCursorRange::two(CCursor::new(0), cursor_at(&rename.text, end));
        state.cursor.set_char_range(Some(stem));
        state.store(ui.ctx(), id);
        return None;
    }
    response.lost_focus().then(|| {
        ui.input(|i| {
            if i.key_pressed(Key::Escape) {
                Renamed::Escape
            } else if i.key_pressed(Key::Enter) {
                Renamed::Enter
            } else {
                Renamed::ClickedElsewhere
            }
        })
    })
}

struct Tab {
    tab: egui::Response,
    close: egui::Response,
}

/// `label` is for screen readers, and says if there are unsaved changes.
fn tab(ui: &mut Ui, p: &Palette, id: u64, name: &str, label: &str, active: bool) -> Tab {
    const CLOSE: f32 = 26.0;
    const PADDING: f32 = 12.0;
    let color = if active { p.text } else { p.muted };
    let font = FontId::proportional(13.0);
    let text = ui.painter().layout(name.to_owned(), font, color, 240.0);
    let size = vec2(PADDING + text.size().x + CLOSE, 28.0);
    let (rect, tab) = ui.allocate_exact_size(size, Sense::click());
    tab.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));

    let hovered = ui.rect_contains_pointer(rect);
    let light = ui
        .ctx()
        .animate_bool_with_time(Id::unique(("tab", id)), hovered, 0.12);
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, 8.0, p.hover.gamma_multiply(1.6));
        let line = Rect::from_center_size(
            egui::pos2(rect.center().x, rect.bottom() - 1.5),
            vec2(rect.width() - 24.0, 2.0),
        );
        painter.rect_filled(line, 1.0, p.accent);
    } else {
        painter.rect_filled(rect, 8.0, p.hover.gamma_multiply(light));
    }
    let at = egui::pos2(rect.left() + PADDING, rect.center().y - text.size().y / 2.0);
    painter.galley(at, text, color);

    let mut close_rect = rect;
    close_rect.set_left(rect.right() - CLOSE);
    let close = ui.interact(close_rect, Id::unique(("close tab", id)), Sense::click());
    close.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Close {label}")));
    let center = close_rect.center();
    // A dot marks unsaved changes. It makes way for the cross under the mouse.
    if label != name && !hovered {
        ui.painter().circle_filled(center, 3.5, p.accent);
    } else if active || hovered {
        if close.hovered() {
            let back = Rect::from_center_size(center, vec2(20.0, 20.0));
            ui.painter().rect_filled(back, 6.0, p.hover);
        }
        let stroke = Stroke::new(1.2, color);
        for y in [3.5, -3.5] {
            ui.painter()
                .line_segment([center - vec2(3.5, y), center + vec2(3.5, y)], stroke);
        }
    }
    Tab { tab, close }
}

/// The speed of one scroll movement over time.
fn speed_curve(ui: &mut Ui, p: &Palette, motion: &Motion) {
    const POINTS: usize = 80;
    let size = vec2(ui.available_width(), 84.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.on_hover_text("Speed of the text, from the start to the end of a step");
    let painter = ui.painter();
    painter.rect(
        rect,
        8.0,
        p.field,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let plot = rect.shrink2(vec2(14.0, 12.0));
    let line = (0..=POINTS)
        .map(|i| {
            let time = i as f32 / POINTS as f32;
            let speed = motion.speed(f64::from(time)) as f32;
            egui::pos2(
                egui::lerp(plot.x_range(), time),
                egui::lerp(plot.bottom()..=plot.top(), speed),
            )
        })
        .collect();
    painter.hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, p.border));
    painter.line(line, Stroke::new(2.0, p.accent));
}

/// A thin line around a sheet that is hard to tell from the background.
pub(super) fn paper_outline(ui: &Ui, paper: Rect, p: &Palette) {
    if p.outlined {
        let stroke = egui::Stroke::new(1.0, p.border);
        ui.painter()
            .rect_stroke(paper, 14.0, stroke, egui::StrokeKind::Inside);
    }
}

fn theme_preview(ui: &mut Ui, p: &Palette, theme: Theme, selected: bool) -> egui::Response {
    let colors = theme.palette();
    let (rect, response) = ui.allocate_exact_size(vec2(66.0, 72.0), Sense::click());
    let name = theme.name();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name} theme")));
    let picture = Rect::from_min_size(rect.min, vec2(rect.width(), 48.0));
    paint_gradient(ui, picture, colors.background);
    // Rounds the picture's corners by drawing over them.
    let painter = ui.painter();
    let frame = Stroke::new(6.0, p.popup);
    painter.rect_stroke(picture.expand(3.0), 11.0, frame, StrokeKind::Middle);
    let color = if selected || response.hovered() {
        p.accent
    } else {
        p.border
    };
    let edge = Stroke::new(if selected { 2.0 } else { 1.0 }, color);
    painter.rect_stroke(picture, 8.0, edge, StrokeKind::Inside);
    let sample = FontId::proportional(18.0);
    painter.text(
        picture.center(),
        Align2::CENTER_CENTER,
        "Aa",
        sample,
        colors.text,
    );
    let at = egui::pos2(rect.center().x, rect.bottom() - 10.0);
    let font = FontId::proportional(12.5);
    painter.text(at, Align2::CENTER_CENTER, name, font, p.text);
    response
}

/// Where the results in tables start, and the space before each that moves it to the right edge.
pub(super) fn result_gaps(
    ctx: &egui::Context,
    text: &str,
    font: &FontId,
    width: f32,
) -> Vec<(usize, f32)> {
    /// The parts of a line are laid out on their own, which can make it a little wider.
    const SPARE: f32 = 4.0;
    let results = calc::results(text).into_iter();
    let gap = |result: calc::Shown| {
        let line = text[result.line..result.end].to_owned();
        let used = ctx.fonts_mut(|f| f.layout_no_wrap(line, font.clone(), Color32::WHITE));
        // A line that is too long wraps as usual.
        (result.arrow, (width - used.size().x - SPARE).max(0.0))
    };
    results.map(gap).collect()
}

/// Where the cursor goes if it is in a result: to the end of the formula.
fn before_result(text: &str, cursor: CCursor) -> Option<CCursor> {
    let results = calc::results(text);
    if results.is_empty() {
        return None;
    }
    let at = byte_offset(text, cursor);
    let result = results.iter().find(|r| r.formula_end < at && at <= r.end)?;
    Some(cursor_at(text, result.formula_end))
}

/// Keys next to a result work as if it were not there. Moves the cursor before the text box
/// sees the key.
fn keys_at_result(ui: &Ui, id: Id, text: &str) {
    // The cursor goes to the end of the result, or selects it.
    let (skip, delete, backspace) = ui.input(|i| {
        let typed = i.events.iter().any(|e| matches!(e, egui::Event::Text(_)));
        let pressed = |key| !typed && !i.modifiers.shift && i.key_pressed(key);
        (
            pressed(Key::Enter) || pressed(Key::ArrowRight),
            pressed(Key::Delete),
            pressed(Key::Backspace),
        )
    });
    if !(skip || delete || backspace) || !ui.memory(|m| m.has_focus(id)) {
        return;
    }
    let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) else {
        return;
    };
    let Some(range) = state.cursor.char_range().filter(|r| r.is_empty()) else {
        return;
    };
    let results = calc::results(text);
    if results.is_empty() {
        return;
    }
    let at = byte_offset(text, range.primary);
    let mut set = |from: usize, to: usize| {
        let range = CCursorRange::two(cursor_at(text, from), cursor_at(text, to));
        state.cursor.set_char_range(Some(range));
    };
    if let Some(result) = results.iter().find(|r| r.formula_end == at) {
        if skip {
            set(result.end, result.end);
        } else if delete {
            set(at, result.end);
        }
    } else if backspace
        && let Some(result) = results.iter().rfind(|r| r.end < at)
        && matches!(&text[result.end..at], "\n" | "\r\n")
    {
        // Joins the lines, without the result between them.
        set(result.formula_end, at);
    }
    state.store(ui.ctx(), id);
}

/// Colours links, and marks what is searched for. `results` are places with space before them,
/// and `changes` are what is new compared with a version.
pub(super) fn highlight(
    text: &str,
    search: Option<&Search>,
    results: &[(usize, f32)],
    changes: &[Change],
    font: &FontId,
    p: &Palette,
) -> LayoutJob {
    /// Keeps typing fast when nearly everything matches.
    const MAX_HIGHLIGHTS: usize = 5000;
    let mut links = links::find_all(text).peekable();
    let mut results = results.iter().peekable();
    let matches = search.map_or(&[][..], Search::matches);
    let current = search.map_or(0, Search::current);
    let mut found = matches
        .iter()
        .enumerate()
        .skip(current.saturating_sub(MAX_HIGHLIGHTS / 2))
        .take(MAX_HIGHLIGHTS)
        .peekable();
    let mut changes = changes
        .iter()
        .map(|c| &c.new)
        .filter(|new| !new.is_empty())
        .peekable();
    let is_plain = changes.peek().is_none()
        && links.peek().is_none()
        && found.peek().is_none()
        && results.peek().is_none();
    if text.is_empty() || is_plain {
        return LayoutJob::simple(text.to_owned(), font.clone(), p.text, 0.0);
    }
    let mut job = LayoutJob::default();
    let mut done = 0;
    let mut result_end = 0;
    // Each step goes to the next place where a link, a match or a result starts or ends.
    while done < text.len() {
        while links.next_if(|link| link.end <= done).is_some() {}
        while found.next_if(|(_, found)| found.end <= done).is_some() {}
        while changes.next_if(|new| new.end <= done).is_some() {}
        let mut format = TextFormat::simple(font.clone(), p.text);
        let mut end = text.len();
        if let Some(link) = links.peek() {
            if link.start <= done {
                format.color = p.accent;
                end = end.min(link.end);
            } else {
                end = end.min(link.start);
            }
        }
        if let Some(new) = changes.peek() {
            if new.start <= done {
                format.background = p.added;
                end = end.min(new.end);
            } else {
                end = end.min(new.start);
            }
        }
        if let Some((i, found)) = found.peek() {
            if found.start <= done {
                format.background = if *i == current {
                    p.found_current
                } else {
                    p.found
                };
                end = end.min(found.end);
            } else {
                end = end.min(found.start);
            }
        }
        let gap = results.next_if(|(start, _)| *start <= done);
        if let Some((start, _)) = results.peek() {
            end = end.min(*start);
        }
        if gap.is_some() {
            result_end = text[done..].find('\n').map_or(text.len(), |i| done + i);
        }
        if done < result_end {
            format.color = p.result;
            end = end.min(result_end);
        }
        job.append(&text[done..end], gap.map_or(0.0, |(_, gap)| *gap), format);
        done = end;
    }
    job
}

/// The link under the mouse. `mouse` is relative to the text.
fn link_at(text: &str, galley: &Galley, mouse: egui::Vec2) -> Option<std::ops::Range<usize>> {
    let mut characters = 0;
    for row in &galley.rows {
        if (row.min_y()..row.max_y()).contains(&mouse.y) {
            // The character itself, not the nearest place for the cursor, which could belong
            // to a link that is far away in the same line.
            let x = mouse.x - row.pos.x;
            // Positions are rounded, so there are gaps of less than a point between letters.
            let distance = |glyph: &Glyph| {
                let left = glyph.pos.x;
                (left - x).max(x - left - glyph.advance_width).max(0.0)
            };
            let glyphs = row.glyphs.iter().map(distance).enumerate();
            let nearest = glyphs.min_by(|a, b| a.1.total_cmp(&b.1));
            let (column, _) = nearest.filter(|(_, distance)| *distance < 1.0)?;
            let at = byte_offset(text, CCursor::new(characters + column));
            return links::find_all(text)
                .take_while(|link| link.start <= at)
                .find(|link| link.contains(&at));
        }
        characters += row.char_count_including_newline().0;
    }
    None
}
