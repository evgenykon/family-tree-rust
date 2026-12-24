//! Карточка персоны: шапка с фото, семья, события, заметка, фотографии.

use crate::app::*;
use crate::net::Model;
use crate::photos::{Loaded, PhotoCache};
use at5::{Event, Person};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::Path;

enum Act {
    Open(i64),
    OpenViewer(i64, Vec<i64>),
    AddPhoto,
    Replace(i64),
    Delete(i64),
    SetMainPhoto(i64),
    ToggleFav,
    AddEventPhoto(i64),
}

pub fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(Color32::from_white_alpha(12))
        .corner_radius(14)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(title).font(bold(15.5)).color(Color32::from_gray(235)));
                ui.add_space(4.0);
                add(ui);
            });
        });
}

/// Миниатюра фото в сетке: картинка cover-фит, звёздочка основной, рамка улучшенной версии.
pub fn photo_tile(
    ui: &mut egui::Ui,
    cache: &mut PhotoCache,
    path: Option<&Path>,
    size: f32,
    fallback: &str,
    star: bool,
    enhanced: bool,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(10);
    painter.rect_filled(rect, radius, Color32::from_white_alpha(18));
    let mut drew = false;
    if let Some(path) = path {
        if let Some(Loaded { texture, size: sz }) = cache.thumb(&ctx, path, 192) {
            let (iw, ih) = (sz[0] as f32, sz[1] as f32);
            if iw > 0.0 && ih > 0.0 {
                let k = (rect.width() / iw).max(rect.height() / ih);
                let dr = Rect::from_center_size(rect.center(), Vec2::new(iw * k, ih * k));
                painter.with_clip_rect(rect).image(
                    texture.id(),
                    dr,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                drew = true;
            }
        }
    }
    if !drew {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            fallback,
            egui::FontId::proportional(11.5),
            Color32::from_gray(150),
        );
    }
    if enhanced {
        painter.rect_stroke(rect, radius, Stroke::new(2.0, C_PURPLE), egui::StrokeKind::Inside);
    }
    if star {
        painter.text(
            Pos2::new(rect.left() + 13.0, rect.top() + 13.0),
            Align2::CENTER_CENTER,
            "★",
            bold(14.0),
            C_GOLD,
        );
    }
    if resp.hovered() {
        painter.rect_stroke(rect, radius, Stroke::new(1.5, Color32::from_white_alpha(150)), egui::StrokeKind::Inside);
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

impl FamilyTreeApp {
    pub fn ui_person(&mut self, ui: &mut egui::Ui) {
        let Screen::Person(pid) = self.screen else { return };
        let Some(p) = self.store.persons.get(&pid).cloned() else {
            ui.label("Персона не найдена");
            return;
        };
        let ctx = ui.ctx().clone();
        let store = &self.store;
        let cache = &mut self.cache;
        let mut acts: Vec<Act> = Vec::new();

        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_white_alpha(5))
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.add_space(6.0);
                            // ---------- шапка ----------
                            ui.horizontal(|ui| {
                                let main_doc = store.main_photo_doc(&p);
                                let path = main_doc.and_then(|d| store.main_image_url(d));
                                let enhanced = main_doc.map(|d| store.has_enhanced(d)).unwrap_or(false);
                                let resp = photo_tile(
                                    ui,
                                    cache,
                                    path.as_deref(),
                                    124.0,
                                    &initials(&p),
                                    false,
                                    enhanced,
                                );
                                if resp.clicked() {
                                    if let Some(doc) = main_doc {
                                        acts.push(Act::OpenViewer(doc, p.photos.clone()));
                                    }
                                }
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&p.display_name)
                                            .font(bold(24.0))
                                            .color(Color32::WHITE),
                                    );
                                    let ls = lifespan_text(&p);
                                    if !ls.is_empty() {
                                        ui.label(egui::RichText::new(ls).color(Color32::from_gray(180)));
                                    }
                                    if !p.alt_surname.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!("другая фамилия: {}", p.alt_surname))
                                                .small()
                                                .color(Color32::from_gray(150)),
                                        );
                                    }
                                    let badge = sex_badge(&p);
                                    if !badge.is_empty() {
                                        ui.label(egui::RichText::new(badge).small().color(Color32::from_gray(140)));
                                    }
                                    if !p.occupation.is_empty() {
                                        ui.label(egui::RichText::new(&p.occupation).color(Color32::from_gray(210)));
                                    }
                                    if let Some(bp) = p.birth_place.as_ref().filter(|s| !s.is_empty()) {
                                        ui.label(
                                            egui::RichText::new(format!("📍 род. {}", bp))
                                                .small()
                                                .color(Color32::from_gray(175)),
                                        );
                                    }
                                    if let Some(dp) = p.death_place.as_ref().filter(|s| !s.is_empty()) {
                                        ui.label(
                                            egui::RichText::new(format!("📍 ум. {}", dp))
                                                .small()
                                                .color(Color32::from_gray(175)),
                                        );
                                    }
                                    let contacts: Vec<String> = [p.phone.clone(), p.email.clone()]
                                        .into_iter()
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if !contacts.is_empty() {
                                        ui.label(
                                            egui::RichText::new(contacts.join(" · "))
                                                .small()
                                                .color(Color32::from_gray(140)),
                                        );
                                    }
                                    ui.add_space(4.0);
                                    let fav = store.is_favorite(p.id);
                                    let label = if fav { "★ В избранных" } else { "☆ В избранное" };
                                    if ui
                                        .add(egui::Button::new(
                                            egui::RichText::new(label).color(if fav { C_GOLD } else { Color32::from_gray(210) }),
                                        ))
                                        .on_hover_text("Дерево при открытии центрируется на этой персоне")
                                        .clicked()
                                    {
                                        acts.push(Act::ToggleFav);
                                    }
                                });
                                if !p.extra.is_empty() {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                        ui.vertical(|ui| {
                                            for f in &p.extra {
                                                ui.label(
                                                    egui::RichText::new(format!("{}: {}", f.label, f.value))
                                                        .small()
                                                        .color(Color32::from_gray(185)),
                                                );
                                            }
                                        });
                                    });
                                }
                            });

                            // ---------- семья ----------
                            let has_rel = p.father.is_some()
                                || p.mother.is_some()
                                || !p.siblings.is_empty()
                                || !p.spouses.is_empty()
                                || !p.children.is_empty();
                            if has_rel {
                                ui.add_space(10.0);
                                card(ui, "Семья", |ui| {
                                    let groups: [(&str, Vec<i64>); 5] = [
                                        ("Отец", p.father.into_iter().collect()),
                                        ("Мать", p.mother.into_iter().collect()),
                                        ("Супруги", p.spouses.clone()),
                                        ("Дети", p.children.clone()),
                                        ("Братья и сёстры", p.siblings.clone()),
                                    ];
                                    for (label, ids) in groups {
                                        if ids.is_empty() {
                                            continue;
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("{label}:")).color(Color32::from_gray(160)),
                                            );
                                            for id in ids {
                                                if let Some(rel) = store.persons.get(&id) {
                                                    let txt = format!("{} {}", rel.short_name(), year_of(&rel.birth));
                                                    if ui.button(txt.trim()).clicked() {
                                                        acts.push(Act::Open(id));
                                                    }
                                                }
                                            }
                                        });
                                    }
                                });
                            }

                            // ---------- события ----------
                            let mut events: Vec<Event> = p
                                .events
                                .iter()
                                .filter(|ev| {
                                    let role = ev.role.as_deref().unwrap_or("");
                                    if role == "Отец" || role == "Мать" || role == "Участник" {
                                        return false;
                                    }
                                    if ev.gedcom == "BIRT" && (role == "Женщина" || role == "Мужчина") {
                                        return false;
                                    }
                                    true
                                })
                                .cloned()
                                .collect();
                            events.sort_by(|a, b| {
                                let sa = a.date.as_ref().map(|d| d.sort).unwrap_or(i64::MAX);
                                let sb = b.date.as_ref().map(|d| d.sort).unwrap_or(i64::MAX);
                                sa.cmp(&sb).then(a.id.cmp(&b.id))
                            });
                            if !events.is_empty() {
                                ui.add_space(10.0);
                                card(ui, &format!("События ({})", events.len()), |ui| {
                                    for (idx, ev) in events.iter().enumerate() {
                                        if idx > 0 {
                                            ui.add_space(10.0);
                                        }
                                        ui.horizontal(|ui| {
                                            // таймлайн-засечка
                                            let (gr, _) = ui.allocate_exact_size(Vec2::new(16.0, 20.0), Sense::hover());
                                            let gp = ui.painter_at(gr);
                                            let c = if ev.date.is_some() { Color32::from_rgb(90, 220, 110) } else { Color32::from_gray(110) };
                                            gp.line_segment(
                                                [Pos2::new(gr.left() + 7.0, gr.top()), Pos2::new(gr.left() + 7.0, gr.bottom() + 40.0)],
                                                Stroke::new(2.0, Color32::from_white_alpha(40)),
                                            );
                                            gp.line_segment(
                                                [Pos2::new(gr.left() + if ev.date.is_some() { 1.0 } else { 3.0 }, gr.top() + 10.0), Pos2::new(gr.left() + if ev.date.is_some() { 13.0 } else { 11.0 }, gr.top() + 10.0)],
                                                Stroke::new(2.5, c),
                                            );
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new(&ev.title).font(bold(14.5)));
                                                    if let Some(d) = &ev.date {
                                                        ui.label(egui::RichText::new(&d.text).color(Color32::from_rgb(90, 220, 110)));
                                                    }
                                                    if let Some(role) = ev.role.as_ref().filter(|r| !r.is_empty()) {
                                                        ui.label(egui::RichText::new(role).small().color(Color32::from_gray(150)));
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    if !ev.photos.is_empty() {
                                                        ui.horizontal_wrapped(|ui| {
                                                            for doc in &ev.photos {
                                                                let path = store.main_image_url(*doc);
                                                                let r = photo_tile(ui, cache, path.as_deref(), 72.0, "фото", false, store.has_enhanced(*doc));
                                                                if r.clicked() {
                                                                    acts.push(Act::OpenViewer(*doc, ev.photos.clone()));
                                                                }
                                                            }
                                                        });
                                                    }
                                                    if ui
                                                        .add(egui::Button::new("＋").min_size(Vec2::splat(28.0)))
                                                        .on_hover_text("Добавить фото к событию")
                                                        .clicked()
                                                    {
                                                        acts.push(Act::AddEventPhoto(ev.id));
                                                    }
                                                    ui.vertical(|ui| {
                                                        if let Some(pl) = ev.place.as_ref().filter(|s| !s.is_empty()) {
                                                            ui.label(
                                                                egui::RichText::new(format!("📍 {pl}"))
                                                                    .small()
                                                                    .color(Color32::from_gray(175)),
                                                            );
                                                        }
                                                        if !ev.description.is_empty() {
                                                            ui.add(egui::Label::new(&ev.description).wrap());
                                                        }
                                                        for f in &ev.fields {
                                                            ui.label(
                                                                egui::RichText::new(format!("{}: {}", f.label, f.value))
                                                                    .small()
                                                                    .color(Color32::from_gray(200)),
                                                            );
                                                        }
                                                        if !ev.note.is_empty() {
                                                            ui.label(
                                                                egui::RichText::new(&ev.note)
                                                                    .small()
                                                                    .color(Color32::from_gray(165)),
                                                            );
                                                        }
                                                    });
                                                });
                                            });
                                        });
                                    }
                                });
                            }

                            // ---------- заметка ----------
                            if !p.note.is_empty() {
                                ui.add_space(10.0);
                                card(ui, "Заметка", |ui| {
                                    ui.add(egui::Label::new(&p.note).wrap());
                                });
                            }

                            // ---------- фотографии ----------
                            ui.add_space(10.0);
                            let title = if p.photos.is_empty() {
                                "Фотографии".to_string()
                            } else {
                                format!("Фотографии ({})", p.photos.len())
                            };
                            card(ui, &title, |ui| {
                                let main_doc = store.main_photo_doc(&p);
                                ui.horizontal_wrapped(|ui| {
                                    for doc_id in &p.photos {
                                        let path = store.main_image_url(*doc_id);
                                        let resp = photo_tile(
                                            ui,
                                            cache,
                                            path.as_deref(),
                                            104.0,
                                            "фото",
                                            main_doc == Some(*doc_id),
                                            store.has_enhanced(*doc_id),
                                        );
                                        if resp.clicked() {
                                            acts.push(Act::OpenViewer(*doc_id, p.photos.clone()));
                                        }
                                        let doc_id = *doc_id;
                                        resp.context_menu(|ui| {
                                            if main_doc != Some(doc_id)
                                                && ui.button("Сделать основным фото").clicked()
                                            {
                                                acts.push(Act::SetMainPhoto(doc_id));
                                                ui.close();
                                            }
                                            if ui.button("Заменить фото…").clicked() {
                                                acts.push(Act::Replace(doc_id));
                                                ui.close();
                                            }
                                            if ui.button("Удалить фото…").clicked() {
                                                acts.push(Act::Delete(doc_id));
                                                ui.close();
                                            }
                                        });
                                    }
                                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(104.0), Sense::click());
                                    let painter = ui.painter_at(r);
                                    painter.rect_filled(r, CornerRadius::same(10), Color32::from_white_alpha(14));
                                    painter.rect_stroke(
                                        r,
                                        CornerRadius::same(10),
                                        Stroke::new(1.0, Color32::from_white_alpha(40)),
                                        egui::StrokeKind::Inside,
                                    );
                                    painter.text(r.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, "＋", bold(22.0), Color32::from_gray(190));
                                    painter.text(r.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Добавить", egui::FontId::proportional(11.5), Color32::from_gray(170));
                                    if resp.hovered() {
                                        painter.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.5, Color32::from_white_alpha(140)), egui::StrokeKind::Inside);
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        acts.push(Act::AddPhoto);
                                    }
                                });
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new("Клик — открыть фото · правый клик — основное / заменить / удалить")
                                        .small()
                                        .color(Color32::from_gray(125)),
                                );
                            });
                            ui.add_space(12.0);
                        });
                    });
            });

        for act in acts {
            match act {
                Act::Open(id) => self.open_from_detail(id),
                Act::OpenViewer(doc, photos) => {
                    self.open_viewer(pid, doc, &photos);
                }
                Act::AddPhoto => {
                    if let Some(path) = pick_image("Выберите фотографию") {
                        match self.store.add_photo(13, pid, "person", &path) {
                            Ok(()) => self.show_notice("Фото добавлено"),
                            Err(e) => self.show_error(&format!("Не удалось сохранить фото: {e}")),
                        }
                    }
                }
                Act::Replace(doc) => {
                    if let Some(path) = pick_image("Выберите новое фото") {
                        match self.store.replace_photo(doc, &path) {
                            Ok(()) => self.show_notice("Фото заменено"),
                            Err(e) => self.show_error(&format!("Не удалось заменить фото: {e}")),
                        }
                    }
                }
                Act::Delete(doc) => {
                    match self.store.delete_photo(doc) {
                        Ok(()) => {
                            if self.viewer.as_ref().map(|v| v.doc_id) == Some(doc) {
                                self.viewer = None;
                            }
                            self.show_notice("Фото удалено");
                        }
                        Err(e) => self.show_error(&format!("Не удалось удалить фото: {e}")),
                    }
                }
                Act::SetMainPhoto(doc) => {
                    self.store.set_main_photo(pid, doc);
                }
                Act::ToggleFav => {
                    self.store.toggle_favorite(pid);
                    self.tree_state.fit_requested = true;
                    self.tree_state.inited = false;
                }
                Act::AddEventPhoto(ev_id) => {
                    if let Some(path) = pick_image("Выберите фотографию события") {
                        match self.store.add_photo(7, ev_id, "event", &path) {
                            Ok(()) => self.show_notice("Фото события добавлено"),
                            Err(e) => self.show_error(&format!("Не удалось сохранить фото: {e}")),
                        }
                    }
                }
            }
        }
    }
}

pub fn pick_image(title: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Изображения", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
        .pick_file()
}

#[allow(dead_code)]
fn _unused(_: &Person, _: &Model) {}
