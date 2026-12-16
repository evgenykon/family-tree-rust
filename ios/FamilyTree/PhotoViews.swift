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
    /// Закрытие просмотра (сбрасывает привязку в родителе).
    let onClose: () -> Void
    @State private var image: PlatformImage?
    #if os(macOS)
    @State private var escMonitor: Any?
    #endif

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
                        .shadow(color: .black.opacity(0.6), radius: 24, x: 0, y: 8)
                        // поглощаем клик по самому фото, чтобы не закрывать просмотр
                        .contentShape(Rectangle())
                        .onTapGesture { }
                } else {
                    Text("Фото не найдено в папке .files")
                        .foregroundStyle(.secondary)
                }
            }
            .frame(width: geo.size.width, height: geo.size.height)
        }
        #if os(macOS)
        // Esc перехватываем до NavigationStack, иначе он закрывает ещё и карточку персоны
        .onAppear {
            escMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
                if event.keyCode == 53 {
                    DispatchQueue.main.async { onClose() }
                    return nil
                }
                return event
            }
        }
        .onDisappear {
            if let monitor = escMonitor {
                NSEvent.removeMonitor(monitor)
                escMonitor = nil
            }
        }
        #endif
        .task(id: docId) {
            image = store.cachedImage(for: docId)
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
