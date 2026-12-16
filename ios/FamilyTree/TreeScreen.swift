import SwiftUI

struct TreeScreen: View {
    @EnvironmentObject private var store: TreeStore
    @Binding var showImporter: Bool
    @State private var path: [Int64] = []
    @State private var scale: CGFloat = 0.6
    @State private var fitToken = 0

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
                }
            }
            .navigationDestination(for: Int64.self) { id in
                PersonDetailView(personId: id)
            }
        }
    }
}

struct TreeCanvas: View {
    let tree: TreeData
    @Binding var scale: CGFloat
    let fitToken: Int
    let onSelect: (Int64) -> Void
    @State private var gestureBase: CGFloat?
    @State private var didInitialFit = false

    var body: some View {
        let layout = tree.layout
        let width = max(layout.width, 1) * scale
        let height = max(layout.height, 1) * scale
        GeometryReader { geo in
            ScrollViewReader { proxy in
                ScrollView([.horizontal, .vertical], showsIndicators: false) {
                    ZStack(alignment: .topLeading) {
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
                        // невидимые якоря, чтобы ScrollViewReader мог прокрутить к персоне
                        ForEach(layout.nodes) { node in
                            Color.clear
                                .frame(
                                    width: CGFloat(layout.nodeWidth) * scale,
                                    height: CGFloat(layout.nodeHeight) * scale
                                )
                                .offset(x: CGFloat(node.x) * scale, y: CGFloat(node.y) * scale)
                                .id(node.id)
                                .allowsHitTesting(false)
                        }
                    }
                    .frame(width: width, height: height, alignment: .topLeading)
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
                    if !didInitialFit {
                        didInitialFit = true
                        applyFit(geo: geo, proxy: proxy)
                    }
                }
                .onChange(of: fitToken) { _, _ in
                    applyFit(geo: geo, proxy: proxy)
                }
                .onChange(of: tree.layout.width) { _, _ in
                    applyFit(geo: geo, proxy: proxy)
                }
            }
        }
    }

    /// Подгоняет масштаб под высоту (все поколения видны) и центрирует на «стволе».
    private func applyFit(geo: GeometryProxy, proxy: ScrollViewProxy) {
        let layout = tree.layout
        let availableHeight = geo.size.height - 24
        let fitted = availableHeight > 0 ? availableHeight / CGFloat(max(layout.height, 1)) : 0.6
        withAnimation(.easeInOut(duration: 0.2)) {
            scale = min(max(fitted, 0.15), 1.0)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
            if let focus = layout.focus {
                proxy.scrollTo(focus, anchor: .center)
            } else if let first = layout.nodes.first {
                proxy.scrollTo(first.id, anchor: .topLeading)
            }
        }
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

        // Карточки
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

            let name = Self.truncate(person.shortName, max: 21)
            var nameText = ctx.resolve(Text(name).font(.system(size: 13, weight: .semibold)))
            nameText.shading = .color(.white)
            ctx.draw(nameText, at: CGPoint(x: rect.midX, y: rect.midY - 10), anchor: .center)

            let years = Self.truncate(person.lifespanText, max: 24)
            if !years.isEmpty {
                var yearsText = ctx.resolve(Text(years).font(.system(size: 11)))
                yearsText.shading = .color(Color(white: 0.85))
                ctx.draw(yearsText, at: CGPoint(x: rect.midX, y: rect.midY + 10), anchor: .center)
            }
        }
    }

    private static func truncate(_ s: String, max: Int) -> String {
        if s.count <= max { return s }
        return String(s.prefix(max - 1)) + "…"
    }
}
