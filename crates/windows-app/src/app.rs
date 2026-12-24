//! Главное окно приложения: состояние, верхняя панель, переключение экранов,
//! фоновые задачи (OpenRouter) и всплывающие уведомления.

use crate::fonts;
use crate::net::{self, Model};
use crate::photos::PhotoCache;
use crate::store::{log_line, TreeStore};
use at5::{DateValue, Person, Sex};
use eframe::egui::{self, Color32, FontId, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub const C_BG: Color32 = Color32::from_rgb(13, 13, 13);
pub const C_PANEL: Color32 = Color32::from_rgb(24, 24, 26);
pub const C_TREE_BG: Color32 = Color32::from_rgb(15, 15, 15);
pub const C_MALE: Color32 = Color32::from_rgb(38, 79, 133);
pub const C_FEMALE: Color32 = Color32::from_rgb(133, 51, 87);
pub const C_UNKNOWN: Color32 = Color32::from_rgb(71, 71, 71);
pub const C_GOLD: Color32 = Color32::from_rgb(255, 214, 64);
pub const C_PURPLE: Color32 = Color32::from_rgb(166, 115, 255);
pub const C_LINE: Color32 = Color32::from_rgb(128, 128, 128);

pub fn bold(size: f32) -> FontId {
    FontId::new(size, fonts::bold_family())
}

pub fn initials(p: &Person) -> String {
    let a = p.surname.chars().next().map(|c| c.to_string()).unwrap_or_default();
    let b = p.given_name.chars().next().map(|c| c.to_string()).unwrap_or_default();
    let s = format!("{a}{b}");
    if s.is_empty() {
        "?".into()
    } else {
        s.to_uppercase()
    }
}

pub fn lifespan_text(p: &Person) -> String {
    let b = p.birth.as_ref().map(|d| d.text.clone()).unwrap_or_default();
    let d = p.death.as_ref().map(|d| d.text.clone()).unwrap_or_default();
    match (b.is_empty(), d.is_empty()) {
        (false, false) => format!("{b} – {d}"),
        (false, true) => format!("род. {b}"),
        (true, false) => format!("ум. {d}"),
        _ => String::new(),
    }
}

pub fn year_of(d: &Option<DateValue>) -> String {
    d.as_ref()
        .and_then(|d| d.year.or(d.year2))
        .map(|y| y.to_string())
        .unwrap_or_default()
}

pub fn truncate(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn sex_badge(p: &Person) -> &'static str {
    match p.sex {
        Sex::M => "муж.",
        Sex::F => "жен.",
        Sex::U => "",
    }
}

pub fn person_fill(p: &Person) -> Color32 {
    match p.sex {
        Sex::M => C_MALE,
        Sex::F => C_FEMALE,
        Sex::U => C_UNKNOWN,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Tree,
    People,
    Person(i64),
}

pub enum BgResult {
    KeyChecked(Result<(), String>),
    Models(Result<(Vec<Model>, Vec<Model>), String>),
    Enhanced { doc_id: i64, result: Result<Vec<u8>, String> },
}

#[derive(Clone, PartialEq)]
pub enum SettingsStatus {
    Idle,
    Checking,
    Valid,
    Invalid(String),
}

pub struct SettingsState {
    pub key_draft: String,
    pub status: SettingsStatus,
    pub text_models: Vec<Model>,
    pub image_models: Vec<Model>,
    pub loading_models: bool,
    pub model_error: Option<String>,
    pub filter_text: String,
    pub filter_image: String,
    pub draft_loaded: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState {
            key_draft: String::new(),
            status: SettingsStatus::Idle,
            text_models: Vec::new(),
            image_models: Vec::new(),
            loading_models: false,
            model_error: None,
            filter_text: String::new(),
            filter_image: String::new(),
            draft_loaded: false,
        }
    }
}

pub struct TreeViewState {
    pub scale: f32,
    pub pan: Vec2,
    pub inited: bool,
    pub fit_requested: bool,
}

impl Default for TreeViewState {
    fn default() -> Self {
        TreeViewState {
            scale: 0.6,
            pan: Vec2::ZERO,
            inited: false,
            fit_requested: true,
        }
    }
}

pub struct ViewerState {
    pub doc_id: i64,
    pub person_id: i64,
    /// 0 — оригинал, 1.. — индекс улучшенной версии (enhanced_urls).
    pub version_index: usize,
    pub photos: Vec<i64>,
    pub zoom: f32,
    pub pan: Vec2,
    pub prompt_open: bool,
    pub prompt: String,
    pub confirm_delete: bool,
    pub notice: Option<(String, f64)>,
}

impl ViewerState {
    pub fn show_notice(&mut self, text: &str) {
        self.notice = Some((text.to_string(), now() + 2.5));
    }
}

pub fn now() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub struct FamilyTreeApp {
    pub store: TreeStore,
    pub cache: PhotoCache,
    pub screen: Screen,
    pub person_history: Vec<i64>,
    pub tree_state: TreeViewState,
    pub search: String,
    pub viewer: Option<ViewerState>,
    pub settings: SettingsState,
    pub show_settings: bool,
    pub tx: Sender<BgResult>,
    pub rx: Receiver<BgResult>,
    pub enhancing_doc: Option<i64>,
    pub enhance_started: Instant,
    pub error_dialog: Option<String>,
    pub notice: Option<(String, f64)>,
    pub last_photo_rev: u64,
    pub ctx_holder: Option<egui::Context>,
}

impl FamilyTreeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::install(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let mut store = TreeStore::new();
        store.load_at_startup();

        let mut screen = Screen::Tree;
        if std::env::var("FTR_TAB").ok().as_deref() == Some("1") {
            screen = Screen::People;
        }
        let mut person_history = Vec::new();
        if let Some(id) = std::env::var("FTR_OPEN_PERSON").ok().and_then(|s| s.parse::<i64>().ok()) {
            if store.persons.contains_key(&id) {
                screen = Screen::Person(id);
                person_history.push(id);
            }
        }

        let (tx, rx) = channel();
        let mut app = FamilyTreeApp {
            store,
            cache: PhotoCache::new(),
            screen,
            person_history,
            tree_state: TreeViewState::default(),
            search: String::new(),
            viewer: None,
            settings: SettingsState::default(),
            show_settings: false,
            tx,
            rx,
            enhancing_doc: None,
            enhance_started: Instant::now(),
            error_dialog: None,
            notice: None,
            last_photo_rev: 0,
            ctx_holder: Some(cc.egui_ctx.clone()),
        };
        app.settings.key_draft = app.store.cfg.openrouter_key.clone();
        app.settings.draft_loaded = true;
        if !app.store.cfg.openrouter_key.is_empty() {
            app.settings.status = SettingsStatus::Valid;
        }
        // Отладка: FTR_PHOTO=<docId> — сразу открыть фото на весь экран.
        if let (Some(id), Screen::Person(pid)) = (
            std::env::var("FTR_PHOTO").ok().and_then(|s| s.parse::<i64>().ok()),
            app.screen,
        ) {
            if let Some(p) = app.store.persons.get(&pid).cloned() {
                if !p.photos.is_empty() {
                    app.open_viewer(pid, id, &p.photos);
                }
            }
        }
        // Отладка: FTR_PROMPT=1 — сразу открыть окно промпта ИИ-улучшения.
        if std::env::var("FTR_PROMPT").ok().as_deref() == Some("1") {
            if let Some(v) = app.viewer.as_mut() {
                v.prompt_open = true;
            }
        }
        // Отладка: FTR_SETTINGS=1 — сразу открыть окно настроек.
        if std::env::var("FTR_SETTINGS").ok().as_deref() == Some("1") {
            app.show_settings = true;
        }
        app
    }

    // -------- уведомления / ошибки --------

    pub fn show_notice(&mut self, text: &str) {
        self.notice = Some((text.to_string(), now() + 2.5));
    }

    pub fn show_error(&mut self, text: &str) {
        log_line(&format!("FTR error: {text}"));
        self.error_dialog = Some(text.to_string());
    }

    // -------- фоновая работа --------

    pub fn spawn_check_key(&mut self, key: String) {
        let tx = self.tx.clone();
        let ctx = self.ctx_holder.clone();
        self.settings.status = SettingsStatus::Checking;
        std::thread::spawn(move || {
            let res = net::check_key(&key);
            let _ = tx.send(BgResult::KeyChecked(res));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    pub fn spawn_load_models(&mut self, key: String) {
        let tx = self.tx.clone();
        let ctx = self.ctx_holder.clone();
        self.settings.loading_models = true;
        self.settings.model_error = None;
        std::thread::spawn(move || {
            let res = net::load_models(&key);
            let _ = tx.send(BgResult::Models(res));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    pub fn spawn_enhance(&mut self, doc_id: i64, prompt: String) {
        let key = self.store.cfg.openrouter_key.clone();
        let model = self.store.cfg.image_model.clone();
        let Some(url) = self.store.photo_url(doc_id) else {
            self.show_error("Исходный файл фото недоступен");
            return;
        };
        let Ok(data) = std::fs::read(&url) else {
            self.show_error("Исходный файл фото недоступен");
            return;
        };
        if key.is_empty() {
            self.show_error("Сначала укажите API-ключ OpenRouter в настройках");
            return;
        }
        if model.is_empty() {
            self.show_error("Не выбрана модель генерации изображений в настройках");
            return;
        }
        let mime = net::mime_for(&url).to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx_holder.clone();
        self.enhancing_doc = Some(doc_id);
        self.enhance_started = Instant::now();
        log_line(&format!("FTR enhance: старт doc {doc_id}, модель {model}"));
        std::thread::spawn(move || {
            let result = net::enhance_photo(&key, &model, &prompt, &data, &mime);
            let _ = tx.send(BgResult::Enhanced { doc_id, result });
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgResult::KeyChecked(Ok(())) => {
                    self.store.cfg.openrouter_key = self.settings.key_draft.trim().to_string();
                    self.store.save_cfg();
                    self.settings.status = SettingsStatus::Valid;
                    let key = self.store.cfg.openrouter_key.clone();
                    self.spawn_load_models(key);
                }
                BgResult::KeyChecked(Err(e)) => {
                    self.settings.status = SettingsStatus::Invalid(e);
                }
                BgResult::Models(Ok((texts, images))) => {
                    self.settings.loading_models = false;
                    self.settings.model_error = None;
                    self.settings.text_models = texts;
                    self.settings.image_models = images;
                    let mut changed = false;
                    if !self.settings.text_models.iter().any(|m| m.id == self.store.cfg.text_model) {
                        if let Some(first) = self.settings.text_models.first() {
                            self.store.cfg.text_model = first.id.clone();
                            changed = true;
                        }
                    }
                    if !self.settings.image_models.iter().any(|m| m.id == self.store.cfg.image_model) {
                        if let Some(first) = self.settings.image_models.first() {
                            self.store.cfg.image_model = first.id.clone();
                            changed = true;
                        }
                    }
                    if changed {
                        self.store.save_cfg();
                    }
                }
                BgResult::Models(Err(e)) => {
                    self.settings.loading_models = false;
                    self.settings.model_error = Some(e);
                }
                BgResult::Enhanced { doc_id, result } => {
                    self.enhancing_doc = None;
                    match result {
                        Ok(bytes) => match self.store.save_enhanced(doc_id, &bytes) {
                            Ok(_) => {
                                if let Some(v) = self.viewer.as_mut().filter(|v| v.doc_id == doc_id) {
                                    let count = self.store.enhanced_urls(doc_id).len();
                                    v.version_index = count;
                                    v.zoom = 1.0;
                                    v.pan = Vec2::ZERO;
                                    v.show_notice("Улучшенная версия готова");
                                }
                                self.show_notice("Улучшенная версия готова");
                            }
                            Err(e) => self.show_error(&format!("Не удалось сохранить улучшенную версию: {e}")),
                        },
                        Err(e) => self.show_error(&format!("Не удалось улучшить фото: {e}")),
                    }
                }
            }
        }
        // сброс кэша картинок при изменении фото
        if self.last_photo_rev != self.store.photo_rev {
            self.last_photo_rev = self.store.photo_rev;
            self.cache.clear();
        }
        // таймеры уведомлений
        if let Some((_, until)) = &self.notice {
            if now() >= *until {
                self.notice = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if let Some(v) = &self.viewer {
            if let Some((_, until)) = &v.notice {
                if now() >= *until {
                    // будет снято в viewer-е
                }
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.enhancing_doc.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    // -------- навигация --------

    pub fn open_from_root(&mut self, id: i64) {
        self.screen = Screen::Person(id);
        self.person_history.clear();
        self.person_history.push(id);
    }

    pub fn open_from_detail(&mut self, id: i64) {
        self.screen = Screen::Person(id);
        self.person_history.push(id);
    }

    pub fn go_back(&mut self) {
        if self.person_history.len() > 1 {
            self.person_history.pop();
            self.screen = Screen::Person(*self.person_history.last().unwrap());
        } else {
            self.person_history.clear();
            self.screen = Screen::Tree;
        }
    }

    pub fn open_viewer(&mut self, person_id: i64, doc_id: i64, photos: &[i64]) {
        let mut version_index = 0;
        if let Some(main) = self.store.main_image_url(doc_id) {
            if let Some(idx) = self
                .store
                .enhanced_urls(doc_id)
                .iter()
                .position(|p| p.file_name() == main.file_name())
            {
                version_index = idx + 1;
            }
        }
        self.viewer = Some(ViewerState {
            doc_id,
            person_id,
            version_index,
            photos: photos.to_vec(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            prompt_open: false,
            prompt: net::DEFAULT_ENHANCE_PROMPT.to_string(),
            confirm_delete: false,
            notice: None,
        });
    }

    // -------- импорт --------

    pub fn pick_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Выберите папку с древом (.at5 и .files)")
            .pick_folder()
        {
            self.import_path(path);
        }
    }

    pub fn pick_tree_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Выберите файл древа")
            .add_filter("Древо Жизни", &["at5", "at4"])
            .pick_file()
        {
            self.import_path(path);
        }
    }

    pub fn import_path(&mut self, path: PathBuf) {
        match self.store.import(&path) {
            Ok(()) => {
                self.cache.clear();
                self.tree_state = TreeViewState::default();
                self.screen = Screen::Tree;
                self.person_history.clear();
                self.viewer = None;
                self.show_notice(&format!("Древо загружено: {}", self.store.imported_folder));
            }
            Err(e) => {
                self.store.tree = None;
                self.show_error(&format!("Не удалось импортировать: {e}"));
            }
        }
    }

    // -------- верхняя панель --------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(C_PANEL)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let in_person = matches!(self.screen, Screen::Person(_));
                    if in_person && ui.button("← Назад").clicked() {
                        self.go_back();
                    }
                    let tab_tree = matches!(self.screen, Screen::Tree);
                    let tab_people = matches!(self.screen, Screen::People);
                    if ui.selectable_label(tab_tree, "🌳 Дерево").clicked() && !tab_tree {
                        self.screen = Screen::Tree;
                        self.person_history.clear();
                    }
                    if ui.selectable_label(tab_people, "👥 Люди").clicked() && !tab_people {
                        self.screen = Screen::People;
                        self.person_history.clear();
                    }
                    ui.add_space(8.0);
                    let title = self
                        .store
                        .tree
                        .as_ref()
                        .map(|t| t.dataset.title.clone())
                        .unwrap_or_else(|| "Родовое древо".into());
                    ui.label(egui::RichText::new(title).font(bold(16.0)).color(Color32::from_gray(225)));
                    if let Some(p) = match self.screen {
                        Screen::Person(id) => self.store.persons.get(&id),
                        _ => None,
                    } {
                        ui.label(
                            egui::RichText::new(format!("· {}", p.short_name()))
                                .color(Color32::from_gray(160)),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⚙ Настройки").clicked() {
                            self.show_settings = true;
                            if !self.store.cfg.openrouter_key.is_empty()
                                && self.settings.text_models.is_empty()
                                && !self.settings.loading_models
                            {
                                let key = self.store.cfg.openrouter_key.clone();
                                self.spawn_load_models(key);
                            }
                        }
                        ui.menu_button("📁 Импорт", |ui| {
                            if ui.button("Выбрать папку с древом…").clicked() {
                                ui.close();
                                self.pick_folder();
                            }
                            if ui.button("Выбрать файл .at5…").clicked() {
                                ui.close();
                                self.pick_tree_file();
                            }
                        });
                        if self.store.tree.is_some() && ui.button("⤢ Показать всё").clicked() {
                            self.tree_state.fit_requested = true;
                            self.screen = Screen::Tree;
                        }
                    });
                });
            });
    }

    // -------- всплывающие окна --------

    fn notice_toast(&mut self, ctx: &egui::Context) {
        let Some((text, _)) = self.notice.clone() else { return };
        egui::Area::new(egui::Id::unique("notice_toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -28.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(200))
                    .corner_radius(egui::CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).color(Color32::WHITE));
                    });
            });
    }

    fn error_modal(&mut self, ctx: &egui::Context) {
        let Some(msg) = self.error_dialog.clone() else { return };
        let mut close = false;
        egui::Window::new("Ошибка")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label(egui::RichText::new(&msg).color(Color32::from_rgb(255, 170, 150)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("OK").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close {
            self.error_dialog = None;
        }
    }
}

impl eframe::App for FamilyTreeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_background(&ctx);
        if self.ctx_holder.is_none() {
            self.ctx_holder = Some(ctx.clone());
        }

        self.top_bar(ui);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(C_BG))
            .show(ui, |ui| {
                match self.screen {
                    Screen::Tree => self.ui_tree(ui),
                    Screen::People => self.ui_people(ui),
                    Screen::Person(_) => self.ui_person(ui),
                }
            });

        if self.viewer.is_some() {
            self.ui_viewer(&ctx);
        }
        if self.show_settings {
            self.ui_settings(&ctx);
        }
        self.error_modal(&ctx);
        self.notice_toast(&ctx);
    }
}
