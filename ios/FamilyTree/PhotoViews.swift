import SwiftUI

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
        .task(id: docId) {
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
    let docId: Int64
    @Environment(\.dismiss) private var dismiss
    @State private var image: PlatformImage?

    var body: some View {
        GeometryReader { geo in
            ZStack {
                Color.black.opacity(0.92)
                    .ignoresSafeArea()
                    .contentShape(Rectangle())
                    .onTapGesture { dismiss() }

                if let image {
                    Image(platformImage: image)
                        .resizable()
                        .interpolation(.high)
                        .scaledToFit()
                        .frame(width: geo.size.width * 0.9, height: geo.size.height * 0.9)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                        .shadow(color: .black.opacity(0.6), radius: 24, x: 0, y: 8)
                        // поглощаем клик по фото, чтобы не закрывать просмотр
                        .contentShape(Rectangle())
                        .onTapGesture { }
                } else {
                    Text("Фото не найдено в папке .files")
                        .foregroundStyle(.secondary)
                }

                // скрытая кнопка: Esc (= cancelAction) закрывает просмотр на macOS
                Button("") { dismiss() }
                    .keyboardShortcut(.cancelAction)
                    .frame(width: 0, height: 0)
                    .opacity(0)
                    .accessibilityHidden(true)
            }
            .frame(width: geo.size.width, height: geo.size.height)
        }
        #if os(macOS)
        .onExitCommand { dismiss() }
        #endif
        .task(id: docId) {
            image = store.cachedImage(for: docId)
        }
    }
}
