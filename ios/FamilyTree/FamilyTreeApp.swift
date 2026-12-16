import SwiftUI

@main
struct FamilyTreeApp: App {
    @StateObject private var store = TreeStore()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(store)
                .task { store.loadIfNeeded() }
                .preferredColorScheme(.dark)
        }
        .defaultSize(width: 1280, height: 860)
    }
}
