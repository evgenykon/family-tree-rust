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
