import Foundation
import SQLite3

/// Правка фотографий в импортированной копии древа: замена существующего
/// файла в `<имя>.files` и добавление нового документа в SQLite-базу `.at5`.
enum PhotoEditError: LocalizedError {
    case noTree
    case noPhotoDir
    case documentNotFound
    case badSource

    var errorDescription: String? {
        switch self {
        case .noTree: return "Древо не загружено"
        case .noPhotoDir: return "Не найден каталог с фотографиями (.files)"
        case .documentNotFound: return "Документ не найден в базе"
        case .badSource: return "Не удалось прочитать выбранный файл"
        }
    }
}

extension TreeStore {
    /// Заменяет фото персоны: пишет выбранный файл поверх существующего
    /// (имя файла из базы сохраняется, расширение тоже).
    func replacePhoto(docId: Int64, with source: URL) throws {
        guard let doc = docsById[docId] else { throw PhotoEditError.documentNotFound }
        guard let dir = photosDir else { throw PhotoEditError.noPhotoDir }
        guard let data = try? Data(contentsOf: source), !data.isEmpty else {
            throw PhotoEditError.badSource
        }
        let dest = dir.appendingPathComponent(doc.fileName)
        try data.write(to: dest, options: .atomic)
        dropCachedImage(for: docId)
        bumpPhotoRevision()
        print("FTR photo: заменено \(doc.fileName) (\(data.count) bytes)")
        fflush(stdout)
    }

    /// Добавляет новое фото персоне: файл копируется в `<имя>.files`,
    /// в базу пишется новая строка Documents + привязка DocumentDetails к персоне.
    func addPhoto(personId: Int64, from source: URL) throws {
        try addPhotoTo(table: 13, recId: personId, namePrefix: "person_\(personId)", from: source)
    }

    /// Добавляет новое фото к событию (rec_table = 7).
    func addPhotoToEvent(eventId: Int64, from source: URL) throws {
        try addPhotoTo(table: 7, recId: eventId, namePrefix: "event_\(eventId)", from: source)
    }

    private func addPhotoTo(table: Int64, recId: Int64, namePrefix: String, from source: URL) throws {
        guard let file = currentFile else { throw PhotoEditError.noTree }
        guard let dir = photosDir else { throw PhotoEditError.noPhotoDir }
        guard let data = try? Data(contentsOf: source), !data.isEmpty else {
            throw PhotoEditError.badSource
        }

        let ext = source.pathExtension.isEmpty ? "jpg" : source.pathExtension.lowercased()
        var name = "\(namePrefix)_\(Int(Date().timeIntervalSince1970)).\(ext)"
        var n = 1
        while docsById.values.contains(where: { $0.fileName == name })
            || FileManager.default.fileExists(atPath: dir.appendingPathComponent(name).path) {
            name = "\(namePrefix)_\(Int(Date().timeIntervalSince1970))_\(n).\(ext)"
            n += 1
        }

        let dest = dir.appendingPathComponent(name)
        try data.write(to: dest, options: .atomic)
        do {
            try Self.insertDocument(dbPath: file.path, fileName: name, recTable: table, recId: recId)
        } catch {
            try? FileManager.default.removeItem(at: dest)
            throw error
        }

        // Перечитываем древо, чтобы в модели появился новый документ.
        guard let folder = currentFolder else { throw PhotoEditError.noTree }
        try load(file: file, folder: folder)
        bumpPhotoRevision()
        print("FTR photo: добавлено \(name) (\(table == 7 ? "событие" : "персона") \(recId))")
        fflush(stdout)
    }

    /// Удаляет фото: строку документа и все его привязки из базы, файл из `<имя>.files`,
    /// затем перечитывает древо.
    func deletePhoto(docId: Int64) throws {
        guard let file = currentFile else { throw PhotoEditError.noTree }
        guard let doc = docsById[docId] else { throw PhotoEditError.documentNotFound }
        try Self.deleteDocument(dbPath: file.path, docId: docId)

        if let dir = photosDir {
            try? FileManager.default.removeItem(at: dir.appendingPathComponent(doc.fileName))
        }
        dropCachedImage(for: docId)
        if let folder = currentFolder {
            try load(file: file, folder: folder)
        }
        bumpPhotoRevision()
        print("FTR photo: удалено \(doc.fileName) (doc \(docId))")
        fflush(stdout)
    }

    /// DELETE документа и его привязок. Триггеры схемы сами чистят __Recs.
    static func deleteDocument(dbPath: String, docId: Int64) throws {
        var db: OpaquePointer?
        guard sqlite3_open_v2(dbPath, &db, SQLITE_OPEN_READWRITE, nil) == SQLITE_OK, let db else {
            throw NSError(domain: "FamilyTree", code: 1,
                          userInfo: [NSLocalizedDescriptionKey: "Не удалось открыть базу"])
        }
        defer { sqlite3_close(db) }
        sqlite3_busy_timeout(db, 3000)

        func fail(_ msg: String) -> NSError {
            NSError(domain: "FamilyTree", code: 2, userInfo: [NSLocalizedDescriptionKey: msg])
        }
        func exec(_ sql: String) throws {
            var err: UnsafeMutablePointer<CChar>?
            if sqlite3_exec(db, sql, nil, nil, &err) != SQLITE_OK {
                let text = err.map { String(cString: $0) } ?? "unknown"
                sqlite3_free(err)
                throw fail("SQL: \(text)")
            }
        }

        try exec("BEGIN IMMEDIATE")
        do {
            var stmt: OpaquePointer?
            guard sqlite3_prepare_v2(db, "DELETE FROM DocumentDetails WHERE d_id = ?", -1, &stmt, nil) == SQLITE_OK,
                  let stmt else { throw fail("prepare delete DocumentDetails") }
            sqlite3_bind_int64(stmt, 1, docId)
            guard sqlite3_step(stmt) == SQLITE_DONE else {
                let m = String(cString: sqlite3_errmsg(db))
                sqlite3_finalize(stmt)
                throw fail("delete DocumentDetails: \(m)")
            }
            sqlite3_finalize(stmt)

            var stmt2: OpaquePointer?
            guard sqlite3_prepare_v2(db, "DELETE FROM Documents WHERE id = ?", -1, &stmt2, nil) == SQLITE_OK,
                  let stmt2 else { throw fail("prepare delete Documents") }
            sqlite3_bind_int64(stmt2, 1, docId)
            guard sqlite3_step(stmt2) == SQLITE_DONE else {
                let m = String(cString: sqlite3_errmsg(db))
                sqlite3_finalize(stmt2)
                throw fail("delete Documents: \(m)")
            }
            sqlite3_finalize(stmt2)

            try exec("COMMIT")
        } catch {
            try? exec("ROLLBACK")
            throw error
        }
    }

    /// INSERT документа и его привязки к персоне. Штатные триггеры схемы
    /// «Древа Жизни 5» сами выдают id из __Ids и заводят записи в __Recs.
    static func insertDocument(dbPath: String, fileName: String, recTable: Int64, recId: Int64) throws {
        var db: OpaquePointer?
        let flags = SQLITE_OPEN_READWRITE
        guard sqlite3_open_v2(dbPath, &db, flags, nil) == SQLITE_OK, let db else {
            throw NSError(domain: "FamilyTree", code: 1,
                          userInfo: [NSLocalizedDescriptionKey: "Не удалось открыть базу"])
        }
        defer { sqlite3_close(db) }
        sqlite3_busy_timeout(db, 3000)

        func fail(_ msg: String) -> NSError {
            NSError(domain: "FamilyTree", code: 2, userInfo: [NSLocalizedDescriptionKey: msg])
        }
        func exec(_ sql: String) throws {
            var err: UnsafeMutablePointer<CChar>?
            if sqlite3_exec(db, sql, nil, nil, &err) != SQLITE_OK {
                let text = err.map { String(cString: $0) } ?? "unknown"
                sqlite3_free(err)
                throw fail("SQL: \(text)")
            }
        }
        func prepare(_ sql: String) throws -> OpaquePointer {
            var s: OpaquePointer?
            guard sqlite3_prepare_v2(db, sql, -1, &s, nil) == SQLITE_OK, let s else {
                throw fail("prepare: \(String(cString: sqlite3_errmsg(db)))")
            }
            return s
        }
        func lastError() -> String { String(cString: sqlite3_errmsg(db)) }

        try exec("BEGIN IMMEDIATE")
        do {
            let insDoc = try prepare("INSERT INTO Documents (id, db_id, path) VALUES (0, 0, ?)")
            defer { sqlite3_finalize(insDoc) }
            let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
            sqlite3_bind_text(insDoc, 1, fileName, -1, transient)
            guard sqlite3_step(insDoc) == SQLITE_DONE else {
                throw fail("insert Documents: \(lastError())")
            }

            let selDoc = try prepare("SELECT id, db_id FROM Documents WHERE rowid = last_insert_rowid()")
            defer { sqlite3_finalize(selDoc) }
            var docId: Int64 = 0
            var docDbId: Int64 = 0
            if sqlite3_step(selDoc) == SQLITE_ROW {
                docId = sqlite3_column_int64(selDoc, 0)
                docDbId = sqlite3_column_int64(selDoc, 1)
            }
            guard docId != 0 else { throw fail("триггер не выдал id документа") }

            let insDetail = try prepare(
                "INSERT INTO DocumentDetails (id, db_id, d_id, d_db_id, rec_id, rec_db_id, rec_table, d_ord, r_ord) " +
                "VALUES (0, 0, ?, ?, ?, 0, ?, 1, 1)"
            )
            defer { sqlite3_finalize(insDetail) }
            sqlite3_bind_int64(insDetail, 1, docId)
            sqlite3_bind_int64(insDetail, 2, docDbId)
            sqlite3_bind_int64(insDetail, 3, recId)
            sqlite3_bind_int64(insDetail, 4, recTable)
            guard sqlite3_step(insDetail) == SQLITE_DONE else {
                throw fail("insert DocumentDetails: \(lastError())")
            }

            try exec("COMMIT")
        } catch {
            try? exec("ROLLBACK")
            throw error
        }
    }
}
