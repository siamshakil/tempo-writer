//! Buttons in the app's own style.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Margin, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, epaint::EllipseShape, pos2, vec2,
};

use crate::{fonts, theme::Palette};

/// Places in the Windows icon font.
pub mod icon {
    pub const MENU: char = '\u{e700}';
    pub const ADD: char = '\u{e710}';
    pub const CLOSE: char = '\u{e711}';
    pub const DOWN: char = '\u{e70d}';
    pub const RIGHT: char = '\u{e76c}';
    pub const FOLDER: char = '\u{e8b7}';
    pub const UP: char = '\u{e70e}';
    pub const SEARCH: char = '\u{e721}';
    pub const RESET: char = '\u{e72c}';
    pub const FULL_SCREEN: char = '\u{e740}';
    pub const SAVE: char = '\u{e74e}';
    pub const PLAY: char = '\u{e768}';
    pub const PAUSE: char = '\u{e769}';
    pub const APPEARANCE: char = '\u{e790}';
    pub const SAVE_AS: char = '\u{e792}';
    pub const MOTION: char = '\u{ec4a}';
    pub const ZEN: char = '\u{e7b3}';
    pub const FLAG: char = '\u{e7c1}';
    pub const NEW: char = '\u{e7c3}';
    pub const OPEN: char = '\u{e8e5}';
    pub const SIDE_BY_SIDE: char = '\u{e90d}';
    pub const STACKED: char = '\u{e90e}';
    pub const PIN: char = '\u{e718}';
    pub const UNPIN: char = '\u{e77a}';
    pub const RENAME: char = '\u{e8ac}';
    pub const CLEAR: char = '\u{e75c}';
    pub const CALC: char = '\u{e8ef}';
    pub const OPEN_WITH: char = '\u{e8a7}';
    pub const ZIP: char = '\u{f012}';
    pub const VIEW: char = '\u{e7f4}';
    pub const SETTINGS: char = '\u{e713}';
    pub const HISTORY: char = '\u{e81c}';
    pub const DELETE: char = '\u{e74d}';
    pub const COPY: char = '\u{e8c8}';
}

const HEIGHT: f32 = 32.0;
const TEXT_SIZE: f32 = 13.5;
const ICON_SIZE: f32 = 14.0;
const PADDING: f32 = 10.0;
const GAP: f32 = 7.0;

/// A button with an icon, a text, or both.
pub struct UiButton<'a> {
    /// For screen readers, and shown if there is no icon font.
    name: &'a str,
    text: Option<&'a str>,
    icon: Option<char>,
    icon_after: bool,
    accent: bool,
    selected: bool,
    outlined: bool,
    min_width: f32,
    height: f32,
}

impl<'a> UiButton<'a> {
    pub fn text(text: &'a str) -> Self {
        Self {
            name: text,
            text: Some(text),
            icon: None,
            icon_after: false,
            accent: false,
            selected: false,
            outlined: false,
            min_width: 0.0,
            height: HEIGHT,
        }
    }

    pub fn icon(icon: char, name: &'a str) -> Self {
        Self {
            text: None,
            min_width: HEIGHT,
            ..Self::text(name)
        }
        .with_icon(icon)
    }

    pub fn with_icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_after(mut self) -> Self {
        self.icon_after = true;
        self
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    /// For the one most important button.
    pub fn accent(mut self) -> Self {
        self.accent = true;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// For buttons between other text, where they would look like more of it.
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn show(self, ui: &mut Ui, p: &Palette) -> Response {
        let filled = self.accent || self.selected;
        let color = if filled { p.on_accent } else { p.text };
        let icon_font = fonts::icons(ui.ctx(), ICON_SIZE);
        let icon = self.icon.zip(icon_font);
        let text = self.text.or(icon.is_none().then_some(self.name));

        let icon =
            icon.map(|(icon, font)| ui.painter().layout_no_wrap(icon.to_string(), font, color));
        let text = text.map(|text| {
            let font = if self.accent {
                fonts::semibold(ui.ctx(), TEXT_SIZE)
            } else {
                egui::FontId::proportional(TEXT_SIZE)
            };
            ui.painter().layout_no_wrap(text.to_owned(), font, color)
        });
        let mut parts: Vec<_> = icon.into_iter().chain(text).collect();
        if self.icon_after {
            parts.reverse();
        }
        let content = parts.iter().map(|g| g.size().x).sum::<f32>()
            + GAP * parts.len().saturating_sub(1) as f32;
        let padding = if self.text.is_some() {
            2.0 * PADDING
        } else {
            0.0
        };
        let size = vec2((content + padding).max(self.min_width), self.height);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let name = self.name;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let fill = if filled {
            p.accent
        } else {
            Color32::TRANSPARENT
        };
        paint_back(ui, p, &response, fill);
        if self.outlined && !filled {
            let line = Stroke::new(1.0, p.muted.gamma_multiply(0.55));
            let radius = CornerRadius::same(8);
            ui.painter()
                .rect_stroke(rect, radius, line, StrokeKind::Inside);
        }
        let mut x = rect.center().x - content / 2.0;
        for galley in parts {
            let size = galley.size();
            let at = pos2(x, rect.center().y - size.y / 2.0);
            ui.painter().galley(at, galley, color);
            x += size.x + GAP;
        }
        response
    }
}

/// Rounded background that lights up softly under the mouse.
fn paint_back(ui: &Ui, p: &Palette, response: &Response, fill: Color32) {
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let strength = if response.is_pointer_button_down_on() {
        1.8
    } else {
        hover
    };
    let radius = CornerRadius::same(8);
    let painter = ui.painter();
    painter.rect_filled(response.rect, radius, fill);
    painter.rect_filled(response.rect, radius, p.hover.gamma_multiply(strength));
    if response.has_focus() {
        let ring = Stroke::new(1.5, p.accent);
        painter.rect_stroke(response.rect, radius, ring, StrokeKind::Outside);
    }
}

/// Starts a pomodoro. Drawn by hand, as the icon font has no tomato.
pub fn tomato_button(ui: &mut Ui, p: &Palette) -> Response {
    let button = UiButton::text("").name("Pomodoro").min_width(HEIGHT);
    let response = button.show(ui, p);
    let center = response.rect.center();
    let painter = ui.painter();
    let red = Color32::from_rgb(226, 58, 44);
    painter.add(EllipseShape::filled(
        center + vec2(0.0, 1.5),
        vec2(8.0, 7.0),
        red,
    ));
    let shine = Color32::from_white_alpha(110);
    painter.add(EllipseShape::filled(
        center + vec2(-3.5, -0.5),
        vec2(1.6, 1.2),
        shine,
    ));
    let green = Stroke::new(1.8, Color32::from_rgb(66, 146, 62));
    let top = center + vec2(0.0, -4.5);
    for leaf in [
        (-4.8, 0.6),
        (-2.6, 2.8),
        (2.6, 2.8),
        (4.8, 0.6),
        (0.8, -3.6),
    ] {
        painter.line_segment([top, top + leaf.into()], green);
    }
    response
}

/// A line in a menu, with its shortcut on the right.
pub fn menu_item(ui: &mut Ui, p: &Palette, icon: char, text: &str, shortcut: &str) -> Response {
    let response = menu_row(ui, p, icon, text, shortcut);
    if response.clicked() {
        // Clicks from the keyboard don't close menus by themselves.
        ui.close();
    }
    response
}

/// A line of a menu that opens another menu next to it.
pub fn sub_menu(ui: &mut Ui, p: &Palette, icon: char, text: &str, content: impl FnOnce(&mut Ui)) {
    let response = menu_row(ui, p, icon, text, "");
    if let Some(font) = fonts::icons(ui.ctx(), 10.0) {
        let at = pos2(response.rect.right() - 15.0, response.rect.center().y);
        ui.painter()
            .text(at, Align2::CENTER_CENTER, icon::RIGHT, font, p.muted);
    }
    egui::containers::menu::SubMenu::new().show(ui, &response, |ui| {
        ui.set_width(230.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        content(ui);
    });
}

fn menu_row(ui: &mut Ui, p: &Palette, icon: char, text: &str, shortcut: &str) -> Response {
    let size = vec2(ui.available_width(), 29.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    paint_back(ui, p, &response, Color32::TRANSPARENT);
    let y = rect.center().y;
    let painter = ui.painter();
    if let Some(font) = fonts::icons(ui.ctx(), ICON_SIZE) {
        let at = pos2(rect.left() + 18.0, y);
        painter.text(at, Align2::CENTER_CENTER, icon, font, p.muted);
    }
    let font = egui::FontId::proportional(TEXT_SIZE);
    let at = pos2(rect.left() + 38.0, y);
    painter.text(at, Align2::LEFT_CENTER, text, font.clone(), p.text);
    let at = pos2(rect.right() - 10.0, y);
    painter.text(at, Align2::RIGHT_CENTER, shortcut, font, p.muted);
    response
}

/// A row of choices of which one is on. Returns whether the choice changed.
pub fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: &Palette,
    value: &mut T,
    options: &[(T, &str, &str)],
) -> bool {
    let before = *value;
    Frame::new()
        .fill(p.field)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(9.0)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(2.0);
            ui.horizontal(|ui| {
                let mut options: Vec<_> = options.iter().collect();
                if ui.layout().prefer_right_to_left() {
                    options.reverse(); // Placed from the right, so the last one goes first.
                }
                for (option, name, help) in options {
                    let button = UiButton::text(name)
                        .selected(*value == *option)
                        .height(26.0);
                    let mut response = button.show(ui, p);
                    if !help.is_empty() {
                        response = response.on_hover_text(*help);
                    }
                    if response.clicked() {
                        *value = *option;
                    }
                }
            });
        });
    *value != before
}

/// A bar or panel floating on the background.
pub fn card(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(14.0)
        .inner_margin(Margin::same(8))
}
