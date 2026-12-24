import SwiftUI

/// Раздел «Семья» в виде дерева: сверху родители (отец и мать на одном уровне),
/// затем дети родителей (братья/сёстры + место текущей персоны) от старшего к младшему,
/// затем супруги (столбцом сверху вниз, слева — квадрат персоны с золотой обводкой),
/// затем дети персоны от старшего к младшему. Уровни соединены линиями.
struct FamilyTreeView: View {
    @EnvironmentObject private var store: TreeStore
    let person: Person

    private let cardW: CGFloat = 200
    private let cardH: CGFloat = 54
    private let cardGap: CGFloat = 14
    private let rowGap: CGFloat = 42
    private let spouseVGap: CGFloat = 10
    private let avatarGap: CGFloat = 16

    private enum Kind { case horizontal, spouses }

    private struct Block {
        let kind: Kind
        /// Слоты строки: id родственника; nil — место текущей персоны (пустой слот).
        let slots: [Int64?]
        var top: CGFloat
        var height: CGFloat
        var width: CGFloat
        var startX: CGFloat
        var centers: [CGPoint]      // центры слотов
        var avatarCenter: CGPoint?  // центр квадрата персоны (только .spouses)
    }

    private func birthSort(_ id: Int64) -> Int64 {
        store.person(id)?.birth?.sort ?? Int64.max
    }

    /// Сортировка «от старшего к младшему»; без даты рождения — в конец.
    private func sortByBirth(_ ids: [Int64]) -> [Int64] {
        ids.enumerated().sorted { a, b in
            let sa = birthSort(a.element), sb = birthSort(b.element)
            if sa != sb { return sa < sb }
            return a.offset < b.offset
        }.map { $0.element }
    }

    private func buildBlocks() -> (blocks: [Block], totalW: CGFloat, totalH: CGFloat) {
        var specs: [(Kind, [Int64?])] = []
        var parents: [Int64] = []
        if let f = person.father { parents.append(f) }
        if let m = person.mother { parents.append(m) }
        if !parents.isEmpty { specs.append((.horizontal, parents.map { Optional($0) })) }

        // Дети родителей = сёстры/братья + текущая персона; текущая — пустой слот
        if !person.siblings.isEmpty {
            let kids = sortByBirth(person.siblings + [person.id])
            let slots: [Int64?] = kids.map { $0 == person.id ? nil : Optional($0) }
            specs.append((.horizontal, slots))
        }

        if !person.spouses.isEmpty { specs.append((.spouses, person.spouses.map { Optional($0) })) }

        // Дети персоны — от старшего к младшему
        if !person.children.isEmpty {
            let kids = sortByBirth(person.children)
            specs.append((.horizontal, kids.map { Optional($0) }))
        }

        func rowWidth(_ n: Int) -> CGFloat {
            CGFloat(n) * cardW + CGFloat(max(n - 1, 0)) * cardGap
        }
        func blockHeight(_ kind: Kind, _ n: Int) -> CGFloat {
            if kind == .spouses {
                return max(cardH, CGFloat(n) * cardH + CGFloat(max(n - 1, 0)) * spouseVGap)
            }
            return cardH
        }
        func blockWidth(_ kind: Kind, _ n: Int) -> CGFloat {
            if kind == .spouses { return cardH + avatarGap + cardW }
            return rowWidth(n)
        }

        let widths = specs.map { blockWidth($0.0, $0.1.count) }
        let totalW = max(widths.max() ?? 1, 1)

        var blocks: [Block] = []
        var y: CGFloat = 0
        for (kind, slots) in specs {
            let h = blockHeight(kind, slots.count)
            let w = blockWidth(kind, slots.count)
            let startX = (totalW - w) / 2
            var centers: [CGPoint] = []
            var avatarCenter: CGPoint?
            switch kind {
            case .horizontal:
                for i in 0..<slots.count {
                    let x = startX + cardW / 2 + CGFloat(i) * (cardW + cardGap)
                    centers.append(CGPoint(x: x, y: y + h / 2))
                }
            case .spouses:
                avatarCenter = CGPoint(x: startX + cardH / 2, y: y + h / 2)
                let colH = CGFloat(slots.count) * cardH + CGFloat(max(slots.count - 1, 0)) * spouseVGap
                let colTop = y + (h - colH) / 2
                let x = startX + cardH + avatarGap + cardW / 2
                for i in 0..<slots.count {
                    let cy = colTop + cardH / 2 + CGFloat(i) * (cardH + spouseVGap)
                    centers.append(CGPoint(x: x, y: cy))
                }
            }
            blocks.append(Block(kind: kind, slots: slots, top: y, height: h, width: w,
                                startX: startX, centers: centers, avatarCenter: avatarCenter))
            y += h + rowGap
        }
        let totalH = max(y - rowGap, 0)
        return (blocks, totalW, totalH)
    }

    var body: some View {
        let layout = buildBlocks()
        let blocks = layout.blocks
        let totalW = layout.totalW
        let totalH = layout.totalH

        GeometryReader { geo in
            ScrollView(.horizontal, showsIndicators: false) {
                ZStack(alignment: .topLeading) {
                    Canvas { ctx, _ in
                        drawLines(ctx: &ctx, blocks: blocks)
                    }
                    ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                        ForEach(Array(block.slots.enumerated()), id: \.offset) { i, slot in
                            if let id = slot, let rel = store.person(id), i < block.centers.count {
                                NavigationLink(value: id) {
                                    RelationCard(person: rel)
                                }
                                .buttonStyle(.plain)
                                .frame(width: cardW, height: cardH)
                                .position(block.centers[i])
                            }
                        }
                        if let c = block.avatarCenter {
                            // Текущая персона: квадрат с золотой обводкой (фото или инициалы)
                            PersonSquare(person: store.person(person.id) ?? person)
                                .frame(width: cardH, height: cardH)
                                .position(c)
                        }
                    }
                }
                .frame(width: totalW, height: totalH)
                // центрируем дерево, если оно уже окна; иначе — горизонтальный скролл
                .frame(width: max(geo.size.width, totalW), height: totalH, alignment: .center)
            }
        }
        .frame(height: totalH)
    }

    // MARK: - Линии дерева

    private func drawLines(ctx: inout GraphicsContext, blocks: [Block]) {
        let lineColor = Color.white.opacity(0.28)
        let lw: CGFloat = 2

        for (r, block) in blocks.enumerated() {
            // Родители: горизонтальная связь между отцом и матерью — только в промежутке
            // между карточками (карточки полупрозрачные, линия сквозь них просвечивала)
            if block.kind == .horizontal, block.slots.count == 2,
               r == 0, person.father != nil, person.mother != nil {
                let fromX = block.centers[0].x + cardW / 2
                let toX = block.centers[1].x - cardW / 2
                if toX > fromX {
                    var p = Path()
                    let y = block.centers[0].y
                    p.move(to: CGPoint(x: fromX, y: y))
                    p.addLine(to: CGPoint(x: toX, y: y))
                    ctx.stroke(p, with: .color(lineColor), lineWidth: lw)
                }
            }

            // Супруги: горизонтальные линии от квадрата персоны к каждому супругу
            if block.kind == .spouses, let av = block.avatarCenter {
                var p = Path()
                let fromX = av.x + cardH / 2
                for c in block.centers {
                    let toX = c.x - cardW / 2
                    if toX > fromX {
                        p.move(to: CGPoint(x: fromX, y: c.y))
                        p.addLine(to: CGPoint(x: toX, y: c.y))
                    }
                }
                ctx.stroke(p, with: .color(lineColor), lineWidth: lw)
            }

            guard r + 1 < blocks.count else { continue }
            let below = blocks[r + 1]

            // Точка выхода сверху текущего блока:
            // для строки с местом персоны — ровно над её слотом, иначе среднее
            let pivotX: CGFloat
            if block.kind == .spouses, let av = block.avatarCenter {
                pivotX = av.x
            } else if let personIdx = block.slots.firstIndex(where: { $0 == nil }),
                      personIdx < block.centers.count {
                pivotX = block.centers[personIdx].x
            } else {
                let xs = block.centers.map { $0.x }
                guard !xs.isEmpty else { continue }
                pivotX = xs.reduce(0, +) / CGFloat(xs.count)
            }
            let startY = block.top + block.height

            // Точки входа снизу следующего блока (верх карточек; для супругов — верх квадрата)
            let targets: [CGPoint]
            if below.kind == .spouses, let av = below.avatarCenter {
                targets = [CGPoint(x: av.x, y: below.top)]
            } else {
                targets = below.centers.map { CGPoint(x: $0.x, y: below.top) }
            }
            guard !targets.isEmpty else { continue }

            let busY = startY + (below.top - startY) / 2
            var p = Path()
            p.move(to: CGPoint(x: pivotX, y: startY))
            p.addLine(to: CGPoint(x: pivotX, y: busY))
            let xsAll = targets.map { $0.x } + [pivotX]
            p.move(to: CGPoint(x: xsAll.min()!, y: busY))
            p.addLine(to: CGPoint(x: xsAll.max()!, y: busY))
            for (i, t) in targets.enumerated() {
                var endY = t.y
                // Пустой слот (место текущей персоны) — линия проходит сквозь него до низа строки
                if below.kind == .horizontal, i < below.slots.count, below.slots[i] == nil {
                    endY = below.top + below.height
                }
                p.move(to: CGPoint(x: t.x, y: busY))
                p.addLine(to: CGPoint(x: t.x, y: endY))
            }
            ctx.stroke(p, with: .color(lineColor), lineWidth: lw)
        }
    }
}

/// Квадрат текущей персоны в дереве семьи: основное фото или инициалы, золотая обводка.
struct PersonSquare: View {
    @EnvironmentObject private var store: TreeStore
    let person: Person

    var body: some View {
        ZStack {
            Color(white: 0.14)
            if let docId = store.mainPhotoDocId(for: person),
               let img = store.cachedImage(for: docId),
               img.size.width > 0, img.size.height > 0 {
                Image(platformImage: img)
                    .resizable()
                    .scaledToFill()
            } else {
                Text(initials)
                    .font(.system(size: 18, weight: .bold))
                    .foregroundStyle(.white.opacity(0.9))
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 10))
        .overlay(
            RoundedRectangle(cornerRadius: 10)
                .stroke(Color(red: 1.0, green: 0.84, blue: 0.25), lineWidth: 3)
        )
    }

    private var initials: String {
        let a = person.surname.first.map(String.init) ?? ""
        let b = person.givenName.first.map(String.init) ?? ""
        let s = a + b
        return s.isEmpty ? "?" : s
    }
}

/// Карточка родственника в дереве семьи.
struct RelationCard: View {
    let person: Person

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "person.fill")
                .foregroundStyle(color)
                .frame(width: 22)
            VStack(alignment: .leading, spacing: 1) {
                Text(person.displayName)
                    .font(.callout.weight(.medium))
                    .lineLimit(1)
                if !person.lifespanText.isEmpty {
                    Text(person.lifespanText)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 4)
            Image(systemName: "chevron.right")
                .font(.caption2)
                .foregroundStyle(.tertiary)
        }
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.white.opacity(0.07), in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(Color.white.opacity(0.08), lineWidth: 1))
        .contentShape(Rectangle())
    }

    private var color: Color {
        person.isMale ? Color.blue : person.isFemale ? Color.pink : Color.gray
    }
}
