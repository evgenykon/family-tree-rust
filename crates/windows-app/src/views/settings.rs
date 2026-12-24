//! Окно настроек: провайдер ИИ (OpenRouter), API-ключ, выбор моделей.

use crate::app::*;
use eframe::egui::{self, Color32, Vec2};

impl FamilyTreeApp {
    pub fn ui_settings(&mut self, ctx: &egui::Context) {
        if !self.settings.draft_loaded {
            self.settings.key_draft = self.store.cfg.openrouter_key.clone();
            self.settings.draft_loaded = true;
        }
        let mut close = false;
        let mut save_clicked = false;
        let mut clear_clicked = false;
        let mut reload_clicked = false;

        egui::Window::new("Настройки")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .order(egui::Order::Foreground)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Готово").clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();
                ui.add_space(4.0);

                egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                    ui.label(egui::RichText::new("✨ Провайдер ИИ-моделей").font(bold(15.0)).color(Color32::from_rgb(120, 220, 140)));
                    ui.label(egui::RichText::new("OpenRouter").color(Color32::from_gray(215)));
                    ui.add_space(6.0);

                    ui.label(egui::RichText::new("API-ключ").small().color(Color32::from_gray(160)));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.key_draft)
                                .password(true)
                                .hint_text("sk-or-v1-…")
                                .desired_width(340.0),
                        );
                        let checking = self.settings.status == SettingsStatus::Checking;
                        if ui
                            .add_enabled(
                                !checking && !self.settings.key_draft.trim().is_empty(),
                                egui::Button::new(if checking { "Проверяю…" } else { "Проверить и сохранить" }),
                            )
                            .clicked()
                        {
                            save_clicked = true;
                        }
                    });
                    ui.label(
                        egui::RichText::new("Ключ хранится только локально, в %APPDATA%\\FamilyTree\\config.json, и нигде не логируется.")
                            .small()
                            .color(Color32::from_gray(125)),
                    );

                    match &self.settings.status {
                        SettingsStatus::Idle => {
                            ui.label(egui::RichText::new("Ключ не задан").small().color(Color32::from_gray(160)));
                        }
                        SettingsStatus::Checking => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0));
                                ui.label(egui::RichText::new("Проверяю ключ…").small().color(Color32::from_gray(180)));
                            });
                        }
                        SettingsStatus::Valid => {
                            ui.label(egui::RichText::new("✓ Ключ принят").small().color(Color32::from_rgb(110, 220, 130)));
                        }
                        SettingsStatus::Invalid(e) => {
                            ui.label(egui::RichText::new(e.clone()).small().color(Color32::from_rgb(255, 170, 120)));
                        }
                    }

                    let key = self.store.cfg.openrouter_key.clone();
                    if !key.is_empty() {
                        ui.add_space(8.0);
                        ui.separator();
                        if self.settings.loading_models {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0));
                                ui.label(egui::RichText::new("Загружаю список моделей…").color(Color32::from_gray(180)));
                            });
                        } else if self.settings.text_models.is_empty() && self.settings.image_models.is_empty() {
                            if ui.button("Загрузить список моделей").clicked() {
                                reload_clicked = true;
                            }
                        } else {
                            let mut chosen_text: Option<String> = None;
                            let mut chosen_image: Option<String> = None;

                            // ---- текстовая модель ----
                            ui.label(egui::RichText::new("Модель для текста (описания, анализ)").small().color(Color32::from_gray(165)));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings.filter_text)
                                    .hint_text("фильтр по id…")
                                    .desired_width(320.0),
                            );
                            let ft = self.settings.filter_text.to_lowercase();
                            let cur_text = self.store.cfg.text_model.clone();
                            let text_list: Vec<(String, bool)> = self
                                .settings
                                .text_models
                                .iter()
                                .filter(|m| ft.is_empty() || m.id.to_lowercase().contains(&ft))
                                .take(250)
                                .map(|m| (m.id.clone(), m.id == cur_text))
                                .collect();
                            egui::ComboBox::from_id_salt("combo_text_model")
                                .width(420.0)
                                .selected_text(if cur_text.is_empty() { "— выберите модель —" } else { cur_text.as_str() })
                                .show_ui(ui, |ui| {
                                    egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                                        for (id, sel) in &text_list {
                                            if ui.selectable_label(*sel, id).clicked() {
                                                chosen_text = Some(id.clone());
                                            }
                                        }
                                    });
                                });
                            ui.add_space(8.0);

                            // ---- image-модель ----
                            ui.label(egui::RichText::new("Модель генерации изображений (улучшение фото)").small().color(Color32::from_gray(165)));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings.filter_image)
                                    .hint_text("фильтр по id…")
                                    .desired_width(320.0),
                            );
                            let fi = self.settings.filter_image.to_lowercase();
                            let cur_image = self.store.cfg.image_model.clone();
                            let image_list: Vec<(String, bool)> = self
                                .settings
                                .image_models
                                .iter()
                                .filter(|m| fi.is_empty() || m.id.to_lowercase().contains(&fi))
                                .take(250)
                                .map(|m| (m.id.clone(), m.id == cur_image))
                                .collect();
                            egui::ComboBox::from_id_salt("combo_image_model")
                                .width(420.0)
                                .selected_text(if cur_image.is_empty() { "— выберите модель —" } else { cur_image.as_str() })
                                .show_ui(ui, |ui| {
                                    egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                                        for (id, sel) in &image_list {
                                            if ui.selectable_label(*sel, id).clicked() {
                                                chosen_image = Some(id.clone());
                                            }
                                        }
                                    });
                                });

                            if let Some(id) = chosen_text {
                                self.store.cfg.text_model = id;
                                self.store.save_cfg();
                            }
                            if let Some(id) = chosen_image {
                                self.store.cfg.image_model = id;
                                self.store.save_cfg();
                            }
                        }
                        if let Some(err) = self.settings.model_error.clone() {
                            ui.label(egui::RichText::new(format!("Не удалось загрузить модели: {err}")).small().color(Color32::from_rgb(255, 180, 100)));
                            if ui.button("Повторить").clicked() {
                                reload_clicked = true;
                            }
                        }
                        ui.add_space(10.0);
                        if ui.button("Удалить сохранённый ключ").clicked() {
                            clear_clicked = true;
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Улучшение фото отправляет снимок выбранной image-модели OpenRouter и сохраняет результат рядом с оригиналом в .files (оригинал не меняется).")
                            .small()
                            .color(Color32::from_gray(120)),
                    );
                });
            });

        if save_clicked {
            let key = self.settings.key_draft.trim().to_string();
            if key.is_empty() {
                self.settings.status = SettingsStatus::Invalid("Ключ пустой".into());
            } else {
                self.spawn_check_key(key);
            }
        }
        if clear_clicked {
            self.store.cfg.openrouter_key.clear();
            self.store.save_cfg();
            self.settings.key_draft.clear();
            self.settings.status = SettingsStatus::Idle;
            self.settings.text_models.clear();
            self.settings.image_models.clear();
        }
        if reload_clicked {
            let key = self.store.cfg.openrouter_key.clone();
            self.spawn_load_models(key);
        }
        if close {
            self.show_settings = false;
        }
    }
}
