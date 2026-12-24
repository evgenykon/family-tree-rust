import SwiftUI

@main
struct FamilyTreeApp: App {
    @StateObject private var store = TreeStore()
    @StateObject private var settings = OpenRouterSettings()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(store)
                .environmentObject(settings)
                .task { store.loadIfNeeded() }
                .task { await settings.loadModelsIfNeeded() }
                .preferredColorScheme(.dark)
        }
        .defaultSize(width: 1280, height: 860)
    }
}
