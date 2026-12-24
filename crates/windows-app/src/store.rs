//! Состояние приложения и работа с данными древа (аналог TreeStore.swift).

use at5::{Document, LaidOutNode, Person, TreeData};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| std::env::temp_dir().to_path_buf());
    base.join("FamilyTree")
}

/// Лог приложения: `%APPDATA%\FamilyTree\logs\app.log`.
pub fn log_line(msg: &str) {
    use std::io::Write;
    let dir = app_data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("app.log"))
    {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{ts}] {msg}");
    }
    if std::env::var_os("FTR_LOG").is_some() {
        println!("FTR {msg}");
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Config {
    pub favorite_person: Option<i64>,
    /// Имя папки внутри `Import` (как в macOS-версии).
    pub current_folder: Option<String>,
    /// docId (строкой) → имя файла улучшенной версии, выбранной основной.
    pub main_versions: BTreeMap<String, String>,
    /// personId (строкой) → docId основной фотографии.
    pub main_photos: BTreeMap<String, i64>,
    /// Ключ OpenRouter хранится только локально, в `%APPDATA%`.
    pub openrouter_key: String,
    pub text_model: String,
    pub image_model: String,
}

impl Config {
    pub fn main_version(&self, doc_id: i64) -> Option<&str> {
        self.main_versions.get(&doc_id.to_string()).map(|s| s.as_str())
    }
    pub fn set_main_version(&mut self, doc_id: i64, name: Option<String>) {
        match name {
            Some(n) => {
                self.main_versions.insert(doc_id.to_string(), n);
            }
            None => {
                self.main_versions.remove(&doc_id.to_string());
            }
        }
    }
    pub fn main_photo(&self, person_id: i64) -> Option<i64> {
        self.main_photos.get(&person_id.to_string()).copied()
    }
    pub fn set_main_photo(&mut self, person_id: i64, doc_id: i64) {
        self.main_photos.insert(person_id.to_string(), doc_id);
    }
}

pub struct TreeStore {
    pub cfg: Config,
    pub tree: Option<TreeData>,
    pub persons: HashMap<i64, Person>,
    pub nodes: HashMap<i64, LaidOutNode>,
    pub docs: HashMap<i64, Document>,
    pub photos_dir: Option<PathBuf>,
    pub current_file: Option<PathBuf>,
    pub current_folder: Option<PathBuf>,
    pub imported_folder: String,
    pub error: Option<String>,
    /// Счётчик изменений фото: по нему сбрасывается кэш картинок.
    pub photo_rev: u64,
    pub enhanced: HashSet<i64>,
}

impl TreeStore {
    pub fn new() -> Self {
        let mut s = TreeStore {
            cfg: Config::default(),
            tree: None,
            persons: HashMap::new(),
            nodes: HashMap::new(),
            docs: HashMap::new(),
            photos_dir: None,
            current_file: None,
            current_folder: None,
            imported_folder: String::new(),
            error: None,
            photo_rev: 0,
            enhanced: HashSet::new(),
        };
        if let Ok(text) = std::fs::read_to_string(app_data_dir().join("config.json")) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&text) {
                s.cfg = cfg;
            }
        }
        s
    }

    pub fn save_cfg(&self) {
        let dir = app_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(&self.cfg) {
            let _ = std::fs::write(dir.join("config.json"), text);
        }
    }

    pub fn imports_dir(&self) -> PathBuf {
        app_data_dir().join("Import")
    }

    /// Загрузка при старте: отладочный `FTR_TREE_FOLDER`, иначе последняя импортированная папка.
    pub fn load_at_startup(&mut self) {
        if let Ok(folder) = std::env::var("FTR_TREE_FOLDER") {
            if !folder.is_empty() {
                if let Err(e) = self.load_folder(Path::new(&folder)) {
                    log_line(&format!("FTR error: {e}"));
                    self.error = Some(e);
                }
                return;
            }
        }
        if let Some(name) = self.cfg.current_folder.clone() {
            let folder = self.imports_dir().join(&name);
            if folder.is_dir() {
                if let Err(e) = self.load_folder(&folder) {
                    log_line(&format!("FTR error: {e}"));
                    self.error = Some(e);
                }
            }
        }
    }

    fn sanitize(name: &str) -> String {
        let cleaned: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if cleaned.trim().is_empty() {
            "tree".into()
        } else {
            cleaned
        }
    }

    fn copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dest).map_err(|e| format!("{e}"))?;
        for entry in std::fs::read_dir(src).map_err(|e| format!("{e}"))? {
            let entry = entry.map_err(|e| format!("{e}"))?;
            let ft = entry.file_type().map_err(|e| format!("{e}"))?;
            let to = dest.join(entry.file_name());
            if ft.is_dir() {
                Self::copy_dir(&entry.path(), &to)?;
            } else {
                std::fs::copy(entry.path(), &to).map_err(|e| format!("{e}"))?;
            }
        }
        Ok(())
    }

    /// Импорт выбранной папки (с `.at5` и `.files`) или одиночного файла `.at5`/`.at4`.
    pub fn import(&mut self, path: &Path) -> Result<(), String> {
        let imports = self.imports_dir();
        std::fs::create_dir_all(&imports).map_err(|e| e.to_string())?;
        let dest;
        if path.is_dir() {
            let safe = Self::sanitize(
                &path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "tree".into()),
            );
            dest = imports.join(safe);
            if dest.exists() {
                let _ = std::fs::remove_dir_all(&dest);
            }
            Self::copy_dir(path, &dest)?;
        } else {
            let file_name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let stem = Self::sanitize(
                &path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "tree".into()),
            );
            dest = imports.join(stem);
            let _ = std::fs::remove_dir_all(&dest);
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            std::fs::copy(path, dest.join(&file_name)).map_err(|e| e.to_string())?;
            // соседний каталог фото <имя>.files
            let sidecar = format!(
                "{}.files",
                path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            );
            if let Some(parent) = path.parent() {
                let src = parent.join(&sidecar);
                if src.is_dir() {
                    let _ = Self::copy_dir(&src, &dest.join(&sidecar));
                }
            }
        }
        self.load_folder(&dest)
    }

    /// Ищет `.at5` (или `.at4`) в папке и загружает.
    pub fn load_folder(&mut self, folder: &Path) -> Result<(), String> {
        let mut at5_file: Option<PathBuf> = None;
        let mut other: Option<PathBuf> = None;
        let entries = std::fs::read_dir(folder).map_err(|e| format!("Ошибка чтения папки: {e}"))?;
        for e in entries.flatten() {
            let p = e.path();
            match p
                .extension()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default()
                .as_str()
            {
                "at5" if at5_file.is_none() => at5_file = Some(p),
                "at4" if other.is_none() => other = Some(p),
                _ => {}
            }
        }
        let file = at5_file
            .or(other)
            .ok_or_else(|| "В выбранной папке нет файла .at5".to_string())?;
        self.load_file(&file, folder)
    }

    fn load_file(&mut self, file: &Path, folder: &Path) -> Result<(), String> {
        let tree = at5::load_tree(file).map_err(|e| e.to_string())?;
        self.apply(tree, folder, file);
        Ok(())
    }

    fn apply(&mut self, tree: TreeData, folder: &Path, file: &Path) {
        self.persons = tree
            .dataset
            .persons
            .iter()
            .map(|p| (p.id, p.clone()))
            .collect();
        self.nodes = tree.layout.nodes.iter().map(|n| (n.id, n.clone())).collect();
        self.docs = tree.dataset.documents.iter().map(|d| (d.id, d.clone())).collect();
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let sidecar = folder.join(format!("{stem}.files"));
        self.photos_dir = Some(if sidecar.is_dir() { sidecar } else { folder.to_path_buf() });
        self.current_file = Some(file.to_path_buf());
        self.current_folder = Some(folder.to_path_buf());
        self.imported_folder = folder
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        self.tree = Some(tree);
        self.error = None;
        self.refresh_enhanced();
        self.cfg.current_folder = folder.file_name().map(|s| s.to_string_lossy().to_string());
        self.save_cfg();
        self.bump();
        let (p, f, d) = {
            let t = self.tree.as_ref().unwrap();
            (t.dataset.persons.len(), t.dataset.families.len(), t.dataset.documents.len())
        };
        log_line(&format!(
            "FTR loaded: {p} persons, {f} families, {d} documents, photosDir={:?}",
            self.photos_dir
        ));
    }

    fn reload(&mut self) {
        let file = self.current_file.clone();
        let folder = self.current_folder.clone();
        if let (Some(file), Some(folder)) = (file, folder) {
            if let Err(e) = self.load_file(&file, &folder) {
                log_line(&format!("FTR reload error: {e}"));
                self.error = Some(e);
            }
        }
    }

    // -------- избранное / основные фото / версии --------

    pub fn valid_favorite(&self) -> Option<i64> {
        self.cfg
            .favorite_person
            .filter(|id| self.persons.contains_key(id))
    }

    pub fn is_favorite(&self, id: i64) -> bool {
        self.cfg.favorite_person == Some(id)
    }

    pub fn toggle_favorite(&mut self, id: i64) {
        if self.cfg.favorite_person == Some(id) {
            self.cfg.favorite_person = None;
        } else {
            self.cfg.favorite_person = Some(id);
        }
        self.save_cfg();
    }

    pub fn main_photo_doc(&self, person: &Person) -> Option<i64> {
        if let Some(doc) = self.cfg.main_photo(person.id) {
            if person.photos.contains(&doc) {
                return Some(doc);
            }
        }
        person.photos.first().copied()
    }

    pub fn set_main_photo(&mut self, person_id: i64, doc_id: i64) {
        self.cfg.set_main_photo(person_id, doc_id);
        self.save_cfg();
        self.bump();
    }

    pub fn photo_url(&self, doc_id: i64) -> Option<PathBuf> {
        let doc = self.docs.get(&doc_id)?;
        let dir = self.photos_dir.as_ref()?;
        let path = dir.join(&doc.file_name);
        if path.is_file() {
            Some(path)
        } else {
            None
        }
    }

    /// Улучшенные версии фото по порядку: сначала `<имя>.enhanced.<ext>`,
    /// затем пронумерованные `<имя>.enhanced-<timestamp>.<ext>`.
    pub fn enhanced_urls(&self, doc_id: i64) -> Vec<PathBuf> {
        let (Some(doc), Some(dir)) = (self.docs.get(&doc_id), self.photos_dir.as_ref()) else {
            return Vec::new();
        };
        let name = &doc.file_name;
        let path = Path::new(name);
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| name.clone());
        let ext = path
            .extension()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let legacy = if ext.is_empty() {
            format!("{stem}.enhanced")
        } else {
            format!("{stem}.enhanced.{ext}")
        };
        let prefix = format!("{stem}.enhanced-");
        let mut stamped: Vec<(u64, PathBuf)> = Vec::new();
        let mut legacy_path: Option<PathBuf> = None;
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                if n == legacy {
                    legacy_path = Some(p);
                } else if let Some(rest) = n.strip_prefix(&prefix) {
                    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(ts) = digits.parse::<u64>() {
                        stamped.push((ts, p));
                    }
                }
            }
        }
        stamped.sort_by_key(|a| a.0);
        let mut out = Vec::new();
        if let Some(l) = legacy_path {
            out.push(l);
        }
        out.extend(stamped.into_iter().map(|(_, p)| p));
        out
    }

    pub fn main_image_url(&self, doc_id: i64) -> Option<PathBuf> {
        if let Some(name) = self.cfg.main_version(doc_id) {
            if let Some(p) = self
                .enhanced_urls(doc_id)
                .into_iter()
                .find(|p| p.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false))
            {
                return Some(p);
            }
        }
        self.photo_url(doc_id)
    }

    pub fn is_main_version(&self, doc_id: i64, url: &Path) -> bool {
        self.main_image_url(doc_id)
            .and_then(|p| p.file_name().map(|n| n.to_os_string()))
            .zip(url.file_name().map(|n| n.to_os_string()))
            .map(|(a, b)| a == b)
            .unwrap_or(false)
    }

    pub fn set_main_version(&mut self, doc_id: i64, url: Option<&Path>) {
        let Some(doc) = self.docs.get(&doc_id).cloned() else { return };
        let name = match url {
            Some(u) => {
                let n = u.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if n == doc.file_name {
                    None
                } else {
                    Some(n)
                }
            }
            None => None,
        };
        self.cfg.set_main_version(doc_id, name);
        self.save_cfg();
        self.bump();
    }

    pub fn has_enhanced(&self, doc_id: i64) -> bool {
        self.enhanced.contains(&doc_id)
    }

    pub fn refresh_enhanced(&mut self) {
        let ids: Vec<i64> = self.docs.keys().copied().collect();
        let mut set = HashSet::new();
        for id in ids {
            if !self.enhanced_urls(id).is_empty() {
                set.insert(id);
            }
        }
        self.enhanced = set;
        // Сбрасываем «основную» версию, если её файл удалён.
        let mut changed = false;
        let keys: Vec<i64> = self
            .cfg
            .main_versions
            .keys()
            .filter_map(|k| k.parse::<i64>().ok())
            .collect();
        for doc_id in keys {
            let Some(name) = self.cfg.main_version(doc_id).map(|s| s.to_string()) else { continue };
            let exists = self
                .enhanced_urls(doc_id)
                .iter()
                .any(|p| p.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false));
            if !exists {
                self.cfg.set_main_version(doc_id, None);
                changed = true;
            }
        }
        if changed {
            self.save_cfg();
        }
    }

    pub fn bump(&mut self) {
        self.photo_rev = self.photo_rev.wrapping_add(1);
    }

    fn doc_stem_ext(name: &str) -> (String, String) {
        let p = Path::new(name);
        (
            p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.to_string()),
            p.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        )
    }

    /// Сохраняет новую улучшенную версию рядом с оригиналом в `.files`
    /// (`<имя>.enhanced-<ts>.<ext>`), не перезаписывая прежние.
    pub fn save_enhanced(&mut self, doc_id: i64, data: &[u8]) -> Result<PathBuf, String> {
        let doc = self.docs.get(&doc_id).ok_or("Документ не найден в базе")?.clone();
        let dir = self.photos_dir.clone().ok_or("Не найден каталог с фотографиями (.files)")?;
        let (stem, ext) = Self::doc_stem_ext(&doc.file_name);
        let mut ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mk = |ts: u64| {
            let p = if ext.is_empty() {
                dir.join(format!("{stem}.enhanced-{ts}"))
            } else {
                dir.join(format!("{stem}.enhanced-{ts}.{ext}"))
            };
            p
        };
        let mut dest = mk(ts);
        while dest.exists() {
            ts += 1;
            dest = mk(ts);
        }
        at5::write_atomic(&dest, data).map_err(|e| format!("Не удалось записать файл: {e}"))?;
        self.refresh_enhanced();
        self.bump();
        log_line(&format!(
            "FTR enhanced: сохранено {} ({} bytes)",
            dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            data.len()
        ));
        Ok(dest)
    }

    pub fn delete_enhanced(&mut self, url: &Path) {
        let _ = std::fs::remove_file(url);
        self.refresh_enhanced();
        self.bump();
    }

    pub fn replace_photo(&mut self, doc_id: i64, source: &Path) -> Result<(), String> {
        let doc = self.docs.get(&doc_id).ok_or("Документ не найден в базе")?.clone();
        let dir = self.photos_dir.clone().ok_or("Не найден каталог с фотографиями (.files)")?;
        let n = at5::replace_photo_file(&dir, &doc.file_name, source).map_err(|e| e.to_string())?;
        self.bump();
        log_line(&format!("FTR photo: заменено {} ({n} bytes)", doc.file_name));
        Ok(())
    }

    /// Добавляет новое фото персоне (или событию): файл в `.files` + документ в базе.
    pub fn add_photo(&mut self, table: i64, rec_id: i64, prefix: &str, source: &Path) -> Result<(), String> {
        let file = self.current_file.clone().ok_or("Древо не загружено")?;
        let dir = self.photos_dir.clone().ok_or("Не найден каталог с фотографиями (.files)")?;
        let data = std::fs::read(source).map_err(|_| "Не удалось прочитать выбранный файл")?;
        if data.is_empty() {
            return Err("Не удалось прочитать выбранный файл".into());
        }
        let ext = source
            .extension()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let existing: HashSet<String> = self.docs.values().map(|d| d.file_name.clone()).collect();
        let name = at5::new_photo_file_name(&format!("{prefix}_{rec_id}"), &ext, |n| {
            existing.contains(n) || dir.join(n).exists()
        });
        let dest = dir.join(&name);
        at5::write_atomic(&dest, &data).map_err(|e| format!("Не удалось записать файл: {e}"))?;
        if let Err(e) = at5::insert_document(&file, &name, table, rec_id) {
            let _ = std::fs::remove_file(&dest);
            return Err(e.to_string());
        }
        self.reload();
        self.bump();
        log_line(&format!("FTR photo: добавлено {name} (table {table}, rec {rec_id})"));
        Ok(())
    }

    pub fn delete_photo(&mut self, doc_id: i64) -> Result<(), String> {
        let file = self.current_file.clone().ok_or("Древо не загружено")?;
        let doc = self.docs.get(&doc_id).ok_or("Документ не найден в базе")?.clone();
        at5::delete_document(&file, doc_id).map_err(|e| e.to_string())?;
        if let Some(dir) = self.photos_dir.as_ref() {
            let _ = std::fs::remove_file(dir.join(&doc.file_name));
        }
        // привязки к улучшенным версиям этого документа больше не нужны
        self.cfg.set_main_version(doc_id, None);
        self.reload();
        self.bump();
        log_line(&format!("FTR photo: удалено {} (doc {doc_id})", doc.file_name));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_flow_photos_favorites_and_persistence() {
        let base = std::env::temp_dir().join(format!("ft-flow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let appdata = base.join("appdata");
        std::fs::create_dir_all(&appdata).unwrap();
        std::env::set_var("APPDATA", &appdata);
        let tree_dir = base.join("Tree");
        at5::fixture::build(&tree_dir);

        let src1 = base.join("new1.png");
        let src2 = base.join("new2.jpg");
        std::fs::write(&src1, b"PNG-ONE").unwrap();
        std::fs::write(&src2, b"JPG-TWO").unwrap();

        let mut s = TreeStore::new();
        s.load_folder(&tree_dir).unwrap();
        assert_eq!(s.persons.len(), 9);
        assert_eq!(s.docs.len(), 10);
        assert_eq!(s.persons[&3].photos, vec![3]);

        // избранная персона
        s.toggle_favorite(3);
        assert_eq!(s.valid_favorite(), Some(3));

        // добавление фото персоне: документ в базе + файл в .files + перечитывание
        s.add_photo(13, 3, "person", &src1).unwrap();
        assert_eq!(s.persons[&3].photos.len(), 2);
        assert_eq!(s.docs.len(), 11);
        let new_doc = *s.persons[&3].photos.last().unwrap();
        let new_url = s.photo_url(new_doc).unwrap();
        assert_eq!(std::fs::read(&new_url).unwrap(), b"PNG-ONE");
        assert!(s.nodes.contains_key(&3));

        // основное фото персоны
        s.set_main_photo(3, new_doc);
        assert_eq!(s.main_photo_doc(&s.persons[&3]), Some(new_doc));

        // замена файла фото
        s.replace_photo(new_doc, &src2).unwrap();
        assert_eq!(std::fs::read(&new_url).unwrap(), b"JPG-TWO");

        // улучшенная версия + выбор основной версии
        let enhanced = s.save_enhanced(new_doc, b"ENHANCED-BYTES").unwrap();
        assert!(enhanced.exists());
        assert!(s.has_enhanced(new_doc));
        assert_eq!(s.enhanced_urls(new_doc).len(), 1);
        s.set_main_version(new_doc, Some(&enhanced));
        assert_eq!(s.main_image_url(new_doc).unwrap(), enhanced);
        assert!(s.is_main_version(new_doc, &enhanced));

        // персистентность конфигурации
        let s2 = TreeStore::new();
        assert_eq!(s2.cfg.favorite_person, Some(3));
        assert_eq!(s2.cfg.main_photo(3), Some(new_doc));
        assert_eq!(s2.cfg.main_version(new_doc).map(|x| x.to_string()), enhanced.file_name().map(|n| n.to_string_lossy().to_string()));

        // удаление улучшенной версии
        s.delete_enhanced(&enhanced);
        assert!(!enhanced.exists());
        assert!(!s.has_enhanced(new_doc));
        assert_eq!(s.main_image_url(new_doc).unwrap(), new_url);

        // удаление фото: документ, привязка и файл
        s.delete_photo(new_doc).unwrap();
        assert_eq!(s.persons[&3].photos, vec![3]);
        assert_eq!(s.docs.len(), 10);
        assert!(!new_url.exists());
        assert!(s.photo_url(3).is_some());

        // фото к событию (брак 110)
        s.add_photo(7, 110, "event", &src1).unwrap();
        let t = s.tree.as_ref().unwrap();
        let ev = t.dataset.persons.iter().flat_map(|p| p.events.iter()).find(|e| e.id == 110).unwrap();
        assert_eq!(ev.photos.len(), 2);

        let _ = std::fs::remove_dir_all(&base);
    }
}
