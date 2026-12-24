import Foundation
import SwiftUI

/// Настройки провайдера ИИ. Пока один провайдер — OpenRouter.
@MainActor
final class OpenRouterSettings: ObservableObject {
    struct Model: Decodable, Identifiable, Hashable {
        let id: String
        let name: String
        let architecture: Architecture?

        struct Architecture: Decodable, Hashable {
            let outputModalities: [String]?

            enum CodingKeys: String, CodingKey {
                case outputModalities = "output_modalities"
            }
        }

        var isImageOutput: Bool {
            architecture?.outputModalities?.contains("image") ?? false
        }

        var isTextOutput: Bool {
            architecture?.outputModalities?.contains("text") ?? false
        }
    }

    enum Status: Equatable {
        case idle
        case checking
        case valid
        case invalid(String)
    }

    @Published var apiKey: String
    @Published var status: Status = .idle
    @Published private(set) var textModels: [Model] = []
    @Published private(set) var imageModels: [Model] = []
    @Published var isLoadingModels = false
    @Published var modelError: String?

    @Published var selectedTextModel: String {
        didSet { UserDefaults.standard.set(selectedTextModel, forKey: Self.textModelKey) }
    }
    @Published var selectedImageModel: String {
        didSet { UserDefaults.standard.set(selectedImageModel, forKey: Self.imageModelKey) }
    }

    private static let textModelKey = "openrouter.textModel"
    private static let imageModelKey = "openrouter.imageModel"

    var hasSavedKey: Bool { !apiKey.isEmpty && KeychainStore.get(KeychainStore.openRouterKey) == apiKey }

    init() {
        apiKey = KeychainStore.get(KeychainStore.openRouterKey) ?? ""
        selectedTextModel = UserDefaults.standard.string(forKey: Self.textModelKey) ?? ""
        selectedImageModel = UserDefaults.standard.string(forKey: Self.imageModelKey) ?? ""
        if !apiKey.isEmpty {
            status = .valid
        }
    }

    /// При старте: если ключ сохранён — подтянуть список моделей.
    func loadModelsIfNeeded() async {
        guard !apiKey.isEmpty, textModels.isEmpty, imageModels.isEmpty else { return }
        await loadModels()
    }

    /// Проверяет ключ через `GET /api/v1/key`, сохраняет его в Keychain и грузит модели.
    func checkAndSave(_ rawKey: String) async {
        let key = rawKey.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !key.isEmpty else {
            status = .invalid("Ключ пустой")
            return
        }
        status = .checking
        do {
            let url = URL(string: "https://openrouter.ai/api/v1/key")!
            var req = URLRequest(url: url)
            req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
            req.timeoutInterval = 20
            let (data, response) = try await URLSession.shared.data(for: req)
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard code == 200 else {
                let msg = Self.errorMessage(data: data) ?? "HTTP \(code)"
                status = .invalid("Ключ не принят: \(msg)")
                return
            }
            if KeychainStore.set(key, for: KeychainStore.openRouterKey) {
                apiKey = key
                status = .valid
                await loadModels()
            } else {
                status = .invalid("Не удалось сохранить ключ в Keychain")
            }
        } catch {
            status = .invalid("Сеть недоступна: \(error.localizedDescription)")
        }
    }

    func loadModels() async {
        guard !apiKey.isEmpty else { return }
        isLoadingModels = true
        modelError = nil
        defer { isLoadingModels = false }
        do {
            // Важно: дефолтный `/api/v1/models` отдаёт не всё — часть image-моделей
            // (например meta/muse-image-2) приходит только с фильтром по output_modalities.
            async let textList = fetchModels(query: "output_modalities=text")
            async let imageList = fetchModels(query: "output_modalities=image")
            let (texts, images) = try await (textList, imageList)

            var byId: [String: Model] = [:]
            for m in texts + images { byId[m.id] = m }
            let all = byId.values.filter { !$0.id.hasSuffix(":batch") }
            textModels = all.filter { $0.isTextOutput }
                .sorted { $0.id < $1.id }
            imageModels = all.filter { $0.isImageOutput }
                .sorted { $0.id < $1.id }
            // Дефолты, если сохранённый выбор невалиден.
            if !textModels.contains(where: { $0.id == selectedTextModel }) {
                selectedTextModel = textModels.first?.id ?? ""
            }
            if !imageModels.contains(where: { $0.id == selectedImageModel }) {
                selectedImageModel = imageModels.first?.id ?? ""
            }
        } catch {
            modelError = error.localizedDescription
        }
    }

    private func fetchModels(query: String) async throws -> [Model] {
        let url = URL(string: "https://openrouter.ai/api/v1/models?\(query)")!
        var req = URLRequest(url: url)
        req.setValue("Bearer \(apiKey)", forHTTPHeaderField: "Authorization")
        req.timeoutInterval = 30
        let (data, response) = try await URLSession.shared.data(for: req)
        let code = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard code == 200 else {
            throw NSError(domain: "OpenRouter", code: code, userInfo: [
                NSLocalizedDescriptionKey: Self.errorMessage(data: data) ?? "HTTP \(code)",
            ])
        }
        struct Payload: Decodable { let data: [Model] }
        return try JSONDecoder().decode(Payload.self, from: data).data
    }

    /// Промпт по умолчанию для улучшения фото (можно править перед отправкой).
    static let defaultEnhancePrompt = """
    Restore and enhance this old family photograph: remove scratches, dust and tears, \
    fix fading and color cast, improve sharpness and dynamic range, natural colors. \
    Keep the same people and their faces, identities, expressions, clothing and pose \
    exactly as in the original; do not change the composition or add or remove objects.
    """

    /// Генерирует улучшенную версию фото через выбранную image-модель OpenRouter.
    /// Возвращает бинарные данные картинки (PNG/JPEG/WEBP).
    func enhancePhoto(data: Data, mimeType: String, prompt: String) async throws -> Data {
        guard !apiKey.isEmpty else {
            throw NSError(domain: "OpenRouter", code: 401, userInfo: [
                NSLocalizedDescriptionKey: "Сначала укажите API-ключ OpenRouter в настройках",
            ])
        }
        guard !selectedImageModel.isEmpty else {
            throw NSError(domain: "OpenRouter", code: 400, userInfo: [
                NSLocalizedDescriptionKey: "Не выбрана модель генерации изображений в настройках",
            ])
        }
        let ref: [String: Any] = [
            "type": "image_url",
            "image_url": ["url": "data:\(mimeType);base64,\(data.base64EncodedString())"],
        ]

        func request(references: Bool) async throws -> Data {
            var body: [String: Any] = [
                "model": selectedImageModel,
                "prompt": prompt,
            ]
            // Image API OpenRouter: POST /api/v1/images, исходное фото — в input_references
            if references { body["input_references"] = [ref] }
            var req = URLRequest(url: URL(string: "https://openrouter.ai/api/v1/images")!)
            req.httpMethod = "POST"
            req.setValue("Bearer \(apiKey)", forHTTPHeaderField: "Authorization")
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.timeoutInterval = 240
            req.httpBody = try JSONSerialization.data(withJSONObject: body)

            let (respData, response) = try await URLSession.shared.data(for: req)
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard (200..<300).contains(code) else {
                let msg = Self.errorMessage(data: respData) ?? "HTTP \(code)"
                throw NSError(domain: "OpenRouter", code: code, userInfo: [NSLocalizedDescriptionKey: msg])
            }
            guard let json = try JSONSerialization.jsonObject(with: respData) as? [String: Any],
                  let items = json["data"] as? [[String: Any]],
                  let first = items.first else {
                throw NSError(domain: "OpenRouter", code: 500, userInfo: [
                    NSLocalizedDescriptionKey: "Некорректный ответ OpenRouter",
                ])
            }
            if let b64 = first["b64_json"] as? String,
               let bytes = Data(base64Encoded: b64, options: .ignoreUnknownCharacters) {
                return bytes
            }
            if let urlString = first["url"] as? String {
                if urlString.hasPrefix("data:"), let comma = urlString.range(of: ","),
                   let bytes = Data(base64Encoded: String(urlString[comma.upperBound...]),
                                     options: .ignoreUnknownCharacters) {
                    return bytes
                }
                if let remote = URL(string: urlString), remote.scheme?.hasPrefix("http") == true {
                    let (imgData, _) = try await URLSession.shared.data(from: remote)
                    if !imgData.isEmpty { return imgData }
                }
            }
            throw NSError(domain: "OpenRouter", code: 500, userInfo: [
                NSLocalizedDescriptionKey: "Модель не вернула изображение",
            ])
        }

        do {
            return try await request(references: true)
        } catch let err as NSError {
            // Модель может не принимать референс-картинки (только text-to-image) — пробуем без них.
            let m = err.localizedDescription.lowercased()
            if err.code == 400 || err.code == 422,
               m.contains("reference") || m.contains("input_references") {
                return try await request(references: false)
            }
            throw err
        }
    }

    /// Удаляет ключ из Keychain и сбрасывает состояние.
    func clearKey() {
        KeychainStore.remove(KeychainStore.openRouterKey)
        apiKey = ""
        status = .idle
        textModels = []
        imageModels = []
    }

    static func errorMessage(data: Data) -> String? {
        if let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            if let err = obj["error"] as? [String: Any], let m = err["message"] as? String { return m }
            if let m = obj["message"] as? String { return m }
        }
        return String(data: data, encoding: .utf8).map { String($0.prefix(200)) }
    }
}
