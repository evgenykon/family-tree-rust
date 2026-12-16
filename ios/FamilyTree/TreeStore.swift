import Foundation

/// Загрузка и хранение разобранного дерева.
@MainActor
final class TreeStore: ObservableObject {
    @Published private(set) var tree: TreeData?
    @Published var errorMessage: String?
    @Published var isBusy = false
    @Published var importedFolderName: String?

    private(set) var personsById: [Int64: Person] = [:]
    private(set) var nodesById: [Int64: LaidOutNode] = [:]
    private(set) var docsById: [Int64: DocumentItem] = [:]
    private var photosDir: URL?
    private let imageCache = NSCache<NSNumber, PlatformImage>()

    private let fm = FileManager.default
    private let currentFolderKey = "currentImportFolder"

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
                // Одиночный файл: кладём в собственную папку
                let stem = Self.sanitize(url.deletingPathExtension().lastPathComponent)
                let destDir = importsDir.appendingPathComponent(stem, isDirectory: true)
                try? fm.removeItem(at: destDir)
                try fm.createDirectory(at: destDir, withIntermediateDirectories: true)
                let destFile = destDir.appendingPathComponent(url.lastPathComponent)
                try fm.copyItem(at: url, to: destFile)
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
        importedFolderName = nil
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
        guard let url = photoURL(for: docId) else { return nil }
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