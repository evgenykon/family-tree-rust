//! Клиент OpenRouter: проверка ключа, список моделей, генерация улучшенного фото.

use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};

pub const DEFAULT_ENHANCE_PROMPT: &str = "Restore and enhance this old family photograph: remove scratches, dust and tears, fix fading and color cast, improve sharpness and dynamic range, natural colors. Keep the same people and their faces, identities, expressions, clothing and pose exactly as in the original; do not change the composition or add or remove objects.";

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub id: String,
    #[serde(default, rename = "name")]
    pub _name: String,
    #[serde(default)]
    pub architecture: Option<Architecture>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Architecture {
    #[serde(default)]
    pub output_modalities: Option<Vec<String>>,
}

impl Model {
    pub fn is_image_output(&self) -> bool {
        self.architecture
            .as_ref()
            .and_then(|a| a.output_modalities.as_ref())
            .map(|m| m.iter().any(|s| s == "image"))
            .unwrap_or(false)
    }
    pub fn is_text_output(&self) -> bool {
        self.architecture
            .as_ref()
            .and_then(|a| a.output_modalities.as_ref())
            .map(|m| m.iter().any(|s| s == "text"))
            .unwrap_or(false)
    }
}

fn error_message(body: &str) -> Option<String> {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(m) = v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
            return Some(m.to_string());
        }
        if let Some(m) = v.get("message").and_then(|m| m.as_str()) {
            return Some(m.to_string());
        }
    }
    let trimmed: String = body.chars().take(200).collect();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn get_with_timeout(url: &str, key: &str, timeout: u64) -> Result<(u16, String), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(timeout))
        .build();
    match agent.get(url).set("Authorization", &format!("Bearer {key}")).call() {
        Ok(resp) => {
            let code = resp.status();
            let body = resp.into_string().map_err(|e| e.to_string())?;
            Ok((code, body))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Ok((code, body))
        }
        Err(e) => Err(format!("Сеть недоступна: {e}")),
    }
}

/// `GET /api/v1/key` — проверка ключа.
pub fn check_key(key: &str) -> Result<(), String> {
    let (code, body) = get_with_timeout("https://openrouter.ai/api/v1/key", key, 20)?;
    if code == 200 {
        Ok(())
    } else {
        Err(format!(
            "Ключ не принят: {}",
            error_message(&body).unwrap_or_else(|| format!("HTTP {code}"))
        ))
    }
}

fn fetch_models(key: &str, query: &str) -> Result<Vec<Model>, String> {
    let url = format!("https://openrouter.ai/api/v1/models?{query}");
    let (code, body) = get_with_timeout(&url, key, 30)?;
    if code != 200 {
        return Err(error_message(&body).unwrap_or_else(|| format!("HTTP {code}")));
    }
    #[derive(Deserialize)]
    struct Payload {
        data: Vec<Model>,
    }
    let p: Payload = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(p.data)
}

/// Загружает текстовые и image-модели (дефолтный `/models` отдаёт не все image-модели,
/// поэтому два запроса с фильтром по output_modalities).
pub fn load_models(key: &str) -> Result<(Vec<Model>, Vec<Model>), String> {
    let texts = fetch_models(key, "output_modalities=text")?;
    let images = fetch_models(key, "output_modalities=image")?;
    let mut by_id: std::collections::HashMap<String, Model> = std::collections::HashMap::new();
    for m in texts.into_iter().chain(images.into_iter()) {
        by_id.insert(m.id.clone(), m);
    }
    let all: Vec<Model> = by_id
        .into_values()
        .filter(|m| !m.id.ends_with(":batch"))
        .collect();
    let mut text_models: Vec<Model> = all.iter().filter(|m| m.is_text_output()).cloned().collect();
    let mut image_models: Vec<Model> = all.iter().filter(|m| m.is_image_output()).cloned().collect();
    text_models.sort_by(|a, b| a.id.cmp(&b.id));
    image_models.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((text_models, image_models))
}

fn request_image(
    key: &str,
    model: &str,
    prompt: &str,
    data_url: Option<&str>,
) -> Result<Vec<u8>, (u16, String)> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(240))
        .build();
    let mut body = json!({ "model": model, "prompt": prompt });
    if let Some(url) = data_url {
        body["input_references"] = json!([{ "type": "image_url", "image_url": { "url": url } }]);
    }
    let resp = agent
        .post("https://openrouter.ai/api/v1/images")
        .set("Authorization", &format!("Bearer {key}"))
        .set("Content-Type", "application/json")
        .send_json(body);
    let (code, text) = match resp {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(code, r)) => (code, r.into_string().unwrap_or_default()),
        Err(e) => return Err((0, format!("Сеть недоступна: {e}"))),
    };
    if !(200..300).contains(&code) {
        return Err((
            code,
            error_message(&text).unwrap_or_else(|| format!("HTTP {code}")),
        ));
    }
    let json: Value = serde_json::from_str(&text).map_err(|e| (500, format!("Некорректный ответ OpenRouter: {e}")))?;
    let first = json
        .get("data")
        .and_then(|d| d.get(0))
        .ok_or((500, "Некорректный ответ OpenRouter".to_string()))?;
    if let Some(b64) = first.get("b64_json").and_then(|b| b.as_str()) {
        let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(cleaned) {
            return Ok(bytes);
        }
    }
    if let Some(url) = first.get("url").and_then(|u| u.as_str()) {
        if let Some(rest) = url.strip_prefix("data:") {
            if let Some((_, payload)) = rest.split_once(",") {
                let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
                if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(cleaned) {
                    return Ok(bytes);
                }
            }
        }
        if url.starts_with("http") {
            let img = agent.get(url).call().map_err(|e| (500, format!("Не удалось скачать результат: {e}")))?;
            let mut buf = Vec::new();
            use std::io::Read;
            img.into_reader()
                .read_to_end(&mut buf)
                .map_err(|e| (500, format!("Не удалось скачать результат: {e}")))?;
            if !buf.is_empty() {
                return Ok(buf);
            }
        }
    }
    Err((500, "Модель не вернула изображение".to_string()))
}

/// Улучшение фото через `/api/v1/images`. Если модель не принимает референсы
/// (400/422 с упоминанием reference) — повторяем запрос без исходного фото.
pub fn enhance_photo(key: &str, model: &str, prompt: &str, data: &[u8], mime: &str) -> Result<Vec<u8>, String> {
    if key.is_empty() {
        return Err("Сначала укажите API-ключ OpenRouter в настройках".into());
    }
    if model.is_empty() {
        return Err("Не выбрана модель генерации изображений в настройках".into());
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(data);
    let data_url = format!("data:{mime};base64,{b64}");
    match request_image(key, model, prompt, Some(&data_url)) {
        Ok(bytes) => Ok(bytes),
        Err((code, msg)) => {
            let low = msg.to_lowercase();
            if (code == 400 || code == 422) && (low.contains("reference") || low.contains("input_references")) {
                request_image(key, model, prompt, None).map_err(|(_, m)| m)
            } else {
                Err(msg)
            }
        }
    }
}

/// MIME по расширению файла.
pub fn mime_for(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .as_str()
    {
        "png" => "image/png",
        "webp" => "image/webp",
        "heic" | "heif" => "image/heic",
        "gif" => "image/gif",
        _ => "image/jpeg",
    }
}
