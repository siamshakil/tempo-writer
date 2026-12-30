// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bundle;
mod cursor;
mod document;
mod search;
mod tree;

use eframe::egui;
// The parts that Blood Sheet uses too. Named here, so that `crate::calc` works everywhere.
use tempo_shared::{
    calc, diff, file, fonts, links, motion, picture, recovery, scroll, sys, theme, timer,
    title_bar, versions, widgets,
};

/// Also the name of the settings folder, so changing it would lose people's settings.
const APP_NAME: &str = "Tempo Write";

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the bundled icon is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 740.0])
            .with_min_inner_size(app::MIN_SIZE)
            // The app draws its own title bar.
            .with_decorations(false)
            .with_icon(icon),
        ..Default::default()
    };
    // Files passed on the command line are opened, so "Open with" works.
    let files = std::env::args_os().skip(1).map(Into::into).collect();
    let recovery_dir = eframe::storage_dir(APP_NAME).map(|dir| dir.join("recovery"));
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            Ok(Box::new(app::App::new(
                files,
                cc.storage,
                recovery_dir.as_deref(),
            )))
        }),
    )
}
