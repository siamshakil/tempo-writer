//! Fonts for the interface and the editor.

use std::path::{Path, PathBuf};

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use fontdb::{Database, Family, Query, Source};

/// egui's own font, which the editor uses until another is picked.
const EDITOR_DEFAULT: &str = "editor default";
const SEMIBOLD: &str = "semibold";
const ICONS: &str = "icons";

/// Fonts that come with Windows, best first.
const UI_FILES: [&str; 1] = ["segoeui.ttf"];
const SEMIBOLD_FILES: [&str; 1] = ["seguisb.ttf"];
/// Windows 11 and Windows 10. Both have the same icons at the same places.
const ICON_FILES: [&str; 2] = ["SegoeIcons.ttf", "segmdl2.ttf"];

pub struct SystemFonts {
    db: Database,
    names: Vec<String>,
}

impl SystemFonts {
    /// Reads all installed fonts, which can take a moment.
    pub fn load() -> Self {
        let mut db = Database::new();
        db.load_system_fonts();
        Self::from_database(db)
    }

    /// Reads just one file. Much faster than all fonts.
    pub fn load_file(path: &Path) -> Self {
        let mut db = Database::new();
        // If this fails, the font is not found later, which is handled there.
        let _ = db.load_font_file(path);
        Self::from_database(db)
    }

    fn from_database(db: Database) -> Self {
        let mut names: Vec<String> = db
            .faces()
            .filter_map(|face| face.families.first())
            .map(|(name, _language)| name.clone())
            .collect();
        names.sort_by_cached_key(|name| name.to_lowercase());
        names.dedup();
        Self { db, names }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Makes a font available as [`editor_family`]. Returns its file, or nothing if it is
    /// not installed.
    pub fn install(&self, ctx: &Context, name: &str) -> Option<PathBuf> {
        // The default query asks for the regular weight and upright style.
        let query = Query {
            families: &[Family::Name(name)],
            ..Default::default()
        };
        let id = self.db.query(&query)?;
        let data = self.db.with_face_data(id, |bytes, index| FontData {
            index,
            ..FontData::from_owned(bytes.to_vec())
        })?;
        let mut fonts = base();
        add_family(&mut fonts, name, Some(data));
        ctx.set_fonts(fonts);
        match self.db.face_source(id)?.0 {
            Source::File(path) | Source::SharedFile(path, _) => Some(path),
            Source::Binary(_) => None,
        }
    }
}

pub fn install_base(ctx: &Context) {
    ctx.set_fonts(base());
}

/// The interface fonts, without a picked editor font.
fn base() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    add_family(&mut fonts, EDITOR_DEFAULT, None);
    add_family(&mut fonts, SEMIBOLD, windows_font(&SEMIBOLD_FILES));
    if let Some(icons) = windows_font(&ICON_FILES) {
        fonts.font_data.insert(ICONS.to_owned(), icons.into());
        let family = FontFamily::Name(ICONS.into());
        fonts.families.insert(family, vec![ICONS.to_owned()]);
    }
    if let Some(ui) = windows_font(&UI_FILES) {
        fonts.font_data.insert("ui".to_owned(), ui.into());
        let family = fonts.families.entry(FontFamily::Proportional).or_default();
        family.insert(0, "ui".to_owned());
    }
    fonts
}

/// Adds a family that falls back to egui's fonts for characters that `data` lacks.
fn add_family(fonts: &mut FontDefinitions, name: &str, data: Option<FontData>) {
    let mut chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(data) = data {
        fonts.font_data.insert(name.to_owned(), data.into());
        chain.insert(0, name.to_owned());
    }
    fonts.families.insert(FontFamily::Name(name.into()), chain);
}

fn windows_font(files: &[&str]) -> Option<FontData> {
    let folder = PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
    let bytes = files
        .iter()
        .find_map(|file| std::fs::read(folder.join(file)).ok())?;
    Some(FontData::from_owned(bytes))
}

/// The font called `name`, or the default one if the name is empty or not installed yet.
pub fn editor(ctx: &Context, name: &str, size: f32) -> FontId {
    let name = if name.is_empty() {
        EDITOR_DEFAULT
    } else {
        name
    };
    named(ctx, name, size).unwrap_or_else(|| FontId::proportional(size))
}

pub fn semibold(ctx: &Context, size: f32) -> FontId {
    named(ctx, SEMIBOLD, size).unwrap_or_else(|| FontId::proportional(size))
}

/// Nothing if this computer has no icon font.
pub fn icons(ctx: &Context, size: f32) -> Option<FontId> {
    named(ctx, ICONS, size)
}

/// A newly installed font can only be used from the next frame on.
fn named(ctx: &Context, name: &str, size: f32) -> Option<FontId> {
    let family = FontFamily::Name(name.into());
    ctx.fonts(|f| f.definitions().families.contains_key(&family))
        .then(|| FontId::new(size, family))
}
