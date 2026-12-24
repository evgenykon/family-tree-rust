//! Экран «Дерево»: канва с масштабированием/панорамированием и карточками персон.

use crate::app::*;
use crate::photos::Loaded;
use at5::{LaidOutNode, Person};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, Vec2};

impl FamilyTreeApp {
    pub fn ui_tree(&mut self, ui: &mut egui::Ui) {
        if self.store.tree.is_none() {
            self.welcome(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let Some(tree) = self.store.tree.as_ref() else { return };
        let layout = &tree.layout;
        let nw = layout.node_width as f32;
        let nh = layout.node_height as f32;

        // ---- начальная подгонка под высоту и центрирование на «стволе» ----
        if !self.tree_state.inited || self.tree_state.fit_requested {
            self.tree_state.fit_requested = false;
            self.tree_state.inited = true;
            let avail_h = (rect.height() - 24.0).max(1.0);
            let fitted = avail_h / (layout.height.max(1.0) as f32);
            let scale = fitted.clamp(0.15, 1.0);
            self.tree_state.scale = scale;
            let focus_override = std::env::var("FTR_FOCUS").ok().and_then(|s| s.parse::<i64>().ok());
            let target = focus_override
                .or_else(|| self.store.valid_favorite())
                .or(layout.focus)
                .or_else(|| layout.nodes.first().map(|n| n.id));
            self.tree_state.pan = if let Some(id) = target {
                if let Some(n) = self.store.nodes.get(&id) {
                    let cx = (n.x as f32 + nw / 2.0) * scale;
                    let cy = (n.y as f32 + nh / 2.0) * scale;
                    Vec2::new(rect.width() / 2.0 - cx, rect.height() / 2.0 - cy)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };
        }

        // ---- ввод: перетаскивание и зум колесом ----
        if response.dragged() {
            self.tree_state.pan += response.drag_delta();
        }
        if let Some(pos) = response.hover_pos() {
            let (scroll, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = if (zoom_delta - 1.0).abs() > 1e-4 {
                zoom_delta
            } else if scroll.abs() > 0.01 {
                (scroll * 0.0018).exp()
            } else {
                1.0
            };
            if (factor - 1.0).abs() > 1e-4 {
                let old = self.tree_state.scale;
                let new = (old * factor).clamp(0.15, 3.0);
                let rel = pos - rect.min - self.tree_state.pan;
                self.tree_state.pan = pos - rect.min - rel * (new / old);
                self.tree_state.scale = new;
            }
        }

        // ---- клик по карточке ----
        let mut clicked: Option<i64> = None;
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let world = (pos - rect.min - self.tree_state.pan) / self.tree_state.scale;
                for n in &layout.nodes {
                    let nx = n.x as f32;
                    let ny = n.y as f32;
                    if world.x >= nx && world.x <= nx + nw && world.y >= ny && world.y <= ny + nh {
                        clicked = Some(n.id);
                        break;
                    }
                }
            }
        }

        // ---- отрисовка ----
        let s = self.tree_state.scale;
        let origin = rect.min + self.tree_state.pan;
        let p = painter.with_clip_rect(rect);
        p.rect_filled(rect, 0.0, C_TREE_BG);
        let pt = |x: f32, y: f32| Pos2::new(origin.x + x * s, origin.y + y * s);
        let screen_of = |n: &LaidOutNode| Rect::from_min_size(pt(n.x as f32, n.y as f32), Vec2::new(nw * s, nh * s));
        let visible = rect.expand(80.0);

        // связи: супруги и дети
        for fam in &tree.dataset.families {
            let h = fam.husband.and_then(|id| self.store.nodes.get(&id)).filter(|n| screen_of(n).intersects(visible));
            let w = fam.wife.and_then(|id| self.store.nodes.get(&id)).filter(|n| screen_of(n).intersects(visible));
            let kids: Vec<&LaidOutNode> = fam
                .children
                .iter()
                .filter_map(|id| self.store.nodes.get(id))
                .filter(|n| screen_of(n).intersects(visible))
                .collect();

            if let (Some(h), Some(w)) = (h, w) {
                let left = h.x.min(w.x) as f32;
                let right = h.x.max(w.x) as f32;
                let y = (h.y + nh as f64 / 2.0) as f32;
                let couple = Stroke::new((3.0 * s).max(1.0), Color32::from_gray(190));
                if right - left <= nw + 40.0 {
                    p.line_segment([pt(left + nw, y), pt(right, y)], couple);
                } else {
                    let a = pt(h.x as f32 + nw / 2.0, (h.y + nh as f64) as f32);
                    let b = pt(w.x as f32 + nw / 2.0, (w.y + nh as f64) as f32);
                    let ctrl = Pos2::new((a.x + b.x) / 2.0, a.y.max(b.y) + 28.0 * s);
                    let mut pts = Vec::with_capacity(17);
                    for i in 0..=16 {
                        let t = i as f32 / 16.0;
                        let x = (1.0 - t).powi(2) * a.x + 2.0 * (1.0 - t) * t * ctrl.x + t * t * b.x;
                        let yy = (1.0 - t).powi(2) * a.y + 2.0 * (1.0 - t) * t * ctrl.y + t * t * b.y;
                        pts.push(Pos2::new(x, yy));
                    }
                    p.add(Shape::line(pts, couple));
                }
            }

            let parents: Vec<&LaidOutNode> = [h, w].into_iter().flatten().collect();
            if parents.is_empty() || kids.is_empty() {
                continue;
            }
            let pivot_x = parents.iter().map(|n| n.x as f32).sum::<f32>() / parents.len() as f32 + nw / 2.0;
            let parent_bottom = parents.iter().map(|n| n.y as f32).fold(f32::NEG_INFINITY, f32::max) + nh;
            let bus_y = parent_bottom + 34.0;
            let xs: Vec<f32> = kids.iter().map(|k| k.x as f32 + nw / 2.0).collect();
            let stroke = Stroke::new((2.0 * s).max(1.0), C_LINE);
            let x_min = xs.iter().cloned().fold(f32::INFINITY, f32::min).min(pivot_x);
            let x_max = xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max).max(pivot_x);
            p.line_segment([pt(pivot_x, parent_bottom), pt(pivot_x, bus_y)], stroke);
            p.line_segment([pt(x_min, bus_y), pt(x_max, bus_y)], stroke);
            for kid in &kids {
                let kx = kid.x as f32 + nw / 2.0;
                p.line_segment([pt(kx, bus_y), pt(kx, kid.y as f32)], stroke);
            }
        }

        // карточки персон
        let avatar_side = 46.0;
        let favorite = self.store.cfg.favorite_person;
        for node in &layout.nodes {
            let nr = screen_of(node);
            if !nr.intersects(visible) {
                continue;
            }
            let Some(person) = self.store.persons.get(&node.id) else { continue };
            let radius = CornerRadius::same((12.0 * s).round().clamp(0.0, 40.0) as u8);
            p.rect_filled(nr, radius, person_fill(person));
            p.rect_stroke(nr, radius, Stroke::new(1.0, Color32::from_white_alpha(56)), egui::StrokeKind::Inside);

            if favorite == Some(node.id) {
                p.rect_stroke(nr, radius, Stroke::new((3.0 * s).max(1.5), C_GOLD), egui::StrokeKind::Inside);
                p.text(
                    Pos2::new(nr.right() - 14.0 * s, nr.top() + 16.0 * s),
                    Align2::CENTER_CENTER,
                    "★",
                    bold((14.0 * s).max(9.0)),
                    C_GOLD,
                );
            } else if person.photos.iter().any(|d| self.store.has_enhanced(*d)) {
                p.rect_stroke(nr, radius, Stroke::new((3.0 * s).max(1.5), C_PURPLE), egui::StrokeKind::Inside);
            }

            // мини-фото или инициалы
            let ar = Rect::from_min_size(
                Pos2::new(nr.left() + 9.0 * s, nr.center().y - avatar_side * s / 2.0),
                Vec2::splat(avatar_side * s),
            );
            let ar_radius = CornerRadius::same((9.0 * s).round().clamp(1.0, 30.0) as u8);
            let mut drew_photo = false;
            if let Some(doc_id) = self.store.main_photo_doc(person) {
                if let Some(url) = self.store.main_image_url(doc_id) {
                    if let Some(Loaded { texture, size }) = self.cache.thumb(&ctx, &url, 128) {
                        let (iw, ih) = (size[0] as f32, size[1] as f32);
                        if iw > 0.0 && ih > 0.0 {
                            let k = (ar.width() / iw).max(ar.height() / ih);
                            let (dw, dh) = (iw * k, ih * k);
                            let dr = Rect::from_center_size(ar.center(), Vec2::new(dw, dh));
                            p.with_clip_rect(ar).image(
                                texture.id(),
                                dr,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            p.rect_stroke(
                                ar,
                                ar_radius,
                                Stroke::new((1.5 * s).max(1.0), Color32::from_white_alpha(115)),
                                egui::StrokeKind::Inside,
                            );
                            drew_photo = true;
                        }
                    }
                }
            }
            if !drew_photo {
                p.rect_filled(ar, ar_radius, Color32::from_white_alpha(36));
                p.text(
                    ar.center(),
                    Align2::CENTER_CENTER,
                    initials(person),
                    bold((17.0 * s).max(8.0)),
                    Color32::from_white_alpha(217),
                );
            }

            let text_x = ar.right() + 8.0 * s;
            let text_w = (nr.right() - text_x - 6.0 * s).max(10.0);
            let name_chars = ((text_w / (7.4 * s)).round() as usize).max(6);
            let name = truncate(&person.short_name(), name_chars);
            p.text(
                Pos2::new(text_x, nr.center().y - 10.0 * s),
                Align2::LEFT_CENTER,
                &name,
                bold((13.0 * s).max(7.0)),
                Color32::WHITE,
            );
            let years = lifespan_text(person);
            if !years.is_empty() {
                let years_chars = ((text_w / (6.2 * s)).round() as usize).max(6);
                let years = truncate(&years, years_chars);
                p.text(
                    Pos2::new(text_x, nr.center().y + 10.0 * s),
                    Align2::LEFT_CENTER,
                    &years,
                    egui::FontId::proportional((11.0 * s).max(6.5)),
                    Color32::from_gray(217),
                );
            }
        }

        // ---- подсказка/зум поверх канвы ----
        let hint = "Колесо — масштаб · Перетаскивание — сдвиг · Клик по карточке — открыть";
        p.text(
            rect.left_bottom() + Vec2::new(14.0, -14.0),
            Align2::LEFT_BOTTOM,
            hint,
            egui::FontId::proportional(11.5),
            Color32::from_gray(120),
        );

        let scale = self.tree_state.scale;
        let mut zoom_action: Option<f32> = None;
        let mut fit = false;
        egui::Area::new(egui::Id::unique("tree_zoom_controls"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0))
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(180))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("−").clicked() {
                                zoom_action = Some(1.0 / 1.25);
                            }
                            ui.label(format!("{:.0}%", scale * 100.0));
                            if ui.button("+").clicked() {
                                zoom_action = Some(1.25);
                            }
                            if ui.button("Вписать").clicked() {
                                fit = true;
                            }
                        });
                    });
            });
        if let Some(f) = zoom_action {
            let old = self.tree_state.scale;
            let new = (old * f).clamp(0.15, 3.0);
            let center = Vec2::new(rect.width() / 2.0, rect.height() / 2.0);
            let rel = center - self.tree_state.pan;
            self.tree_state.pan = center - rel * (new / old);
            self.tree_state.scale = new;
        }
        if fit {
            self.tree_state.fit_requested = true;
            self.tree_state.inited = false;
            ctx.request_repaint();
        }

        if let Some(id) = clicked {
            self.open_from_root(id);
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.22);
            ui.label(egui::RichText::new("🌳").size(56.0));
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Родовое древо").font(bold(28.0)));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Просмотр семейного древа из файлов «Древа Жизни 5» (.at5)")
                    .color(Color32::from_gray(160)),
            );
            ui.add_space(18.0);
            if let Some(err) = self.store.error.clone() {
                ui.label(egui::RichText::new(err).color(Color32::from_rgb(255, 130, 110)));
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                let need = 360.0;
                let avail = ui.available_width();
                ui.add_space(((avail - need) / 2.0).max(0.0));
                if ui.button("📁  Выбрать папку с древом…").clicked() {
                    self.pick_folder();
                }
                if ui.button("Выбрать файл .at5…").clicked() {
                    self.pick_tree_file();
                }
            });
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(
                    "Скопируйте в папку файл .at5 и каталог .files рядом с ним (фото подтянутся автоматически).",
                )
                .small()
                .color(Color32::from_gray(130)),
            );
            ui.label(
                egui::RichText::new(format!(
                    "Импорт копируется в {}",
                    self.store.imports_dir().display()
                ))
                .small()
                .color(Color32::from_gray(110)),
            );
        });
    }
}

#[allow(dead_code)]
fn _unused(_: &Person) {}
