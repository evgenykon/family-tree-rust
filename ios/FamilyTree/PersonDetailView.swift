import SwiftUI

struct PersonDetailView: View {
    @EnvironmentObject private var store: TreeStore
    let personId: Int64
    @State private var viewerDocId: Int64?

    var body: some View {
        Group {
            if let person = store.person(personId) {
                content(for: person)
            } else {
                Text("Персона не найдена")
                    .foregroundStyle(.secondary)
            }
        }
        .task(id: personId) {
            // Отладка: SIMCTL_CHILD_FTR_PHOTO=<docId> — сразу открыть фото на весь экран
            if let raw = ProcessInfo.processInfo.environment["FTR_PHOTO"], let id = Int64(raw) {
                viewerDocId = id
            }
        }
    }

    @ViewBuilder
    private func content(for p: Person) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                header(p)
                relations(p)
                eventsSection(p)
                if !p.note.isEmpty {
                    card("Заметка") {
                        Text(p.note)
                            .font(.callout)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                if !p.extra.isEmpty {
                    card("Дополнительно") {
                        VStack(alignment: .leading, spacing: 6) {
                            ForEach(p.extra, id: \.self) { f in
                                HStack(alignment: .top, spacing: 8) {
                                    Text(f.label + ":")
                                        .foregroundStyle(.secondary)
                                    Text(f.value)
                                }
                                .font(.callout)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                if !p.photos.isEmpty {
                    card("Фотографии (\(p.photos.count))") {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 3), spacing: 8) {
                            ForEach(p.photos, id: \.self) { docId in
                                Button {
                                    viewerDocId = docId
                                } label: {
                                    PhotoThumb(docId: docId, size: 96)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }
            }
            .padding(16)
        }
        .background(Color(white: 0.05))
        .navigationTitle(p.shortName)
        .inlineNavTitle()
        .photoViewer(item: $viewerDocId)
    }

    // MARK: - Шапка

    @ViewBuilder
    private func header(_ p: Person) -> some View {
        HStack(alignment: .top, spacing: 14) {
            if let first = p.photos.first {
                Button {
                    viewerDocId = first
                } label: {
                    PhotoThumb(docId: first, size: 92)
                }
                .buttonStyle(.plain)
            } else {
                ZStack {
                    Circle().fill(personColor(p).opacity(0.35))
                    Text(initials(p))
                        .font(.title3.bold())
                        .foregroundStyle(.white)
                }
                .frame(width: 92, height: 92)
            }
            VStack(alignment: .leading, spacing: 4) {
                Text(p.displayName)
                    .font(.title3.bold())
                    .fixedSize(horizontal: false, vertical: true)
                if !p.lifespanText.isEmpty {
                    Text(p.lifespanText)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                if !p.altSurname.isEmpty {
                    Text("другая фамилия: \(p.altSurname)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if !p.occupation.isEmpty {
                    Text(p.occupation)
                        .font(.caption)
                }
                if let bp = p.birthPlace, !bp.isEmpty {
                    Label(bp, systemImage: "mappin.and.ellipse")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if let dp = p.deathPlace, !dp.isEmpty {
                    Label(dp, systemImage: "mappin.and.ellipse")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if !p.phone.isEmpty || !p.email.isEmpty {
                    Text([p.phone, p.email].filter { !$0.isEmpty }.joined(separator: " · "))
                        .font(.caption2)
                        .foregroundStyle(.tertiary)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: - Родственники

    @ViewBuilder
    private func relations(_ p: Person) -> some View {
        let groups: [(String, [Int64])] = [
            ("Отец", p.father.map { [$0] } ?? []),
            ("Мать", p.mother.map { [$0] } ?? []),
            ("Супруги", p.spouses),
            ("Дети", p.children),
            ("Братья и сёстры", p.siblings),
        ].filter { !$0.1.isEmpty }

        if !groups.isEmpty {
            card("Семья") {
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(groups, id: \.0) { group in
                        Text(group.0)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                        ForEach(group.1, id: \.self) { id in
                            if let rel = store.person(id) {
                                NavigationLink(value: id) {
                                    HStack(spacing: 10) {
                                        Image(systemName: rel.isMale ? "person.fill" : rel.isFemale ? "person.fill" : "person")
                                            .foregroundStyle(personColor(rel))
                                            .frame(width: 20)
                                        VStack(alignment: .leading, spacing: 1) {
                                            Text(rel.displayName)
                                                .font(.callout)
                                                .lineLimit(1)
                                            if !rel.lifespanText.isEmpty {
                                                Text(rel.lifespanText)
                                                    .font(.caption2)
                                                    .foregroundStyle(.secondary)
                                            }
                                        }
                                        Spacer()
                                        Image(systemName: "chevron.right")
                                            .font(.caption2)
                                            .foregroundStyle(.tertiary)
                                    }
                                    .padding(.vertical, 4)
                                    .padding(.horizontal, 8)
                                    .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 8))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: - События

    private func visibleEvents(_ p: Person) -> [EventItem] {
        p.events.filter { ev in
            let role = ev.role ?? ""
            if role == "Отец" || role == "Мать" || role == "Участник" || role == "Женщина" && ev.gedcom == "BIRT" {
                return false
            }
            if role == "Мужчина" && ev.gedcom == "BIRT" {
                return false
            }
            return ev.hasDetails || !ev.title.isEmpty
        }
    }

    @ViewBuilder
    private func eventsSection(_ p: Person) -> some View {
        let items = visibleEvents(p)
        if !items.isEmpty {
            card("События (\(items.count))") {
                VStack(alignment: .leading, spacing: 14) {
                    ForEach(items) { ev in
                        EventRow(event: ev, onPhoto: { viewerDocId = $0 })
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: - Вспомогательное

    private func card<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.headline)
            content()
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 14))
    }

    private func personColor(_ p: Person) -> Color {
        p.isMale ? Color.blue : p.isFemale ? Color.pink : Color.gray
    }

    private func initials(_ p: Person) -> String {
        let a = p.surname.first.map(String.init) ?? ""
        let b = p.givenName.first.map(String.init) ?? ""
        let s = a + b
        return s.isEmpty ? "?" : s
    }
}

struct EventRow: View {
    let event: EventItem
    let onPhoto: (Int64) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(event.title)
                    .font(.subheadline.weight(.semibold))
                if let date = event.date {
                    Text(date.text)
                        .font(.subheadline)
                        .foregroundStyle(.green)
                }
                Spacer()
                if let role = event.role, !role.isEmpty {
                    Text(role)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }
            if let place = event.place, !place.isEmpty {
                Label(place, systemImage: "mappin.and.ellipse")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if !event.description.isEmpty {
                Text(event.description)
                    .font(.callout)
                    .fixedSize(horizontal: false, vertical: true)
            }
            ForEach(event.fields, id: \.self) { f in
                Text("\(f.label): \(f.value)")
                    .font(.caption)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !event.note.isEmpty {
                Text(event.note)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !event.photos.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(event.photos, id: \.self) { docId in
                            Button {
                                onPhoto(docId)
                            } label: {
                                PhotoThumb(docId: docId, size: 72)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
        }
    }
}

extension Int64: @retroactive Identifiable {
    public var id: Int64 { self }
}
