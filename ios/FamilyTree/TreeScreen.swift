import SwiftUI

struct TreeScreen: View {
    @EnvironmentObject private var store: TreeStore
    @Binding var showImporter: Bool
    @State private var path: [Int64] = []
    @State private var scale: CGFloat = 0.6
    @State private var fitToken = 0
    @State private var showSettings = false

    var body: some View {
        NavigationStack(path: $path) {
            Group {
                if let tree = store.tree {
                    TreeCanvas(tree: tree, scale: $scale, fitToken: fitToken) { id in
                        path = [id]
                    }
                    .background(Color(white: 0.06))
                } else {
                    ProgressView()
                }
            }
            .task {
                // Отладочный запуск сразу на карточке персоны: SIMCTL_CHILD_FTR_OPEN_PERSON=8
                if let raw = ProcessInfo.processInfo.environment["FTR_OPEN_PERSON"],
                   let id = Int64(raw), store.person(id) != nil, path.isEmpty {
                    path = [id]
                }
            }
            .navigationTitle(store.tree?.dataset.title ?? "Дерево")
            .inlineNavTitle()
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    Button {
                        fitToken += 1
                    } label: {
                        Image(systemName: "arrow.up.left.and.arrow.down.right")
                    }
                    .accessibilityLabel("Показать всё дерево")
                    Button {
                        showImporter = true
                    } label: {
                        Image(systemName: "folder.badge.plus")
                    }
                    .accessibilityLabel("Импорт")
                    Button {
                        showSettings = true
                    } label: {
                        Image(systemName: "gearshape")
                    }
                    .accessibilityLabel("Настройки")
                }
            }
            .navigationDestination(for: Int64.self) { id in
                PersonDetailView(personId: id)
            }
        }
        .sheet(isPresented: $showSettings) {
            SettingsView()
        }
    }
}

struct TreeCanvas: View {
    @EnvironmentObject private var store: TreeStore
    let tree: TreeData
    @Binding var scale: CGFloat
    let fitToken: Int
    let onSelect: (Int64) -> Void
    @State private var gestureBase: CGFloat?
    @State private var didInitialFit = false
    @State private var scrollOffset: CGPoint = .zero
    @State private var scrollTick = 0

    var body: some View {
        let layout = tree.layout
        let width = max(layout.width, 1) * scale
        let height = max(layout.height, 1) * scale
        GeometryReader { geo in
            ScrollView([.horizontal, .vertical], showsIndicators: false) {
                Canvas { context, _ in
                    draw(context: &context)
                }
                .frame(width: width, height: height)
                .contentShape(Rectangle())
                .gesture(
                    SpatialTapGesture().onEnded { value in
                        let point = CGPoint(
                            x: value.location.x / scale,
                            y: value.location.y / scale
                        )
                        let nw = CGFloat(layout.nodeWidth)
                        let nh = CGFloat(layout.nodeHeight)
                        if let node = layout.nodes.first(where: {
                            point.x >= $0.x && point.x <= $0.x + nw &&
                            point.y >= $0.y && point.y <= $0.y + nh
                        }) {
                            onSelect(node.id)
                        }
                    }
                )
                // точная прокрутка к нужной точке (SwiftUI scrollTo по якорям внутри Canvas ненадёжен)
                .background(
                    ScrollOffsetSetter(offset: scrollOffset, trigger: scrollTick)
                        .frame(width: 0, height: 0)
                )
            }
            .simultaneousGesture(
                MagnifyGesture()
                    .onChanged { value in
                        if gestureBase == nil { gestureBase = scale }
                        let base = gestureBase ?? scale
                        scale = min(max(base * value.magnification, 0.15), 3.0)
                    }
                    .onEnded { _ in gestureBase = nil }
            )
            .onAppear {
                // onAppear может прийти до первого layout (geo.size == .zero)
                if !didInitialFit && geo.size.width > 0 {
                    didInitialFit = true
                    applyFit(geo: geo)
                }
            }
            .onChange(of: geo.size) { _, newSize in
                if !didInitialFit && newSize.width > 0 {
                    didInitialFit = true
                    applyFit(geo: geo)
                }
            }
            .onChange(of: fitToken) { _, _ in
                applyFit(geo: geo)
            }
            .onChange(of: tree.layout.width) { _, _ in
                applyFit(geo: geo)
            }
            .onChange(of: store.favoritePersonId) { _, _ in
                applyFit(geo: geo)
            }
        }
    }

    /// Подгоняет масштаб под высоту (все поколения видны) и центрирует на «стволе».
    private func applyFit(geo: GeometryProxy) {
        let layout = tree.layout
        let availableHeight = geo.size.height - 24
        let fitted = availableHeight > 0 ? availableHeight / CGFloat(max(layout.height, 1)) : 0.6
        let newScale = min(max(fitted, 0.15), 1.0)
        scale = newScale
        // Отладка: SIMCTL_CHILD_FTR_FOCUS=<id> — центрировать вид на конкретной персоне.
        // Приоритет: отладка → избранная персона → автофокус ядра (максимум потомков).
        let focusOverride = ProcessInfo.processInfo.environment["FTR_FOCUS"].flatMap { Int64($0) }
        let targetId = focusOverride ?? store.validFavoritePersonId ?? layout.focus ?? layout.nodes.first?.id
        if let id = targetId, let node = layout.nodes.first(where: { $0.id == id }) {
            let cx = (CGFloat(node.x) + CGFloat(layout.nodeWidth) / 2) * newScale
            let cy = (CGFloat(node.y) + CGFloat(layout.nodeHeight) / 2) * newScale
            scrollOffset = CGPoint(x: cx - geo.size.width / 2, y: cy - geo.size.height / 2)
        } else {
            scrollOffset = .zero
        }
        scrollTick += 1
    }

    // MARK: - Отрисовка

    private func draw(context ctx: inout GraphicsContext) {
        let layout = tree.layout
        let s = scale
        ctx.scaleBy(x: s, y: s)

        let nw = CGFloat(layout.nodeWidth)
        let nh = CGFloat(layout.nodeHeight)
        var positions: [Int64: CGPoint] = [:]
        for n in layout.nodes {
            positions[n.id] = CGPoint(x: n.x, y: n.y)
        }
        var persons: [Int64: Person] = [:]
        for p in tree.dataset.persons {
            persons[p.id] = p
        }

        let lineColor = Color(white: 0.5)

        // Связи: супруги и дети
        for family in tree.dataset.families {
            let husband = family.husband.flatMap { positions[$0] }
            let wife = family.wife.flatMap { positions[$0] }
            let kids = family.children.compactMap { positions[$0] }

            if let h = husband, let w = wife {
                let y = h.y + nh / 2
                let left = min(h.x, w.x)
                let right = max(h.x, w.x)
                if right - left <= nw + 40 {
                    // супруги рядом: прямая линия между карточками
                    var path = Path()
                    path.move(to: CGPoint(x: left + nw, y: y))
                    path.addLine(to: CGPoint(x: right, y: y))
                    ctx.stroke(path, with: .color(Color(white: 0.75)), lineWidth: 3)
                } else {
                    // супруги далеко (несколько браков/перенос): дуга под карточками
                    let a = CGPoint(x: h.x + nw / 2, y: h.y + nh)
                    let b = CGPoint(x: w.x + nw / 2, y: w.y + nh)
                    var path = Path()
                    path.move(to: a)
                    path.addQuadCurve(
                        to: b,
                        control: CGPoint(x: (a.x + b.x) / 2, y: max(a.y, b.y) + 28)
                    )
                    ctx.stroke(path, with: .color(Color(white: 0.75)), lineWidth: 3)
                }
            }

            let parents = [husband, wife].compactMap { $0 }
            guard !parents.isEmpty, !kids.isEmpty else { continue }
            let pivotX = parents.map { $0.x }.reduce(0, +) / CGFloat(parents.count) + nw / 2
            // шина сразу под родителями, затем спуски к каждому ребёнку
            let parentBottom = (parents.map { $0.y }.max() ?? 0) + nh
            let busY = parentBottom + 34
            let xs = kids.map { $0.x + nw / 2 }

            var path = Path()
            path.move(to: CGPoint(x: pivotX, y: parentBottom))
            path.addLine(to: CGPoint(x: pivotX, y: busY))
            path.move(to: CGPoint(x: min(xs.min()!, pivotX), y: busY))
            path.addLine(to: CGPoint(x: max(xs.max()!, pivotX), y: busY))
            for kid in kids {
                let kx = kid.x + nw / 2
                path.move(to: CGPoint(x: kx, y: busY))
                path.addLine(to: CGPoint(x: kx, y: kid.y))
            }
            ctx.stroke(path, with: .color(lineColor), lineWidth: 2)
        }

        // Карточки (с мини-фото слева)
        let avatarSide: CGFloat = 46
        for node in layout.nodes {
            guard let person = persons[node.id] else { continue }
            let rect = CGRect(x: node.x, y: node.y, width: Double(nw), height: Double(nh))
            let box = Path(roundedRect: rect, cornerRadius: 12)

            let fill: Color
            if person.isMale {
                fill = Color(red: 0.15, green: 0.31, blue: 0.52)
            } else if person.isFemale {
                fill = Color(red: 0.52, green: 0.20, blue: 0.34)
            } else {
                fill = Color(white: 0.28)
            }
            ctx.fill(box, with: .color(fill))
            ctx.stroke(box, with: .color(.white.opacity(0.22)), lineWidth: 1)

            // Избранная персона: золотая рамка и звёздочка в углу карточки
            if store.favoritePersonId == node.id {
                ctx.stroke(box, with: .color(Color(red: 1.0, green: 0.84, blue: 0.25)), lineWidth: 3)
                var star = ctx.resolve(Text("★").font(.system(size: 14, weight: .bold)))
                star.shading = .color(Color(red: 1.0, green: 0.84, blue: 0.25))
                ctx.draw(star, at: CGPoint(x: rect.maxX - 12, y: rect.minY + 12), anchor: .center)
            } else if person.photos.contains(where: { store.hasEnhanced($0) }) {
                // Есть улучшенная ИИ-версия фото: фиолетовая рамка
                ctx.stroke(box, with: .color(Color(red: 0.65, green: 0.45, blue: 1.0)), lineWidth: 3)
            }

            // Мини-фото (первое из привязанных к персоне) или инициалы
            let avatarRect = CGRect(
                x: rect.minX + 9,
                y: rect.midY - avatarSide / 2,
                width: avatarSide,
                height: avatarSide
            )
            let avatarPath = Path(roundedRect: avatarRect, cornerRadius: 9)
            if let docId = store.mainPhotoDocId(for: person), let img = store.cachedImage(for: docId), img.size.width > 0, img.size.height > 0 {
                let resolved = ctx.resolve(Image(platformImage: img))
                let iw = img.size.width
                let ih = img.size.height
                let scaleF = max(avatarRect.width / iw, avatarRect.height / ih)
                let drawW = iw * scaleF
                let drawH = ih * scaleF
                let drawRect = CGRect(
                    x: avatarRect.midX - drawW / 2,
                    y: avatarRect.midY - drawH / 2,
                    width: drawW,
                    height: drawH
                )
                ctx.drawLayer { layer in
                    layer.clip(to: avatarPath)
                    layer.draw(resolved, in: drawRect)
                }
                ctx.stroke(avatarPath, with: .color(.white.opacity(0.45)), lineWidth: 1.5)
            } else {
                ctx.fill(avatarPath, with: .color(.white.opacity(0.14)))
                var initialsText = ctx.resolve(
                    Text(Self.initials(person)).font(.system(size: 17, weight: .bold))
                )
                initialsText.shading = .color(.white.opacity(0.85))
                ctx.draw(
                    initialsText,
                    at: CGPoint(x: avatarRect.midX, y: avatarRect.midY),
                    anchor: .center
                )
            }

            let textX = avatarRect.maxX + 8
            let textWidth = rect.maxX - textX - 6
            let nameChars = max(6, Int(textWidth / 7.4))
            let name = Self.truncate(person.shortName, max: nameChars)
            var nameText = ctx.resolve(Text(name).font(.system(size: 13, weight: .semibold)))
            nameText.shading = .color(.white)
            ctx.draw(
                nameText,
                at: CGPoint(x: textX, y: rect.midY - 10),
                anchor: .leading
            )

            let yearsChars = max(6, Int(textWidth / 6.2))
            let years = Self.truncate(person.lifespanText, max: yearsChars)
            if !years.isEmpty {
                var yearsText = ctx.resolve(Text(years).font(.system(size: 11)))
                yearsText.shading = .color(Color(white: 0.85))
                ctx.draw(
                    yearsText,
                    at: CGPoint(x: textX, y: rect.midY + 10),
                    anchor: .leading
                )
            }
        }
    }

    private static func initials(_ p: Person) -> String {
        let a = p.surname.first.map(String.init) ?? ""
        let b = p.givenName.first.map(String.init) ?? ""
        let s = a + b
        return s.isEmpty ? "?" : s
    }

    private static func truncate(_ s: String, max: Int) -> String {
        if s.count <= max { return s }
        return String(s.prefix(max - 1)) + "…"
    }
}
