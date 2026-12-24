//! Синтетическое древо `.at5` для тестов и локальных проверок приложения.
//! Картинки-заглушки пишутся как `<файл>.jpg` с фиктивными байтами — парсер
//! их не читает, а GUI-пример `make_fixture` перезаписывает настоящими.

use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// Создаёт `<dir>/TestTree.at5` + `<dir>/TestTree.files/`. Возвращает путь к базе.
pub fn build(dir: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    let files = dir.join("TestTree.files");
    std::fs::create_dir_all(&files).unwrap();
    for name in [
        "ivan.jpg", "anna.jpg", "pyotr.jpg", "maria.jpg", "olga.jpg", "sergey.jpg", "elena.jpg",
        "dmitry.jpg", "anna2.jpg",
    ] {
        std::fs::write(files.join(name), b"FAKEJPEG").unwrap();
    }
    let db_path = dir.join("TestTree.at5");
    if db_path.exists() {
        std::fs::remove_file(&db_path).unwrap();
    }
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
        "
        CREATE TABLE Global (mainlang_id INTEGER);
        INSERT INTO Global (mainlang_id) VALUES (1);

        CREATE TABLE ValuesStr (rec_db_id INTEGER, rec_table INTEGER, rec_id INTEGER, f_id INTEGER,
            vstr TEXT, vblob BLOB, lang_id INTEGER DEFAULT 1);
        CREATE TABLE ValuesDates (rec_db_id INTEGER, rec_table INTEGER, rec_id INTEGER, f_id INTEGER,
            d INTEGER, m INTEGER, y INTEGER, d2 INTEGER, m2 INTEGER, y2 INTEGER, type INTEGER, sortdate INTEGER);
        CREATE TABLE Places (id INTEGER, parent_id INTEGER, db_id INTEGER);
        CREATE TABLE EventRoles (id INTEGER, et_id INTEGER, ismain INTEGER, mnamelocale INTEGER, fnamelocale INTEGER, db_id INTEGER);
        CREATE TABLE EventTypes (id INTEGER, gedname TEXT, db_id INTEGER);
        CREATE TABLE Documents (id INTEGER, db_id INTEGER, path TEXT);
        CREATE TABLE DocumentDetails (id INTEGER, db_id INTEGER, d_id INTEGER, d_db_id INTEGER,
            rec_id INTEGER, rec_db_id INTEGER, rec_table INTEGER, d_ord INTEGER, r_ord INTEGER);
        CREATE TABLE ValuesLinks (rec_db_id INTEGER, rec_table INTEGER, rec_id INTEGER, f_id INTEGER,
            vlink_id INTEGER, vlink_table INTEGER);
        CREATE TABLE Events (id INTEGER, et_id INTEGER, db_id INTEGER);
        CREATE TABLE EventDetails (p_id INTEGER, e_id INTEGER, er_id INTEGER, db_id INTEGER);
        CREATE TABLE Persons (id INTEGER, sex INTEGER, birth_id INTEGER, death_id INTEGER, db_id INTEGER);

        CREATE TRIGGER documents_ins AFTER INSERT ON Documents WHEN NEW.id = 0 BEGIN
            UPDATE Documents SET id = (SELECT COALESCE(MAX(id), 0) + 1 FROM Documents WHERE rowid <> NEW.rowid)
            WHERE rowid = NEW.rowid;
        END;
        CREATE TRIGGER details_ins AFTER INSERT ON DocumentDetails WHEN NEW.id = 0 BEGIN
            UPDATE DocumentDetails SET id = (SELECT COALESCE(MAX(id), 0) + 1 FROM DocumentDetails WHERE rowid <> NEW.rowid)
            WHERE rowid = NEW.rowid;
        END;
        ",
    )
    .unwrap();

    // роли
    // в реальной базе mnamelocale/fnamelocale — числовые id строк локали
    let roles = [
        (1i64, Some(1i64), 1i64, Some(1i64), Some(2i64)), // главная роль рождения
        (2, Some(1), 0, Some(1), None),
        (3, Some(1), 0, None, Some(2)),
        (4, Some(2), 0, Some(1), None), // брак: муж
        (5, Some(2), 0, None, Some(2)), // брак: жена
        (6, Some(3), 1, Some(1), Some(2)), // главная роль смерти
    ];
    for (id, et, ismain, mn, fnm) in roles {
        conn.execute(
            "INSERT INTO EventRoles (id, et_id, ismain, mnamelocale, fnamelocale, db_id) VALUES (?1,?2,?3,?4,?5,-1)",
            params![id, et, ismain, mn, fnm],
        )
        .unwrap();
    }
    for (id, ged) in [(1i64, "BIRT"), (2, "MARR"), (3, "DEAT"), (4, "OCCU"), (5, "EDUC")] {
        conn.execute("INSERT INTO EventTypes (id, gedname, db_id) VALUES (?1,?2,-1)", params![id, ged])
            .unwrap();
    }

    // места
    conn.execute_batch(
        "INSERT INTO Places (id, parent_id, db_id) VALUES (1, NULL, 0), (2, 1, 0), (3, NULL, 0);
         INSERT INTO ValuesStr (rec_db_id, rec_table, rec_id, f_id, vstr) VALUES
            (0, 14, 1, 93, 'Россия'),
            (0, 14, 2, 93, 'Москва'),
            (0, 14, 3, 93, 'Санкт-Петербург');",
    )
    .unwrap();

    let add_str = |table: i64, rec: i64, f: i64, v: &str| {
        conn.execute(
            "INSERT INTO ValuesStr (rec_db_id, rec_table, rec_id, f_id, vstr, lang_id) VALUES (0,?1,?2,?3,?4,1)",
            params![table, rec, f, v],
        )
        .unwrap();
    };
    let add_date = |table: i64, rec: i64, f: i64, d: Option<i64>, m: Option<i64>, y: i64, typ: i64| {
        let sort = y * 10_000 + m.unwrap_or(0) * 100 + d.unwrap_or(0);
        conn.execute(
            "INSERT INTO ValuesDates (rec_db_id, rec_table, rec_id, f_id, d, m, y, type, sortdate) VALUES (0,?1,?2,?3,?4,?5,?6,?7,?8)",
            params![table, rec, f, d, m, y, typ, sort],
        )
        .unwrap();
    };

    // персоны: (id, sex, фамилия, имя, отчество, год рождения, год смерти, место рождения, профессия)
    let people: [(i64, i64, &str, &str, &str, i64, Option<i64>, Option<i64>, &str); 9] = [
        (1, 1, "Иванов", "Иван", "Петрович", 1920, Some(1998), Some(2), "Учитель"),
        (2, 2, "Иванова", "Анна", "Сергеевна", 1922, Some(2005), Some(2), "Врач"),
        (3, 1, "Иванов", "Пётр", "Иванович", 1946, Some(2015), Some(2), "Инженер"),
        (4, 2, "Иванова", "Мария", "Ивановна", 1949, None, Some(2), "Библиотекарь"),
        (5, 2, "Иванова", "Ольга", "Николаевна", 1950, None, Some(3), "Преподаватель"),
        (6, 1, "Иванов", "Сергей", "Петрович", 1972, None, Some(2), "Программист"),
        (7, 2, "Иванова", "Елена", "Петровна", 1975, None, Some(2), "Дизайнер"),
        (8, 1, "Соколов", "Дмитрий", "Андреевич", 1973, None, Some(3), "Архитектор"),
        (9, 2, "Соколова", "Анна", "Дмитриевна", 2001, None, Some(2), "Студентка"),
    ];
    for (id, sex, sur, given, patr, by, dy, bp, occ) in people {
        conn.execute(
            "INSERT INTO Persons (id, sex, birth_id, death_id, db_id) VALUES (?1,?2,NULL,NULL,0)",
            params![id, sex],
        )
        .unwrap();
        add_str(13, id, 64, sur);
        add_str(13, id, 66, given);
        add_str(13, id, 67, patr);
        if !occ.is_empty() {
            add_str(13, id, 73, occ);
        }
        if let Some(pid) = bp {
            conn.execute(
                "INSERT INTO ValuesLinks (rec_db_id, rec_table, rec_id, f_id, vlink_id, vlink_table) VALUES (0,13,?1,63,?2,14)",
                params![id, pid],
            )
            .unwrap();
        }
        // рождение
        let eid = id * 10 + 1;
        conn.execute("INSERT INTO Events (id, et_id, db_id) VALUES (?1,1,0)", params![eid]).unwrap();
        add_date(7, eid, 29, Some(15), Some(3), by, 0);
        conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,1,0)", params![id, eid]).unwrap();
        if let Some(p) = bp {
            conn.execute(
                "INSERT INTO ValuesLinks (rec_db_id, rec_table, rec_id, f_id, vlink_id, vlink_table) VALUES (0,7,?1,28,?2,14)",
                params![eid, p],
            )
            .unwrap();
        }
        // смерть
        if let Some(yr) = dy {
            let did = id * 10 + 3;
            conn.execute("INSERT INTO Events (id, et_id, db_id) VALUES (?1,3,0)", params![did]).unwrap();
            add_date(7, did, 29, None, Some(7), yr, 0);
            conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,6,0)", params![id, did]).unwrap();
        }
    }
    // события рождения с родителями: (ребёнок, отец, мать)
    let births = [(3i64, 1i64, 2i64), (4, 1, 2), (6, 3, 5), (7, 3, 5), (9, 8, 7)];
    for (child, father, mother) in births {
        let eid = child * 10 + 1;
        conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,2,0)", params![father, eid]).unwrap();
        conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,3,0)", params![mother, eid]).unwrap();
    }
    // браки: (событие, муж, жена, год)
    let marriages = [(110i64, 1i64, 2i64, 1944i64), (111, 3, 5, 1971), (112, 8, 7, 1999)];
    for (eid, h, w, yr) in marriages {
        conn.execute("INSERT INTO Events (id, et_id, db_id) VALUES (?1,2,0)", params![eid]).unwrap();
        add_date(7, eid, 29, Some(20), Some(6), yr, 0);
        add_str(7, eid, 27, "Бракосочетание");
        conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,4,0)", params![h, eid]).unwrap();
        conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (?1,?2,5,0)", params![w, eid]).unwrap();
    }
    // интересные события
    conn.execute("INSERT INTO Events (id, et_id, db_id) VALUES (301,4,0)", []).unwrap();
    add_date(7, 301, 29, None, None, 1968, 0);
    add_str(7, 301, 27, "Начал работать инженером на заводе");
    add_str(7, 301, 41, "Завод «Электросила»");
    add_str(7, 301, 42, "Инженер-конструктор");
    conn.execute("INSERT INTO EventDetails (p_id, e_id, er_id, db_id) VALUES (3,301,1,0)", []).unwrap();

    // заметка и доп. поля
    add_str(13, 3, 89, "Любил рыбалку и коллекционировал марки. В семейном архиве сохранились письма 1965–1970 годов.");
    add_str(13, 3, 85, "+7 900 000-00-00");
    add_str(13, 3, 86, "pyotr@example.org");

    // документы и привязки
    let docs = [
        (1i64, "ivan.jpg", 13i64, 1i64),
        (2, "anna.jpg", 13, 2),
        (3, "pyotr.jpg", 13, 3),
        (4, "maria.jpg", 13, 4),
        (5, "olga.jpg", 13, 5),
        (6, "sergey.jpg", 13, 6),
        (7, "elena.jpg", 13, 7),
        (8, "dmitry.jpg", 13, 8),
        (9, "anna2.jpg", 13, 9),
        (10, "anna.jpg", 7, 110), // фото к событию «Брак»
    ];
    for (id, name, table, rec) in docs {
        conn.execute("INSERT INTO Documents (id, db_id, path) VALUES (?1,0,?2)", params![id, name])
            .unwrap();
        conn.execute(
            "INSERT INTO DocumentDetails (id, db_id, d_id, d_db_id, rec_id, rec_db_id, rec_table, d_ord, r_ord) VALUES (?1,0,?2,0,?3,0,?4,1,1)",
            params![100 + id, id, rec, table],
        )
        .unwrap();
    }

    db_path
}
