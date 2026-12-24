import SwiftUI

/// Модалка настроек: провайдер ИИ (OpenRouter), API-ключ и выбор моделей.
struct SettingsView: View {
    @EnvironmentObject private var settings: OpenRouterSettings
    @Environment(\.dismiss) private var dismiss
    @State private var keyDraft: String = ""
    @State private var didLoadDraft = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Настройки")
                    .font(.title2.bold())
                Spacer()
                Button("Готово") { dismiss() }
                    .keyboardShortcut(.defaultAction)
            }
            .padding(.horizontal, 20)
            .padding(.top, 18)
            .padding(.bottom, 12)

            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    providerSection
                }
                .padding(20)
            }
        }
        .frame(minWidth: 460, idealWidth: 520, minHeight: 380, idealHeight: 480)
        .background(Color(white: 0.08))
        .onAppear {
            if !didLoadDraft {
                didLoadDraft = true
                keyDraft = settings.apiKey
            }
        }
        .task {
            await settings.loadModelsIfNeeded()
        }
    }

    // MARK: - Провайдер

    private var providerSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Image(systemName: "sparkles")
                    .foregroundStyle(.green)
                Text("Провайдер ИИ-моделей")
                    .font(.headline)
            }

            Text("OpenRouter")
                .font(.subheadline.weight(.semibold))
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 8))

            VStack(alignment: .leading, spacing: 6) {
                Text("API-ключ")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                HStack(spacing: 8) {
                    SecureField("sk-or-v1-…", text: $keyDraft)
                        .textFieldStyle(.roundedBorder)
                        .onSubmit { saveKey() }
                    Button {
                        saveKey()
                    } label: {
                        if settings.status == .checking {
                            ProgressView().controlSize(.small)
                        } else {
                            Text("Проверить и сохранить")
                        }
                    }
                    .disabled(settings.status == .checking || keyDraft.trimmingCharacters(in: .whitespaces).isEmpty)
                }
                Text("Ключ хранится локально в файле с доступом только для вашего пользователя (0600) и нигде не логируется.")
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
            }

            statusLine

            if settings.status == .valid || settings.hasSavedKey {
                Divider().padding(.vertical, 2)
                if settings.isLoadingModels {
                    HStack(spacing: 8) {
                        ProgressView().controlSize(.small)
                        Text("Загружаю список моделей…")
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    modelPickers
                }
                if let err = settings.modelError {
                    Text("Не удалось загрузить модели: \(err)")
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
            }

            if KeychainStore.get(KeychainStore.openRouterKey) != nil {
                Button("Удалить сохранённый ключ", role: .destructive) {
                    settings.clearKey()
                    keyDraft = ""
                }
                .font(.caption)
                .padding(.top, 4)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 14))
    }

    @ViewBuilder
    private var statusLine: some View {
        switch settings.status {
        case .idle:
            EmptyView()
        case .checking:
            Label("Проверяю ключ…", systemImage: "arrow.triangle.2.circlepath")
                .font(.callout)
                .foregroundStyle(.secondary)
        case .valid:
            Label("Ключ действителен, сохранён", systemImage: "checkmark.circle.fill")
                .font(.callout)
                .foregroundStyle(.green)
        case .invalid(let msg):
            Label(msg, systemImage: "xmark.octagon.fill")
                .font(.callout)
                .foregroundStyle(.orange)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    @ViewBuilder
    private var modelPickers: some View {
        VStack(alignment: .leading, spacing: 14) {
            modelPicker(
                title: "Текстовая модель",
                models: settings.textModels,
                selection: $settings.selectedTextModel,
                emptyText: "Нет доступных текстовых моделей"
            )
            modelPicker(
                title: "Модель генерации изображений",
                models: settings.imageModels,
                selection: $settings.selectedImageModel,
                emptyText: "Нет доступных моделей генерации изображений"
            )
            Button {
                Task { await settings.loadModels() }
            } label: {
                Label("Обновить список моделей", systemImage: "arrow.clockwise")
                    .font(.caption)
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
    }

    @ViewBuilder
    private func modelPicker(title: String, models: [OpenRouterSettings.Model],
                             selection: Binding<String>, emptyText: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.caption)
                .foregroundStyle(.secondary)
            if models.isEmpty {
                Text(emptyText)
                    .font(.callout)
                    .foregroundStyle(.secondary)
            } else {
                SearchableModelPicker(models: models, selection: selection)
            }
        }
    }

    private func saveKey() {
        let draft = keyDraft
        Task { await settings.checkAndSave(draft) }
    }
}

/// Выпадающий список моделей с поиском: кнопка с текущей моделью → поповер
/// с полем поиска и отфильтрованным списком.
struct SearchableModelPicker: View {
    let models: [OpenRouterSettings.Model]
    @Binding var selection: String
    @State private var showList = false
    @State private var query = ""

    private var current: OpenRouterSettings.Model? {
        models.first { $0.id == selection }
    }

    private var filtered: [OpenRouterSettings.Model] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return models }
        return models.filter {
            $0.name.lowercased().contains(q) || $0.id.lowercased().contains(q)
        }
    }

    var body: some View {
        Button {
            query = ""
            showList = true
        } label: {
            HStack(spacing: 8) {
                Text(current?.name ?? "Выбрать модель")
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer(minLength: 8)
                Image(systemName: "chevron.up.chevron.down")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 8))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .popover(isPresented: $showList, arrowEdge: .bottom) {
            VStack(spacing: 8) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(.secondary)
                    TextField("Поиск модели", text: $query)
                        .textFieldStyle(.plain)
                    if !query.isEmpty {
                        Button {
                            query = ""
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 8))

                if filtered.isEmpty {
                    Text("Ничего не найдено")
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 2) {
                            ForEach(filtered) { m in
                                Button {
                                    selection = m.id
                                    showList = false
                                } label: {
                                    HStack(spacing: 8) {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(m.name)
                                                .font(.callout)
                                                .lineLimit(1)
                                            Text(m.id)
                                                .font(.caption2)
                                                .foregroundStyle(.secondary)
                                                .lineLimit(1)
                                        }
                                        Spacer(minLength: 4)
                                        if m.id == selection {
                                            Image(systemName: "checkmark")
                                                .font(.caption.bold())
                                                .foregroundStyle(.green)
                                        }
                                    }
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 6)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(
                                        m.id == selection ? Color.white.opacity(0.1) : Color.clear,
                                        in: RoundedRectangle(cornerRadius: 6)
                                    )
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }
            }
            .padding(10)
            .frame(width: 380, height: 380)
        }
    }
}
