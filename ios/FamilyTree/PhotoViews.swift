import SwiftUI
import UniformTypeIdentifiers
#if os(macOS)
import AppKit
#endif

/// Что делаем с выбранным в пикере файлом.
enum PhotoPickerMode: Equatable {
    case replace
    case addVersion
}

struct PhotoThumb: View {
    @EnvironmentObject private var store: TreeStore
    let docId: Int64
    let size: CGFloat
    @State private var image: PlatformImage?
    @State private var missing = false

    var body: some View {
        ZStack {
            Color(white: 0.15)
            if let image {
                Image(platformImage: image)
                    .resizable()
                    .scaledToFill()
            } else if missing {
                Image(systemName: "photo")
                    .foregroundStyle(.secondary)
            } else {
                ProgressView()
            }
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: 10))
        .overlay {
            // Улучшенная ИИ-версия: цветная рамочка-индикатор
            if store.hasEnhanced(docId) {
                RoundedRectangle(cornerRadius: 10)
                    .stroke(Color(red: 0.65, green: 0.45, blue: 1.0), lineWidth: 3)
            }
        }
        .task(id: [docId, Int64(store.photoRevision)]) {
            image = nil
            missing = false
            if let img = store.cachedImage(for: docId) {
                image = img
            } else {
                missing = true
            }
        }
    }
}

/// Просмотр фото: изображение занимает 90% экрана, без крестика.
/// Закрывается кликом мимо фото или клавишей Esc.
struct PhotoViewer: View {
    @EnvironmentObject private var store: TreeStore
    @EnvironmentObject private var settings: OpenRouterSettings
    let docId: Int64
    /// Персона, из карточки которой открыт просмотр (для «Сделать основной» аватара).
    let personId: Int64?
    /// Закрытие просмотра (сбрасывает привязку в родителе).
    let onClose: () -> Void
    @State private var image: PlatformImage?
    @State private var notice: String?
    @State private var photoPickerMode: PhotoPickerMode?
    /// Режим, зафиксированный в момент нажатия кнопки: SwiftUI сбрасывает isPresented
    /// раньше completion, поэтому читать photoPickerMode в completion нельзя.
    @State private var pendingPickerMode: PhotoPickerMode = .replace
    @State private var replaceError: String?
    @State private var confirmDelete = false
    @State private var versionIndex = 0
    @State private var enhancing = false
    @State private var showPromptSheet = false
    @State private var promptText = OpenRouterSettings.defaultEnhancePrompt
    #if os(macOS)
    @State private var escMonitor: Any?
    #endif

    /// Улучшенные версии по порядку (0 — оригинал, 1…N — улучшения).
    private var enhancedList: [URL] { store.enhancedURLs(for: docId) }
    private var versionsCount: Int { 1 + enhancedList.count }
    private var viewingEnhanced: Bool { versionIndex > 0 && versionIndex <= enhancedList.count }

    /// URL отображаемой сейчас версии (оригинал или выбранное улучшение).
    private var currentURL: URL? {
        if viewingEnhanced, versionIndex - 1 < enhancedList.count {
            return enhancedList[versionIndex - 1]
        }
        return store.photoURL(for: docId)
    }

    private func goPrev() {
        if versionIndex > 0 { versionIndex -= 1 }
    }

    private func goNext() {
        if versionIndex < max(0, versionsCount - 1) { versionIndex += 1 }
    }

    var body: some View {
        GeometryReader { geo in
            ZStack {
                Color.black.opacity(0.92)
                    .ignoresSafeArea()
                    .contentShape(Rectangle())
                    .onTapGesture { onClose() }

                if let image {
                    // Рамка ровно по пропорциям фото, чтобы вся «подложка» 90%-бокса
                    // оставалась кликабельной для закрытия (раньше прозрачные поля
                    // внутри 90% перехватывали клик).
                    let fitted = Self.fittedSize(
                        image: image,
                        maxWidth: geo.size.width * 0.9,
                        maxHeight: geo.size.height * 0.9
                    )
                    Image(platformImage: image)
                        .resizable()
                        .interpolation(.high)
                        .frame(width: fitted.width, height: fitted.height)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                        .overlay {
                            if viewingEnhanced {
                                RoundedRectangle(cornerRadius: 10)
                                    .stroke(Color(red: 0.65, green: 0.45, blue: 1.0), lineWidth: 4)
                            }
                        }
                        .shadow(color: .black.opacity(0.6), radius: 24, x: 0, y: 8)
                        // поглощаем клик по самому фото, чтобы не закрывать просмотр
                        .contentShape(Rectangle())
                        .onTapGesture { }
                } else {
                    Text("Фото не найдено в папке .files")
                        .foregroundStyle(.secondary)
                }

                if enhancing {
                    VStack(spacing: 12) {
                        ProgressView()
                            .controlSize(.large)
                        Text("Улучшаю фото…")
                            .font(.callout)
                            .foregroundStyle(.white)
                        Text("Модель: \(settings.selectedImageModel)")
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                    .padding(24)
                    .background(Color.black.opacity(0.7), in: RoundedRectangle(cornerRadius: 14))
                }

                // Кнопки поверх просмотра (клик по ним не закрывает просмотр)
                if store.photoURL(for: docId) != nil {
                    VStack {
                        HStack(spacing: 10) {
                            Spacer()
                            makeMainButton
                            addVersionButton
                            improveButton
                            replaceButton
                            deleteButton
                            if let url = currentURL {
                                saveButton(url: url)
                            }
                        }
                        Spacer()
                        if versionsCount > 1 {
                            versionsBar
                        }
                    }
                    .padding(24)

                    if let notice {
                        VStack {
                            Spacer()
                            Text(notice)
                                .font(.callout)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 14)
                                .padding(.vertical, 8)
                                .background(Color.black.opacity(0.7), in: Capsule())
                                .padding(.bottom, versionsCount > 1 ? 70 : 24)
                        }
                        .transition(.opacity)
                    }
                }
            }
            .frame(width: geo.size.width, height: geo.size.height)
            .simultaneousGesture(
                DragGesture(minimumDistance: 50).onEnded { value in
                    guard abs(value.translation.width) > abs(value.translation.height) else { return }
                    if value.translation.width < 0 { goNext() } else { goPrev() }
                }
            )
        }
        .onAppear {
            // Открываем просмотр сразу на основной версии (если основной назначено улучшение)
            if versionIndex == 0, let main = store.mainImageURL(for: docId),
               let idx = store.enhancedURLs(for: docId).firstIndex(where: { $0.lastPathComponent == main.lastPathComponent }) {
                versionIndex = idx + 1
            }
        }
        #if os(macOS)
        // Esc перехватываем до NavigationStack, иначе он закрывает ещё и карточку персоны
        .onAppear {
            escMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
                switch event.keyCode {
                case 53: // Esc
                    DispatchQueue.main.async { onClose() }
                    return nil
                case 123: // ←
                    DispatchQueue.main.async { goPrev() }
                    return nil
                case 124: // →
                    DispatchQueue.main.async { goNext() }
                    return nil
                default:
                    return event
                }
            }
        }
        .onDisappear {
            if let monitor = escMonitor {
                NSEvent.removeMonitor(monitor)
                escMonitor = nil
            }
        }
        #endif
        .task(id: [docId, Int64(store.photoRevision), Int64(versionIndex)]) {
            if viewingEnhanced, let url = currentURL {
                image = store.cachedEnhancedImage(at: url) ?? store.cachedImage(for: docId)
            } else {
                image = store.cachedImage(for: docId)
            }
        }
        .sheet(isPresented: $showPromptSheet) {
            promptSheet
        }
        .fileImporter(
            isPresented: Binding(
                get: { photoPickerMode != nil },
                set: { if !$0 { photoPickerMode = nil } }
            ),
            allowedContentTypes: [.image],
            allowsMultipleSelection: false
        ) { result in
            switch result {
            case .success(let urls):
                if let url = urls.first {
                    switch pendingPickerMode {
                    case .addVersion:
                        applyAddedVersion(url)
                    case .replace:
                        applyReplacement(url)
                    }
                }
            case .failure(let error):
                notice = "Выбор файла не удался: \(error.localizedDescription)"
            }
        }
        .alert(
            "Ошибка",
            isPresented: Binding(get: { replaceError != nil }, set: { if !$0 { replaceError = nil } })
        ) {
            Button("OK", role: .cancel) { replaceError = nil }
        } message: {
            Text(replaceError ?? "")
        }
        .confirmationDialog(
            "Удалить фото?",
            isPresented: $confirmDelete,
            titleVisibility: .visible
        ) {
            Button("Удалить", role: .destructive) {
                deleteCurrentPhoto()
            }
            Button("Отмена", role: .cancel) { }
        } message: {
            Text("Файл и запись в базе будут удалены из импортированной копии древа.")
        }
    }

    /// Нижняя панель переключения версий: стрелки и подпись.
    private var versionsBar: some View {
        HStack(spacing: 14) {
            Button {
                goPrev()
            } label: {
                Image(systemName: "chevron.left")
                    .font(.system(size: 15, weight: .semibold))
                    .frame(width: 32, height: 32)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(versionIndex == 0)
            .opacity(versionIndex == 0 ? 0.35 : 1)

            Text(versionLabel)
                .font(.callout.weight(.medium))
                .foregroundStyle(.white)
                .frame(minWidth: 150)

            Button {
                goNext()
            } label: {
                Image(systemName: "chevron.right")
                    .font(.system(size: 15, weight: .semibold))
                    .frame(width: 32, height: 32)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(versionIndex >= versionsCount - 1)
            .opacity(versionIndex >= versionsCount - 1 ? 0.35 : 1)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(Color.black.opacity(0.65), in: Capsule())
        .overlay(Capsule().stroke(Color.white.opacity(0.2), lineWidth: 1))
        .padding(.bottom, 12)
    }

    private var versionLabel: String {
        versionIndex == 0 ? "Оригинал" : "Улучшение \(versionIndex) из \(enhancedList.count)"
    }

    /// Кнопка «Сделать основной»: выбранная версия идёт в предпросмотры
    /// (галерея, карточки дерева, аватар персоны).
    private var makeMainButton: some View {
        let versionIsMain = store.isMainVersion(docId: docId, url: currentURL)
        let personIsMain: Bool = {
            guard let pid = personId else { return true }
            return store.mainPhotoDocId(forPersonId: pid) == docId
        }()
        let isMain = versionIsMain && personIsMain && (personId != nil || store.hasEnhanced(docId))
        return Button {
            // Версия (оригинал/улучшение) становится основной для этого фото
            if viewingEnhanced, versionIndex - 1 < enhancedList.count {
                store.setMainVersion(docId: docId, url: enhancedList[versionIndex - 1])
            } else {
                store.setMainVersion(docId: docId, url: nil)
            }
            // И это фото становится основным в предпросмотре персоны
            if let pid = personId {
                store.setMainPhoto(personId: pid, docId: docId)
            }
            showNotice(isMain ? "Уже основное" : "Теперь это основное фото")
        } label: {
            Image(systemName: isMain ? "checkmark.seal.fill" : "checkmark.seal")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(isMain ? Color(red: 0.45, green: 0.85, blue: 0.55) : .white)
                .frame(width: 44, height: 44)
                .background(Color.black.opacity(0.55), in: Circle())
                .overlay(Circle().stroke(Color.white.opacity(isMain ? 0.6 : 0.25), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(isMain)
        .help(isMain ? "Эта версия уже основная" : "Сделать основной для предпросмотров")
    }

    /// Кнопка «добавить версию с диска»: выбранный файл сохраняется как ещё одна
    /// улучшенная версия (`.enhanced-<ts>`), оригинал не трогается.
    private var addVersionButton: some View {
        Button {
            pendingPickerMode = .addVersion
            photoPickerMode = .addVersion
        } label: {
            Image(systemName: "photo.badge.plus")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(Color.black.opacity(0.55), in: Circle())
                .overlay(Circle().stroke(Color.white.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(enhancing)
        .help("Добавить версию с диска")
    }

    private func applyAddedVersion(_ url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        do {
            guard let data = try? Data(contentsOf: url), !data.isEmpty else {
                throw NSError(domain: "FamilyTree", code: 1, userInfo: [
                    NSLocalizedDescriptionKey: "Не удалось прочитать выбранный файл",
                ])
            }
            try store.saveEnhancedPhoto(docId: docId, data: data)
            versionIndex = store.enhancedURLs(for: docId).count
            if let cur = currentURL { image = store.cachedEnhancedImage(at: cur) }
            showNotice("Версия добавлена")
        } catch {
            replaceError = "Не удалось добавить версию: \(error.localizedDescription)"
        }
    }

    /// Кнопка «улучшить фото»: открывает окно с предзаполненным промптом.
    private var improveButton: some View {
        Button {
            promptText = OpenRouterSettings.defaultEnhancePrompt
            showPromptSheet = true
        } label: {
            Image(systemName: "wand.and.stars")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(Color(red: 0.35, green: 0.22, blue: 0.55).opacity(0.85), in: Circle())
                .overlay(Circle().stroke(Color.white.opacity(0.3), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(enhancing)
        .help("Улучшить фото (ИИ)")
    }

    /// Модалка с предустановленным текстом промпта.
    private var promptSheet: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Улучшение фотографии")
                .font(.title3.bold())
            Text("Промпт для модели \(settings.selectedImageModel.isEmpty ? "—" : settings.selectedImageModel):")
                .font(.caption)
                .foregroundStyle(.secondary)
            TextEditor(text: $promptText)
                .font(.callout)
                .frame(minWidth: 460, minHeight: 180)
                .padding(8)
                .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 8))
            HStack {
                Spacer()
                Button("Отмена") { showPromptSheet = false }
                    .keyboardShortcut(.cancelAction)
                Button("Сгенерировать") {
                    let prompt = promptText
                    showPromptSheet = false
                    Task { await runEnhance(prompt: prompt) }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(promptText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || enhancing)
            }
        }
        .padding(20)
        .frame(minWidth: 520)
    }

    private func runEnhance(prompt: String) async {
        guard let url = store.photoURL(for: docId),
              let data = try? Data(contentsOf: url) else {
            replaceError = "Исходный файл фото недоступен"
            return
        }
        let ext = url.pathExtension.lowercased()
        let mime: String
        switch ext {
        case "png": mime = "image/png"
        case "webp": mime = "image/webp"
        case "heic", "heif": mime = "image/heic"
        default: mime = "image/jpeg"
        }
        enhancing = true
        defer { enhancing = false }
        do {
            let bytes = try await settings.enhancePhoto(data: data, mimeType: mime, prompt: prompt)
            try store.saveEnhancedPhoto(docId: docId, data: bytes)
            // Переходим на последнюю (только что созданную) версию
            versionIndex = store.enhancedURLs(for: docId).count
            if let url = currentURL { image = store.cachedEnhancedImage(at: url) }
            showNotice("Улучшенная версия готова")
        } catch {
            replaceError = "Не удалось улучшить фото: \(error.localizedDescription)"
        }
    }

    /// Кнопка «удалить фото» с подтверждением.
    private var deleteButton: some View {
        Button {
            confirmDelete = true
        } label: {
            Image(systemName: "trash")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(Color.black.opacity(0.55), in: Circle())
                .overlay(Circle().stroke(Color.white.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .help("Удалить фото")
    }

    private func deleteCurrentPhoto() {
        // Если смотрим улучшенную версию — удаляем только её, оригинал остаётся.
        if viewingEnhanced, versionIndex - 1 < enhancedList.count {
            store.deleteEnhancedPhoto(at: enhancedList[versionIndex - 1])
            versionIndex = max(0, min(versionIndex - 1, store.enhancedURLs(for: docId).count))
            showNotice("Улучшенная версия удалена")
            return
        }
        do {
            try store.deletePhoto(docId: docId)
            onClose()
        } catch {
            replaceError = "Не удалось удалить фото: \(error.localizedDescription)"
        }
    }

    /// Кнопка «заменить фото»: выбор нового файла, который пишется поверх текущего.
    private var replaceButton: some View {
        Button {
            pendingPickerMode = .replace
            photoPickerMode = .replace
        } label: {
            Image(systemName: "photo.on.rectangle")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(Color.black.opacity(0.55), in: Circle())
                .overlay(Circle().stroke(Color.white.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .help("Заменить фото")
    }

    private func applyReplacement(_ url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        do {
            try store.replacePhoto(docId: docId, with: url)
            image = store.cachedImage(for: docId)
            showNotice("Фото заменено")
        } catch {
            replaceError = "Не удалось заменить фото: \(error.localizedDescription)"
        }
    }

    /// Кнопка «скачать» фото: на macOS — окно сохранения файла, на iOS — системное «Поделиться».
    @ViewBuilder
    private func saveButton(url: URL) -> some View {
        let label = Image(systemName: "square.and.arrow.down")
            .font(.system(size: 18, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: 44, height: 44)
            .background(Color.black.opacity(0.55), in: Circle())
            .overlay(Circle().stroke(Color.white.opacity(0.25), lineWidth: 1))
        #if os(macOS)
        Button {
            savePhoto(url: url)
        } label: {
            label
        }
        .buttonStyle(.plain)
        .help("Сохранить фото")
        #else
        ShareLink(item: url) {
            label
        }
        #endif
    }

    #if os(macOS)
    private func savePhoto(url: URL) {
        let name = store.docsById[docId]?.fileName ?? url.lastPathComponent
        let panel = NSSavePanel()
        panel.title = "Сохранить фото"
        panel.nameFieldStringValue = name
        panel.canCreateDirectories = true
        if let type = UTType(filenameExtension: url.pathExtension) {
            panel.allowedContentTypes = [type]
        }
        let complete: (NSApplication.ModalResponse) -> Void = { response in
            guard response == .OK, let dest = panel.url else { return }
            do {
                try Data(contentsOf: url).write(to: dest, options: .atomic)
                showNotice("Сохранено: \(dest.lastPathComponent)")
            } catch {
                showNotice("Не удалось сохранить: \(error.localizedDescription)")
            }
        }
        if let window = NSApp.keyWindow ?? NSApp.mainWindow {
            panel.beginSheetModal(for: window, completionHandler: complete)
        } else {
            panel.begin(completionHandler: complete)
        }
    }
    #endif

    private func showNotice(_ text: String) {
        withAnimation { notice = text }
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
            if notice == text {
                withAnimation { notice = nil }
            }
        }
    }

    /// Размер, в который фото вписывается в 90%-рамку с сохранением пропорций.
    static func fittedSize(image: PlatformImage, maxWidth: CGFloat, maxHeight: CGFloat) -> CGSize {
        let iw = max(image.size.width, 1)
        let ih = max(image.size.height, 1)
        let scale = min(maxWidth / iw, maxHeight / ih)
        return CGSize(width: iw * scale, height: ih * scale)
    }
}
