//! Правка импортированной копии древа: замена файла фотографии в `<имя>.files`,
//! добавление нового документа (`Documents` + `DocumentDetails`) и удаление.
//!
//! SQL повторяет то, что делает macOS/iOS-версия (PhotoEditing.swift): штатные
//! триггеры схемы «Древа Жизни 5» сами выдают `id` из `__Ids` и ведут `__Recs`,
//! поэтому в `INSERT` передаётся `id = 0`.

use crate::parse::Error;
use rusqlite::{params, Connection, OpenFlags};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn open_rw(db_path: &Path) -> Result<Connection, Error> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(3))?;
    Ok(conn)
}

/// Атомарно пишет `data` в `dest` (через временный файл рядом).
pub fn write_atomic(dest: &Path, data: &[u8]) -> Result<(), Error> {
    let tmp = dest.with_extension(format!(
        "{}.tmp{}",
        dest.extension()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        std::process::id()
    ));
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, dest) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e.into())
        }
    }
}

/// Заменяет файл фотографии: выбранный файл пишется поверх существующего
/// (имя файла из базы сохраняется). Возвращает число записанных байт.
pub fn replace_photo_file(photos_dir: &Path, file_name: &str, source: &Path) -> Result<u64, Error> {
    let data = std::fs::read(source)?;
    if data.is_empty() {
        return Err(Error::Other("выбранный файл пуст или недоступен".into()));
    }
    let dest = photos_dir.join(file_name);
    write_atomic(&dest, &data)?;
    Ok(data.len() as u64)
}

/// INSERT документа и его привязки к записи `(rec_table, rec_id)`.
/// Возвращает выданный триггером id документа.
pub fn insert_document(
    db_path: &Path,
    file_name: &str,
    rec_table: i64,
    rec_id: i64,
) -> Result<i64, Error> {
    let mut conn = open_rw(db_path)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO Documents (id, db_id, path) VALUES (0, 0, ?1)",
        params![file_name],
    )?;
    let (doc_id, doc_db_id): (i64, i64) = tx.query_row(
        "SELECT id, db_id FROM Documents WHERE rowid = last_insert_rowid()",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if doc_id == 0 {
        return Err(Error::Other("триггер не выдал id документа".into()));
    }
    tx.execute(
        "INSERT INTO DocumentDetails (id, db_id, d_id, d_db_id, rec_id, rec_db_id, rec_table, d_ord, r_ord) \
         VALUES (0, 0, ?1, ?2, ?3, 0, ?4, 1, 1)",
        params![doc_id, doc_db_id, rec_id, rec_table],
    )?;
    tx.commit()?;
    Ok(doc_id)
}

/// Удаляет документ и все его привязки из базы.
pub fn delete_document(db_path: &Path, doc_id: i64) -> Result<(), Error> {
    let mut conn = open_rw(db_path)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM DocumentDetails WHERE d_id = ?1", params![doc_id])?;
    tx.execute("DELETE FROM Documents WHERE id = ?1", params![doc_id])?;
    tx.commit()?;
    Ok(())
}

/// Имя нового файла для добавляемого фото: `<prefix>_<unix>.<ext>`, при
/// совпадении с существующим (в базе или в каталоге) добавляется `_N`.
pub fn new_photo_file_name(
    prefix: &str,
    ext: &str,
    exists: impl Fn(&str) -> bool,
) -> String {
    let ext = if ext.is_empty() { "jpg" } else { &ext.to_lowercase() };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut name = format!("{prefix}_{ts}.{ext}");
    let mut n = 1;
    while exists(&name) {
        name = format!("{prefix}_{ts}_{n}.{ext}");
        n += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(dir: &Path) -> std::path::PathBuf {
        let db = dir.join("tree.at5");
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE __Ids (t INTEGER PRIMARY KEY AUTOINCREMENT);
             CREATE TABLE Documents (id INTEGER, db_id INTEGER, path TEXT);
             CREATE TABLE DocumentDetails (id INTEGER, db_id INTEGER, d_id INTEGER, d_db_id INTEGER,
                 rec_id INTEGER, rec_db_id INTEGER, rec_table INTEGER, d_ord INTEGER, r_ord INTEGER);
             CREATE TRIGGER documents_ins AFTER INSERT ON Documents WHEN NEW.id = 0 BEGIN
                 UPDATE Documents SET id = (SELECT COALESCE(MAX(id), 0) + 1 FROM Documents WHERE rowid <> NEW.rowid)
                 WHERE rowid = NEW.rowid;
             END;
             CREATE TRIGGER details_ins AFTER INSERT ON DocumentDetails WHEN NEW.id = 0 BEGIN
                 UPDATE DocumentDetails SET id = (SELECT COALESCE(MAX(id), 0) + 1 FROM DocumentDetails WHERE rowid <> NEW.rowid)
                 WHERE rowid = NEW.rowid;
             END;
             INSERT INTO Documents (id, db_id, path) VALUES (1, 0, 'old.jpg');",
        )
        .unwrap();
        db
    }

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("at5-edit-{}", name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn insert_and_delete_document() {
        let dir = tmpdir("insert");
        let db = fixture(&dir);
        let id = insert_document(&db, "person_13_1.jpg", 13, 13).unwrap();
        assert_eq!(id, 2);
        let conn = Connection::open(&db).unwrap();
        let (rec_table, rec_id): (i64, i64) = conn
            .query_row(
                "SELECT rec_table, rec_id FROM DocumentDetails WHERE d_id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((rec_table, rec_id), (13, 13));
        drop(conn);

        delete_document(&db, id).unwrap();
        let conn = Connection::open(&db).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM Documents WHERE id = ?1", params![id], |r| r.get(0))
            .unwrap();
        let m: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM DocumentDetails WHERE d_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!((n, m), (0, 0));
    }

    #[test]
    fn replace_photo_overwrites_file() {
        let dir = tmpdir("replace");
        let src = dir.join("new.png");
        std::fs::write(&src, b"PNGDATA").unwrap();
        let n = replace_photo_file(&dir, "old.jpg", &src).unwrap();
        assert_eq!(n, 7);
        assert_eq!(std::fs::read(dir.join("old.jpg")).unwrap(), b"PNGDATA");
    }

    #[test]
    fn unique_names() {
        let a = new_photo_file_name("person_5", "PNG", |_| false);
        assert!(a.starts_with("person_5_") && a.ends_with(".png"));
        let b = new_photo_file_name("person_5", "jpg", |n| n.starts_with("person_5_") && !n.contains("_1."));
        assert!(b.ends_with("_1.jpg"), "{b}");
    }
}
