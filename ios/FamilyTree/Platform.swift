import SwiftUI

#if canImport(UIKit)
import UIKit
public typealias PlatformImage = UIImage

extension Image {
    init(platformImage: PlatformImage) {
        self.init(uiImage: platformImage)
    }
}

func loadPlatformImage(data: Data) -> PlatformImage? {
    UIImage(data: data)
}
#else
import AppKit
public typealias PlatformImage = NSImage

extension Image {
    init(platformImage: PlatformImage) {
        self.init(nsImage: platformImage)
    }
}

func loadPlatformImage(data: Data) -> PlatformImage? {
    NSImage(data: data)
}
#endif

extension View {
    /// Показ фото-просмотра: на iOS — полноэкранно, на macOS — оверлей поверх окна.
    /// Закрытие идёт через `onClose` (сброс привязки), а не через `@Environment(\.dismiss)`:
    /// в оверлее dismiss() — no-op, а Esc в NavigationStack уводил назад вместе с карточкой.
    @ViewBuilder
    func photoViewer(item: Binding<Int64?>, personId: Int64? = nil) -> some View {
        #if os(iOS)
        self.fullScreenCover(item: item) { id in
            PhotoViewer(docId: id, personId: personId) { item.wrappedValue = nil }
        }
        #else
        self.overlay {
            if let id = item.wrappedValue {
                PhotoViewer(docId: id, personId: personId) { item.wrappedValue = nil }
            }
        }
        #endif
    }

    /// Минимальный размер окна на macOS.
    @ViewBuilder
    func macMinWindowSize() -> some View {
        #if os(macOS)
        self.frame(minWidth: 960, minHeight: 640)
        #else
        self
        #endif
    }

    /// `.inline` есть только в UIKit-навигации; на macOS просто ничего не делаем.
    @ViewBuilder
    func inlineNavTitle() -> some View {
        #if os(iOS)
        self.navigationBarTitleDisplayMode(.inline)
        #else
        self
        #endif
    }
}

/// Прокручивает объемлющий ScrollView к заданной точке (в координатах контента).
/// Нужен вместо SwiftUI ScrollViewReader, который не умеет надёжно адресоваться
/// к элементам, нарисованным внутри Canvas.
struct ScrollOffsetSetter: View {
    let offset: CGPoint
    let trigger: Int

    var body: some View {
        #if os(iOS)
        UIKitScrollOffsetSetter(offset: offset, trigger: trigger)
        #elseif os(macOS)
        AppKitScrollOffsetSetter(offset: offset, trigger: trigger)
        #endif
    }
}

#if os(iOS)
struct UIKitScrollOffsetSetter: UIViewRepresentable {
    let offset: CGPoint
    let trigger: Int

    final class Coordinator {
        var lastTrigger = Int.min
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> UIView {
        let view = UIView(frame: .zero)
        view.isUserInteractionEnabled = false
        view.backgroundColor = .clear
        return view
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        guard context.coordinator.lastTrigger != trigger else { return }
        context.coordinator.lastTrigger = trigger
        let target = offset
        DispatchQueue.main.async {
            var view: UIView? = uiView.superview
            while let v = view, !(v is UIScrollView) {
                view = v.superview
            }
            guard let scroll = view as? UIScrollView else { return }
            let inset = scroll.adjustedContentInset
            let maxX = max(-inset.left, scroll.contentSize.width - scroll.bounds.width + inset.right)
            let maxY = max(-inset.top, scroll.contentSize.height - scroll.bounds.height + inset.bottom)
            let x = min(max(target.x - inset.left, -inset.left), maxX)
            let y = min(max(target.y - inset.top, -inset.top), maxY)
            scroll.setContentOffset(CGPoint(x: x, y: y), animated: false)
        }
    }
}
#endif

#if os(macOS)
struct AppKitScrollOffsetSetter: NSViewRepresentable {
    let offset: CGPoint
    let trigger: Int

    final class Coordinator {
        var lastTrigger = Int.min
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        NSView(frame: .zero)
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        guard context.coordinator.lastTrigger != trigger else { return }
        context.coordinator.lastTrigger = trigger
        let target = offset
        DispatchQueue.main.async {
            var view: NSView? = nsView.superview
            while let v = view, !(v is NSScrollView) {
                view = v.superview
            }
            guard let scroll = view as? NSScrollView, let doc = scroll.documentView else { return }
            let clip = scroll.contentView
            let maxX = max(0, doc.frame.width - clip.bounds.width)
            let maxY = max(0, doc.frame.height - clip.bounds.height)
            let x = min(max(0, target.x), maxX)
            let y = min(max(0, target.y), maxY)
            clip.scroll(to: NSPoint(x: x, y: y))
            scroll.reflectScrolledClipView(clip)
        }
    }
}
#endif
