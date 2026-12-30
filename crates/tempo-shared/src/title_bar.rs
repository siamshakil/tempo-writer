//! Our own title bar. Windows does not allow extra buttons in the standard one.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Rect, ResizeDirection, Response, Role, Sense,
    Stroke, Ui, ViewportCommand, WidgetInfo, pos2, vec2,
};

use crate::{fonts, widgets::icon};

pub const HEIGHT: f32 = 40.0;
const BUTTON_WIDTH: f32 = 46.0;
const RESIZE_EDGE: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    Theme,
    Calc,
    Split,
    Pin,
}

/// Fills the available space. Returns which of the app's own buttons was clicked.
pub fn show(
    ui: &mut Ui,
    title: &str,
    theme_name: &str,
    is_split: bool,
    is_pinned: bool,
) -> Option<Clicked> {
    let rect = ui.max_rect();
    let maximized = is_maximized(ui);

    let bar = ui.interact(rect, Id::unique("title bar"), Sense::click_and_drag());
    if bar.double_clicked() {
        send(ui, ViewportCommand::Maximized(!maximized));
    } else if bar.drag_started_by(egui::PointerButton::Primary) {
        send(ui, ViewportCommand::StartDrag);
    }

    // From right to left.
    let mut right = rect.right();
    let mut next = || {
        right -= BUTTON_WIDTH;
        Rect::from_min_size(pos2(right, rect.top()), vec2(BUTTON_WIDTH, rect.height()))
    };

    let (close, stroke) = button(ui, next(), "Close window", true);
    let c = close.rect.center();
    for (x, y) in [(5.0, 5.0), (5.0, -5.0)] {
        ui.painter()
            .line_segment([c - vec2(x, y), c + vec2(x, y)], stroke);
    }
    if close.clicked() {
        send(ui, ViewportCommand::Close);
    }

    let name = if maximized { "Restore" } else { "Maximize" };
    let (maximize, stroke) = button(ui, next(), name, false);
    let c = maximize.rect.center();
    let square = |offset| Rect::from_center_size(c + offset, vec2(9.0, 9.0));
    let kind = egui::StrokeKind::Middle;
    if maximized {
        ui.painter()
            .rect_stroke(square(vec2(-1.5, 1.5)), 1.0, stroke, kind);
        let back = square(vec2(1.5, -1.5));
        ui.painter().line(
            vec![back.left_top(), back.right_top(), back.right_bottom()],
            stroke,
        );
    } else {
        ui.painter()
            .rect_stroke(square(vec2(0.0, 0.0)), 1.0, stroke, kind);
    }
    if maximize.clicked() {
        send(ui, ViewportCommand::Maximized(!maximized));
    }

    let (minimize, stroke) = button(ui, next(), "Minimize", false);
    let c = minimize.rect.center();
    ui.painter()
        .line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], stroke);
    if minimize.clicked() {
        send(ui, ViewportCommand::Minimized(true));
    }

    let (pin, stroke) = button(ui, next(), "Pin on top", false);
    let symbol = if is_pinned { icon::UNPIN } else { icon::PIN };
    let (symbol, font) = match fonts::icons(ui.ctx(), 14.0) {
        Some(font) => (symbol, font),
        None => ('^', FontId::proportional(18.0)),
    };
    let c = pin.rect.center();
    ui.painter()
        .text(c, Align2::CENTER_CENTER, symbol, font, stroke.color);
    let pin = pin.on_hover_text(if is_pinned {
        "Unpin (Alt+P)"
    } else {
        "Pin on top (Alt+P)"
    });

    let (split, stroke) = button(ui, next(), "Split view", false);
    let area = Rect::from_center_size(split.rect.center(), vec2(14.0, 11.0));
    ui.painter().rect_stroke(area, 1.5, stroke, kind);
    ui.painter()
        .line_segment([area.center_top(), area.center_bottom()], stroke);
    let split = split.on_hover_text(if is_split {
        "Close split view"
    } else {
        "Split view (Alt+V)"
    });

    let (theme, stroke) = button(ui, next(), "Change theme", false);
    let c = theme.rect.center();
    ui.painter().circle_filled(c, 3.5, stroke.color);
    for i in 0..8 {
        let ray = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
        ui.painter()
            .line_segment([c + ray * 5.5, c + ray * 8.0], stroke);
    }
    let theme = theme.on_hover_text(format!("Theme: {theme_name}"));

    let (calc, stroke) = button(ui, next(), "Calculate note", false);
    let (icon, font) = match fonts::icons(ui.ctx(), 15.0) {
        Some(font) => (icon::CALC, font),
        None => ('=', FontId::proportional(18.0)),
    };
    let c = calc.rect.center();
    ui.painter()
        .text(c, Align2::CENTER_CENTER, icon, font, stroke.color);
    let calc = calc.on_hover_text("Calculate (F9)");

    let text = Rect::from_min_max(rect.min + vec2(18.0, 0.0), pos2(right, rect.bottom()));
    ui.painter().with_clip_rect(text).text(
        text.left_center(),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        ui.visuals().text_color(),
    );
    if theme.clicked() {
        Some(Clicked::Theme)
    } else if split.clicked() {
        Some(Clicked::Split)
    } else if pin.clicked() {
        Some(Clicked::Pin)
    } else {
        calc.clicked().then_some(Clicked::Calc)
    }
}

fn button(ui: &Ui, rect: Rect, name: &str, danger: bool) -> (Response, Stroke) {
    let response = ui.interact(
        rect,
        Id::unique((
            "title button",
            rect.right() as i32 - ui.max_rect().right() as i32,
        )),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let mut color = ui.visuals().text_color();
    if response.hovered() {
        let fill = if danger {
            color = Color32::WHITE;
            Color32::from_rgb(196, 43, 28)
        } else {
            color = ui.visuals().strong_text_color();
            ui.visuals().widgets.hovered.weak_bg_fill
        };
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    (response, Stroke::new(1.2, color))
}

/// Lets the window be resized by its edges. Call last, so the edges win over other widgets.
pub fn resize_edges(ui: &Ui) {
    if is_maximized(ui) || is_fullscreen(ui) {
        return;
    }
    let r = ui.ctx().viewport_rect();
    let e = RESIZE_EDGE;
    let edge = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    // Corners come after the sides, so they are on top.
    for (rect, direction, cursor) in [
        (
            edge(r.left(), r.top(), r.right(), r.top() + e),
            ResizeDirection::North,
            CursorIcon::ResizeNorth,
        ),
        (
            edge(r.left(), r.bottom() - e, r.right(), r.bottom()),
            ResizeDirection::South,
            CursorIcon::ResizeSouth,
        ),
        (
            edge(r.left(), r.top(), r.left() + e, r.bottom()),
            ResizeDirection::West,
            CursorIcon::ResizeWest,
        ),
        (
            edge(r.right() - e, r.top(), r.right(), r.bottom()),
            ResizeDirection::East,
            CursorIcon::ResizeEast,
        ),
        (
            edge(r.left(), r.top(), r.left() + e, r.top() + e),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            edge(r.right() - e, r.top(), r.right(), r.top() + e),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            edge(r.left(), r.bottom() - e, r.left() + e, r.bottom()),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            edge(r.right() - e, r.bottom() - e, r.right(), r.bottom()),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
    ] {
        let id = Id::unique(("resize edge", format!("{direction:?}")));
        let response = ui.interact(rect, id, Sense::drag()).on_hover_cursor(cursor);
        if response.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
            send(ui, ViewportCommand::BeginResize(direction));
        }
    }
}

pub fn is_fullscreen(ui: &Ui) -> bool {
    ui.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

fn is_maximized(ui: &Ui) -> bool {
    ui.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn send(ui: &Ui, command: ViewportCommand) {
    ui.ctx().send_viewport_cmd(command);
}
