//! The dialog that puts a note and the files it needs into a zip file.

use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, Ui};

use super::{
    App, Dialog, How, Next, capitalized, counted,
    view::{dialog_buttons, dialog_title, modal},
};
use crate::{
    bundle::{Bundle, Files, Parts, format_size},
    sys,
    theme::Palette,
};

pub(super) struct Zipping {
    doc: u64,
    bundle: Bundle,
    pub parts: Parts,
    /// Other notes in the bundle that are not saved.
    unsaved: Vec<String>,
    error: Option<String>,
}

impl App {
    /// Finds what the note needs, and asks what to put in.
    pub(super) fn ask_to_zip(&mut self, now: Instant) {
        self.focus_editor = true;
        self.finder.begin();
        let calc = self.notes_for_calc(self.active);
        let doc = &self.docs[self.active];
        let Some(note) = &doc.path else {
            self.notice = Some(("Save this note first to zip it".into(), now));
            return;
        };
        let bundle = Bundle::find(note, &doc.text, calc, &mut self.finder);
        let unsaved = bundle.notes.paths.iter().filter_map(|path| {
            let doc = &self.docs[self.tab_of(path)?];
            doc.is_dirty().then(|| doc.name())
        });
        self.zipping = Some(Zipping {
            doc: doc.id,
            unsaved: unsaved.collect(),
            bundle,
            parts: Parts {
                images: true,
                notes: true,
                versions: false,
            },
            error: None,
        });
        self.dialog = Some(Dialog::Zip);
    }

    pub(super) fn zip_dialog(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        now: Instant,
        frame: Option<&eframe::Frame>,
    ) {
        let index = self.zipping.as_ref().map(|zipping| zipping.doc);
        let index = self.docs.iter().position(|doc| Some(doc.id) == index);
        let (Some(zipping), Some(index)) = (&mut self.zipping, index) else {
            self.dialog = None;
            return;
        };
        let doc = &self.docs[index];
        let mut answer = None;
        let modal = modal(ctx).show(ctx, |ui| {
            dialog_title(ui, &format!("Zip {}", doc.name()));
            ui.add_space(4.0);
            let (bundle, parts) = (&zipping.bundle, &mut zipping.parts);
            let shown = *parts;
            part(ui, p, "Images", bundle.images(shown), &mut parts.images);
            part(ui, p, "Linked notes", &bundle.notes, &mut parts.notes);
            part(ui, p, "Versions", &bundle.versions, &mut parts.versions);
            let small = |text: String| RichText::new(text).size(12.5);
            if !bundle.missing.is_empty() {
                const MOST: usize = 5;
                ui.add_space(4.0);
                ui.label(small("These can't be put in:".to_owned()).color(p.alert));
                for what in bundle.missing.iter().take(MOST) {
                    ui.label(small(format!("•  {}", capitalized(what))).color(p.muted));
                }
                if let more @ 1.. = bundle.missing.len().saturating_sub(MOST) {
                    ui.label(small(format!("•  and {more} more")).color(p.muted));
                }
            }
            if parts.notes && !zipping.unsaved.is_empty() {
                let names = zipping.unsaved.join(", ");
                let text = format!("Not saved, so their last changes are not in it: {names}");
                ui.label(small(text).color(p.alert));
            }
            if let Some(error) = &zipping.error {
                ui.label(small(error.clone()).color(p.alert));
            }
            let zip = if doc.is_dirty() {
                "Save and zip"
            } else {
                "Zip it"
            };
            answer = dialog_buttons(ui, p, vec![(zip, true), ("Cancel", false)]);
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        let Some(answer) = answer else {
            return;
        };
        self.focus_editor = true;
        self.dialog = None;
        if answer {
            // Saving may ask or fail, with a dialog of its own.
            let is_saved =
                !self.docs[index].is_dirty() || self.save(index, How::Normal, Next::Stay, frame);
            if is_saved && let Some(zipping) = &mut self.zipping {
                let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
                match zipping.bundle.write(zipping.parts, &time.to_string()) {
                    Ok(path) => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        self.notice = Some((format!("Saved as {name}").into(), now));
                        if frame.is_some() {
                            sys::show_in_folder(&path); // Not in tests.
                        }
                    }
                    Err(e) => {
                        zipping.error = Some(format!("Could not make the zip file: {e}"));
                        self.dialog = Some(Dialog::Zip);
                        return;
                    }
                }
            }
        }
        self.zipping = None;
    }
}

/// A line with what a part has in it.
fn part(ui: &mut Ui, p: &Palette, name: &str, files: &Files, on: &mut bool) {
    let count = files.paths.len();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(count > 0, |ui| {
            let mut none = false;
            ui.checkbox(if count > 0 { on } else { &mut none }, name);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = match count {
                0 => "none".to_owned(),
                _ => format!("{}, {}", counted(count, "file"), format_size(files.bytes)),
            };
            ui.label(RichText::new(text).color(p.muted));
        });
    });
}
