import Foundation

/// Загрузка и хранение разобранного дерева.
@MainActor
final class TreeStore: ObservableObject {
    @Published private(set) var tree: TreeData?
    @Published var errorMessage: String?
    @Published var isBusy = false
    @Published var importedFolderName: String?
    /// Избранная персона: дерево при открытии центрируется на ней.
    @Published private(set) var favoritePersonId: Int64?

    private(set) var personsById: [Int64: Person] = [:]
    private(set) var nodesById: [Int64: LaidOutNode] = [:]
    private(set) var docsById: [Int64: DocumentItem] = [:]
    private(set) var photosDir: URL?
    private let imageCache = NSCache<NSNumber, PlatformImage>()

    /// Текущий файл базы и папка импорта (нужны для правки фото).
    private(set) var currentFile: URL?
    private(set) var currentFolder: URL?
    /// Счётчик изменений фото: по нему перечитывают картинку миниатюры и Canvas.
    @Published private(set) var photoRevision = 0
    /// Документы, у которых есть улучшенная ИИ-версия (`<имя>.enhanced[-ts].<ext>` в .files).
    @Published private(set) var enhancedDocs: Set<Int64> = []
    private let enhancedCache = NSCache<NSString, PlatformImage>()

    static func enhancedName(_ name: String) -> String {
        let ns = name as NSString
        let stem = ns.deletingPathExtension
        let ext = ns.pathExtension
        return ext.isEmpty ? stem + ".enhanced" : "\(stem).enhanced.\(ext)"
    }

    /// Все улучшенные версии фото по порядку: сначала старая `<имя>.enhanced.<ext>`,
    /// затем пронумерованные по времени `<имя>.enhanced-<timestamp>.<ext>`.
    func enhancedURLs(for docId: Int64) -> [URL] {
        guard let doc = docsById[docId], let dir = photosDir else { return [] }
        let ns = doc.fileName as NSString
        let stem = ns.deletingPathExtension
        let ext = ns.pathExtension
        let legacyName = ext.isEmpty ? stem + ".enhanced" : "\(stem).enhanced.\(ext)"
        let prefix = stem + ".enhanced-"
        let files = (try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil)) ?? []
        var legacy: URL?
        var stamped: [(Int, URL)] = []
        for f in files {
            let n = f.lastPathComponent
            if n == legacyName {
                legacy = f
            } else if n.hasPrefix(prefix) {
                let rest = n.dropFirst(prefix.count)
                let digits = rest.prefix(while: { $0.isNumber })
                if let ts = Int(digits) { stamped.append((ts, f)) }
            }
        }
        stamped.sort { $0.0 < $1.0 }
        var out: [URL] = []
        if let legacy { out.append(legacy) }
        out.append(contentsOf: stamped.map { $0.1 })
        return out
    }

    func enhancedURL(for docId: Int64) -> URL? {
        enhancedURLs(for: docId).first
    }

    func hasEnhanced(_ docId: Int64) -> Bool {
        enhancedDocs.contains(docId)
    }

    func refreshEnhancedDocs() {
        enhancedDocs = Set(docsById.keys.filter { !enhancedURLs(for: $0).isEmpty })
        // Сбрасываем «основную» версию, если её файл удалён/не существует.
        var changed = false
        for (docId, name) in mainVersion {
            if !enhancedURLs(for: docId).contains(where: { $0.lastPathComponent == name }) {
                mainVersion.removeValue(forKey: docId)
                changed = true
            }
        }
        if changed {
            persistMainVersion()
            for docId in docsById.keys { imageCache.removeObject(forKey: NSNumber(value: docId)) }
        }
    }

    /// Картинка улучшенной версии по её URL (отдельный кэш).
    func cachedEnhancedImage(at url: URL) -> PlatformImage? {
        let key = url.path as NSString
        if let cached = enhancedCache.object(forKey: key) { return cached }
        guard let data = try? Data(contentsOf: url), let img = loadPlatformImage(data: data) else { return nil }
        enhancedCache.setObject(img, forKey: key)
        return img
    }

    /// Сохраняет новую улучшенную версию рядом с оригиналом в `.files`
    /// (несколько генераций не перезаписывают друг друга).
    @discardableResult
    func saveEnhancedPhoto(docId: Int64, data: Data) throws -> URL {
        guard let doc = docsById[docId] else { throw PhotoEditError.documentNotFound }
        guard let dir = photosDir else { throw PhotoEditError.noPhotoDir }
        let ns = doc.fileName as NSString
        let stem = ns.deletingPathExtension
        let ext = ns.pathExtension
        var ts = Int(Date().timeIntervalSince1970)
        var dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem).enhanced-\(ts)" : "\(stem).enhanced-\(ts).\(ext)")
        var n = 1
        while fm.fileExists(atPath: dest.path) {
            ts += 1
            dest = dir.appendingPathComponent(ext.isEmpty ? "\(stem).enhanced-\(ts)" : "\(stem).enhanced-\(ts).\(ext)")
            n += 1
        }
        try data.write(to: dest, options: .atomic)
        enhancedCache.removeAllObjects()
        refreshEnhancedDocs()
        bumpPhotoRevision()
        print("FTR enhanced: сохранено \(dest.lastPathComponent) (\(data.count) bytes)")
        fflush(stdout)
        return dest
    }

    /// Удаляет конкретную улучшенную версию (оригинал остаётся).
    func deleteEnhancedPhoto(at url: URL) {
        try? fm.removeItem(at: url)
        enhancedCache.removeObject(forKey: url.path as NSString)
        refreshEnhancedDocs()
        bumpPhotoRevision()
    }

    func bumpPhotoRevision() {
        photoRevision += 1
    }

    // MARK: - Основная версия фото (для предпросмотров)

    private let mainVersionKey = "photoMainVersion"

    /// docId → имя файла улучшенной версии, выбранной основной для предпросмотров.
    @Published private(set) var mainVersion: [Int64: String] = [:]

    private func persistMainVersion() {
        let raw = Dictionary(uniqueKeysWithValues: mainVersion.map { (String($0.key), $0.value) })
        UserDefaults.standard.set(raw, forKey: mainVersionKey)
    }

    /// URL версии, которая считается основной (улучшение, если выбрано, иначе оригинал).
    func mainImageURL(for docId: Int64) -> URL? {
        if let name = mainVersion[docId],
           let url = enhancedURLs(for: docId).first(where: { $0.lastPathComponent == name }) {
            return url
        }
        return photoURL(for: docId)
    }

    func isMainVersion(docId: Int64, url: URL?) -> Bool {
        guard let url else { return false }
        return mainImageURL(for: docId)?.lastPathComponent == url.lastPathComponent
    }

    /// Назначает основную версию фото; `url == nil` или оригинал — вернуть оригинал.
    func setMainVersion(docId: Int64, url: URL?) {
        guard let doc = docsById[docId] else { return }
        if let url, url.lastPathComponent != doc.fileName {
            mainVersion[docId] = url.lastPathComponent
        } else {
            mainVersion.removeValue(forKey: docId)
        }
        persistMainVersion()
        imageCache.removeObject(forKey: NSNumber(value: docId))
        bumpPhotoRevision()
        print("FTR main: doc \(docId) → \(mainVersion[docId] ?? "оригинал")")
        fflush(stdout)
    }

    // MARK: - Основное фото персоны (аватар в списке/дереве/карточке)

    private let mainPhotoKey = "personMainPhoto"

    /// personId → docId фотографии, выбранной основной для предпросмотра персоны.
    @Published private(set) var mainPhotoByPerson: [Int64: Int64] = [:]

    private func persistMainPhoto() {
        let raw = Dictionary(uniqueKeysWithValues: mainPhotoByPerson.map { (String($0.key), $0.value) })
        UserDefaults.standard.set(raw, forKey: mainPhotoKey)
    }

    /// Фото, которое показывается в предпросмотре персоны (выбранное основной или первое).
    func mainPhotoDocId(for person: Person) -> Int64? {
        if let doc = mainPhotoByPerson[person.id], person.photos.contains(doc) { return doc }
        return person.photos.first
    }

    func mainPhotoDocId(forPersonId id: Int64) -> Int64? {
        guard let p = personsById[id] else { return nil }
        return mainPhotoDocId(for: p)
    }

    func setMainPhoto(personId: Int64, docId: Int64) {
        mainPhotoByPerson[personId] = docId
        persistMainPhoto()
        bumpPhotoRevision()
        print("FTR main photo: person \(personId) → doc \(docId)")
        fflush(stdout)
    }

    func dropCachedImage(for docId: Int64) {
        imageCache.removeObject(forKey: NSNumber(value: docId))
    }

    private let fm = FileManager.default
    private let currentFolderKey = "currentImportFolder"
    private let favoriteKey = "favoritePersonId"

    init() {
        if let n = UserDefaults.standard.object(forKey: favoriteKey) as? NSNumber {
            favoritePersonId = n.int64Value
        }
        if let raw = UserDefaults.standard.dictionary(forKey: mainVersionKey) as? [String: String] {
            var parsed: [Int64: String] = [:]
            for (k, v) in raw { if let id = Int64(k) { parsed[id] = v } }
            mainVersion = parsed
        }
        if let rawPhoto = UserDefaults.standard.dictionary(forKey: mainPhotoKey) {
            var parsedPhoto: [Int64: Int64] = [:]
            for (k, v) in rawPhoto {
                if let id = Int64(k), let num = v as? NSNumber { parsedPhoto[id] = num.int64Value }
            }
            mainPhotoByPerson = parsedPhoto
        }
    }

    /// Переключает избранную персону (повторный выбор снимает отметку).
    func toggleFavorite(_ id: Int64) {
        if favoritePersonId == id {
            favoritePersonId = nil
            UserDefaults.standard.removeObject(forKey: favoriteKey)
        } else {
            favoritePersonId = id
            UserDefaults.standard.set(NSNumber(value: id), forKey: favoriteKey)
        }
    }

    /// Избранная персона, если она есть в текущем дереве.
    var validFavoritePersonId: Int64? {
        guard let id = favoritePersonId, personsById[id] != nil else { return nil }
        return id
    }

    func isFavorite(_ id: Int64) -> Bool {
        favoritePersonId == id
    }

    var documentsDir: URL {
        #if os(macOS)
        return fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("FamilyTree", isDirectory: true)
        #else
        return fm.urls(for: .documentDirectory, in: .userDomainMask)[0]
        #endif
    }

    var importsDir: URL {
        documentsDir.appendingPathComponent("Import", isDirectory: true)
    }

    // MARK: - Загрузка при старте

    func loadIfNeeded() {
        guard tree == nil else { return }
        print("FTR loadIfNeeded: env=\(ProcessInfo.processInfo.environment["FTR_TREE_FOLDER"] ?? "nil")")
        fflush(stdout)
        // Отладка: FTR_TREE_FOLDER=/path/to/folder открывает папку с древом напрямую (без копирования).
        if let folder = ProcessInfo.processInfo.environment["FTR_TREE_FOLDER"], !folder.isEmpty {
            loadTree(in: URL(fileURLWithPath: folder, isDirectory: true))
            return
        }
        if let name = UserDefaults.standard.string(forKey: currentFolderKey) {
            let folder = importsDir.appendingPathComponent(name, isDirectory: true)
            if fm.fileExists(atPath: folder.path) {
                loadTree(in: folder)
            }
        }
    }

    // MARK: - Импорт

    /// Пользователь выбрал папку (с .at5 и .files) или сам файл .at5/.at4.
    func importSelection(_ url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        isBusy = true
        defer { isBusy = false }
        do {
            try fm.createDirectory(at: importsDir, withIntermediateDirectories: true)
            var isDir: ObjCBool = false
            guard fm.fileExists(atPath: url.path, isDirectory: &isDir) else {
                throw importError("Файл недоступен")
            }
            if isDir.boolValue {
                let safeName = Self.sanitize(url.lastPathComponent)
                let dest = importsDir.appendingPathComponent(safeName, isDirectory: true)
                if fm.fileExists(atPath: dest.path) {
                    try fm.removeItem(at: dest)
                }
                try fm.copyItem(at: url, to: dest)
                loadTree(in: dest)
            } else {
                // Одиночный файл: кладём в собственную папку и пытаемся подтянуть соседний каталог
                // с фотографиями <имя>.files из той же папки (если доступ к нему выдан).
                let stem = Self.sanitize(url.deletingPathExtension().lastPathComponent)
                let destDir = importsDir.appendingPathComponent(stem, isDirectory: true)
                try? fm.removeItem(at: destDir)
                try fm.createDirectory(at: destDir, withIntermediateDirectories: true)
                let destFile = destDir.appendingPathComponent(url.lastPathComponent)
                try fm.copyItem(at: url, to: destFile)

                let sidecarName = url.deletingPathExtension().lastPathComponent + ".files"
                let sourceSidecar = url.deletingLastPathComponent().appendingPathComponent(sidecarName, isDirectory: true)
                var srcIsDir: ObjCBool = false
                if fm.fileExists(atPath: sourceSidecar.path, isDirectory: &srcIsDir), srcIsDir.boolValue {
                    let scope = sourceSidecar.startAccessingSecurityScopedResource()
                    defer { if scope { sourceSidecar.stopAccessingSecurityScopedResource() } }
                    let destSidecar = destDir.appendingPathComponent(sidecarName, isDirectory: true)
                    do {
                        try fm.copyItem(at: sourceSidecar, to: destSidecar)
                        print("FTR import: скопирован каталог фото \(sidecarName)")
                    } catch {
                        print("FTR import: не удалось скопировать \(sidecarName): \(error.localizedDescription)")
                    }
                } else {
                    print("FTR import: рядом с файлом нет каталога \(sidecarName)")
                }
                loadTree(in: destDir)
            }
        } catch {
            errorMessage = "Не удалось импортировать: \(error.localizedDescription)"
        }
    }

    /// Ищет .at5 (или .at4) в папке и загружает.
    private func loadTree(in folder: URL) {
        do {
            let items = try fm.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
            let candidates = items.filter {
                let ext = $0.pathExtension.lowercased()
                return ext == "at5" || ext == "at4"
            }
            guard let file = candidates.first(where: { $0.pathExtension.lowercased() == "at5" })
                    ?? candidates.first else {
                throw importError("В выбранной папке нет файла .at5")
            }
            try load(file: file, folder: folder)
        } catch let err as ImportFailure {
            print("FTR error: \(err.message)")
            fflush(stdout)
            errorMessage = err.message
            tree = nil
        } catch {
            print("FTR error: \(error.localizedDescription)")
            fflush(stdout)
            errorMessage = "Ошибка чтения папки: \(error.localizedDescription)"
            tree = nil
        }
    }

    /// Загрузка файла через Rust-ядро.
    func load(file: URL, folder: URL) throws {
        guard let raw = ft_load(file.path) else {
            throw importError("Ядро не вернуло результата")
        }
        let jsonString = String(cString: raw)
        ft_free(raw)

        guard let data = jsonString.data(using: .utf8) else {
            throw importError("Некорректный ответ ядра")
        }
        let envelope: FFIEnvelope
        do {
            envelope = try JSONDecoder().decode(FFIEnvelope.self, from: data)
        } catch {
            throw importError("Не удалось разобрать ответ ядра: \(error.localizedDescription)")
        }
        guard envelope.ok, let tree = envelope.data else {
            throw importError(envelope.error ?? "Неизвестная ошибка разбора")
        }
        apply(tree: tree, folder: folder, file: file)
    }

    private func apply(tree: TreeData, folder: URL, file: URL) {
        self.tree = tree
        self.errorMessage = nil
        self.importedFolderName = folder.lastPathComponent
        self.currentFile = file
        self.currentFolder = folder

        personsById = Dictionary(uniqueKeysWithValues: tree.dataset.persons.map { ($0.id, $0) })
        nodesById = Dictionary(uniqueKeysWithValues: tree.layout.nodes.map { ($0.id, $0) })
        docsById = Dictionary(uniqueKeysWithValues: tree.dataset.documents.map { ($0.id, $0) })
        let sidecar = folder.appendingPathComponent(file.deletingPathExtension().lastPathComponent + ".files", isDirectory: true)
        if fm.fileExists(atPath: sidecar.path) {
            photosDir = sidecar
        } else {
            photosDir = folder
        }
        imageCache.removeAllObjects()
        refreshEnhancedDocs()
        UserDefaults.standard.set(folder.lastPathComponent, forKey: currentFolderKey)
        print("FTR loaded: \(tree.dataset.persons.count) persons, \(tree.dataset.families.count) families, \(tree.dataset.documents.count) documents, photosDir=\(photosDir?.path ?? "nil")")
        fflush(stdout)
    }

    func reset() {
        tree = nil
        personsById = [:]
        nodesById = [:]
        docsById = [:]
        photosDir = nil
        currentFile = nil
        currentFolder = nil
        importedFolderName = nil
        enhancedDocs = []
        imageCache.removeAllObjects()
        UserDefaults.standard.removeObject(forKey: currentFolderKey)
    }

    // MARK: - Доступ к данным

    func person(_ id: Int64) -> Person? { personsById[id] }

    func family(for personId: Int64) -> Family? {
        guard let tree else { return nil }
        return tree.dataset.families.first { $0.husband == personId || $0.wife == personId }
    }

    func families(for personId: Int64) -> [Family] {
        guard let tree else { return [] }
        return tree.dataset.families.filter {
            $0.husband == personId || $0.wife == personId || $0.children.contains(personId)
        }
    }

    func photoURL(for docId: Int64) -> URL? {
        guard let doc = docsById[docId], let dir = photosDir else { return nil }
        let url = dir.appendingPathComponent(doc.fileName)
        return fm.fileExists(atPath: url.path) ? url : nil
    }

    func cachedImage(for docId: Int64) -> PlatformImage? {
        if let cached = imageCache.object(forKey: NSNumber(value: docId)) {
            return cached
        }
        // Предпросмотры показывают основную версию (улучшение, если выбрано).
        guard let url = mainImageURL(for: docId) else { return nil }
        guard let data = try? Data(contentsOf: url), let img = loadPlatformImage(data: data) else { return nil }
        imageCache.setObject(img, forKey: NSNumber(value: docId))
        return img
    }

    // MARK: - Вспомогательное

    private func importError(_ message: String) -> ImportFailure {
        ImportFailure(message: message)
    }

    private static func sanitize(_ name: String) -> String {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-_.")).union(.init(charactersIn: "абвгдеёжзийклмнопрстуфхцчшщъыьэюяАБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ "))
        let cleaned = name.unicodeScalars.map { allowed.contains($0) ? Character($0) : "_" }
        let s = String(cleaned)
        return s.isEmpty ? "tree" : s
    }
}

struct ImportFailure: Error {
    let message: String
    var errorDescription: String? { message }
}