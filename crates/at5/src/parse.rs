//! Parser for the `.at5` format — the SQLite database used by
//! «Древо Жизни 5» (Genery Software).
//!
//! Layout of the useful tables (verified against real files):
//! * `Persons` — person records: `id`, `sex` (1=муж, 2=жен), `birth_id`, `death_id`.
//! * `Events` / `EventTypes` / `EventRoles` / `EventDetails` — events and
//!   their participants. A birth event (BIRT) holds the child as the main
//!   role and the father/mother as gendered roles; a marriage event (MARR)
//!   holds husband/wife roles. That is where family links come from.
//! * `Fields` + `ValuesStr/ValuesNum/ValuesDates/ValuesLinks` — an EAV store.
//!   `rec_table` is the logical table: 4 = Documents, 7 = Events,
//!   13 = Persons, 14 = Places.
//! * `Places` — hierarchy (`parent_id`), names in `ValuesStr` f_id 93/94.
//! * `Documents` — media files stored next to the DB in `<name>.files`.

use crate::model::*;
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const TABLE_EVENTS: i64 = 7;
const TABLE_PERSONS: i64 = 13;
const TABLE_PLACES: i64 = 14;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("это не файл Древа Жизни 5 (.at5): {0}")]
    NotAt5(String),
    #[error("формат .at4 (Absolute Database) пока не поддерживается: {0}")]
    At4(String),
    #[error("{0}")]
    Other(String),
}

pub fn detect_format(path: &Path) -> Result<&'static str, Error> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 32];
    let n = f.read(&mut head)?;
    let head = &head[..n];
    if head.starts_with(b"SQLite format 3\0") {
        Ok("at5")
    } else if head.starts_with(b"ABS0LUTEDATABASE") {
        Ok("at4")
    } else {
        Err(Error::NotAt5("неизвестный заголовок файла".into()))
    }
}

fn event_title(gedcom: &str) -> &'static str {
    match gedcom {
        "BIRT" => "Рождение",
        "DEAT" => "Смерть",
        "MARR" => "Брак",
        "DIV" => "Развод",
        "RESI" => "Проживание",
        "OCCU" => "Работа",
        "EDUC" => "Образование",
        "GRAD" => "Выпуск",
        "CHR" => "Крещение",
        "BAPM" => "Крещение",
        "BURI" => "Погребение",
        "CREM" => "Кремация",
        "ADOP" => "Усыновление",
        "CONF" => "Конфирмация",
        "EMIG" => "Эмиграция",
        "IMMI" => "Иммиграция",
        "NATU" => "Натурализация",
        "PROB" => "Наследование",
        "WILL" => "Завещание",
        "RETI" => "Пенсия",
        "ENGA" => "Помолвка",
        "ANUL" => "Аннулирование брака",
        "DIVF" => "Развод (помолвка)",
        "MARB" => "Помолвка",
        "MARC" => "Брачный контракт",
        "MARL" => "Брачная лицензия",
        "MARS" => "Брачное соглашение",
        "FCOM" => "Первое причастие",
        "ORDN" => "Рукоположение",
        "BLES" => "Благословение",
        "BARM" => "Бар-мицва",
        "BASM" => "Бат-мицва",
        "CHRA" => "Взрослое крещение",
        _ => "Событие",
    }
}

fn field_label(rec_table: i64, f_id: i64) -> String {
    match (rec_table, f_id) {
        (TABLE_PERSONS, 64) => "Фамилия".into(),
        (TABLE_PERSONS, 65) => "Другая фамилия".into(),
        (TABLE_PERSONS, 66) => "Имя".into(),
        (TABLE_PERSONS, 67) => "Отчество".into(),
        (TABLE_PERSONS, 63) => "Место".into(),
        (TABLE_PERSONS, 73) => "Профессия".into(),
        (TABLE_PERSONS, 85) => "Телефон".into(),
        (TABLE_PERSONS, 86) => "Email".into(),
        (TABLE_PERSONS, 89) => "Примечание".into(),
        (TABLE_EVENTS, 27) => "Описание".into(),
        (TABLE_EVENTS, 37) => "Примечание".into(),
        (TABLE_EVENTS, 39) => "Род войск".into(),
        (TABLE_EVENTS, 40) => "Звание".into(),
        (TABLE_EVENTS, 41) => "Место работы".into(),
        (TABLE_EVENTS, 42) => "Должность".into(),
        (TABLE_EVENTS, 43) => "Учебное заведение".into(),
        (TABLE_EVENTS, 44) => "Специальность".into(),
        (_, f) => format!("Поле {}", f),
    }
}

fn fmt_date(d: Option<i64>, m: Option<i64>, y: Option<i64>) -> Option<String> {
    match (d, m, y) {
        (Some(d), Some(m), Some(y)) => Some(format!("{:02}.{:02}.{}", d, m, y)),
        (None, Some(m), Some(y)) => Some(format!("{:02}.{}", m, y)),
        (_, _, Some(y)) => Some(format!("{}", y)),
        (_, _, None) => None,
    }
}

fn build_date(
    d: Option<i64>,
    m: Option<i64>,
    y: Option<i64>,
    d2: Option<i64>,
    m2: Option<i64>,
    y2: Option<i64>,
    db_type: i64,
    sortdate: Option<i64>,
) -> Option<DateValue> {
    if d.is_none() && m.is_none() && y.is_none() && y2.is_none() && d2.is_none() && m2.is_none() {
        return None;
    }
    let kind = match db_type {
        0 => DateKind::Exact,
        4 | 10 => DateKind::Range,
        1 | 2 => DateKind::Approx,
        _ => DateKind::Exact,
    };
    let first = fmt_date(d, m, y);
    let second = fmt_date(d2, m2, y2);
    let text = match kind {
        DateKind::Range => match (&first, &second) {
            (Some(a), Some(b)) => format!("с {} по {}", a, b),
            (Some(a), None) => format!("с {}", a),
            (None, Some(b)) => format!("до {}", b),
            _ => String::new(),
        },
        DateKind::Approx => match &first {
            Some(a) => format!("ок. {}", a),
            None => second.map(|b| format!("ок. {}", b)).unwrap_or_default(),
        },
        DateKind::Exact => first
            .or(second)
            .map(|s| s.to_string())
            .unwrap_or_default(),
    };
    if text.is_empty() {
        return None;
    }
    let sort = sortdate.unwrap_or_else(|| {
        y.unwrap_or(0) * 10000 + m.unwrap_or(0) * 100 + d.unwrap_or(0)
    });
    Some(DateValue {
        day: d.map(|v| v as u32),
        month: m.map(|v| v as u32),
        year: y.map(|v| v as i32),
        day2: d2.map(|v| v as u32),
        month2: m2.map(|v| v as u32),
        year2: y2.map(|v| v as i32),
        kind,
        text,
        sort,
    })
}

type Strings = HashMap<(i64, i64, i64), String>;

/// Декодирует полный текст из `vblob` (UTF-8, иногда с нулевым байтом в конце).
fn decode_blob(bytes: &[u8]) -> Option<String> {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    let slice = &bytes[..end];
    if slice.is_empty() {
        return None;
    }
    String::from_utf8(slice.to_vec())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn load_strings(conn: &Connection) -> Result<Strings, Error> {
    let main_lang: i64 = conn
        .query_row("SELECT COALESCE(mainlang_id, 1) FROM Global LIMIT 1", [], |r| r.get(0))
        .unwrap_or(1);
    // В «Древе Жизни» длинные тексты (примечания, описания событий, заметки)
    // не влезают в vstr (обрезается на ~120 символах) — полный текст лежит
    // в vblob. Поэтому vblob приоритетнее.
    let mut stmt = conn.prepare(
        "SELECT rec_table, rec_id, f_id, vstr, vblob FROM ValuesStr \
         WHERE rec_db_id = 0 AND ((vstr IS NOT NULL AND vstr <> '') OR vblob IS NOT NULL) \
         ORDER BY (lang_id <> ?1), lang_id",
    )?;
    let rows = stmt.query_map([main_lang], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<Vec<u8>>>(4)?,
        ))
    })?;
    let mut map = Strings::new();
    for row in rows {
        let (t, rec, f, vstr, vblob) = row?;
        let value = vblob
            .as_deref()
            .and_then(decode_blob)
            .or_else(|| vstr.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        if let Some(v) = value {
            map.entry((t, rec, f)).or_insert(v);
        }
    }
    Ok(map)
}

fn s_str(strings: &Strings, table: i64, rec: i64, field: i64) -> Option<String> {
    strings
        .get(&(table, rec, field))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn load_dates(conn: &Connection) -> Result<HashMap<(i64, i64, i64), DateValue>, Error> {
    let mut stmt = conn.prepare(
        "SELECT rec_table, rec_id, f_id, d, m, y, d2, m2, y2, type, sortdate \
         FROM ValuesDates WHERE rec_db_id = 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, Option<i64>>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, Option<i64>>(5)?,
            r.get::<_, Option<i64>>(6)?,
            r.get::<_, Option<i64>>(7)?,
            r.get::<_, Option<i64>>(8)?,
            r.get::<_, Option<i64>>(9)?,
            r.get::<_, Option<i64>>(10)?,
        ))
    })?;
    let mut map = HashMap::new();
    for row in rows {
        let (t, rec, f, d, m, y, d2, m2, y2, ty, sortdate) = row?;
        if let Some(dv) = build_date(d, m, y, d2, m2, y2, ty.unwrap_or(0), sortdate) {
            map.entry((t, rec, f)).or_insert(dv);
        }
    }
    Ok(map)
}

fn load_places(conn: &Connection, strings: &Strings) -> Result<HashMap<i64, String>, Error> {
    let mut parents: HashMap<i64, Option<i64>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT id, parent_id FROM Places WHERE db_id = 0")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)))?;
    for row in rows {
        let (id, parent) = row?;
        parents.insert(id, parent);
    }
    let own = |id: i64| -> Option<String> {
        s_str(strings, TABLE_PLACES, id, 93).or_else(|| s_str(strings, TABLE_PLACES, id, 94))
    };
    let mut full: HashMap<i64, String> = HashMap::new();
    for &id in parents.keys() {
        let mut parts: Vec<String> = Vec::new();
        let mut cur = Some(id);
        let mut seen = HashSet::new();
        while let Some(pid) = cur {
            if !seen.insert(pid) {
                break;
            }
            if let Some(name) = own(pid) {
                parts.push(name);
            }
            cur = parents.get(&pid).copied().flatten();
        }
        parts.reverse();
        if !parts.is_empty() {
            full.insert(id, parts.join(", "));
        }
    }
    Ok(full)
}

#[derive(Debug, Clone)]
struct RoleInfo {
    is_main: bool,
    is_male: bool,
    is_female: bool,
    /// Нейтральная роль-участник (оба названия, но ismain = 0) — для событий
    /// без явной главной роли (образование, работа, проживание) это сам субъект.
    is_neutral: bool,
}

/// Парсит `.at5` и возвращает нормализованный набор данных.
pub fn parse_at5(path: &Path) -> Result<Dataset, Error> {
    match detect_format(path)? {
        "at5" => {}
        "at4" => return Err(Error::At4("конвертируйте файл в .at5".into())),
        other => return Err(Error::NotAt5(other.to_string())),
    }
    let source = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let strings = load_strings(&conn)?;
    let dates = load_dates(&conn)?;
    let places = load_places(&conn, &strings)?;

    // --- EventRoles: как классифицировать участников события ---------------
    let mut role_info: HashMap<i64, RoleInfo> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(et_id, 0), COALESCE(ismain, 0), mnamelocale, fnamelocale \
             FROM EventRoles WHERE db_id = -1",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })?;
        for row in rows {
            let (id, _et_id, ismain, mn, fnm) = row?;
            role_info.insert(
                id,
                RoleInfo {
                    // главная роль события: и мужское, и женское название + флаг ismain.
                    // Без флага нейтральные роли-участники (id 26, et_id NULL) ошибочно
                    // считались «ребёнком» и дублировали события «Рождение».
                    is_main: ismain != 0 && mn.is_some() && fnm.is_some(),
                    is_male: mn.is_some() && fnm.is_none(),
                    is_female: fnm.is_some() && mn.is_none(),
                    is_neutral: ismain == 0 && mn.is_some() && fnm.is_some(),
                },
            );
        }
    }

    // --- типы событий -------------------------------------------------------
    let mut event_types: HashMap<i64, (String, String)> = HashMap::new(); // id -> (gedcom, title)
    {
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(gedname, '') FROM EventTypes \
             WHERE db_id = -1 OR db_id = 0 ORDER BY (db_id = 0)",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, ged) = row?;
            if event_types.contains_key(&id) {
                continue;
            }
            let title = if ged.is_empty() {
                "Событие".to_string()
            } else {
                event_title(&ged).to_string()
            };
            event_types.insert(id, (ged, title));
        }
    }

    // --- документы и их привязки -------------------------------------------
    let mut doc_names: HashMap<i64, String> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT id, COALESCE(path, '') FROM Documents WHERE db_id = 0")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, path) = row?;
            let name = Path::new(&path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or(path);
            doc_names.insert(id, name);
        }
    }
    let mut owner_photos: HashMap<(i64, i64), Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT rec_table, rec_id, d_id FROM DocumentDetails \
             WHERE rec_db_id = 0 ORDER BY COALESCE(d_ord, 0), d_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (t, rec, d) = row?;
            owner_photos.entry((t, rec)).or_default().push(d);
        }
    }
    let photos_of = |table: i64, rec: i64| -> Vec<i64> {
        owner_photos
            .get(&(table, rec))
            .map(|v| {
                let mut seen = HashSet::new();
                v.iter()
                    .copied()
                    .filter(|d| doc_names.contains_key(d) && seen.insert(*d))
                    .collect()
            })
            .unwrap_or_default()
    };

    // --- места у событий и персон ------------------------------------------
    let mut event_place: HashMap<i64, i64> = HashMap::new(); // event -> place
    let mut person_place: HashMap<i64, i64> = HashMap::new(); // person -> place
    {
        let mut stmt = conn.prepare(
            "SELECT rec_table, rec_id, f_id, vlink_id FROM ValuesLinks \
             WHERE rec_db_id = 0 AND vlink_table = 14 AND rec_table IN (7, 13)",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (t, rec, f, place_id) = row?;
            match (t, f) {
                (TABLE_EVENTS, 28) => {
                    event_place.entry(rec).or_insert(place_id);
                }
                (TABLE_PERSONS, 63) => {
                    person_place.entry(rec).or_insert(place_id);
                }
                _ => {}
            }
        }
    }

    // --- события ------------------------------------------------------------
    let mut event_type_of: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT id, et_id FROM Events WHERE db_id = 0")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (id, et) = row?;
            event_type_of.insert(id, et);
        }
    }

    // Собираем «сырые» события один раз, потом клонируем в карточки.
    let build_event = |eid: i64| -> Option<Event> {
        let et_id = *event_type_of.get(&eid)?;
        let (gedcom, title) = event_types
            .get(&et_id)
            .cloned()
            .unwrap_or_else(|| (String::new(), "Событие".into()));
        let date = dates
            .get(&(TABLE_EVENTS, eid, 29))
            .cloned();
        let place = event_place.get(&eid).and_then(|pid| places.get(pid).cloned());
        let description = s_str(&strings, TABLE_EVENTS, eid, 27).unwrap_or_default();
        let note = s_str(&strings, TABLE_EVENTS, eid, 37).unwrap_or_default();
        let mut fields: Vec<FieldValue> = Vec::new();
        // прочие текстовые поля события (свои/стандартные)
        for (&(t, rec, f), v) in strings.iter() {
            if t != TABLE_EVENTS || rec != eid || f == 27 || f == 37 {
                continue;
            }
            fields.push(FieldValue {
                label: field_label(TABLE_EVENTS, f),
                value: v.clone(),
            });
        }
        fields.sort_by(|a, b| a.label.cmp(&b.label));
        let photos = photos_of(TABLE_EVENTS, eid);
        Some(Event {
            id: eid,
            title,
            gedcom,
            date,
            place,
            description,
            note,
            photos,
            fields,
            role: None,
        })
    };

    // --- участники событий -------------------------------------------------
    let mut person_events: HashMap<i64, Vec<Event>> = HashMap::new();
    let mut birth_of: HashMap<i64, i64> = HashMap::new(); // child -> event id
    let mut death_of: HashMap<i64, i64> = HashMap::new(); // person -> event id
    let mut father_of: HashMap<i64, i64> = HashMap::new(); // child -> father person id
    let mut mother_of: HashMap<i64, i64> = HashMap::new(); // child -> mother person id
    // event id -> (main, male, female) person ids
    let mut ev_main: HashMap<i64, i64> = HashMap::new();
    let mut ev_male: HashMap<i64, i64> = HashMap::new();
    let mut ev_female: HashMap<i64, i64> = HashMap::new();

    {
        let mut stmt = conn.prepare(
            "SELECT p_id, e_id, er_id FROM EventDetails WHERE db_id = 0",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (pid, eid, erid) = row?;
            let et_id = match event_type_of.get(&eid) {
                Some(v) => *v,
                None => continue,
            };
            let ri = match role_info.get(&erid) {
                Some(r) => r,
                None => continue,
            };
            let (gedcom, _title) = event_types
                .get(&et_id)
                .cloned()
                .unwrap_or_else(|| (String::new(), "Событие".into()));

            if ri.is_main {
                ev_main.entry(eid).or_insert(pid);
            } else if ri.is_male {
                ev_male.entry(eid).or_insert(pid);
            } else if ri.is_female {
                ev_female.entry(eid).or_insert(pid);
            }

            match gedcom.as_str() {
                "BIRT" | "CHR" | "BAPM" | "ADOP" => {
                    if ri.is_main {
                        birth_of.entry(pid).or_insert(eid);
                    }
                }
                "DEAT" | "BURI" | "CREM" => {
                    if ri.is_main {
                        death_of.entry(pid).or_insert(eid);
                    }
                }
                _ => {}
            }

            if let Some(mut ev) = build_event(eid) {
                if ev.is_empty() {
                    continue;
                }
                let role_label = role_name(Some(ri), &gedcom);
                ev.role = Some(role_label);
                let list = person_events.entry(pid).or_default();
                if !list.iter().any(|e| e.id == eid) {
                    list.push(ev);
                }
            }
        }
    }

    // Родители из событий рождения: ребёнок = main, отец = male-роль, мать = female-роль
    for (&child, &eid) in birth_of.iter() {
        let et_id = event_type_of.get(&eid).copied().unwrap_or(0);
        let ged = event_types
            .get(&et_id)
            .map(|(g, _)| g.as_str())
            .unwrap_or("");
        if !matches!(ged, "BIRT" | "CHR" | "BAPM" | "ADOP") {
            continue;
        }
        if let Some(&f) = ev_male.get(&eid) {
            if f != child {
                father_of.entry(child).or_insert(f);
            }
        }
        if let Some(&m) = ev_female.get(&eid) {
            if m != child {
                mother_of.entry(child).or_insert(m);
            }
        }
    }

    // --- персоны ------------------------------------------------------------
    let mut raw_persons: Vec<(i64, i64, Option<i64>, Option<i64>)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(sex, 0), birth_id, death_id FROM Persons \
             WHERE db_id = 0 ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<i64>>(3)?,
            ))
        })?;
        for row in rows {
            raw_persons.push(row?);
        }
    }

    // --- семьи: браки + дети ------------------------------------------------
    let mut families: Vec<Family> = Vec::new();
    let mut family_index: HashMap<(Option<i64>, Option<i64>), usize> = HashMap::new();
    let mut family_id_counter = 1i64;

    let mut ensure_family = |husband: Option<i64>,
                             wife: Option<i64>,
                             marriage: Option<Event>,
                             families: &mut Vec<Family>,
                             index: &mut HashMap<(Option<i64>, Option<i64>), usize>|
     -> usize {
        let key = (husband, wife);
        if let Some(&i) = index.get(&key) {
            if families[i].marriage.is_none() {
                families[i].marriage = marriage;
            }
            return i;
        }
        let i = families.len();
        let id = family_id_counter;
        family_id_counter += 1;
        families.push(Family {
            id,
            husband,
            wife,
            children: Vec::new(),
            marriage,
        });
        index.insert(key, i);
        i
    };

    // Медовые/брачные события: et_id с gedname MARR
    let marriage_events: Vec<i64> = event_type_of
        .iter()
        .filter(|(eid, et)| {
            event_types
                .get(et)
                .map(|(g, _)| g == "MARR")
                .unwrap_or(false)
                && ev_male.contains_key(eid)
                && ev_female.contains_key(eid)
        })
        .map(|(eid, _)| *eid)
        .collect();
    let mut marriage_event_ids: Vec<i64> = Vec::new();
    for &eid in &marriage_events {
        let h = ev_male.get(&eid).copied();
        let w = ev_female.get(&eid).copied();
        let ev = build_event(eid);
        let idx = ensure_family(h, w, ev, &mut families, &mut family_index);
        marriage_event_ids.push(idx as i64);
    }

    // Дети: из BIRT-событий, где есть main-ребёнок и хотя бы один родитель
    let mut children_of: HashMap<i64, Vec<i64>> = HashMap::new();
    for (&child, &eid) in birth_of.iter() {
        let _ = eid;
        let f = father_of.get(&child).copied();
        let m = mother_of.get(&child).copied();
        if f.is_none() && m.is_none() {
            continue;
        }
        let idx = ensure_family(f, m, None, &mut families, &mut family_index);
        if !families[idx].children.contains(&child) {
            families[idx].children.push(child);
        }
        if let Some(f) = f {
            children_of.entry(f).or_default().push(child);
        }
        if let Some(m) = m {
            children_of.entry(m).or_default().push(child);
        }
    }
    let _ = marriage_event_ids;

    // --- сборка персон ------------------------------------------------------
    let mut persons: Vec<Person> = Vec::with_capacity(raw_persons.len());
    let mut by_id: HashMap<i64, usize> = HashMap::new();
    for (id, sex_raw, birth_id, death_id) in &raw_persons {
        let id = *id;
        let sex = Sex::from_db(*sex_raw);
        let surname = s_str(&strings, TABLE_PERSONS, id, 64).unwrap_or_default();
        let given_name = s_str(&strings, TABLE_PERSONS, id, 66).unwrap_or_default();
        let patronymic = s_str(&strings, TABLE_PERSONS, id, 67).unwrap_or_default();
        let alt_surname = s_str(&strings, TABLE_PERSONS, id, 65).unwrap_or_default();
        let occupation = s_str(&strings, TABLE_PERSONS, id, 73).unwrap_or_default();
        let phone = s_str(&strings, TABLE_PERSONS, id, 85).unwrap_or_default();
        let email = s_str(&strings, TABLE_PERSONS, id, 86).unwrap_or_default();
        let note = s_str(&strings, TABLE_PERSONS, id, 89).unwrap_or_default();
        let mut extra: Vec<FieldValue> = Vec::new();
        if let Some(pid) = person_place.get(&id) {
            if let Some(name) = places.get(pid) {
                extra.push(FieldValue {
                    label: "Место".into(),
                    value: name.clone(),
                });
            }
        }
        for (&(t, rec, f), v) in strings.iter() {
            if t != TABLE_PERSONS || rec != id {
                continue;
            }
            if matches!(f, 63 | 64 | 65 | 66 | 67 | 73 | 85 | 86 | 89) {
                continue;
            }
            extra.push(FieldValue {
                label: field_label(TABLE_PERSONS, f),
                value: v.clone(),
            });
        }
        extra.sort_by(|a, b| a.label.cmp(&b.label));

        let birth_ev_id = birth_of
            .get(&id)
            .copied()
            .or_else(|| birth_id.filter(|e| event_type_of.contains_key(e)));
        let death_ev_id = death_of
            .get(&id)
            .copied()
            .or_else(|| death_id.filter(|e| event_type_of.contains_key(e)));

        let ev_info = |eid: i64| -> (Option<DateValue>, Option<String>) {
            let d = dates.get(&(TABLE_EVENTS, eid, 29)).cloned();
            let p = event_place.get(&eid).and_then(|pid| places.get(pid).cloned());
            (d, p)
        };
        let (birth, birth_place) = birth_ev_id.map(ev_info).unwrap_or((None, None));
        let (death, death_place) = death_ev_id.map(ev_info).unwrap_or((None, None));

        let mut events = person_events.remove(&id).unwrap_or_default();
        // приоритет: рождение → смерть → остальные, внутри — по дате
        events.sort_by(|a, b| {
            let rank = |e: &Event| match e.gedcom.as_str() {
                "BIRT" => 0,
                "DEAT" => 1,
                "MARR" => 2,
                _ => 3,
            };
            rank(a)
                .cmp(&rank(b))
                .then(a.date.as_ref().map(|d| d.sort).unwrap_or(0).cmp(&b.date.as_ref().map(|d| d.sort).unwrap_or(0)))
        });

        let display_name = {
            let parts: Vec<&str> = [surname.as_str(), given_name.as_str(), patronymic.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if parts.is_empty() {
                format!("Персона #{}", id)
            } else {
                parts.join(" ")
            }
        };

        let person = Person {
            id,
            sex,
            surname,
            given_name,
            patronymic,
            alt_surname,
            display_name,
            birth,
            death,
            birth_place,
            death_place,
            occupation,
            phone,
            email,
            note,
            extra,
            events,
            photos: photos_of(TABLE_PERSONS, id),
            father: father_of.get(&id).copied(),
            mother: mother_of.get(&id).copied(),
            spouses: Vec::new(),
            children: children_of.remove(&id).unwrap_or_default(),
            siblings: Vec::new(),
        };
        by_id.insert(id, persons.len());
        persons.push(person);
    }

    // Связи: супруги и сиблинги
    for fam in families.iter() {
        if let Some(h) = fam.husband {
            if let Some(&i) = by_id.get(&h) {
                if let Some(w) = fam.wife {
                    if !persons[i].spouses.contains(&w) {
                        persons[i].spouses.push(w);
                    }
                }
            }
        }
        if let Some(w) = fam.wife {
            if let Some(&i) = by_id.get(&w) {
                if let Some(h) = fam.husband {
                    if !persons[i].spouses.contains(&h) {
                        persons[i].spouses.push(h);
                    }
                }
            }
        }
    }
    // дети и сиблинги
    for i in 0..persons.len() {
        let father = persons[i].father;
        let mother = persons[i].mother;
        let mut kids: Vec<i64> = Vec::new();
        if let Some(f) = father {
            if let Some(&fi) = by_id.get(&f) {
                for c in persons[fi].children.iter() {
                    if *c != persons[i].id && !kids.contains(c) {
                        kids.push(*c);
                    }
                }
            }
        }
        if let Some(m) = mother {
            if let Some(&mi) = by_id.get(&m) {
                for c in persons[mi].children.iter() {
                    if *c != persons[i].id && !kids.contains(c) && !kids.contains(c) {
                        kids.push(*c);
                    }
                }
            }
        }
        persons[i].siblings = kids;
    }

    // документы
    let documents: Vec<Document> = {
        let mut v: Vec<Document> = doc_names
            .iter()
            .map(|(id, file_name)| Document {
                id: *id,
                file_name: file_name.clone(),
            })
            .collect();
        v.sort_by_key(|d| d.id);
        v
    };

    // сортируем семьи по id, детей — по дате рождения
    families.sort_by_key(|f| f.id);
    let birth_rank: HashMap<i64, i64> = persons
        .iter()
        .map(|p| {
            (
                p.id,
                p.birth.as_ref().map(|d| d.sort).unwrap_or(i64::MAX / 2),
            )
        })
        .collect();
    let birth_sort = |id: i64| -> i64 { birth_rank.get(&id).copied().unwrap_or(i64::MAX / 2) };
    for f in families.iter_mut() {
        f.children.sort_by_key(|c| birth_sort(*c));
    }
    for p in persons.iter_mut() {
        p.children.sort_by_key(|c| birth_sort(*c));
        p.siblings.sort_by_key(|c| birth_sort(*c));
    }

    let extra = BTreeMap::new();

    Ok(Dataset {
        format: "at5".into(),
        source,
        title,
        persons,
        families,
        documents,
        extra,
    })
}

fn role_name(role: Option<&RoleInfo>, gedcom: &str) -> String {
    match gedcom {
        "BIRT" | "CHR" | "BAPM" | "ADOP" => match role {
            Some(r) if r.is_main => "Ребёнок",
            Some(r) if r.is_male => "Отец",
            Some(r) if r.is_female => "Мать",
            _ => "Участник",
        },
        "MARR" | "ENGA" | "MARB" | "MARC" | "MARL" | "MARS" => match role {
            Some(r) if r.is_male => "Муж",
            Some(r) if r.is_female => "Жена",
            _ => "Супруг",
        },
        "DIV" | "ANUL" => match role {
            Some(r) if r.is_male => "Муж",
            Some(r) if r.is_female => "Жена",
            _ => "Участник",
        },
        "DEAT" | "BURI" | "CREM" => match role {
            Some(r) if r.is_main || r.is_neutral => "",
            _ => "Участник",
        },
        _ => match role {
            Some(r) if r.is_main || r.is_neutral => "",
            Some(r) if r.is_male => "Мужчина",
            Some(r) if r.is_female => "Женщина",
            _ => "Участник",
        },
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_range_dates() {
        let exact = build_date(Some(10), Some(12), Some(1854), None, None, None, 0, Some(185412101))
            .unwrap();
        assert_eq!(exact.text, "10.12.1854");
        assert_eq!(exact.kind, DateKind::Exact);

        let range = build_date(None, None, Some(1925), None, None, Some(1935), 4, None).unwrap();
        assert_eq!(range.text, "с 1925 по 1935");
        assert_eq!(range.kind, DateKind::Range);
        assert_eq!(range.sort, 19_250_000);

        let approx = build_date(None, None, Some(1906), None, None, None, 1, None).unwrap();
        assert_eq!(approx.text, "ок. 1906");
        assert_eq!(approx.kind, DateKind::Approx);

        assert!(build_date(None, None, None, None, None, None, 0, None).is_none());
    }

    #[test]
    fn month_range_date() {
        let d = build_date(None, Some(5), Some(2009), None, Some(5), Some(2012), 10, Some(200905001))
            .unwrap();
        assert_eq!(d.kind, DateKind::Range);
        assert_eq!(d.text, "с 05.2009 по 05.2012");
    }

    #[test]
    fn blob_decoding_prefers_full_text() {
        let blob = "длинный текст примечания".as_bytes().to_vec();
        assert_eq!(decode_blob(&blob).as_deref(), Some("длинный текст примечания"));
        // нулевой терминатор в конце допустим
        let mut with_zero = blob.clone();
        with_zero.push(0);
        with_zero.push(0);
        assert_eq!(decode_blob(&with_zero).as_deref(), Some("длинный текст примечания"));
        assert_eq!(decode_blob(&[]), None);
        assert_eq!(decode_blob(&[0, 0]), None);
    }

    #[test]
    fn titles_for_gedcom_codes() {
        assert_eq!(event_title("BIRT"), "Рождение");
        assert_eq!(event_title("MARR"), "Брак");
        assert_eq!(event_title("EDUC"), "Образование");
        assert_eq!(event_title(""), "Событие");
    }
}

/// Загружает `.at5` и строит раскладку дерева.
pub fn load_tree(path: &Path) -> Result<TreeData, Error> {
    let dataset = parse_at5(path)?;
    let layout = crate::layout::build_layout(&dataset);
    Ok(TreeData { dataset, layout })
}
