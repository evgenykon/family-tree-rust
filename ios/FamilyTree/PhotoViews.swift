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

struct PhotoViewer: View {
    @EnvironmentObject private var store: TreeStore
    let docId: Int64
    @Environment(\.dismiss) private var dismiss
    @State private var image: PlatformImage?

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if let image {
                Image(platformImage: image)
                    .resizable()
                    .scaledToFit()
                    .ignoresSafeArea(edges: .bottom)
            } else {
                Text("Фото не найдено в папке .files")
                    .foregroundStyle(.secondary)
            }
            VStack {
                HStack {
                    Spacer()
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.title)
                            .foregroundStyle(.white.opacity(0.8))
                    }
                    .padding()
                }
                Spacer()
            }
        }
        .task(id: docId) {
            image = store.cachedImage(for: docId)
        }
    }
}
