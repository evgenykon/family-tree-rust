//! Data model shared between the Rust parser, the CLI and the iOS app.
//!
//! Everything is serialized to JSON with camelCase keys so Swift `Codable`
//! structs can decode it directly.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Sex {
    M,
    F,
    U,
}

impl Sex {
    pub fn from_db(v: i64) -> Sex {
        match v {
            1 => Sex::M,
            2 => Sex::F,
            _ => Sex::U,
        }
    }
}

/// How the date was recorded in "Древо Жизни".
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DateKind {
    /// 0 — точная дата
    Exact,
    /// 1, 2 — приблизительная («около», «предположительно»)
    Approx,
    /// 4, 10 — период («между ... и ...»)
    Range,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DateValue {
    pub day: Option<u32>,
    pub month: Option<u32>,
    pub year: Option<i32>,
    pub day2: Option<u32>,
    pub month2: Option<u32>,
    pub year2: Option<i32>,
    pub kind: DateKind,
    /// Готовая строка для показа, например «12.03.1854» или «ок. 1906».
    pub text: String,
    /// Ключ для сортировки (YYYYMMDD).
    pub sort: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldValue {
    pub label: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    /// Русское название («Рождение», «Брак», …)
    pub title: String,
    /// GEDCOM-код типа события (BIRT, MARR, …), может быть пустым у своих типов.
    pub gedcom: String,
    pub date: Option<DateValue>,
    pub place: Option<String>,
    pub description: String,
    pub note: String,
    pub photos: Vec<i64>,
    pub fields: Vec<FieldValue>,
    /// Роль персоны в событии (если событие привязано к персоне).
    pub role: Option<String>,
}

impl Event {
    pub fn is_empty(&self) -> bool {
        self.date.is_none()
            && self.place.is_none()
            && self.description.is_empty()
            && self.note.is_empty()
            && self.photos.is_empty()
            && self.fields.is_empty()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: i64,
    pub sex: Sex,
    pub surname: String,
    pub given_name: String,
    pub patronymic: String,
    pub alt_surname: String,
    /// «Фамилия Имя Отчество» без лишних пробелов.
    pub display_name: String,
    pub birth: Option<DateValue>,
    pub death: Option<DateValue>,
    pub birth_place: Option<String>,
    pub death_place: Option<String>,
    pub occupation: String,
    pub phone: String,
    pub email: String,
    pub note: String,
    pub extra: Vec<FieldValue>,
    pub events: Vec<Event>,
    pub photos: Vec<i64>,
    pub father: Option<i64>,
    pub mother: Option<i64>,
    pub spouses: Vec<i64>,
    pub children: Vec<i64>,
    pub siblings: Vec<i64>,
}

impl Person {
    pub fn short_name(&self) -> String {
        let mut s = self.surname.clone();
        if !s.is_empty() && !self.given_name.is_empty() {
            s.push(' ');
        }
        s.push_str(&self.given_name);
        if s.is_empty() {
            s = format!("Персона #{}", self.id);
        }
        s
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub id: i64,
    pub husband: Option<i64>,
    pub wife: Option<i64>,
    pub children: Vec<i64>,
    pub marriage: Option<Event>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: i64,
    /// Имя файла (без пути), лежит в каталоге `<имя базы>.files`.
    pub file_name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    pub format: String,
    pub source: String,
    pub title: String,
    pub persons: Vec<Person>,
    pub families: Vec<Family>,
    pub documents: Vec<Document>,
    /// Дополнительные поля, не разложенные по модели (на будущее).
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

impl Dataset {
    pub fn person(&self, id: i64) -> Option<&Person> {
        self.persons.iter().find(|p| p.id == id)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LaidOutNode {
    pub id: i64,
    pub x: f64,
    pub y: f64,
    pub generation: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub node_width: f64,
    pub node_height: f64,
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<LaidOutNode>,
    /// Персона, на которой стоит центрировать вид (больше всего потомков).
    pub focus: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TreeData {
    pub dataset: Dataset,
    pub layout: Layout,
}
