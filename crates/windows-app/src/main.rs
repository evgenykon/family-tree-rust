#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod net;
mod photos;
mod store;
mod views;

use app::FamilyTreeApp;

const ICON_PNG: &[u8] = include_bytes!("../../../ios/FamilyTree/Assets-iOS.xcassets/AppIcon.appiconset/AppIcon-1024.png");

fn main() -> eframe::Result<()> {
    store::log_line("FTR start");

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([900.0, 600.0])
        .with_title("Родовое древо")
        .with_app_id("FamilyTree");
    if let Ok(img) = image::load_from_memory(ICON_PNG) {
        let rgba = img.to_rgba8();
        viewport = viewport.with_icon(eframe::egui::IconData {
            rgba: rgba.as_raw().clone(),
            width: rgba.width(),
            height: rgba.height(),
        });
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Родовое древо",
        options,
        Box::new(|cc| Ok(Box::new(FamilyTreeApp::new(cc)))),
    )
}
