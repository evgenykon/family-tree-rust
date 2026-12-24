import SwiftUI
import UniformTypeIdentifiers

struct RootView: View {
    @EnvironmentObject private var store: TreeStore
    @State private var showImporter = false

    var body: some View {
        Group {
            if store.tree != nil {
                MainView(showImporter: $showImporter)
            } else {
                WelcomeView(showImporter: $showImporter)
            }
        }
        .fileImporter(
            isPresented: $showImporter,
            allowedContentTypes: Self.allowedTypes,
            allowsMultipleSelection: false
        ) { result in
            switch result {
            case .success(let urls):
                if let url = urls.first {
                    store.importSelection(url)
                }
            case .failure(let error):
                store.errorMessage = "Выбор файла не удался: \(error.localizedDescription)"
            }
        }
        .macMinWindowSize()
        .alert(
            "Ошибка",
            isPresented: Binding(
                get: { store.errorMessage != nil },
                set: { if !$0 { store.errorMessage = nil } }
            )
        ) {
            Button("OK", role: .cancel) { store.errorMessage = nil }
        } message: {
            Text(store.errorMessage ?? "")
        }
    }

    static var allowedTypes: [UTType] {
        var types: [UTType] = [.folder]
        if let at5 = UTType(filenameExtension: "at5") { types.append(at5) }
        if let at4 = UTType(filenameExtension: "at4") { types.append(at4) }
        types.append(.data)
        return types
    }
}

struct WelcomeView: View {
    @EnvironmentObject private var store: TreeStore
    @Binding var showImporter: Bool
    @State private var showSettings = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            VStack(spacing: 24) {
                Image(systemName: "tree.fill")
                    .font(.system(size: 64))
                    .foregroundStyle(.green)
                Text("Родовое древо")
                    .font(.largeTitle.bold())
                Text("Откройте папку с файлом семейного древа «Древо Жизни» (.at5). В папке рядом должны лежать файл древа и каталог с фотографиями .files.")
                    .font(.callout)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 32)
                if store.isBusy {
                    ProgressView("Читаю древо…")
                } else {
                    Button {
                        showImporter = true
                    } label: {
                        Label("Выбрать папку с древом", systemImage: "folder")
                            .font(.headline)
                            .padding(.vertical, 14)
                            .padding(.horizontal, 24)
                            .background(Color.accentColor, in: RoundedRectangle(cornerRadius: 14))
                            .foregroundStyle(.white)
                    }
                }
                Text("Файлы можно также скопировать в приложение через Finder / Files.\nФормат .at4 (старая версия) пока не поддерживается — сохраните древо в .at5 в «Древе Жизни 5».")
                    .font(.caption)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(.tertiary)
                    .padding(.horizontal, 28)
            }
            .overlay(alignment: .topTrailing) {
                Button {
                    showSettings = true
                } label: {
                    Image(systemName: "gearshape")
                        .font(.title3)
                        .padding(12)
                }
                .accessibilityLabel("Настройки")
            }
        }
        .sheet(isPresented: $showSettings) {
            SettingsView()
        }
    }
}

struct MainView: View {
    @Binding var showImporter: Bool
    @State private var tab: Int = MainView.initialTab

    var body: some View {
        TabView(selection: $tab) {
            TreeScreen(showImporter: $showImporter)
                .tabItem { Label("Дерево", systemImage: "network") }
                .tag(0)
            PeopleScreen(showImporter: $showImporter)
                .tabItem { Label("Люди", systemImage: "person.2") }
                .tag(1)
        }
    }

    /// Отладка: SIMCTL_CHILD_FTR_TAB=1 откроет список людей.
    static var initialTab: Int {
        Int(ProcessInfo.processInfo.environment["FTR_TAB"] ?? "0") ?? 0
    }
}
