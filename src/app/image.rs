//! The preview of an image under the mouse, and the pane that shows one next to the text.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CursorIcon, FontId, Id, Key, Label, Layout, Margin,
    Rect, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, text::CCursorRange, vec2,
};

use super::{
    App, Dialog, Direction, Split, capitalized, cursor_at,
    view::{EDGE, dialog_buttons, dialog_title, modal},
};
use crate::{
    document::checked_name,
    links,
    picture::{self, Picture},
    sys,
    theme::Palette,
    widgets::{UiButton, icon},
};

/// How long the mouse rests on a link before the preview appears, in seconds.
const DELAY: f64 = 0.3;
const PREVIEW_SIZE: Vec2 = vec2(380.0, 280.0);
const MAX_ZOOM: f32 = 16.0;

/// The image next to the text.
pub(super) struct ImagePane {
    pub path: PathBuf,
    /// Where it is if there is no split view. `other` has no meaning here.
    pub layout: Split,
    /// Size on screen compared to the file, or None to fit the pane.
    pub zoom: Option<f32>,
    /// From the middle of the pane to the middle of the image.
    pub offset: Vec2,
}

/// A link to an image that the mouse is on.
pub(super) struct Hovered {
    pub doc: u64,
    pub link: String,
    /// The row of text with the mouse, from the start of the link.
    pub row: Rect,
}

pub(super) struct Preview {
    hovered: Hovered,
    since: f64,
    /// The file, once the preview is shown, or why there is none.
    pub found: Option<Result<PathBuf, String>>,
    area: Rect,
}

/// These have a meaning in links.
const NOT_IN_LINKS: [char; 5] = ['[', ']', '#', '|', '^'];

/// A pasted image that is being named.
pub(super) struct Pasted {
    /// The document it goes into.
    doc: u64,
    picture: Arc<ColorImage>,
    folder: PathBuf,
    /// The note's name.
    stem: String,
    /// What has been typed. Starts as the note's name and "-".
    pub text: String,
    /// The note's name, the date and the time.
    pub default: String,
    pub error: Option<String>,
    /// Set until the text box has the keyboard.
    focus: bool,
}

#[derive(Clone, Copy)]
enum Naming {
    Confirm,
    Cancel,
    Default,
}

impl App {
    /// The two panes on screen: two notes, or a note and an image.
    pub(super) fn layout(&self) -> Option<Split> {
        let image = self.image.as_ref().map(|image| image.layout);
        let versions = self.versions.as_ref().map(|versions| versions.layout);
        self.split.or(image).or(versions)
    }

    pub(super) fn layout_mut(&mut self) -> Option<&mut Split> {
        let image = self.image.as_mut().map(|image| &mut image.layout);
        let versions = self.versions.as_mut().map(|versions| &mut versions.layout);
        self.split.as_mut().or(image).or(versions)
    }

    /// Shows the image a link leads to, in the place of the last one.
    pub(super) fn open_image(&mut self, id: u64, link: &str, now: Instant) {
        self.finder.begin();
        let doc = self.docs.iter().find(|d| d.id == id);
        let path = doc.and_then(|d| d.path.as_deref());
        match self.finder.find_image(path, link) {
            Ok(path) => self.show_image(path, now),
            Err(e) => self.notice = Some((capitalized(&e.to_string()).into(), now)),
        }
    }

    /// Asks for a name for a pasted image.
    pub(super) fn paste_image(&mut self, picture: Arc<ColorImage>, now: Instant) {
        self.focus_editor = true;
        let doc = &self.docs[self.active];
        let Some(note) = doc.path.clone() else {
            self.notice = Some(("Save this note first to paste images".into(), now));
            return;
        };
        if picture.pixels().iter().all(|color| color.a() == 0) {
            self.notice = Some(("The copied image is empty".into(), now));
            return;
        }
        let stem = note.file_stem().unwrap_or_default().to_string_lossy();
        // Some signs can't be in a link.
        let stem = stem.replace(NOT_IN_LINKS, "_");
        self.pasted = Some(Pasted {
            doc: doc.id,
            picture,
            folder: note.with_file_name(format!("{stem}{}", links::ASSETS)),
            text: format!("{stem}-"),
            default: format!("{stem}-{}", chrono::Local::now().format("%Y-%m-%d-%H%M%S")),
            stem,
            error: None,
            focus: true,
        });
        self.dialog = Some(Dialog::NameImage);
    }

    /// The dialog for the name of a pasted image.
    pub(super) fn name_image(&mut self, ctx: &egui::Context, p: &Palette, now: Instant) {
        let Some(pasted) = &mut self.pasted else {
            self.dialog = None;
            return;
        };
        let mut answer = None;
        let modal = modal(ctx).show(ctx, |ui| {
            dialog_title(ui, "Name this image");
            ui.add_space(4.0);
            let id = Id::unique("image name");
            let output = TextEdit::singleline(&mut pasted.text)
                .id(id)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 7))
                .show(ui);
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label("Image name"));
            let response = output.response.response;
            if std::mem::take(&mut pasted.focus) {
                response.request_focus();
                // To go on after the note's name.
                let end = CCursorRange::one(cursor_at(&pasted.text, pasted.text.len()));
                let mut state = output.state;
                state.cursor.set_char_range(Some(end));
                state.store(ui.ctx(), id);
            } else if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(Naming::Confirm);
            }
            if response.changed() {
                pasted.error = None;
            }
            let (text, color) = match &pasted.error {
                Some(error) => (error.clone(), p.alert),
                None => (format!("Default: {}.jpg", pasted.default), p.muted),
            };
            ui.label(RichText::new(text).size(12.5).color(color));
            let buttons = vec![
                ("Confirm", Naming::Confirm),
                ("Cancel", Naming::Cancel),
                ("Default", Naming::Default),
            ];
            answer = dialog_buttons(ui, p, buttons).or(answer);
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(Naming::Cancel);
        }
        let saved = match answer {
            None => return,
            Some(Naming::Cancel) => None,
            Some(Naming::Default) => Some(pasted.save_as_default()),
            Some(Naming::Confirm) => Some(pasted.save_as_typed()),
        };
        match saved {
            Some(Err(error)) => {
                pasted.error = Some(error);
                pasted.focus = true;
                ctx.request_repaint();
                return;
            }
            Some(Ok(path)) => self.link_pasted(ctx, &path, now),
            None => {}
        }
        self.pasted = None;
        self.dialog = None;
        self.focus_editor = true;
    }

    /// Writes the link to a pasted image at the cursor.
    fn link_pasted(&mut self, ctx: &egui::Context, path: &Path, now: Instant) {
        let doc = &self.docs[self.active];
        let (Some(note), Some(pasted)) = (doc.path.clone(), &self.pasted) else {
            return;
        };
        if doc.id != pasted.doc {
            return;
        }
        self.finder.added(path);
        let name = file_name(path);
        let link = self.finder.link_to(&note, path);
        let link = link.unwrap_or_else(|| name.clone());
        self.insert(ctx, &format!("![[{link}]]"));
        self.notice = Some((format!("Image saved as {name}").into(), now));
    }

    fn show_image(&mut self, path: PathBuf, now: Instant) {
        self.focus_editor = true;
        self.preview = None;
        self.preview_waits = true;
        if self.zen {
            self.notice = Some(("Leave zen mode to open images".into(), now));
            return;
        }
        let layout = self.layout().unwrap_or(Split {
            direction: Direction::SideBySide,
            other: 0,
            second: false,
            ratio: 0.5,
        });
        self.versions = None;
        self.image = Some(ImagePane {
            path,
            layout,
            zoom: None,
            offset: Vec2::ZERO,
        });
    }

    pub(super) fn close_image(&mut self) {
        self.image = None;
        self.focus_editor = true;
    }

    /// Shows a preview when the mouse rests on a link to an image. It stays while the mouse is
    /// on it, and goes away when something else happens.
    pub(super) fn image_preview(&mut self, ui: &Ui, p: &Palette, now: Instant) {
        let hovered = self.hovered.take();
        let (time, mouse, moved, busy) = ui.input(|i| {
            let mouse = i.pointer.hover_pos();
            let busy = i.pointer.any_down()
                || i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key { pressed: true, .. }
                            | egui::Event::Text(_)
                            | egui::Event::Ime(_)
                            | egui::Event::MouseWheel { .. }
                    )
                });
            (i.time, mouse, i.pointer.delta() != Vec2::ZERO, busy)
        });
        let is_on = |area: Rect| mouse.is_some_and(|mouse| area.contains(mouse));
        let on_preview = self.preview.as_ref().is_some_and(|p| is_on(p.area));
        if busy && !on_preview {
            // After typing next to a resting mouse, it only comes back once the mouse moves.
            self.preview = None;
            self.preview_waits = true;
            return;
        }
        if moved {
            self.preview_waits = false;
        }
        let same = |preview: &Preview, hovered: &Hovered| {
            preview.hovered.doc == hovered.doc && preview.hovered.link == hovered.link
        };
        match (&mut self.preview, hovered) {
            (Some(_), _) if on_preview => {}
            (Some(preview), Some(hovered)) if same(preview, &hovered) => {
                preview.hovered = hovered;
            }
            (_, Some(hovered)) if !self.preview_waits => {
                self.preview = Some(Preview {
                    hovered,
                    since: time,
                    found: None,
                    area: Rect::NOTHING,
                });
            }
            // On the way from the link to the preview, there is a small gap.
            (Some(preview), None) if is_on(preview.area.expand(8.0)) => {}
            _ => self.preview = None,
        }
        let Some(preview) = &mut self.preview else {
            return;
        };
        let rest = preview.since + DELAY - time;
        if rest > 0.0 {
            let rest = std::time::Duration::from_secs_f64(rest);
            ui.ctx().request_repaint_after(rest);
            return;
        }
        if preview.found.is_none() {
            let doc = self.docs.iter().find(|d| d.id == preview.hovered.doc);
            let from = doc.and_then(|d| d.path.as_deref());
            self.finder.begin();
            let found = self.finder.find_image(from, &preview.hovered.link);
            if let Ok(path) = &found {
                self.pictures.request(ui.ctx(), path);
            }
            preview.found = Some(found.map_err(|e| capitalized(&e.to_string())));
        }
        let shown = match preview.found.clone() {
            Some(Ok(path)) => match self.pictures.get(ui.ctx(), &path) {
                Some(Ok(picture)) => Ok((path, picture)),
                Some(Err(e)) => Err(format!("Could not show this image: {e}")),
                None => Err("Loading…".to_owned()),
            },
            Some(Err(e)) => Err(e),
            None => return,
        };
        if preview_box(ui, p, preview, &shown)
            && let Ok((path, _)) = shown
        {
            self.show_image(path, now);
        }
    }

    /// The image next to the text. The wheel zooms, and dragging moves it.
    pub(super) fn image_pane(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(image) = &mut self.image else {
            return;
        };
        if ui.input(|i| i.events.contains(&egui::Event::WindowFocused(true))) {
            // Another program may have changed it.
            self.pictures.request(ui.ctx(), &image.path);
        }
        let picture = self.pictures.get(ui.ctx(), &image.path);
        let rect = ui.max_rect();
        let size = vec2(rect.width() - 2.0 * f32::from(EDGE), rect.height() - 8.0);
        let paper = Rect::from_center_size(rect.center(), size);
        if let Some(color) = p.paper {
            ui.painter().rect_filled(paper, 14.0, color);
            super::view::paper_outline(ui, paper, p);
        }
        let mut body = paper.shrink(12.0);
        body.min.y += 28.0;
        let name = file_name(&image.path);
        let points = ui.ctx().pixels_per_point();
        let fit = |picture: &Picture| {
            let size = picture.size / points;
            (body.width() / size.x).min(body.height() / size.y).min(1.0)
        };

        let id = Id::unique("image pane");
        let response = ui.interact(body, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Image: {name}")));
        let painter = ui.painter().with_clip_rect(body);
        match &picture {
            Some(Ok(picture)) => {
                let fit = fit(picture);
                let mut zoom = image.zoom.unwrap_or(fit);
                if let Some(mouse) = response.hover_pos() {
                    let factor =
                        ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta.y / 250.0).exp());
                    if factor != 1.0 {
                        let new = (zoom * factor).clamp(fit, MAX_ZOOM);
                        // What is under the mouse stays there.
                        let mouse = mouse - body.center();
                        image.offset = (image.offset - mouse) * (new / zoom) + mouse;
                        image.zoom = (new > fit).then_some(new);
                        zoom = new;
                    }
                }
                if response.dragged() {
                    image.offset += response.drag_delta();
                }
                if response.double_clicked() {
                    image.zoom = None;
                    zoom = fit;
                }
                let size = picture.size / points * zoom;
                // Its edges don't come further in than the pane's.
                let room = ((size - body.size()) / 2.0).max(Vec2::ZERO);
                image.offset = image.offset.clamp(-room, room);
                let place = Rect::from_center_size(body.center() + image.offset, size);
                paint(&painter, picture, place);
                if room != Vec2::ZERO {
                    response.clone().on_hover_and_drag_cursor(CursorIcon::Grab);
                }
            }
            other => {
                let text = match other {
                    Some(Err(e)) => format!("Could not show this image: {e}"),
                    _ => "Loading…".to_owned(),
                };
                let font = FontId::proportional(14.0);
                let text = painter.layout(text, font, p.muted, body.width() - 20.0);
                let at = body.center() - text.size() / 2.0;
                painter.galley(at, text, p.muted);
            }
        }
        if response.clicked() || response.drag_stopped() {
            self.focus_editor = true; // To go on writing.
        }

        let mut close = false;
        let head = Rect::from_min_max(
            paper.min + vec2(14.0, 4.0),
            pos2(paper.right() - 6.0, body.top() - 4.0),
        );
        let layout = Layout::right_to_left(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(head).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let button = |symbol, name| UiButton::icon(symbol, name).height(26.0);
            close = button(icon::CLOSE, "Close image").show(ui, p).clicked();
            let open = button(icon::OPEN_WITH, "Open in the image viewer").show(ui, p);
            let open = open.on_hover_text("Open in the image viewer");
            if open.clicked() && !sys::open_file(&image.path) {
                let text = "Windows could not open this image";
                self.notice = Some((text.into(), Instant::now()));
            }
            if let Some(Ok(picture)) = &picture {
                let percent = image.zoom.unwrap_or_else(|| fit(picture)) * 100.0;
                let text = format!("{percent:.0}%");
                ui.label(RichText::new(text).size(12.5).color(p.muted));
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let name = RichText::new(&name).size(12.5).color(p.muted);
                ui.add(Label::new(name).truncate());
            });
        });
        if close {
            self.close_image();
        }
    }
}

impl Pasted {
    /// Without anything typed after the note's name, this is the default name.
    fn save_as_typed(&self) -> Result<PathBuf, String> {
        let name = self.text.trim();
        // It is always a JPG.
        let name = match name.rsplit_once('.') {
            Some((stem, _)) if picture::is_picture(name) => stem,
            _ => name,
        };
        if name.is_empty() || name.trim_end_matches('-') == self.stem {
            return self.save_as_default();
        }
        if name.contains(NOT_IN_LINKS) {
            return Err("The name can't contain any of these: [ ] # ^ |".to_owned());
        }
        let name = checked_name(name, "").map_err(|e| e.to_string())?;
        self.save(&name).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => format!("There is already an image named {name}.jpg."),
            _ => format!("Could not save it: {e}"),
        })
    }

    /// If the name is taken, it gets a number.
    fn save_as_default(&self) -> Result<PathBuf, String> {
        let mut name = self.default.clone();
        let mut number = 1;
        loop {
            match self.save(&name) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    number += 1;
                    name = format!("{}-{number}", self.default);
                }
                result => return result.map_err(|e| format!("Could not save it: {e}")),
            }
        }
    }

    fn save(&self, name: &str) -> io::Result<PathBuf> {
        let path = self.folder.join(format!("{name}.jpg"));
        // Looks first, as making the JPG takes longer.
        if path.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !self.folder.is_dir() {
            fs::create_dir_all(&self.folder).map_err(io::Error::other)?;
        }
        picture::save_jpg(&self.picture, &path).map(|()| path)
    }
}

/// Draws the preview, and returns whether it was clicked.
fn preview_box(
    ui: &Ui,
    p: &Palette,
    preview: &mut Preview,
    shown: &Result<(PathBuf, Picture), String>,
) -> bool {
    const PADDING: f32 = 8.0;
    const CAPTION: f32 = 24.0;
    let font = FontId::proportional(12.5);
    let window = ui.ctx().content_rect();
    let painter = ui.painter();
    let (image, caption) = match shown {
        Ok((path, picture)) => {
            let size = picture.size / ui.ctx().pixels_per_point();
            let most = PREVIEW_SIZE.min(window.size() * 0.45);
            let size = size * (most.x / size.x).min(most.y / size.y).min(1.0);
            let Vec2 { x, y } = picture.size;
            (size, format!("{}  {x} × {y}", file_name(path)))
        }
        Err(text) => (Vec2::ZERO, text.clone()),
    };
    // A long name is cut off, but a message is shown whole.
    let mut job = egui::text::LayoutJob::simple(caption.clone(), font, p.muted, PREVIEW_SIZE.x);
    job.wrap.max_rows = if shown.is_ok() { 1 } else { 5 };
    let text = painter.layout_job(job);
    let width = image.x.max(text.size().x) + 2.0 * PADDING;
    let below = if shown.is_ok() {
        image.y + PADDING
    } else {
        0.0
    };
    let size = vec2(width, below + CAPTION.max(text.size().y + 12.0));

    let row = preview.hovered.row;
    let left = row.left().min(window.right() - size.x - 8.0).max(8.0);
    let top = if row.bottom() + 4.0 + size.y < window.bottom() {
        row.bottom() + 4.0
    } else {
        (row.top() - 4.0 - size.y).max(4.0)
    };
    preview.area = Rect::from_min_size(pos2(left, top), size);
    let area = egui::Area::new(Id::unique("image preview"))
        .order(egui::Order::Foreground)
        .fixed_pos(preview.area.min);
    let clicked = area.show(ui.ctx(), |ui| {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let name = format!("Preview: {caption}");
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        let border = if response.hovered() && shown.is_ok() {
            p.accent
        } else {
            p.border
        };
        let stroke = Stroke::new(1.0, border);
        ui.painter()
            .rect(rect, 10.0, p.popup, stroke, StrokeKind::Inside);
        if let Ok((_, picture)) = shown {
            let center = pos2(rect.center().x, rect.top() + PADDING + image.y / 2.0);
            paint(ui.painter(), picture, Rect::from_center_size(center, image));
        }
        let middle = (rect.top() + below + rect.bottom()) / 2.0;
        let at = Align2::LEFT_CENTER
            .anchor_size(pos2(rect.left() + PADDING, middle), text.size())
            .min;
        ui.painter().galley(at, text, p.muted);
        let response = if shown.is_ok() {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        response.clicked()
    });
    clicked.inner
}

fn paint(painter: &egui::Painter, picture: &Picture, place: Rect) {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(picture.texture.id(), place, whole, Color32::WHITE);
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Whether a link leads to an image, so it is shown instead of opened as a note.
pub(super) fn is_image(link: &str) -> bool {
    links::image_name(link).is_some()
}
