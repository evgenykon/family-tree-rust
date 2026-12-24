import Foundation
import Security

/// Хранилище секретов (API-ключей).
///
/// Ключ лежит в файле с правами 0600 в каталоге приложения
/// (`Application Support/FamilyTree/secrets` на macOS, `Documents/FamilyTree/secrets` на iOS).
/// Keychain намеренно не используется для новых записей: у неподписанной (ad-hoc) сборки
/// подпись меняется при каждой пересборке, и macOS каждый раз спрашивал бы пароль
/// на доступ к записи. Старое значение из Keychain (если есть) один раз мигрируется
/// в файл и дальше не читается.
enum KeychainStore {
    static let openRouterKey = "com.evgenykon.familytree.openrouter.apiKey"

    private static var secretsDir: URL {
        let base: URL
        #if os(macOS)
        base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        #else
        base = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        #endif
        return base
            .appendingPathComponent("FamilyTree", isDirectory: true)
            .appendingPathComponent("secrets", isDirectory: true)
    }

    private static func fileURL(for account: String) -> URL {
        let safe = account.replacingOccurrences(of: "/", with: "_")
        return secretsDir.appendingPathComponent(safe)
    }

    @discardableResult
    static func set(_ value: String, for account: String) -> Bool {
        guard let data = value.data(using: .utf8) else { return false }
        let fm = FileManager.default
        do {
            try fm.createDirectory(at: secretsDir, withIntermediateDirectories: true,
                                   attributes: [.posixPermissions: 0o700])
            let url = fileURL(for: account)
            try data.write(to: url, options: .atomic)
            try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
            return true
        } catch {
            print("FTR secrets: не удалось сохранить \(account): \(error.localizedDescription)")
            return false
        }
    }

    static func get(_ account: String) -> String? {
        let url = fileURL(for: account)
        if let data = try? Data(contentsOf: url), let s = String(data: data, encoding: .utf8) {
            return s
        }
        // Однократная миграция из старого Keychain-хранилища.
        if let legacy = legacyKeychainGet(account), !legacy.isEmpty {
            if set(legacy, for: account) {
                print("FTR secrets: ключ перенесён из Keychain в файл")
            }
            return legacy
        }
        return nil
    }

    @discardableResult
    static func remove(_ account: String) -> Bool {
        let url = fileURL(for: account)
        var removed = false
        if FileManager.default.fileExists(atPath: url.path) {
            removed = (try? FileManager.default.removeItem(at: url)) != nil
        }
        // Старую запись в Keychain не трогаем: её удаление снова вызвало бы запрос пароля.
        return removed
    }

    // MARK: - Legacy Keychain (только чтение для миграции)

    private static func legacyKeychainGet(_ account: String) -> String? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Bundle.main.bundleIdentifier ?? "FamilyTree",
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    private static func legacyKeychainRemove(_ account: String) -> Bool {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Bundle.main.bundleIdentifier ?? "FamilyTree",
            kSecAttrAccount as String: account,
        ]
        return SecItemDelete(query as CFDictionary) == errSecSuccess
    }
}
