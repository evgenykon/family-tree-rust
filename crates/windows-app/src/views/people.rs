//! Экран «Люди»: список персон с поиском по имени/фамилии/году.

use crate::app::*;
use crate::photos::Loaded;
use at5::Person;
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

impl FamilyTreeApp {
    pub fn ui_people(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.store.tree.is_none() {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(egui::RichText::new("Древо не загружено — импортируйте папку с .at5").color(Color32::from_gray(160)));
                ui.add_space(10.0);
                if ui.button("📁  Выбрать папку с древом…").clicked() {
                    self.pick_folder();
                }
            });
            return;
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label("🔍");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Поиск по имени, фамилии, году…")
                    .desired_width(340.0),
            );
            if !self.search.is_empty() && ui.button("✕").clicked() {
                self.search.clear();
            }
        });
        ui.add_space(6.0);

        let q = self.search.trim().to_lowercase();
        let mut persons: Vec<Person> = self
            .store
            .persons
            .values()
            .filter(|p| {
                if q.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {} {} {} {}",
                    p.surname.to_lowercase(),
                    p.given_name.to_lowercase(),
                    p.patronymic.to_lowercase(),
                    p.alt_surname.to_lowercase(),
                    p.display_name.to_lowercase(),
                    year_of(&p.birth),
                    year_of(&p.death),
                );
                hay.contains(&q)
            })
            .cloned()
            .collect();
        persons.sort_by(|a, b| {
            a.surname
                .to_lowercase()
                .cmp(&b.surname.to_lowercase())
                .then(a.given_name.to_lowercase().cmp(&b.given_name.to_lowercase()))
                .then(a.id.cmp(&b.id))
        });

        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("Показано: {}", persons.len()))
                    .small()
                    .color(Color32::from_gray(130)),
            );
        });

        let mut clicked: Option<i64> = None;
        let cache = &mut self.cache;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for p in &persons {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
                    let painter = ui.painter_at(rect);
                    if resp.hovered() {
                        painter.rect_filled(rect, 0.0, Color32::from_white_alpha(12));
                    }
                    // аватар
                    let ar = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 7.0), Vec2::splat(44.0));
                    let radius = CornerRadius::same(9);
                    let mut drew = false;
                    if let Some(doc_id) = cached_main_photo(cache, &self.store, p) {
                        if let Some(Loaded { texture, size }) = cache.thumb(&ctx, &doc_id, 128) {
                            let (iw, ih) = (size[0] as f32, size[1] as f32);
                            if iw > 0.0 && ih > 0.0 {
                                let k = (ar.width() / iw).max(ar.height() / ih);
                                let dr = Rect::from_center_size(ar.center(), Vec2::new(iw * k, ih * k));
                                painter.with_clip_rect(ar).image(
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
                        painter.rect_filled(ar, radius, person_fill(p).linear_multiply(0.8));
                        painter.text(
                            ar.center(),
                            Align2::CENTER_CENTER,
                            initials(p),
                            bold(15.0),
                            Color32::from_white_alpha(220),
                        );
                    }
                    let tx = ar.right() + 12.0;
                    painter.text(
                        Pos2::new(tx, rect.center().y - 9.0),
                        Align2::LEFT_CENTER,
                        &p.display_name,
                        bold(15.0),
                        if resp.hovered() { Color32::WHITE } else { Color32::from_gray(235) },
                    );
                    let years = lifespan_text(p);
                    if !years.is_empty() {
                        painter.text(
                            Pos2::new(tx, rect.center().y + 11.0),
                            Align2::LEFT_CENTER,
                            &years,
                            egui::FontId::proportional(11.5),
                            Color32::from_gray(160),
                        );
                    }
                    let badge = sex_badge(p);
                    if !badge.is_empty() {
                        painter.text(
                            Pos2::new(rect.right() - 14.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            badge,
                            egui::FontId::proportional(11.0),
                            Color32::from_gray(120),
                        );
                    }
                    if resp.clicked() {
                        clicked = Some(p.id);
                    }
                }
                ui.add_space(12.0);
            });

        if let Some(id) = clicked {
            self.open_from_root(id);
        }
    }
}

/// Путь к основной картинке персоны (для списка): кэш-ключ — путь файла.
fn cached_main_photo(
    cache: &mut crate::photos::PhotoCache,
    store: &crate::store::TreeStore,
    p: &Person,
) -> Option<std::path::PathBuf> {
    let _ = cache;
    let doc = store.main_photo_doc(p)?;
    store.main_image_url(doc)
}

#[allow(dead_code)]
fn _unused(_: Stroke) {}
