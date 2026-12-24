//! Полноэкранный просмотр фото: зум/сдвиг, версии (оригинал + улучшенные),
//! выбор основной версии, замена/добавление/удаление, ИИ-улучшение через OpenRouter.

use crate::app::*;
use crate::net;
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::PathBuf;

enum VAct {
    Close,
    SetMain(Option<PathBuf>),
    AddVersion,
    Replace,
    Delete,
    SaveAs,
    Generate(String),
    SetVersion(usize),
    PrevPhoto,
    NextPhoto,
}

impl FamilyTreeApp {
    pub fn ui_viewer(&mut self, ctx: &egui::Context) {
        let Some(mut v) = self.viewer.take() else { return };
        let screen = ctx.content_rect();
        let mut acts: Vec<VAct> = Vec::new();
        let mut close = false;

        let keys_ok = !v.prompt_open && !v.confirm_delete;
        if keys_ok {
            ctx.input(|i| {
                if i.key_pressed(egui::Key::Escape) {
                    close = true;
                }
                if i.key_pressed(egui::Key::ArrowLeft) {
                    acts.push(VAct::PrevPhoto);
                }
                if i.key_pressed(egui::Key::ArrowRight) {
                    acts.push(VAct::NextPhoto);
                }
            });
        }

        egui::Window::new("photo_viewer_window")
            .title_bar(false)
            .movable(false)
            .resizable(false)
            .collapsible(false)
            .fixed_pos(screen.min)
            .fixed_size(screen.size())
            .order(egui::Order::Foreground)
            .frame(egui::Frame::new().fill(Color32::from_rgb(10, 10, 12)).inner_margin(egui::Margin::same(10)))
            .show(ctx, |ui| {
                ui.set_min_size(screen.size() - Vec2::splat(20.0));
                let doc_id = v.doc_id;
                let enhanced = self.store.enhanced_urls(doc_id);
                if v.version_index > enhanced.len() {
                    v.version_index = enhanced.len();
                }
                let current_url: Option<PathBuf> = if v.version_index == 0 {
                    self.store.photo_url(doc_id)
                } else {
                    enhanced.get(v.version_index - 1).cloned()
                };
                let viewing_enhanced = v.version_index > 0;
                let enhancing = self.enhancing_doc == Some(doc_id);

                // ---------- верхняя панель кнопок ----------
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    let pos_in_list = v.photos.iter().position(|d| *d == doc_id);
                    let can_prev = pos_in_list.map(|i| i > 0).unwrap_or(false);
                    let can_next = pos_in_list.map(|i| i + 1 < v.photos.len()).unwrap_or(false);
                    if ui.add_enabled(can_prev, egui::Button::new("‹")).on_hover_text("Предыдущее фото").clicked() {
                        acts.push(VAct::PrevPhoto);
                    }
                    if ui.add_enabled(can_next, egui::Button::new("›")).on_hover_text("Следующее фото").clicked() {
                        acts.push(VAct::NextPhoto);
                    }
                    if let Some(p) = self.store.persons.get(&v.person_id) {
                        ui.label(egui::RichText::new(p.short_name()).font(bold(15.0)).color(Color32::from_gray(230)));
                    }
                    if viewing_enhanced {
                        ui.label(egui::RichText::new("· улучшенная версия").color(C_PURPLE));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("✕").on_hover_text("Закрыть (Esc)").clicked() {
                            acts.push(VAct::Close);
                        }
                        if current_url.is_some() && ui.button("💾").on_hover_text("Сохранить фото на диск").clicked() {
                            acts.push(VAct::SaveAs);
                        }
                        if current_url.is_some() {
                            if ui.button("🗑").on_hover_text("Удалить фото").clicked() {
                                v.confirm_delete = true;
                            }
                        }
                        if current_url.is_some() && !enhancing && ui.button("✎").on_hover_text("Заменить фото (файл в .files, имя сохраняется)").clicked() {
                            acts.push(VAct::Replace);
                        }
                        if current_url.is_some() && !enhancing && ui.button("＋ Версия…").on_hover_text("Добавить ещё одну версию фото с диска").clicked() {
                            acts.push(VAct::AddVersion);
                        }
                        if current_url.is_some() && !enhancing {
                            if ui.add(egui::Button::new(egui::RichText::new("✨ Улучшить (ИИ)").color(Color32::from_rgb(215, 190, 255)))).clicked() {
                                v.prompt = net::DEFAULT_ENHANCE_PROMPT.to_string();
                                v.prompt_open = true;
                            }
                        }
                        if let Some(url) = current_url.as_deref() {
                            let is_main = self.store.is_main_version(doc_id, url);
                            let txt = if is_main { "★ Основная" } else { "☆ Основная" };
                            let mut btn = egui::Button::new(egui::RichText::new(txt).color(if is_main { C_GOLD } else { Color32::from_gray(225) }));
                            if is_main {
                                btn = btn.selected(true);
                            }
                            if ui.add_enabled(!is_main, btn).clicked() {
                                if viewing_enhanced {
                                    acts.push(VAct::SetMain(Some(url.to_path_buf())));
                                } else {
                                    acts.push(VAct::SetMain(None));
                                }
                            }
                        }
                    });
                });

                // ---------- изображение ----------
                let bottom_h = if enhanced.is_empty() { 14.0 } else { 52.0 };
                let avail = ui.available_size();
                let img_size = Vec2::new(avail.x, (avail.y - bottom_h).max(100.0));
                let (rect, resp) = ui.allocate_exact_size(img_size, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, Color32::from_black_alpha(200));

                // ввод: зум/панорама
                if resp.dragged() {
                    v.pan += resp.drag_delta();
                }
                if resp.double_clicked() {
                    v.zoom = 1.0;
                    v.pan = Vec2::ZERO;
                }
                if let Some(ptr) = resp.hover_pos() {
                    let (scroll, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                    let factor = if (zoom_delta - 1.0).abs() > 1e-4 {
                        zoom_delta
                    } else if scroll.abs() > 0.01 {
                        (scroll * 0.0015).exp()
                    } else {
                        1.0
                    };
                    if (factor - 1.0).abs() > 1e-4 {
                        let old = v.zoom;
                        let new = (old * factor).clamp(0.2, 10.0);
                        let center = rect.center();
                        let rel = ptr - center - v.pan;
                        v.pan = ptr - center - rel * (new / old);
                        v.zoom = new;
                    }
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }

                let mut drawn = false;
                if let Some(url) = current_url.as_deref() {
                    if let Some(loaded) = self.cache.full(ui.ctx(), url, 2048) {
                        let (iw, ih) = (loaded.size[0] as f32, loaded.size[1] as f32);
                        if iw > 0.0 && ih > 0.0 {
                            let fit = ((rect.width() * 0.9) / iw).min((rect.height() * 0.9) / ih);
                            let (dw, dh) = (iw * fit * v.zoom, ih * fit * v.zoom);
                            let dr = Rect::from_center_size(rect.center() + v.pan, Vec2::new(dw, dh));
                            painter.image(
                                loaded.texture.id(),
                                dr,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            if viewing_enhanced {
                                painter.rect_stroke(
                                    dr,
                                    CornerRadius::same(8),
                                    Stroke::new(4.0, C_PURPLE),
                                    egui::StrokeKind::Outside,
                                );
                            }
                            drawn = true;
                        }
                    }
                }
                if !drawn {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "Фото не найдено в папке .files",
                        egui::FontId::proportional(16.0),
                        Color32::from_gray(170),
                    );
                }
                if (v.zoom - 1.0).abs() > 0.01 || v.pan.length() > 1.0 {
                    painter.text(
                        rect.right_bottom() + Vec2::new(-14.0, -12.0),
                        Align2::RIGHT_BOTTOM,
                        format!("{:.0}% · двойной клик — сброс", v.zoom * 100.0),
                        egui::FontId::proportional(11.0),
                        Color32::from_gray(150),
                    );
                }

                // индикатор ИИ-улучшения
                if enhancing {
                    let r = Rect::from_center_size(rect.center(), Vec2::new(300.0, 110.0));
                    let p = ui.painter_at(r);
                    p.rect_filled(r, CornerRadius::same(14), Color32::from_black_alpha(190));
                    p.text(r.center() - Vec2::new(0.0, 30.0), Align2::CENTER_CENTER, "◌", bold(34.0), Color32::WHITE);
                    p.text(r.center() + Vec2::new(0.0, 4.0), Align2::CENTER_CENTER, "Улучшаю фото…", egui::FontId::proportional(15.0), Color32::WHITE);
                    let model = if self.store.cfg.image_model.is_empty() { "—".to_string() } else { self.store.cfg.image_model.clone() };
                    p.text(r.center() + Vec2::new(0.0, 26.0), Align2::CENTER_CENTER, format!("Модель: {model}"), egui::FontId::proportional(11.0), Color32::from_gray(160));
                }

                // ---------- нижняя панель версий ----------
                if !enhanced.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let total = enhanced.len() + 1;
                        let label = if v.version_index == 0 {
                            format!("Оригинал · {} из {}", 1, total)
                        } else {
                            format!("Улучшенная версия {} из {}", v.version_index, enhanced.len())
                        };
                        let w = ui.available_width();
                        ui.add_space(((w - 420.0) / 2.0).max(0.0));
                        if ui.add_enabled(v.version_index > 0, egui::Button::new("‹")).clicked() {
                            acts.push(VAct::SetVersion(v.version_index - 1));
                        }
                        ui.label(egui::RichText::new(label).color(Color32::from_gray(220)));
                        if ui
                            .add_enabled(v.version_index < enhanced.len(), egui::Button::new("›"))
                            .clicked()
                        {
                            acts.push(VAct::SetVersion(v.version_index + 1));
                        }
                        for (i, u) in std::iter::once(None).chain(enhanced.iter().map(Some)).enumerate() {
                            let name = match u {
                                None => "Оригинал".to_string(),
                                Some(p) => p
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "версия".into()),
                            };
                            let short = truncate(&name, 26);
                            if ui.selectable_label(v.version_index == i, short).clicked() {
                                acts.push(VAct::SetVersion(i));
                            }
                        }
                    });
                }

                // уведомление
                if let Some((text, until)) = v.notice.clone() {
                    if now() < until {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                        ui.add_space(4.0);
                        ui.vertical_centered(|ui| {
                            egui::Frame::new()
                                .fill(Color32::from_black_alpha(190))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::symmetric(14, 6))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(text).color(Color32::WHITE));
                                });
                        });
                    }
                }
            });

        // ---------- модалка промпта ----------
        if v.prompt_open {
            let mut open = true;
            egui::Window::new("✨ Улучшение фотографии")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .order(egui::Order::Tooltip)
                .default_width(580.0)
                .show(ctx, |ui| {
                    ui.set_min_width(560.0);
                    let model = if self.store.cfg.image_model.is_empty() { "—".to_string() } else { self.store.cfg.image_model.clone() };
                    ui.label(
                        egui::RichText::new(format!("Промпт для модели {model}:"))
                            .small()
                            .color(Color32::from_gray(160)),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut v.prompt)
                            .desired_rows(8)
                            .desired_width(560.0),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if self.store.cfg.openrouter_key.is_empty() {
                            ui.label(egui::RichText::new("Нужен API-ключ OpenRouter в настройках").small().color(Color32::from_rgb(255, 190, 120)));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let can_gen = !v.prompt.trim().is_empty()
                                && self.enhancing_doc.is_none()
                                && !self.store.cfg.openrouter_key.is_empty()
                                && !self.store.cfg.image_model.is_empty();
                            if ui.add_enabled(can_gen, egui::Button::new("Сгенерировать")).clicked() {
                                acts.push(VAct::Generate(v.prompt.clone()));
                                open = false;
                            }
                            if ui.button("Отмена").clicked() {
                                open = false;
                            }
                        });
                    });
                });
            if !open {
                v.prompt_open = false;
            }
        }

        // ---------- подтверждение удаления ----------
        if v.confirm_delete {
            let mut open = true;
            egui::Window::new("Удалить фото?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    ui.set_max_width(420.0);
                    let viewing_enhanced = v.version_index > 0;
                    let text = if viewing_enhanced {
                        "Будет удалена только эта улучшенная версия; оригинал останется."
                    } else {
                        "Файл и запись в базе будут удалены из импортированной копии древа."
                    };
                    ui.label(text);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(egui::Button::new(egui::RichText::new("Удалить").color(Color32::from_rgb(255, 120, 110))))
                                .clicked()
                            {
                                acts.push(VAct::Delete);
                                open = false;
                            }
                            if ui.button("Отмена").clicked() {
                                open = false;
                            }
                        });
                    });
                });
            if !open {
                v.confirm_delete = false;
            }
        }

        if let Some((_, until)) = &v.notice {
            if now() >= *until {
                v.notice = None;
            }
        }

        // ---------- применение действий ----------
        for act in acts {
            match act {
                VAct::Close => {
                    close = true;
                }
                VAct::SetMain(url) => {
                    self.store.set_main_version(v.doc_id, url.as_deref());
                    v.show_notice("Основная версия выбрана");
                }
                VAct::AddVersion => {
                    if let Some(path) = crate::views::detail::pick_image("Выберите файл версии") {
                        match std::fs::read(&path) {
                            Ok(data) if !data.is_empty() => {
                                match self.store.save_enhanced(v.doc_id, &data) {
                                    Ok(_) => {
                                        v.version_index = self.store.enhanced_urls(v.doc_id).len();
                                        v.zoom = 1.0;
                                        v.pan = Vec2::ZERO;
                                        v.show_notice("Версия добавлена");
                                    }
                                    Err(e) => self.show_error(&format!("Не удалось добавить версию: {e}")),
                                }
                            }
                            _ => self.show_error("Не удалось прочитать выбранный файл"),
                        }
                    }
                }
                VAct::Replace => {
                    if let Some(path) = crate::views::detail::pick_image("Выберите новое фото") {
                        match self.store.replace_photo(v.doc_id, &path) {
                            Ok(()) => v.show_notice("Фото заменено"),
                            Err(e) => self.show_error(&format!("Не удалось заменить фото: {e}")),
                        }
                    }
                }
                VAct::Delete => {
                    if v.version_index > 0 {
                        let list = self.store.enhanced_urls(v.doc_id);
                        if let Some(url) = list.get(v.version_index - 1) {
                            self.store.delete_enhanced(url);
                            v.version_index = (v.version_index - 1).min(self.store.enhanced_urls(v.doc_id).len());
                            v.zoom = 1.0;
                            v.pan = Vec2::ZERO;
                            v.show_notice("Улучшенная версия удалена");
                        }
                    } else {
                        match self.store.delete_photo(v.doc_id) {
                            Ok(()) => {
                                close = true;
                            }
                            Err(e) => self.show_error(&format!("Не удалось удалить фото: {e}")),
                        }
                    }
                }
                VAct::SaveAs => {
                    if let Some(url) = self.current_viewer_url(&v) {
                        let name = self
                            .store
                            .docs
                            .get(&v.doc_id)
                            .map(|d| d.file_name.clone())
                            .or_else(|| url.file_name().map(|n| n.to_string_lossy().to_string()))
                            .unwrap_or_else(|| "photo.jpg".into());
                        if let Some(dest) = rfd::FileDialog::new().set_title("Сохранить фото").set_file_name(&name).save_file() {
                            match std::fs::copy(&url, &dest) {
                                Ok(_) => v.show_notice("Сохранено"),
                                Err(e) => self.show_error(&format!("Не удалось сохранить: {e}")),
                            }
                        }
                    }
                }
                VAct::Generate(prompt) => {
                    self.spawn_enhance(v.doc_id, prompt);
                    v.show_notice("Улучшение запущено…");
                }
                VAct::SetVersion(i) => {
                    v.version_index = i;
                    v.zoom = 1.0;
                    v.pan = Vec2::ZERO;
                }
                VAct::PrevPhoto | VAct::NextPhoto => {
                    let delta: i32 = if matches!(act, VAct::PrevPhoto) { -1 } else { 1 };
                    if let Some(pos) = v.photos.iter().position(|d| *d == v.doc_id) {
                        let np = pos as i32 + delta;
                        if np >= 0 && (np as usize) < v.photos.len() {
                            let new_doc = v.photos[np as usize];
                            let photos = v.photos.clone();
                            let pid = v.person_id;
                            let old_doc = v.doc_id;
                            let _ = old_doc;
                            self.viewer = Some(v);
                            self.open_viewer(pid, new_doc, &photos);
                            return;
                        }
                    }
                }
            }
        }

        if close {
            self.viewer = None;
        } else {
            self.viewer = Some(v);
        }
    }

    fn current_viewer_url(&self, v: &ViewerState) -> Option<PathBuf> {
        if v.version_index == 0 {
            self.store.photo_url(v.doc_id)
        } else {
            self.store
                .enhanced_urls(v.doc_id)
                .get(v.version_index - 1)
                .cloned()
        }
    }
}
