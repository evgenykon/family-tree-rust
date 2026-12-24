//! Шрифты с кириллицей: берём системные Segoe UI / Consolas с Windows,
//! а если их нет — остаются встроенные шрифты egui.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut have_regular = false;
    let mut have_bold = false;

    let regular = ["C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/tahoma.ttf"];
    for path in regular {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("segoe".into(), Arc::new(FontData::from_owned(bytes)));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, "segoe".into());
            }
            have_regular = true;
            break;
        }
    }
    let bold = ["C:/Windows/Fonts/segoeuib.ttf", "C:/Windows/Fonts/seguisb.ttf"];
    for path in bold {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("segoe_bold".into(), Arc::new(FontData::from_owned(bytes)));
            have_bold = true;
            break;
        }
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/consola.ttf") {
        fonts
            .font_data
            .insert("consola".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "consola".into());
        }
    }

    let mut bold_list: Vec<String> = Vec::new();
    if have_bold {
        bold_list.push("segoe_bold".into());
    }
    if have_regular {
        bold_list.push("segoe".into());
    }
    bold_list.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    fonts.families.insert(bold_family(), bold_list);

    ctx.set_fonts(fonts);

    // Размеры текста в px (SwiftUI-пункты примерно ×1.1).
    ctx.all_styles_mut(|style| {
        use egui::{FontId, TextStyle};
        style.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
        style.text_styles.insert(TextStyle::Heading, FontId::proportional(20.0));
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(9.0, 5.0);
    });
}
