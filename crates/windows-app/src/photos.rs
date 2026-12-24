//! Кэш картинок: декодируем файлы через `image` и загружаем текстуры в egui.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct PhotoCache {
    thumbs: HashMap<PathBuf, Option<Loaded>>,
    fulls: HashMap<(PathBuf, u32), Option<Loaded>>,
}

#[derive(Clone)]
pub struct Loaded {
    pub texture: TextureHandle,
    pub size: [u32; 2],
}

impl PhotoCache {
    pub fn new() -> Self {
        PhotoCache {
            thumbs: HashMap::new(),
            fulls: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.thumbs.clear();
        self.fulls.clear();
    }

    /// Миниатюра: уменьшенная копия (не больше `max` по стороне).
    pub fn thumb(&mut self, ctx: &egui::Context, path: &Path, max: u32) -> Option<Loaded> {
        if let Some(v) = self.thumbs.get(path) {
            return v.clone();
        }
        let loaded = load_texture(ctx, path, max);
        self.thumbs.insert(path.to_path_buf(), loaded.clone());
        loaded
    }

    /// Полноразмерная версия для просмотра (с ограничением по стороне).
    pub fn full(&mut self, ctx: &egui::Context, path: &Path, max_side: u32) -> Option<Loaded> {
        let key = (path.to_path_buf(), max_side);
        if let Some(v) = self.fulls.get(&key) {
            return v.clone();
        }
        let loaded = load_texture(ctx, path, max_side);
        self.fulls.insert(key, loaded.clone());
        loaded
    }
}

fn load_texture(ctx: &egui::Context, path: &Path, max: u32) -> Option<Loaded> {
    let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let img = reader.decode().ok()?;
    let img = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width(), rgba.height()];
    if size[0] == 0 || size[1] == 0 {
        return None;
    }
    let color = ColorImage::from_rgba_unmultiplied(
        [size[0] as usize, size[1] as usize],
        rgba.as_raw(),
    );
    let name = format!("photo:{}", path.to_string_lossy());
    let texture = ctx.load_texture(name, color, TextureOptions::LINEAR);
    Some(Loaded { texture, size })
}
