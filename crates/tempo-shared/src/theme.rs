//! Colour themes.

use eframe::egui::{
    self, Color32, CornerRadius, Margin, Rect, Shadow, Stroke, Style, TextStyle, Ui, Visuals,
    epaint::FontColorTransferFunction, vec2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Sky,
    Sunset,
    Jade,
    Sanguine,
    Dark,
    White,
}

/// All colours of a theme.
pub struct Palette {
    pub dark: bool,
    /// Window background, from top to bottom.
    pub background: &'static [Color32],
    /// Sheet behind the text, if any. Lets the background shine through.
    pub paper: Option<Color32>,
    pub text: Color32,
    /// Less important text.
    pub muted: Color32,
    /// Bars, on top of the background.
    pub surface: Color32,
    /// Menus and dialogs.
    pub popup: Color32,
    /// Input fields.
    pub field: Color32,
    pub border: Color32,
    /// Laid over things under the mouse.
    pub hover: Color32,
    pub accent: Color32,
    /// Text on the accent colour.
    pub on_accent: Color32,
    pub alert: Color32,
    /// Search results, and the current one.
    pub found: Color32,
    pub found_current: Color32,
    /// Behind words that are new, or gone, compared with a version.
    pub added: Color32,
    pub removed: Color32,
    /// Where something is gone.
    pub removed_line: Color32,
    /// Calc's results at the right edge.
    pub result: Color32,
    /// Whether the sheet needs a line around it to stand out.
    pub outlined: bool,
}

const SKY: [Color32; 4] = [
    Color32::from_rgb(172, 200, 217),
    Color32::from_rgb(214, 227, 234),
    Color32::from_rgb(238, 233, 226),
    Color32::from_rgb(203, 215, 224),
];
/// Night blue, violet, rose, orange, and gold at the horizon.
const SUNSET: [Color32; 5] = [
    Color32::from_rgb(42, 26, 74),
    Color32::from_rgb(98, 42, 108),
    Color32::from_rgb(186, 66, 104),
    Color32::from_rgb(240, 124, 84),
    Color32::from_rgb(252, 186, 112),
];

/// Charcoal green, emerald, jade, and mint at the bottom, like green ink in water.
const JADE: [Color32; 5] = [
    Color32::from_rgb(24, 40, 37),
    Color32::from_rgb(6, 66, 54),
    Color32::from_rgb(10, 98, 78),
    Color32::from_rgb(48, 146, 118),
    Color32::from_rgb(126, 204, 176),
];

/// Blood from clotted to arterial.
const SANGUINE: [Color32; 5] = [
    Color32::from_rgb(44, 5, 18),
    Color32::from_rgb(82, 10, 28),
    Color32::from_rgb(120, 10, 32),
    Color32::from_rgb(180, 18, 42),
    Color32::from_rgb(226, 58, 52),
];

impl Theme {
    pub const ALL: [Self; 6] = [
        Self::Sky,
        Self::Sunset,
        Self::Jade,
        Self::Sanguine,
        Self::Dark,
        Self::White,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::Sunset => "Sunset",
            Self::Jade => "Jade",
            Self::Sanguine => "Sanguine",
            Self::Dark => "Dark",
            Self::White => "White",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    pub fn palette(self) -> Palette {
        let rgb = Color32::from_rgb;
        let rgba = Color32::from_rgba_unmultiplied;
        match self {
            Self::Sky => Palette {
                dark: false,
                background: &SKY,
                paper: Some(rgba(255, 255, 255, 90)),
                text: rgb(22, 28, 34),
                muted: rgb(72, 86, 98),
                surface: rgba(255, 255, 255, 160),
                popup: rgb(248, 251, 253),
                field: rgba(255, 255, 255, 190),
                border: rgba(40, 70, 95, 38),
                hover: rgba(20, 60, 95, 24),
                accent: rgb(24, 100, 164),
                on_accent: Color32::WHITE,
                alert: rgb(178, 28, 20),
                found: rgb(255, 232, 120),
                found_current: rgb(255, 165, 60),
                added: rgb(176, 232, 190),
                removed: rgb(255, 200, 196),
                removed_line: rgb(208, 60, 50),
                result: rgb(22, 28, 34),
                outlined: false,
            },
            Self::Sunset => Palette {
                dark: true,
                background: &SUNSET,
                paper: Some(rgba(34, 16, 48, 160)),
                text: rgb(255, 244, 232),
                muted: rgb(232, 206, 204),
                surface: rgba(40, 20, 52, 180),
                popup: rgb(58, 32, 70),
                field: rgba(20, 8, 30, 120),
                border: rgba(255, 214, 190, 40),
                hover: rgba(255, 224, 200, 30),
                accent: rgb(255, 158, 94),
                on_accent: rgb(54, 22, 40),
                alert: rgb(255, 170, 160),
                found: rgb(122, 62, 20),
                found_current: rgb(176, 66, 16),
                added: rgb(24, 96, 58),
                removed: rgb(128, 40, 48),
                removed_line: rgb(255, 110, 100),
                result: rgb(255, 244, 232),
                outlined: false,
            },
            // The accent is the gold of the veins in the stone.
            Self::Jade => Palette {
                dark: true,
                background: &JADE,
                paper: Some(rgba(6, 30, 27, 170)),
                text: rgb(240, 250, 244),
                muted: rgb(190, 218, 206),
                surface: rgba(6, 32, 28, 196),
                popup: rgb(16, 54, 47),
                field: rgba(2, 18, 15, 120),
                border: rgba(236, 206, 130, 52),
                hover: rgba(214, 255, 236, 28),
                accent: rgb(226, 184, 92),
                on_accent: rgb(30, 32, 14),
                alert: rgb(255, 184, 164),
                found: rgb(104, 82, 14),
                found_current: rgb(164, 84, 10),
                added: rgb(24, 96, 58),
                removed: rgb(128, 40, 48),
                removed_line: rgb(255, 110, 100),
                result: rgb(240, 250, 244),
                outlined: false,
            },
            // The accent is the blue of a horseshoe crab's blood.
            Self::Sanguine => Palette {
                dark: true,
                background: &SANGUINE,
                paper: Some(rgba(22, 3, 8, 178)),
                text: rgb(253, 238, 228),
                muted: rgb(230, 191, 184),
                surface: rgba(28, 4, 11, 204),
                popup: rgb(46, 8, 19),
                field: rgba(12, 1, 5, 130),
                border: rgba(255, 138, 122, 56),
                hover: rgba(255, 210, 200, 30),
                accent: rgb(98, 210, 228),
                on_accent: rgb(5, 34, 42),
                alert: rgb(255, 198, 110),
                found: rgb(29, 90, 104),
                found_current: rgb(10, 112, 134),
                added: rgb(24, 96, 58),
                removed: rgb(168, 28, 56),
                removed_line: rgb(255, 110, 100),
                result: rgb(242, 193, 78),
                outlined: true,
            },
            Self::Dark => Palette {
                dark: true,
                background: &[Color32::BLACK],
                paper: None,
                text: Color32::WHITE,
                muted: rgb(160, 160, 168),
                surface: rgb(22, 22, 25),
                popup: rgb(32, 32, 36),
                field: rgb(12, 12, 14),
                border: rgb(48, 48, 54),
                hover: rgba(255, 255, 255, 24),
                accent: rgb(110, 172, 255),
                on_accent: rgb(8, 20, 40),
                alert: rgb(255, 120, 110),
                found: rgb(95, 80, 0),
                found_current: rgb(172, 72, 0),
                added: rgb(24, 96, 58),
                removed: rgb(128, 40, 48),
                removed_line: rgb(255, 110, 100),
                result: Color32::WHITE,
                outlined: false,
            },
            Self::White => Palette {
                dark: false,
                background: &[Color32::WHITE],
                paper: None,
                text: Color32::BLACK,
                muted: rgb(92, 97, 107),
                surface: rgb(243, 244, 247),
                popup: Color32::WHITE,
                field: Color32::WHITE,
                border: rgb(220, 223, 229),
                hover: rgba(0, 0, 0, 16),
                accent: rgb(37, 99, 235),
                on_accent: Color32::WHITE,
                alert: rgb(190, 30, 20),
                found: rgb(255, 232, 120),
                found_current: rgb(255, 165, 60),
                added: rgb(176, 232, 190),
                removed: rgb(255, 200, 196),
                removed_line: rgb(208, 60, 50),
                result: Color32::BLACK,
                outlined: false,
            },
        }
    }

    /// Makes egui's own widgets fit the theme.
    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        ctx.set_theme(if p.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        ctx.all_styles_mut(|style| {
            style.visuals = visuals(&p);
            spacing(style);
        });
    }

    pub fn paint_background(self, ui: &Ui, rect: Rect) {
        paint_gradient(ui, rect, self.palette().background);
    }
}

fn visuals(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    // How the edges of letters are blended must suit the text colour, or they look jagged.
    v.text_options.color_transfer_function = if p.dark {
        FontColorTransferFunction::DARK_MODE_DEFAULT
    } else {
        FontColorTransferFunction::LIGHT_MODE_DEFAULT
    };
    v.weak_text_color = Some(p.muted);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = p.popup;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    v.window_shadow = Shadow {
        offset: [0, 12],
        blur: 36,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 120 } else { 50 }),
    };
    v.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 100 } else { 36 }),
    };
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.selection.bg_fill = p.accent.gamma_multiply(0.38);
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.widgets.noninteractive.fg_stroke.color = p.text;
    v.widgets.noninteractive.bg_stroke.color = p.border;
    for (widget, fill, border) in [
        (&mut v.widgets.inactive, p.hover, p.border),
        (
            &mut v.widgets.hovered,
            p.hover.gamma_multiply(1.6),
            p.border,
        ),
        (&mut v.widgets.active, p.hover.gamma_multiply(2.2), p.accent),
        (&mut v.widgets.open, p.hover, p.border),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, border);
        widget.fg_stroke.color = p.text;
        widget.corner_radius = CornerRadius::same(8);
        widget.expansion = 0.0;
    }
    v
}

fn spacing(style: &mut Style) {
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.window_margin = Margin::same(18);
    for (name, size) in [
        (TextStyle::Body, 13.5),
        (TextStyle::Button, 13.5),
        (TextStyle::Small, 11.5),
        (TextStyle::Heading, 19.0),
    ] {
        if let Some(font) = style.text_styles.get_mut(&name) {
            font.size = size;
        }
    }
}

/// Also used for the small theme previews.
pub fn paint_gradient(ui: &Ui, rect: Rect, colors: &[Color32]) {
    if let [color] = colors {
        ui.painter().rect_filled(rect, 0.0, *color);
        return;
    }
    let mut mesh = egui::Mesh::default();
    for (i, color) in colors.iter().enumerate() {
        let y = egui::lerp(rect.y_range(), i as f32 / (colors.len() - 1) as f32);
        mesh.colored_vertex(egui::pos2(rect.left(), y), *color);
        mesh.colored_vertex(egui::pos2(rect.right(), y), *color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    ui.painter().add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let channel = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// 4.5 is the usual minimum for readable text (WCAG AA).
    #[test]
    fn text_is_readable_everywhere_in_every_theme() {
        for theme in Theme::ALL {
            let p = theme.palette();
            let check = |what: &str, text: Color32, back: Color32| {
                let ratio = contrast(text, back);
                assert!(ratio >= 4.5, "{}: {what} is {ratio:.2}", theme.name());
            };
            for back in p.background {
                let paper = p.paper.map_or(*back, |paper| back.blend(paper));
                check("text", p.text, paper);
                check("results", p.result, paper);
                check("line numbers", p.muted, paper);
                let bar = back.blend(p.surface);
                check("text on bar", p.text, bar);
                check("muted text on bar", p.muted, bar);
                check("alert on bar", p.alert, bar);
                check("text in field", p.text, bar.blend(p.field));
            }
            check("title", p.text, p.background[0]);
            check("text in popup", p.text, p.popup);
            check("muted text in popup", p.muted, p.popup);
            check("accent button", p.on_accent, p.accent);
            check("found text", p.text, p.found);
            check("current found text", p.text, p.found_current);
        }
    }

    #[test]
    fn cycles_through_all_themes() {
        let mut theme = Theme::default();
        for expected in [
            Theme::Sunset,
            Theme::Jade,
            Theme::Sanguine,
            Theme::Dark,
            Theme::White,
            Theme::Sky,
        ] {
            theme = theme.next();
            assert_eq!(theme, expected);
            assert_eq!(Theme::from_name(theme.name()), Some(theme));
        }
    }
}
